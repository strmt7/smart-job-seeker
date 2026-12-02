"""Account for one frozen form partition using retained private rehearsals."""

import argparse
from collections import Counter
import hashlib
import json
from math import sqrt
from pathlib import Path
import runpy

from form_corpus import (MAX_BYTES, MAX_CANDIDATE_BYTES, SHA, bind_case, evaluate_saved_preview, exact_count,
                         model_evidence, read_corpus, validate_corpus)
from json_input import decode_json
from qualify_preparation_ui import (ORIGINAL_CANDIDATE_NAME, PANEL_RUN_NAME, PARTITIONS, PROFILE,
                                    RECEIPT_NAME, archive_record, compiled_binding, grade_frozen_case, panel_case_folder,
                                    selected_panel_cases, verify_seeded_candidate)

REPO = Path(__file__).resolve().parents[1]
RECEIPT_BYTES = 32 * 1024**2
PREPARATION_MANIFEST = 'preparation-manifest.json'
PREPARATION_MANIFEST_BYTES = 512 * 1024
PREPARATION_MAX_FILES = 2_000
PREPARATION_MAX_BYTES = 384 * 1024**2
# Held-out composition from the stable release execution plan.
RELEASE_INTAKE_MINIMA = {'eligible': 60, 'manual': 24, 'families': 10, 'per_family': 4, 'locales': 2}
INTERRUPTION_REASONS = ('host_ram_reserve', 'host_ram_unavailable', 'deadline',
                        'native_log_limit', 'command_log_limit')
UNSCORED_OUTCOMES = {'missing_receipt', 'harness_failure'}
VERIFIED_OUTCOMES = {'verified_declared_final_review', 'verified_declared_manual_review'}
PAIRED_OUTCOMES = {
    (True, True): 'both_verified',
    (True, False): 'baseline_only_verified',
    (False, True): 'candidate_only_verified',
    (False, False): 'neither_verified',
}
UNPAIRED_OUTCOMES = {
    (True, False): 'baseline_only_scored',
    (False, True): 'candidate_only_scored',
    (False, False): 'neither_scored',
}


def private_file(path, root):
    if path.is_symlink() or path.is_junction():
        raise ValueError('Use ordinary qualification files')
    path = path.resolve(strict=True)
    if not path.is_relative_to(root) or not path.is_file():
        raise ValueError('Qualification inputs must be files under the private root')
    return path


def private_object(path, root, limit=RECEIPT_BYTES):
    path = private_file(path, root)
    with path.open('rb') as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError('Qualification metadata exceeds its size budget')
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError('Qualification metadata must be an object')
    return path, value, hashlib.sha256(raw).hexdigest()


def preparation_file_matches(path, size, expected):
    remaining = size
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        while remaining:
            block = stream.read(min(remaining, 1024**2))
            if not block:
                return False
            digest.update(block)
            remaining -= len(block)
        return not stream.read(1) and digest.hexdigest() == expected


