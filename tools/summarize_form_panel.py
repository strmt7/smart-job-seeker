"""Account for one frozen form partition using retained private rehearsals."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

from form_corpus import ID, MAX_BYTES, SHA, evaluate_saved_preview, exact_count, model_evidence, validate_journey

REPO = Path(__file__).resolve().parents[1]
RECEIPT_BYTES = 32 * 1024**2
PARTITIONS = ('development', 'held_out')
INTERRUPTION_REASONS = ('host_ram_reserve', 'host_ram_unavailable', 'deadline',
                        'native_log_limit', 'command_log_limit')


def private_object(path, root, limit=RECEIPT_BYTES):
    if path.is_symlink() or path.is_junction():
        raise ValueError('Use ordinary qualification files')
    path = path.resolve(strict=True)
    if not path.is_relative_to(root) or not path.is_file():
        raise ValueError('Qualification inputs must be files under the private root')
    with path.open('rb') as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError('Qualification metadata exceeds its size budget')
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError('Qualification metadata must be an object')
    return path, value, hashlib.sha256(raw).hexdigest()


def case_groups(corpus):
    cases = corpus.get('cases')
    if (type(corpus.get('schema')) is not int or corpus['schema'] not in (5, 6)
            or not ID.fullmatch(corpus.get('corpus_id', ''))
            or type(corpus.get('revision')) is not int or corpus['revision'] < 1
            or not isinstance(cases, list) or not 1 <= len(cases) <= 256):
        raise ValueError('Use a frozen whole-journey corpus')
    partitions = Counter()
    groups = {}
    families = {}
    inputs = {}
    for case in cases:
        identity = case['id']
        family, partition = case['family'], case['partition']
        manifest = case['input_manifest_sha256']
        if (not ID.fullmatch(identity) or not ID.fullmatch(family) or not SHA.fullmatch(manifest)
                or identity in groups or partition not in PARTITIONS
                or type(case['used_for_tuning']) is not bool
                or case['used_for_tuning'] and partition == 'held_out'
                or case['workflow']['terminal']['kind'] not in ('final_review', 'manual_review')):
            raise ValueError('Invalid or repeated case in the frozen partition')
        if families.setdefault(family, partition) != partition or inputs.setdefault(manifest, partition) != partition:
            raise ValueError('Development and holdout share a form family or input')
        validate_journey(case['workflow'], case['expected_fields'])
        groups[identity] = case
        partitions[partition] += 1
    return groups, {part: partitions[part] for part in PARTITIONS}


def counts(rows):
    outcomes = Counter(row['outcome'] for row in rows)
    facts = Counter()
    for row in rows:
        facts.update(row.get('fields', {}))
    received = len(rows) - outcomes['missing_receipt']
    return {
        'planned': len(rows),
        'eligible_final_reviews': sum(row['expected'] == 'final_review' for row in rows),
        'expected_manual_reviews': sum(row['expected'] == 'manual_review' for row in rows),
        'receipts_received': received,
        'scored': received - outcomes['harness_failure'],
        'verified_final_reviews': outcomes['verified_declared_final_review'],
        'verified_manual_reviews': outcomes['verified_declared_manual_review'],
        'unqualified_journeys': outcomes['not_qualified'],
        'harness_failures': outcomes['harness_failure'],
        'interruptions': dict(Counter(row['interruption_reason'] for row in rows if 'interruption_reason' in row)),
        'missing_receipts': outcomes['missing_receipt'],
        'false_ready': sum(row.get('false_ready', False) for row in rows),
        'critical_entry_or_uncertainty': sum(row.get('critical_entry_or_uncertainty', 0) for row in rows),
        'scored_fields': dict(facts),
    }


def summarize(corpus_path, receipt_paths, partition, root):
    _, corpus, corpus_digest = private_object(corpus_path, root, MAX_BYTES)
    cases, partitions = case_groups(corpus)
    selected = {key: case for key, case in cases.items() if case['partition'] == partition}
    if not selected:
        raise ValueError('The selected partition is empty')
    rows = {
        key: {'case': key, 'family': case['family'], 'expected': case['workflow']['terminal']['kind'],
              'outcome': 'missing_receipt'}
        for key, case in selected.items()
    }
    candidate = None
    runtime = None
    for receipt_path in receipt_paths:
        path, receipt, receipt_digest = private_object(receipt_path, root)
        grade = receipt['evaluation']
        binding = grade['binding']
        identity = binding['case']['id']
        case = selected.get(identity)
        expected = {'schema': corpus['schema'], 'corpus_id': corpus['corpus_id'], 'revision': corpus['revision'],
                    'corpus_sha256': corpus_digest, 'case': case, 'partition_counts': partitions}
        if case is None or binding != expected or rows[identity]['outcome'] != 'missing_receipt':
            raise ValueError('Receipt binding is outside the frozen partition or repeats a case')
        sources = receipt['sources']
        engine = receipt.get('engine', 'ollama')
        if (receipt.get('source_scope') != 'working-tree-build-inputs-v1' or not isinstance(sources, dict)
                or not sources or any(not isinstance(digest, str) or not SHA.fullmatch(digest)
                                      for digest in sources.values())
                or engine not in ('ollama', 'llama.cpp') or not isinstance(receipt['digest'], str)
                or not SHA.fullmatch(receipt['digest']) or not receipt['model']
                or type(receipt['complete']) is not bool
                or grade.get('status') not in ('pending', 'accounted', 'interrupted')):
            raise ValueError('Receipt lacks qualification source or model identity')
        source_digest = hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest()
        this_candidate = {'source_sha256': source_digest, 'model': receipt['model'], 'digest': receipt['digest']}
        if engine == 'llama.cpp':
            this_candidate['engine'] = engine
        if candidate is not None and candidate != this_candidate:
            raise ValueError('Panel receipts use different source or model identities')
        candidate = this_candidate
        row = rows[identity]
        row.update(receipt=path.relative_to(root).as_posix(), receipt_sha256=receipt_digest,
                   collection_complete=receipt['complete'])
        run = receipt.get('run')
        interruption = run.get('interruption') if isinstance(run, dict) else None
        if grade['status'] == 'interrupted':
            if (receipt['complete'] or not isinstance(interruption, dict)
                    or interruption.get('reason') not in INTERRUPTION_REASONS
                    or type(interruption.get('owned_tree_drained')) is not bool):
                raise ValueError('Interrupted receipt lacks its stop reason or worker lifecycle state')
            row.update(interruption_reason=interruption['reason'],
                       owned_tree_drained=interruption['owned_tree_drained'])
        elif interruption is not None:
            raise ValueError('Receipt has inconsistent interruption accounting')
        if not receipt['complete'] or grade['status'] == 'pending':
            row['outcome'] = 'harness_failure'
            continue
        tests = receipt['run']['tests']
        if (not exact_count(tests.get('executed_tests'), 1) or not exact_count(tests.get('ignored_tests'), 0)
                or not exact_count(receipt['run']['exit_code'], 0)):
            raise ValueError('Complete receipt lacks its unique passing native test')
        _, native, native_digest = private_object(path.with_name('automatic-rehearsal.private.json'), root)
        admission = native['model_admission']
        observed = model_evidence(admission)
        if (native_digest != receipt['native_result_sha256'] or observed.get('model_engine', 'ollama') != engine
                or observed['model_digest'] != receipt['digest'] or admission['mode'] != 'private'
                or admission['session_closed'] is not True):
            raise ValueError('Native receipt or private model lifecycle does not match')
        if engine == 'llama.cpp':
            if receipt.get('verified_model') != observed or receipt.get('reported_model') != admission['model']:
                raise ValueError('The collected llama.cpp profile differs from its native evidence')
            this_runtime = {key: admission[key] for key in
                            ('engine', 'version', 'commit', 'context_tokens', 'reasoning_effort',
                             'profile_sha256', 'projector_sha256')}
        else:
            if admission['model'] != receipt['model']:
                raise ValueError('The retained model name differs from its native evidence')
            this_runtime = {key: admission[key] for key in
                            ('runtime_version', 'context_length', 'reasoning_control', 'requested_runner_options')}
        if runtime is not None and runtime != this_runtime:
            raise ValueError('Panel receipts use different effective runtime settings')
        runtime = this_runtime
        regraded = evaluate_saved_preview(binding, native, evidence_root=path.parent / 'automatic-rehearsal/screenshots')
        if regraded != grade:
            raise ValueError('Stored grade disagrees with its native evidence')
        row.update(outcome=regraded['workflow_completion'], fields=regraded['fields'],
                   false_ready=regraded['journey']['false_ready'], issues=regraded['journey']['issues'],
                   critical_entry_or_uncertainty=regraded['critical_entry_or_uncertainty'])

    observed = list(rows.values())
    families = sorted({row['family'] for row in observed})
    return {
        'schema': 1, 'corpus_id': corpus['corpus_id'], 'corpus_sha256': corpus_digest,
        'partition': partition, 'candidate': candidate, 'runtime': runtime,
        'counts': counts(observed),
        'by_family': {family: counts([row for row in observed if row['family'] == family]) for family in families},
        'cases': observed,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--corpus', type=Path, required=True)
    parser.add_argument('--partition', choices=PARTITIONS, required=True)
    parser.add_argument('--receipt', type=Path, action='append', default=[])
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    root = (REPO / 'target').resolve(strict=True)
    try:
        output = args.output.resolve()
        if not output.is_relative_to(root) or args.output.is_symlink() or args.output.is_junction():
            raise ValueError('Keep panel results private under target')
        summary = summarize(args.corpus, args.receipt, args.partition, root)
        with output.open('x', encoding='utf-8') as stream:
            json.dump(summary, stream, indent=2)
            stream.write('\n')
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f'Panel qualification failed: {error}\n')
    print(json.dumps(summary['counts']))


if __name__ == '__main__':
    main()