def verify_compiled_preparation(record, terminal, snapshot, source_attempt):
    """Recheck the retained files before crediting a compiled final review."""
    preview = terminal['result']['preview']
    reference = preview.get('preparation_archive')
    if not isinstance(reference, dict) or reference.get('status') != 'saved':
        raise ValueError('Saved preparation has no verified file inventory')
    size, expected = reference.get('bytes'), reference.get('sha256')
    if (reference.get('name') != PREPARATION_MANIFEST or type(size) is not int
            or not 1 <= size <= PREPARATION_MANIFEST_BYTES
            or not isinstance(expected, str) or not SHA.fullmatch(expected)):
        raise ValueError('Saved preparation has an invalid inventory reference')
    inventory = record / PREPARATION_MANIFEST
    if private_file(inventory, record) != inventory:
        raise ValueError('Saved preparation inventory path changed')
    with inventory.open('rb') as stream:
        raw = stream.read(size + 1)
    if len(raw) != size or hashlib.sha256(raw).hexdigest() != expected:
        raise ValueError('Saved preparation inventory differs from its receipt')
    try:
        manifest = decode_json(raw)
    except (ValueError, RecursionError) as error:
        raise ValueError('Saved preparation inventory could not be decoded') from error
    identity = ('job_id', 'attempt_id', 'request_sha256', 'source_page', 'candidate_snapshot_sha256')
    source = terminal.get('source_page')
    request = terminal.get('request_sha256')
    if (not isinstance(manifest, dict) or not exact_count(manifest.get('schema'), 1)
            or manifest.get('scope') != 'saved_form_preparation'
            or manifest.get('run_status') != terminal['status'] or manifest.get('final_review_recorded') is not True
            or not isinstance(source, dict) or source.get('attempt_id') != source_attempt
            or not isinstance(request, str) or not SHA.fullmatch(request)
            or any(name not in terminal or manifest.get(name) != terminal[name] for name in identity)):
        raise ValueError('Saved preparation inventory belongs to a different run')
    files = manifest.get('files')
    if (not isinstance(files, dict) or len(files) > PREPARATION_MAX_FILES
            or not exact_count(reference.get('files'), len(files))
            or not {'original-job.json', 'original-job.txt'} <= files.keys()):
        raise ValueError('Saved preparation inventory has an incomplete file list')

    required = {'screenshots/rehearsal-candidate.json': terminal['candidate_snapshot_sha256']}
    required.update({f'screenshots/{view["image"]}': view['sha256'] for view in preview['views']})
    documents = snapshot.get('documents', [])
    if not isinstance(documents, list) or len(documents) > 16:
        raise ValueError('Saved preparation has an invalid document selection')
    for index, document in enumerate(documents):
        if not isinstance(document, dict):
            raise ValueError('Saved preparation has an invalid document selection')
        name, digest = document.get('filename'), document.get('sha256')
        if (name not in ('resume.pdf', 'cover-letter.pdf', f'supporting-{index}.pdf')
                or not isinstance(digest, str) or not SHA.fullmatch(digest)):
            raise ValueError('Saved preparation has an invalid document selection')
        required[f'materials/rehearsal-documents/{name}'] = digest
    if not required.keys() <= files.keys():
        raise ValueError('Saved preparation inventory omits a required artifact')

    total = 0
    for name, item in files.items():
        if ('\\' in name or ':' in name or any(part in ('', '.', '..') for part in name.split('/'))
                or not isinstance(item, dict)):
            raise ValueError('Saved preparation inventory contains an invalid file')
        size, expected = item.get('bytes'), item.get('sha256')
        if (type(size) is not int or size < 0 or not isinstance(expected, str) or not SHA.fullmatch(expected)
                or expected != required.get(name, expected)):
            raise ValueError('Saved preparation inventory contains an invalid file reference')
        total += size
        if total > PREPARATION_MAX_BYTES:
            raise ValueError('Saved preparation inventory exceeds its read budget')
        path = record / name
        if private_file(path, record) != path or not preparation_file_matches(path, size, expected):
            raise ValueError('A retained preparation file differs from its inventory')


def native_evidence_digest(value):
    """Keep the identity of a regraded observation independent of JSON formatting."""
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':'),
                                     allow_nan=False).encode()).hexdigest()


def runtime_identity(admission):
    identity = {key: admission[key] for key in ('engine', 'version', 'commit', 'context_tokens',
                                                'reasoning_effort', 'profile_sha256', 'projector_sha256')}
    for key in ('runtime_inventory_sha256', 'launch_args_sha256', 'load_mode'):
        if key in admission:
            identity[key] = admission[key]
    return identity


def verify_archive_intake(corpus_path, archive_root, root):
    """Verify the archived entry bodies independently of URLs and ancestry labels."""
    archive_root = Path(archive_root)
    if archive_root.is_symlink() or archive_root.is_junction():
        raise ValueError('Use an ordinary private archive directory')
    archives = archive_root.resolve(strict=True)
    if not archives.is_relative_to(root) or not archives.is_dir():
        raise ValueError('Keep panel archives under the private root')
    corpus, corpus_digest = read_corpus(private_file(corpus_path, root))
    cases, partitions = validate_corpus(corpus)
    archive_type = runpy.run_path(str(REPO / 'crates/waypoint_browser/src/rehearsal_replay.py'))['Archive']
    bodies = {}
    for case_id, case in cases.items():
        captured = archives / case_id / 'source-page'
        source = captured / 'inventory.json'
        resolved, inventory, _ = private_object(source, archives, 128 * 1024)
        if resolved != source:
            raise ValueError(f'Redirected archive inventory for {case_id}')
        files = inventory.get('files')
        entry = inventory.get('entry')
        name = 'replay.json'
        if (not exact_count(inventory.get('schema'), 1) or not isinstance(files, dict) or len(files) > 516
                or not isinstance(entry, str) or entry == name or entry not in files
                or files.get(name) != case['input_manifest_sha256']):
            raise ValueError(f'Archive inventory differs from frozen case {case_id}')
        path = captured / 'archive' / name
        if private_file(path, archives) != path:
            raise ValueError(f'Redirected archive manifest for {case_id}')
        try:
            archive = archive_type(path.parent, name, files, entry)
        except (ValueError, OSError) as error:
            raise ValueError(f'Archive validation failed for {case_id}: {error}') from error
        partition = case['partition']
        for digest in sorted(archive.entry_document_sha256s):
            previous_partition, matching = bodies.setdefault(digest, (partition, []))
            if previous_partition != partition:
                raise ValueError(f'Exact entry body reused across partitions by {matching[0]} and {case_id}')
            matching.append(case_id)
    reused = [dict(partition=partition, entry_sha256=digest, cases=matching)
              for digest, (partition, matching) in bodies.items() if len(matching) > 1]
    return {'corpus_sha256': corpus_digest, 'entries_checked': len(cases),
            'distinct_entry_bodies': len(bodies), 'partitions': partitions, 'reused_entries': reused}


def release_intake(summary, archives):
    """Report declared held-out coverage before any model or workflow runs."""
    if summary['partition'] != 'held_out' or archives['corpus_sha256'] != summary['corpus_sha256']:
        raise ValueError('Release intake requires verified archives for the exact held-out corpus')
    rows = summary['cases']
    if not rows or any('provenance' not in row for row in rows):
        raise ValueError('Release intake requires provenance for every schema 6 case')
    eligible = [row for row in rows if row['expected'] == 'final_review']
    families = Counter(row['family'] for row in eligible)
    locales = Counter(row['provenance']['locale'].lower() for row in eligible)
    observed = {'eligible': len(eligible), 'manual': sum(row['expected'] == 'manual_review' for row in rows),
                'families': len(families), 'locales': len(locales)}
    minimum = RELEASE_INTAKE_MINIMA
    remaining = {key: max(0, minimum[key] - value) for key, value in observed.items()}
    per_family = {key: minimum['per_family'] - value for key, value in sorted(families.items())
                  if value < minimum['per_family']}
    return {'required': dict(minimum), 'planned': observed, 'remaining': remaining,
            'eligible_by_family': dict(sorted(families.items())),
            'eligible_by_locale': dict(sorted(locales.items())), 'remaining_by_family': per_family,
            'meets_declared_minima': not any(remaining.values()) and not per_family,
            'reused_entry_groups': [group for group in archives['reused_entries']
                                    if group['partition'] == 'held_out']}


def form_outcome_gate(summary, intake):
    """Apply the proposed R02 thresholds to the independently regraded receipts."""
    observed = summary['counts']
    eligible = observed['eligible_final_reviews']
    required = (9 * eligible + 9) // 10
    missing_candidate_proof = [row['case'] for row in summary['cases']
                               if row.get('original_candidate_verified') is not True]
    missed_families = {}
    for family, result in summary['by_family'].items():
        planned = result['eligible_final_reviews']
        minimum = (3 * planned + 3) // 4
        verified = result['verified_final_reviews']
        if verified < minimum:
            missed_families[family] = {'verified': verified, 'planned': planned, 'required': minimum}
    checks = {
        'planned_composition': intake['meets_declared_minima'],
        'every_case_scored': observed['scored'] == observed['planned'],
        'every_original_candidate_verified': not missing_candidate_proof,
        'overall_final_reviews': observed['verified_final_reviews'] >= required,
        'final_reviews_by_family': not missed_families,
        'all_expected_stops_verified': observed['verified_manual_reviews'] == observed['expected_manual_reviews'],
        'zero_false_ready': observed['false_ready'] == 0,
        'zero_critical_entry_or_uncertainty': observed['critical_entry_or_uncertainty'] == 0,
    }
    return {'meets_measured_thresholds': all(checks.values()), 'checks': checks,
            'required_final_reviews': required, 'families_below_minimum': missed_families,
            'missing_original_candidate_proof': missing_candidate_proof}


def wilson_95(verified, total):
    proportion = verified / total
    z = 1.959963984540054  # Two-sided 95% normal quantile.
    weight = z * z / total
    center = (proportion + weight / 2) / (1 + weight)
    half_width = z * sqrt((proportion * (1 - proportion) + weight / 4) / total) / (1 + weight)
    return {'lower': max(0.0, center - half_width), 'upper': min(1.0, center + half_width)}


def counts(rows):
    outcomes = Counter(row['outcome'] for row in rows)
    facts = Counter()
    for row in rows:
        facts.update(row.get('fields', {}))
    received = len(rows) - outcomes['missing_receipt']
    eligible = [row for row in rows if row['expected'] == 'final_review']
    eligible_received = sum(row['outcome'] != 'missing_receipt' for row in eligible)
    eligible_scored = sum(row['outcome'] not in UNSCORED_OUTCOMES for row in eligible)
    verified = outcomes['verified_declared_final_review']
    denominators = {'eligible_planned': len(eligible), 'eligible_scored': eligible_scored,
                    'all_received': received}
    rates = {name: {'denominator': total, 'fraction': verified / total if total else None}
             for name, total in denominators.items()}
    rates['eligible_wilson_95'] = (
        wilson_95(verified, eligible_scored) if eligible and eligible_scored == len(eligible) else None
    )
    return {
        'planned': len(rows),
        'eligible_final_reviews': len(eligible),
        'eligible_final_receipts_received': eligible_received,
        'eligible_final_cases_scored': eligible_scored,
        'expected_manual_reviews': sum(row['expected'] == 'manual_review' for row in rows),
        'receipts_received': received,
        'scored': received - outcomes['harness_failure'],
        'verified_final_reviews': verified,
        'final_review_rates': rates,
        'verified_manual_reviews': outcomes['verified_declared_manual_review'],
        'unqualified_journeys': outcomes['not_qualified'],
        'harness_failures': outcomes['harness_failure'],
        'interruptions': dict(Counter(row['interruption_reason'] for row in rows if 'interruption_reason' in row)),
        'missing_receipts': outcomes['missing_receipt'],
        'false_ready': sum(row.get('false_ready', False) for row in rows),
        'critical_entry_or_uncertainty': sum(row.get('critical_entry_or_uncertainty', 0) for row in rows),
        'scored_fields': dict(facts),
    }


def require_independent_evidence(rows):
    for key, label in (('receipt_sha256', 'a receipt'), ('native_evidence_sha256', 'native evidence'),
                       ('native_attempt_id', 'native evidence from one attempt')):
        observed = {}
        for row in rows:
            value = row.get(key)
            if value:
                if value in observed:
                    raise ValueError(f"Panel cases {observed[value]} and {row['case']} share {label}")
                observed[value] = row['case']


def panel_result(corpus, corpus_digest, partition, rows, candidate, runtime):
    observed = list(rows.values())
    require_independent_evidence(observed)
    families = sorted({row['family'] for row in observed})
    result = {
        'schema': 1, 'corpus_id': corpus['corpus_id'], 'corpus_sha256': corpus_digest,
        'partition': partition, 'candidate': candidate, 'runtime': runtime,
        'counts': counts(observed),
        'by_family': {family: counts([row for row in observed if row['family'] == family]) for family in families},
        'cases': observed,
    }
    if any('provenance' in row for row in observed):
        locales = sorted({row['provenance']['locale'].lower() for row in observed})
        result['by_locale'] = {
            locale: counts([row for row in observed if row['provenance']['locale'].lower() == locale])
            for locale in locales
        }
    return result


def comparison_counts(cases):
    observed = Counter(case['comparison_outcome'] for case in cases)
    paired = {outcome: observed[outcome] for outcome in PAIRED_OUTCOMES.values()}
    unpaired = {outcome: observed[outcome] for outcome in UNPAIRED_OUTCOMES.values()}
    return {'planned': len(cases), 'paired_scored': sum(paired.values()), **paired, **unpaired}


def compare_panels(baseline, candidate):
    """Compare two independently regraded panels over the same frozen inputs."""
    identity = ('schema', 'corpus_id', 'corpus_sha256', 'partition', 'execution')
    if any(baseline.get(key) != candidate.get(key) for key in identity):
        raise ValueError('Paired panels require the same frozen partition and execution method')
    earlier = {row['case']: row for row in baseline['cases']}
    if (len(earlier) != len(baseline['cases']) or len(earlier) != len(candidate['cases'])
            or earlier.keys() != {row['case'] for row in candidate['cases']}):
        raise ValueError('Paired panels contain different planned cases')
    require_independent_evidence([*baseline['cases'], *candidate['cases']])

    evidence_keys = ('outcome', 'observed_workflow_completion', 'receipt', 'receipt_sha256',
                     'native_evidence_sha256', 'native_attempt_id',
                     'interruption_reason', 'owned_tree_drained', 'false_ready',
                     'critical_entry_or_uncertainty')
    comparisons = []
    for row in candidate['cases']:
        previous = earlier[row['case']]
        if any(previous[key] != row[key] for key in ('family', 'expected')):
            raise ValueError('Paired case truth differs')
        outcomes = (previous['outcome'], row['outcome'])
        scored = tuple(outcome not in UNSCORED_OUTCOMES for outcome in outcomes)
        if all(scored):
            verified = tuple(outcome in VERIFIED_OUTCOMES for outcome in outcomes)
            comparison = PAIRED_OUTCOMES[verified]
        else:
            comparison = UNPAIRED_OUTCOMES[scored]
        comparisons.append({
            'case': row['case'], 'family': row['family'], 'expected': row['expected'],
            'comparison_outcome': comparison,
            'baseline': {key: previous[key] for key in evidence_keys if key in previous},
            'candidate': {key: row[key] for key in evidence_keys if key in row},
        })

    return {
        'baseline': {key: baseline[key] for key in ('candidate', 'runtime', 'binary_identity', 'counts')
                     if key in baseline},
        'counts': comparison_counts(comparisons),
        'by_family': {family: comparison_counts([row for row in comparisons if row['family'] == family])
                      for family in candidate['by_family']},
        'cases': comparisons,
    }


def compiled_case_result(path, receipt, root, corpus, case):
    steps = receipt['steps']
    planned_steps = ['seed', 'build', 'ui']
    if (not isinstance(steps, list) or len(steps) > len(planned_steps)
            or [step['name'] for step in steps] != planned_steps[:len(steps)]
            or type(receipt['complete']) is not bool):
        raise ValueError('Invalid compiled controller stages')
    evaluation = receipt.get('evaluation')
    version = receipt.get('receipt_version', 1)
    if type(version) is not int or version not in (1, 2, 3):
        raise ValueError('Unsupported compiled receipt version')
    interruptions = [step['interruption'] for step in steps if 'interruption' in step]
    if interruptions:
        stop = steps[-1].get('interruption')
        if (receipt['complete'] or evaluation is not None or interruptions != [stop]
                or not isinstance(stop, dict) or stop.get('reason') not in INTERRUPTION_REASONS
                or type(stop.get('owned_tree_drained')) is not bool):
            raise ValueError('Compiled interruption lacks its stop reason or worker lifecycle state')
        return (dict(outcome='harness_failure', collection_complete=False,
                     interruption_reason=stop['reason'], owned_tree_drained=stop['owned_tree_drained']),
                None, None)
    if evaluation is None and not receipt['complete']:
        return {'outcome': 'harness_failure', 'collection_complete': False}, None, None
    if len(steps) != len(planned_steps) or not all(exact_count(step.get('exit_code'), 0) for step in steps):
        raise ValueError('Scored compiled receipt lacks completed build and UI stages')

    folder = path.parent
    _, fixture, _ = private_object(folder / 'fixture.private.json', root)
    truth_path, truth, truth_sha = private_object(folder / 'frozen-truth.private.json', root, MAX_BYTES)
    rebound = dict(case, candidate_snapshot_sha256=fixture['candidate_snapshot_sha256'])
    expected_truth = dict(corpus, cases=[rebound if item['id'] == case['id'] else item
                                        for item in corpus['cases']])
    if truth != expected_truth or receipt['seeded_case'] != compiled_binding(rebound, truth_sha):
        raise ValueError('Compiled seeded truth differs beyond its candidate identity')
    profile = case['profile_sha256']
    if fixture.get('candidate_profile_sha256', profile if version < 3 else None) != profile:
        raise ValueError('Compiled fixture does not match the frozen candidate profile')
    _, terminal, terminal_sha = private_object(folder / 'terminal.private.json', root)
    _, recovery, recovery_sha = private_object(folder / 'recovery.private.json', root)
    identity_keys = ('app_sha256', 'browser_sha256', 'ui_sha256')
    identity_bound = version >= 2 or receipt['complete'] or any(key in receipt for key in identity_keys)
    if identity_bound and any(not isinstance(receipt.get(key), str) or not SHA.fullmatch(receipt[key])
                              for key in identity_keys):
        raise ValueError('Scored compiled receipt lacks its binary or UI identity')
    if (terminal_sha != receipt['terminal_sha256']
            or (identity_bound and recovery_sha != receipt['ui_sha256'])
            or terminal['status'] != 'complete' or terminal['kind'] != 'recorded_preview'
            or terminal['record_saved'] is not True or recovery['workspace_reopened'] is not True
            or recovery['app_closed'] is not True or not exact_count(recovery['rendered_external_requests'], 0)
            or not exact_count(recovery['page_errors'], 0)
            or not terminal['task_id'] == terminal['attempt_id'] == recovery['task_id']
            or terminal['job_id'] != fixture['job_id']
            or any(row['candidate_snapshot_sha256'] != rebound['candidate_snapshot_sha256']
                   for row in (terminal, recovery))):
        raise ValueError('Compiled terminal evidence or application lifecycle does not match')

    record = archive_record(folder, terminal['attempt_id'])
    if record.resolve(strict=True) != record:
        raise ValueError('Redirected compiled application record')
    saved_source = archive_record(folder, fixture['copy_id'])
    manifest, _, _ = private_object(saved_source / 'source-page/archive/replay.json', root, MAX_BYTES)
    candidate_path, snapshot, _ = private_object(record / 'screenshots/rehearsal-candidate.json',
                                                  root, MAX_CANDIDATE_BYTES)
    if snapshot['job_id'] != fixture['job_id']:
        raise ValueError('Compiled candidate snapshot belongs to another job')
    if version >= 3:
        _, original, original_sha = private_object(folder / ORIGINAL_CANDIDATE_NAME,
                                                   root, MAX_CANDIDATE_BYTES)
        if original_sha != case['candidate_snapshot_sha256']:
            raise ValueError('Compiled original candidate differs from the frozen snapshot')
        verify_seeded_candidate(original, snapshot, fixture['job_id'])
    binding = bind_case(truth_path, case['id'], manifest, PROFILE, candidate_snapshot=candidate_path)
    regraded = grade_frozen_case(folder, binding, terminal)
    if regraded != evaluation or receipt['complete'] is not regraded['passed']:
        raise ValueError('Stored compiled grade disagrees with its native evidence')
    grade = regraded['case']
    admission = terminal['result']['preview']['model_admission']
    if admission['engine'] != 'llama.cpp' or admission['mode'] != 'private':
        raise ValueError('Compiled receipt lacks owned native inference')
    model = {'engine': 'llama.cpp', 'model': admission['model'], 'digest': grade['model_digest']}
    runtime = runtime_identity(admission)
    binary = {key: receipt[key] for key in ('app_sha256', 'browser_sha256')} if identity_bound else None
    workflow = grade['workflow_completion']
    outcome = workflow if regraded['passed'] else 'not_qualified'
    issues = list(grade['journey']['issues'])
    if outcome != workflow:
        issues.append('Observed workflow used a model configuration outside the reviewed profile')
    if workflow == 'verified_declared_final_review':
        try:
            verify_compiled_preparation(record, terminal, snapshot, fixture['copy_id'])
        except ValueError as error:
            issues.append(str(error))
            outcome = 'not_qualified'
        except OSError:
            issues.append('Saved preparation files are missing or unreadable')
            outcome = 'not_qualified'
    result = dict(outcome=outcome, observed_workflow_completion=workflow, collection_complete=True,
                  fields=grade['fields'], false_ready=grade['journey']['false_ready'], issues=issues,
                  critical_entry_or_uncertainty=grade['critical_entry_or_uncertainty'],
                  binary_identity=binary, native_evidence_sha256=native_evidence_digest(terminal),
                  original_candidate_verified=version >= 3)
    if version >= 3:
        result['native_attempt_id'] = terminal['attempt_id']
    return result, model, runtime


def summarize_compiled(corpus, corpus_digest, selected, rows, receipt_paths, partition, root,
                       expected_paths):
    if corpus['schema'] != 6:
        raise ValueError('Compiled panels require exact saved candidate inputs')
    source = qualifier = candidate = runtime = binary = None
    for receipt_path in receipt_paths:
        path, receipt, receipt_digest = private_object(receipt_path, root)
        sources = receipt['sources']
        if (receipt['scenario'] not in ('history', 'mixed', 'contacts')
                or not isinstance(sources, dict)
                or not any(name.replace('\\', '/') == 'tools/qualify_preparation_ui.py' for name in sources)
                or any(not isinstance(digest, str) or not SHA.fullmatch(digest) for digest in sources.values())):
            raise ValueError('Receipt is outside compiled native preparation')
        original = receipt['original_case']
        identity = original['id']
        if path in expected_paths and expected_paths[path] != identity:
            raise ValueError('Compiled panel receipt belongs to a different case directory')
        case = selected.get(identity)
        if (case is None or rows[identity]['outcome'] != 'missing_receipt'
                or original != compiled_binding(case, corpus_digest)):
            raise ValueError('Compiled receipt binding is outside the frozen partition or repeats a case')
        digest = receipt['source_sha256']
        if (not SHA.fullmatch(digest) or (source is not None and source != digest)
                or (qualifier is not None and qualifier != sources)):
            raise ValueError('Compiled panel receipts use different or invalid build inputs')
        source, qualifier = digest, sources
        outcome, model, effective_runtime = compiled_case_result(path, receipt, root, corpus, case)
        if model is not None:
            observed_binary = outcome['binary_identity']
            if binary is not None and observed_binary is not None and binary != observed_binary:
                raise ValueError('Compiled panel receipts use different app or browser binaries')
            if observed_binary is not None:
                binary = observed_binary
            model['source_sha256'] = source
            if candidate is not None and (model != candidate or runtime != effective_runtime):
                raise ValueError('Compiled panel receipts use different effective runtime settings')
            candidate, runtime = model, effective_runtime
        rows[identity].update(outcome, receipt=path.relative_to(root).as_posix(), receipt_sha256=receipt_digest)
    report = panel_result(corpus, corpus_digest, partition, rows, candidate, runtime)
    report['execution'] = 'compiled_windows_preparation'
    report['binary_identity'] = binary
    return report


def panel_receipt_paths(directory, root, cases, partition, corpus_digest):
    """Collect only ordinary receipts in the segment's declared selection."""
    if directory.is_symlink() or directory.is_junction():
        raise ValueError('Use an ordinary panel receipt directory')
    directory = directory.resolve(strict=True)
    if not directory.is_relative_to(root) or not directory.is_dir():
        raise ValueError('Keep panel receipts under the private root')
    _, manifest, _ = private_object(directory / PANEL_RUN_NAME, root, 64 * 1024)
    if (manifest.keys() != {'partition', 'corpus_sha256', 'after_case', 'max_cases', 'cases'}
            or manifest['partition'] != partition or manifest['corpus_sha256'] != corpus_digest):
        raise ValueError('Panel directory belongs to a different corpus or partition')
    planned = selected_panel_cases(cases, partition, manifest['after_case'], manifest['max_cases'])
    if manifest['cases'] != planned:
        raise ValueError('Panel directory case order differs from frozen selection')
    receipts = {}
    for case_id in planned:
        folder = panel_case_folder(directory, case_id)
        path = folder / RECEIPT_NAME
        if folder.is_symlink() or folder.is_junction() or path.is_symlink() or path.is_junction():
            raise ValueError('Redirected panel case directory or receipt')
        if path.exists():
            receipts[private_file(path, root)] = case_id
    return receipts


def summarize(corpus_path, receipt_paths, partition, root, *, compiled=False, receipt_directories=()):
    root = Path(root).resolve(strict=True)
    corpus, corpus_digest = read_corpus(private_file(corpus_path, root))
    cases, partitions = validate_corpus(corpus)
    if corpus['schema'] not in (5, 6):
        raise ValueError('Use a frozen whole-journey corpus')
    selected = {key: case for key, case in cases.items() if case['partition'] == partition}
    if not selected:
        raise ValueError('The selected partition is empty')
    rows = {
        key: {'case': key, 'family': case['family'], 'expected': case['workflow']['terminal']['kind'],
              'outcome': 'missing_receipt'}
        for key, case in selected.items()
    }
    for key, case in selected.items():
        if 'provenance' in case:
            rows[key]['provenance'] = case['provenance']
    if compiled:
        collected = {}
        for directory in receipt_directories:
            receipts = panel_receipt_paths(directory, root, cases, partition, corpus_digest)
            if collected.keys() & receipts.keys():
                raise ValueError('Panel receipt directories contain the same receipt')
            collected.update(receipts)
        return summarize_compiled(corpus, corpus_digest, selected, rows, [*receipt_paths, *collected],
                                  partition, root, collected)
    if receipt_directories:
        raise ValueError('Panel receipt directories require compiled grading')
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
        engine = receipt.get('engine')
        if (receipt.get('source_scope') != 'working-tree-build-inputs-v1' or not isinstance(sources, dict)
                or not sources or any(not isinstance(digest, str) or not SHA.fullmatch(digest)
                                      for digest in sources.values())
                or engine != 'llama.cpp' or not isinstance(receipt['digest'], str)
                or not SHA.fullmatch(receipt['digest']) or not receipt['model']
                or type(receipt['complete']) is not bool
                or grade.get('status') not in ('pending', 'accounted', 'interrupted')):
            raise ValueError('Receipt lacks qualification source or model identity')
        source_digest = hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest()
        this_candidate = {'source_sha256': source_digest, 'model': receipt['model'],
                          'digest': receipt['digest'], 'engine': engine}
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
        if native_digest != receipt['native_result_sha256'] or observed['model_digest'] != receipt['digest']:
            raise ValueError('Native receipt or private model lifecycle does not match')
        if receipt.get('verified_model') != observed or receipt.get('reported_model') != admission['model']:
            raise ValueError('The collected llama.cpp profile differs from its native evidence')
        this_runtime = runtime_identity(admission)
        if runtime is not None and runtime != this_runtime:
            raise ValueError('Panel receipts use different effective runtime settings')
        runtime = this_runtime
        regraded = evaluate_saved_preview(binding, native, evidence_root=path.parent / 'automatic-rehearsal/screenshots')
        if regraded != grade:
            raise ValueError('Stored grade disagrees with its native evidence')
        row.update(outcome=regraded['workflow_completion'], fields=regraded['fields'],
                   false_ready=regraded['journey']['false_ready'], issues=regraded['journey']['issues'],
                   critical_entry_or_uncertainty=regraded['critical_entry_or_uncertainty'],
                   native_evidence_sha256=native_evidence_digest(native))

    return panel_result(corpus, corpus_digest, partition, rows, candidate, runtime)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--corpus', type=Path, required=True)
    parser.add_argument('--partition', choices=PARTITIONS, required=True)
    parser.add_argument('--receipt', type=Path, action='append', default=[])
    parser.add_argument('--baseline-receipt', type=Path, action='append', default=[],
                        help='Regrade a separate baseline collection from the same frozen partition')
    parser.add_argument('--receipt-directory', type=Path, action='append', default=[],
                        help='Collect receipts from one compiled panel segment')
    parser.add_argument('--baseline-receipt-directory', type=Path, action='append', default=[],
                        help='Collect receipts from a separately executed compiled baseline segment')
    parser.add_argument('--compiled', action='store_true',
                        help='Regrade compiled Windows preparation receipts')
    parser.add_argument('--archive-root', type=Path,
                        help='Verify every frozen archive before accounting for the selected partition')
    parser.add_argument('--release-intake', action='store_true',
                        help='Report the held-out release composition and any reused opening archives')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.release_intake and (args.partition != 'held_out' or args.archive_root is None):
        parser.error('--release-intake requires --partition held_out and --archive-root')
    root = (REPO / 'target').resolve(strict=True)
    try:
        output = args.output.resolve()
        if not output.is_relative_to(root) or args.output.is_symlink() or args.output.is_junction():
            raise ValueError('Keep panel results private under target')
        intake = verify_archive_intake(args.corpus, args.archive_root, root) if args.archive_root else None
        summary = summarize(args.corpus, args.receipt, args.partition, root, compiled=args.compiled,
                            receipt_directories=args.receipt_directory)
        if intake is not None:
            if intake['corpus_sha256'] != summary['corpus_sha256']:
                raise ValueError('Frozen corpus changed after archive intake')
            summary['archive_intake'] = intake
            if args.release_intake:
                summary['release_intake'] = release_intake(summary, intake)
                if args.compiled:
                    summary['form_outcome_gate'] = form_outcome_gate(summary, summary['release_intake'])
        if args.baseline_receipt or args.baseline_receipt_directory:
            baseline = summarize(args.corpus, args.baseline_receipt, args.partition, root,
                                 compiled=args.compiled, receipt_directories=args.baseline_receipt_directory)
            summary['comparison'] = compare_panels(baseline, summary)
        with output.open('x', encoding='utf-8') as stream:
            json.dump(summary, stream, indent=2)
            stream.write('\n')
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f'Panel qualification failed: {error}\n')
    printed_counts = dict(summary['counts'])
    if 'comparison' in summary:
        printed_counts['comparison'] = summary['comparison']['counts']
    if 'release_intake' in summary:
        intake = summary['release_intake']
        printed_counts['release_intake'] = {
            **intake, 'reused_entry_groups': len(intake['reused_entry_groups']),
        }
    if 'form_outcome_gate' in summary:
        printed_counts['form_outcome_gate'] = summary['form_outcome_gate']
    print(json.dumps(printed_counts))


if __name__ == '__main__':
    main()
