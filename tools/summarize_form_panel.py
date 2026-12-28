"""Account for one frozen form partition using retained private rehearsals."""

import argparse
import base64
from collections import Counter
from functools import lru_cache
import hashlib
import json
from math import fsum, isfinite, sqrt
import os
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory

from form_corpus import (GROUPED_LAYOUT, MAX_BYTES, MAX_CANDIDATE_BYTES, SHA, STRATA_PROFILE,
                         bind_case, check_strata_resources, control_key, evaluate_saved_preview, exact_count,
                         model_evidence, read_corpus, retained_image, strata_assets, validate_corpus)
from qualify_preparation_ui import (ORIGINAL_CANDIDATE_NAME, PANEL_RECEIPT_BYTES as RECEIPT_BYTES,
                                    PANEL_RUN_NAME, PARTITIONS, PROFILE,
                                    RECEIPT_NAME, archive_record, compiled_binding, entry_controller, grade_frozen_case,
                                    verify_entry_controller, verify_study_receipt,
                                    panel_case_folder, panel_segment_selection, preparation_archive_issue,
                                    preparation_source_digest,
                                    private_file, private_object, verify_seeded_candidate, verify_strata_workspace)
from qualify_rehearsal import INTERRUPTION_REASONS
from verify_grouped_pixels import grouped_png_size

REPO = Path(__file__).resolve().parents[1]
# Match waypoint_store::source_runs::SOURCE_SUMMARY_BYTES.
SOURCE_SUMMARY_BYTES = 8 * 1024**2 + 16 * 1024
# Held-out composition from the stable release execution plan.
RELEASE_INTAKE_MINIMA = {'eligible': 60, 'manual': 24, 'families': 10, 'per_family': 4, 'locales': 2}
MISSING_RECEIPT_OUTCOMES = {'missing_receipt', 'collection_without_receipt'}
UNSCORED_OUTCOMES = {*MISSING_RECEIPT_OUTCOMES, 'harness_failure'}
VERIFIED_OUTCOMES = {'verified_declared_final_review', 'verified_declared_manual_review'}
PANEL_OUTCOMES = {*UNSCORED_OUTCOMES, *VERIFIED_OUTCOMES, 'not_qualified'}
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


def native_evidence_digest(value):
    """Keep the identity of a regraded observation independent of JSON formatting."""
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':'),
                                     allow_nan=False).encode()).hexdigest()


def runtime_identity(admission):
    """Extract the verified retained runtime identity used for panel comparison.

    Args:
        admission: Recorded native runtime admission evidence.

    Returns:
        Runtime identity mapping.
    """
    if admission.get('engine') == 'Strata':
        check_strata_resources(admission)
        return {key: admission[key] for key in (
            'engine', 'version', 'control_version', 'connection', 'admission_limit',
            'context_tokens', 'reasoning_effort', 'profile_sha256', 'engine_sha256', 'vision_sha256',
            'ram_budget_gib', 'ram_reserve_bytes', 'total_physical_bytes')}
    identity = {key: admission[key] for key in ('engine', 'version', 'commit', 'context_tokens',
                                                'reasoning_effort', 'profile_sha256', 'projector_sha256')}
    for key in ('runtime_inventory_sha256', 'launch_args_sha256', 'load_mode'):
        if key in admission:
            identity[key] = admission[key]
    return identity


@lru_cache(maxsize=1)
def replay_archive_type(repo: Path) -> type:
    """Load the offline replay parser once per checkout without caching any evidence."""
    return runpy.run_path(str(repo / 'crates/waypoint_browser/src/rehearsal_replay.py'))['Archive']


def verified_archive(captured, root, case):
    """Verify one frozen replay against its independent manifest digest.

    Args:
        captured: Saved source-page directory.
        root: Resolved private evidence root.
        case: Frozen case that identifies the expected replay manifest.

    Returns:
        Validated replay archive, source attempt if present and inventory digest.

    Raises:
        ValueError: A path, inventory or replay body differs from its declared identity.
        OSError: A required file cannot be read.
    """
    case_id = case['id']
    source = captured / 'inventory.json'
    resolved, inventory, digest = private_object(source, root, 128 * 1024)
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
    if private_file(path, root) != path:
        raise ValueError(f'Redirected archive manifest for {case_id}')
    try:
        archive_type = replay_archive_type(REPO)
        archive = archive_type(path.parent, name, files, entry)
    except (ValueError, OSError) as error:
        raise ValueError(f'Archive validation failed for {case_id}: {error}') from error
    return archive, inventory.get('task_id'), digest


def verify_archive_intake(corpus_path, archive_root, root):
    """Verify the opening-page bytes for each case in the corpus.

    Args:
        corpus_path: Frozen corpus JSON under the private root.
        archive_root: Private directory containing each case's source-page archive.
        root: Resolved private root shared by the corpus and archives.

    Returns:
        Corpus digest, counts by partition and exact opening-page reuse groups.

    Raises:
        ValueError: A case archive differs from the corpus or an opening-page
            body is shared across partitions.
        OSError: A required corpus or archive file cannot be read.
    """
    archive_root = Path(archive_root)
    if archive_root.is_symlink() or archive_root.is_junction():
        raise ValueError('Use an ordinary private archive directory')
    archives = archive_root.resolve(strict=True)
    if not archives.is_relative_to(root) or not archives.is_dir():
        raise ValueError('Keep panel archives under the private root')
    corpus, corpus_digest = read_corpus(private_file(corpus_path, root))
    cases, partitions = validate_corpus(corpus)
    bodies = {}
    for case_id, case in cases.items():
        captured = archives / case_id / 'source-page'
        archive, _, _ = verified_archive(captured, archives, case)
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
    """Check the held-out corpus composition against the release minima.

    Args:
        summary: Panel report containing the held-out cases and their provenance.
        archives: Independently verified archive inventory for the same corpus.

    Returns:
        Planned coverage, remaining requirements and reused held-out openings.

    Raises:
        ValueError: The corpus identities differ or the case provenance is missing.
    """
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
    """Apply the proposed R02 release thresholds to the regraded panel.

    Args:
        summary: Held-out outcomes with overall counts and counts by family.
        intake: Verified held-out composition for the same corpus.

    Returns:
        Gate results, required final reviews and outstanding evidence.
    """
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
    """Compute the bounded 95 percent Wilson interval for the observed verified count.

    Args:
        verified: Number of verified cases.
        total: Observed denominator.

    Returns:
        Lower and upper limits in the zero-to-one range.
    """
    proportion = verified / total
    z = 1.959963984540054  # Two-sided 95% normal quantile.
    weight = z * z / total
    center = (proportion + weight / 2) / (1 + weight)
    half_width = z * sqrt((proportion * (1 - proportion) + weight / 4) / total) / (1 + weight)
    # At either endpoint subtraction or addition can round toward the interior.
    return {'lower': 0.0 if verified == 0 else max(0.0, center - half_width),
            'upper': 1.0 if verified == total else min(1.0, center + half_width)}


def stage_observations(steps):
    """Keep measured stages, including interrupted attempts, separate from model work."""
    stages = {}
    for step in steps:
        observed = {}
        if 'seconds' in step:
            seconds = step['seconds']
            if type(seconds) not in (int, float) or not 0 <= seconds < 2**64:
                raise ValueError('Invalid compiled stage duration')
            observed['seconds'] = seconds
        peak = step.get('peak_job_commit_bytes')
        if peak is not None:
            if (type(peak) is not int or not 0 <= peak < 2**64
                    or step.get('job_memory_observation_error') is not None):
                raise ValueError('Invalid compiled stage memory observation')
            observed['peak_job_commit_bytes'] = peak
        elif step.get('job_memory_observation_error') is not None:
            observed['memory_unavailable'] = True
        if observed:
            stages[step['name']] = observed
    return stages


def strata_observations(admission):
    """Read accepted generations after regrading. Keep discarded retries separate."""
    timing = admission['decode_timing']
    observations = {'generations': admission['verified_completions'],
                    'output_tokens': timing['tokens'], 'reasoning_tokens': timing['reasoning_tokens']}
    for key in ('minimum_free_ram', 'minimum_free_commit', 'peak_sampled_gpu_bytes'):
        if key in admission:
            value = admission[key]
            if type(value) is not int or not 0 <= value < 2**64:
                raise ValueError('Invalid Strata memory observation')
            observations[key] = value
    if 'elapsed_ms' in timing or 'prefill_ms' in timing:
        decode, prefill = timing.get('elapsed_ms'), timing.get('prefill_ms')
        if any(type(ms) not in (float, int) or not 0 < ms < 2**64 for ms in (decode, prefill)):
            raise ValueError('Invalid Strata generation timing')
        observations.update(decode_ms=decode, prefill_ms=prefill)
    retries = admission.get('recoveries', [])
    if retries:
        observations.update(discarded_generations=len(retries),
                            discarded_tokens=sum(item['tokens'] for item in retries),
                            discarded_decode_ms=fsum(item['elapsed_ms'] for item in retries),
                            discarded_prefill_ms=fsum(item['prefill_ms'] for item in retries))
    return observations


def resource_summary(rows):
    """Aggregate only observed values. Weight native decode speed by measured time."""
    result = {}
    for name in ('seed', 'build', 'ui'):
        stages = [row['stages'][name] for row in rows if name in row.get('stages', {})]
        if stages:
            durations = [s['seconds'] for s in stages if 'seconds' in s]
            peaks = [s['peak_job_commit_bytes'] for s in stages if 'peak_job_commit_bytes' in s]
            result[name] = dict(timed_cases=len(durations), seconds=fsum(durations) if durations else None,
                                memory_cases=len(peaks), max_job_commit_bytes=max(peaks, default=None),
                                memory_errors=sum(s.get('memory_unavailable', False) for s in stages))
    sessions = [row['strata'] for row in rows if 'strata' in row]
    if sessions:
        timed = [item for item in sessions if 'decode_ms' in item]
        model = dict(cases=len(sessions), timed_cases=len(timed))
        for key in ('generations', 'output_tokens', 'reasoning_tokens', 'discarded_generations', 'discarded_tokens'):
            model[key] = sum(item.get(key, 0) for item in sessions)
        for key in ('discarded_decode_ms', 'discarded_prefill_ms'):
            model[key] = fsum(item.get(key, 0) for item in sessions)
        if timed:
            model['decode_ms'] = fsum(item['decode_ms'] for item in timed)
            model['prefill_ms'] = fsum(item['prefill_ms'] for item in timed)
            model['timed_output_tokens'] = sum(item['output_tokens'] for item in timed)
            speed = model['timed_output_tokens'] * 1000 / model['decode_ms']
            if not isfinite(speed):
                raise ValueError('Non-finite Strata decode speed')
            model['decode_tokens_per_second'] = speed
        for key, reduce in (('minimum_free_ram', min), ('minimum_free_commit', min), ('peak_sampled_gpu_bytes', max)):
            values = [item[key] for item in sessions if key in item]
            model[key] = dict(cases=len(values), bytes=reduce(values, default=None))
        result['strata'] = model
    return result


def review_rates(prefix, verified, planned, scored, **additional):
    """Report one declared endpoint. Only complete, nonempty samples get an interval."""
    denominators = {f'{prefix}_planned': planned, f'{prefix}_scored': scored, **additional}
    rates = {name: {'denominator': total, 'fraction': verified / total if total else None}
             for name, total in denominators.items()}
    rates[f'{prefix}_wilson_95'] = wilson_95(verified, scored) if planned and scored == planned else None
    return rates


def validated_outcome(row):
    """Reject inconsistent case evidence before counting or pairing a panel."""
    expected, outcome = row['expected'], row.get('outcome')
    if expected not in ('final_review', 'manual_review'):
        raise ValueError('Unknown declared terminal state')
    if not isinstance(outcome, str) or outcome not in PANEL_OUTCOMES:
        raise ValueError('Unknown panel outcome')
    if outcome in VERIFIED_OUTCOMES and outcome != 'verified_declared_' + expected:
        raise ValueError('Verified outcome differs from the declared terminal state')
    if outcome in UNSCORED_OUTCOMES and row.get('fields'):
        raise ValueError('Unscored case contains field counts')
    if 'admission_refusal' in row and (outcome != 'harness_failure' or 'interruption_reason' in row):
        raise ValueError('A refused launch must be a separate unscored harness failure')
    return outcome


def counts(rows):
    """Calculate outcomes and their denominators for a set of cases.

    Args:
        rows: Planned case rows with an outcome and expected endpoint.

    Returns:
        Planned, collected and scored counts, error counts, and review rates.
        Rates with an empty denominator have a null fraction.
    """
    outcomes = Counter()
    facts = Counter()
    refused = Counter()
    for row in rows:
        outcomes[validated_outcome(row)] += 1
        facts.update(row.get('fields', {}))
        if 'admission_refusal' in row:
            refused[row['admission_refusal']['stage']] += 1
    received = len(rows) - sum(outcomes[outcome] for outcome in MISSING_RECEIPT_OUTCOMES)
    collected = received + outcomes['collection_without_receipt']
    scored = received - outcomes['harness_failure']
    eligible = [row for row in rows if row['expected'] == 'final_review']
    eligible_received = sum(row['outcome'] not in MISSING_RECEIPT_OUTCOMES for row in eligible)
    eligible_scored = sum(row['outcome'] not in UNSCORED_OUTCOMES for row in eligible)
    verified = outcomes['verified_declared_final_review']
    manual = len(rows) - len(eligible)
    verified_manual = outcomes['verified_declared_manual_review']
    reopened = sum(row.get('changed_entry_reopened') is True for row in rows)
    pages = sum(row.get('review_document_reopened') is True for row in rows)
    resources = resource_summary(rows)
    return {
        **({'resources': resources} if resources else {}),
        'planned': len(rows),
        'eligible_final_reviews': len(eligible),
        'eligible_final_receipts_received': eligible_received,
        'eligible_final_cases_scored': eligible_scored,
        'expected_manual_reviews': manual,
        'manual_receipts_received': received - eligible_received,
        'manual_cases_scored': scored - eligible_scored,
        'cases_with_collection_evidence': collected,
        'collections_without_receipt': outcomes['collection_without_receipt'],
        'receipts_received': received,
        'scored': scored,
        'verified_final_reviews': verified,
        'final_review_rates': review_rates('eligible', verified, len(eligible), eligible_scored,
                                          all_received=received, all_with_collection_evidence=collected),
        'verified_manual_reviews': verified_manual,
        'manual_review_rates': review_rates('manual', verified_manual, manual, scored - eligible_scored),
        'unqualified_journeys': outcomes['not_qualified'],
        **({'changed_entries_reopened': reopened} if reopened else {}),
        **({'review_documents_reopened': pages} if pages else {}),
        'harness_failures': outcomes['harness_failure'],
        **({'refused_launches': dict(refused)} if refused else {}),
        'interruptions': dict(Counter(row['interruption_reason'] for row in rows if 'interruption_reason' in row)),
        'missing_receipts': len(rows) - received,
        'false_ready': sum(row.get('false_ready', False) for row in rows),
        'critical_entry_or_uncertainty': sum(row.get('critical_entry_or_uncertainty', 0) for row in rows),
        'scored_fields': dict(facts),
    }


def require_independent_evidence(rows):
    """Require independent evidence binding for every scored panel row.

    Args:
        rows: Retained scored case observations.

    Returns:
        None when the required independence and evidence checks pass.
    """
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
    """Summarize independently graded case results for one bound corpus partition and runtime.

    Args:
        corpus: Frozen corpus metadata.
        corpus_digest: Exact corpus fingerprint.
        partition: Selected evaluation partition.
        rows: Retained observed cases.
        candidate: Candidate identity.
        runtime: Verified native runtime identity.

    Returns:
        Panel result with planned, observed and verified denominators.
    """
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
    """Count paired and unpaired observed panel outcomes.

    Args:
        cases: Bound paired case comparison observations.

    Returns:
        Planned, paired-scored and classification counts.
    """
    observed = Counter(case['comparison_outcome'] for case in cases)
    paired = {outcome: observed[outcome] for outcome in PAIRED_OUTCOMES.values()}
    unpaired = {outcome: observed[outcome] for outcome in UNPAIRED_OUTCOMES.values()}
    scored = sum(paired.values())
    # Never present a gain from the completed subset of an interrupted trial.
    net = paired['candidate_only_verified'] - paired['baseline_only_verified']
    return {'planned': len(cases), 'paired_scored': scored, **paired, **unpaired,
            'net_verified_cases': net if scored and scored == len(cases) else None}


def comparison_identity(baseline, candidate):
    """Distinguish changed settings from unavailable proof in two regraded reports."""
    groups = ['candidate', 'runtime']
    if candidate.get('execution') == 'compiled_windows_preparation':
        groups.extend(('compiled_identity', 'binary_identity', 'package_manifest_sha256'))
    changed, unavailable = [], []
    for group in groups:
        before, after = baseline.get(group), candidate.get(group)
        if before is None or after is None:
            unavailable.append(group)
        elif isinstance(before, dict) and isinstance(after, dict):
            for key in sorted(before.keys() | after.keys()):
                if before.get(key) is None or after.get(key) is None:
                    unavailable.append(f'{group}.{key}')
                elif type(before[key]) is not type(after[key]) or before[key] != after[key]:
                    changed.append(f'{group}.{key}')
        elif before != after:
            changed.append(group)
    return {'changed': changed, 'unavailable': unavailable}


def text_readback_inputs(preview, root):
    """Fingerprint regraded text reads without exporting labels, answers or screenshots.

    Match a compiled preview to its retained screenshots under root. Return
    only adjacent pairs in generation order. Entry numbers start at one
    and include non-text entries. A successful change can unlock later
    fields, which may have no baseline observation.
    """
    # Native grading need only credit verified reads. Here even a failed
    # baseline must have used both retained inputs, in order, exactly once.
    frames = preview['model_admission']['frames']
    cursor = 0

    def frame_key(row):
        data = retained_image(row, root)
        if data is not None:
            return row['sha256'], hashlib.sha256(base64.b64encode(data)).hexdigest()

    images = [(f.get('png_sha256'), f.get('image_base64_sha256')) for f in frames]
    reads = []
    for entry, field in enumerate(preview['rehearsal']['fields'], 1):
        proof = field.get('transcription')
        if field.get('kind') != 'text' or not isinstance(proof, dict):
            continue
        check = proof.get('coverage_recheck')
        if not isinstance(check, dict) or check.get('image_layout') not in (None, GROUPED_LAYOUT):
            continue
        initial = proof.get('initial_review')
        keys = ('view', 'control', 'label', 'summary_key', 'intended_value', 'native_value',
                'sha256', 'detail_sha256')
        grouped = check.get('image_layout') == GROUPED_LAYOUT
        if (field.get('native_verified') is not True or 'horizontal_input' in field
                or not isinstance(initial, dict) or any(field.get(k) is None for k in keys)
                or not exact_count(check.get('attempts'), 2) or check.get('scope') != 'same_native_field_detail'
                or check.get('native_associated_detail_required') is not True
                or check.get('value_mode') != 'literal_readback' or check.get('overlap_conflict') is not False
                or grouped != ('focused_image' in field)):
            continue
        detail = dict(image=field.get('detail_image'), sha256=field['detail_sha256'])
        pair = [frame_key(field), frame_key(field.get('focused_image', detail))]
        index = next((i for i in range(cursor, len(images) - 1) if images[i:i + 2] == pair), None)
        if index is None:
            continue
        cursor = index + 2
        source = native_evidence_digest([initial, *(field[k] for k in keys)])
        reads.append(dict(entry=entry, source_sha256=source, grouped=grouped,
                          visually_matched=field.get('status') == 'visually_matched'))
    return reads


def paired_text_readbacks(before, after):
    """Pair only the same entry, native field, value, input images and initial observation."""
    original = {read['entry']: read for read in before if not read['grouped']}
    paired = []
    for read in after:
        if not read['grouped']:
            continue
        prior = original.get(read['entry'])
        same = prior is not None and prior['source_sha256'] == read['source_sha256']
        paired.append(dict(entry=read['entry'], same_input=same,
                           baseline_visually_matched=prior['visually_matched'] if same else None,
                           trial_visually_matched=read['visually_matched']))
    return paired


def compare_panels(baseline, candidate):
    """Pair independently regraded panels by frozen case ID.

    Args:
        baseline: Earlier panel report.
        candidate: Separate panel report for the same partition and execution method.

    Returns:
        Both panel identities, overall and family comparisons, and case evidence.

    Raises:
        ValueError: Frozen inputs differ or the panels share collected evidence.
    """
    identity = ('schema', 'corpus_id', 'corpus_sha256', 'partition', 'execution')
    if any(baseline.get(key) != candidate.get(key) for key in identity):
        raise ValueError('Paired panels require the same frozen partition and execution method')
    earlier = {row['case']: row for row in baseline['cases']}
    if (len(earlier) != len(baseline['cases']) or len(earlier) != len(candidate['cases'])
            or earlier.keys() != {row['case'] for row in candidate['cases']}):
        raise ValueError('Paired panels contain different planned cases')
    require_independent_evidence([*baseline['cases'], *candidate['cases']])

    evidence_keys = ('outcome', 'observed_workflow_completion', 'fields', 'case_directory', 'receipt', 'receipt_sha256',
                     'package_manifest_sha256',
                     'native_evidence_sha256', 'native_attempt_id',
                     'interruption_reason', 'owned_tree_drained', 'admission_refusal', 'false_ready',
                     'entry_order', 'model_unused',
                     'critical_entry_or_uncertainty', 'stages', 'strata', 'enlarged_text_details',
                     'enlarged_readbacks', 'matched_text_readbacks', 'receipt_version')
    comparisons = []
    for row in candidate['cases']:
        previous = earlier[row['case']]
        if any(previous[key] != row[key] for key in ('family', 'expected')):
            raise ValueError('Paired case truth differs')
        outcomes = (validated_outcome(previous), validated_outcome(row))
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
        if row.get('matched_text_readbacks') and 'text_readbacks' in row:
            comparisons[-1]['grouped_fields'] = paired_text_readbacks(
                previous.get('text_readbacks', ()), row.get('text_readbacks', ()))
            comparisons[-1]['baseline_entries'] = previous.get('recorded_entries', 0)

    baseline_keys = ('candidate', 'runtime', 'compiled_identity', 'binary_identity',
                     'package_manifest_sha256', 'counts')
    return {
        'baseline': {key: baseline[key] for key in baseline_keys if key in baseline},
        'identity': comparison_identity(baseline, candidate),
        'counts': comparison_counts(comparisons),
        'by_expected': {kind: comparison_counts([row for row in comparisons if row['expected'] == kind])
                        for kind in ('final_review', 'manual_review')},
        'by_family': {family: comparison_counts([row for row in comparisons if row['family'] == family])
                      for family in candidate['by_family']},
        'cases': comparisons,
    }


def grouped_readback_issues(comparison: dict) -> list[str]:
    """Explain why a regraded compiled comparison cannot isolate grouped readback.

    Both arms may omit the same frozen cases. Every started case needs two
    scores, including failed journeys, and actual strip use in the trial.
    """
    issues = []
    identity = comparison['identity']
    if identity['unavailable'] or set(identity['changed']) != {
            'runtime.grouped_readback_enabled', 'compiled_identity.grouped_readback_requested'}:
        issues.append('Only the requested and effective grouped readback settings may differ')
    # The regrader has already checked each requested flag against its native setting.
    baseline = comparison['baseline'].get('compiled_identity', {})
    if (baseline.get('model_entry_order_requested') is not True
            or baseline.get('detail_zoom_requested') is not False
            or baseline.get('grouped_readback_requested') is not False):
        issues.append('Use model entry order without zoom and enable grouped readback only in the trial')
    if not comparison['counts']['paired_scored']:
        issues.append('No cases were scored in both arms')
    for pair in comparison['cases']:
        before, after = pair['baseline'], pair['candidate']
        if before['outcome'] == after['outcome'] == 'missing_receipt':
            continue
        if any(arm['outcome'] in UNSCORED_OUTCOMES or arm.get('receipt_version') != 8
               or arm.get('model_unused') is not False for arm in (before, after)):
            issues.append(f"{pair['case']} needs two scored version 8 model runs")
        elif before['matched_text_readbacks'] != 0 or after['matched_text_readbacks'] <= 0:
            issues.append(f"{pair['case']} needs strip reads in the trial only")
        else:
            reads = pair.get('grouped_fields', ())
            if not reads or len(reads) != after['matched_text_readbacks']:
                issues.append(f"{pair['case']} lacks paired image generations for a strip read")
            elif any(not r['same_input'] and (i == 0 or r['entry'] <= pair['baseline_entries'])
                     for i, r in enumerate(reads)):
                issues.append(f"{pair['case']} needs matching original images, owner and initial observation")
    return issues


def verify_compiled_source(source, fixture, terminal, recovery, case):
    """Bind the compiled Strata preview and reopened workspace to the retained source copy.

    Args:
        source: Source-copy attempt directory beside the preparation attempt.
        fixture: Seeded job and source-copy identity.
        terminal: Saved native preparation result.
        recovery: UI evidence collected after the app reopened.
        case: Independent frozen case containing the replay manifest digest.

    Raises:
        ValueError: The copy, retained archive, terminal or reopened identity disagrees.
        OSError: A required source file cannot be read.
    """
    if source.resolve(strict=True) != source:
        raise ValueError('Redirected compiled source record')
    _, summary, summary_sha = private_object(source / 'source-page-summary.json', source, SOURCE_SUMMARY_BYTES)
    archive, attempt, inventory_sha = verified_archive(source / 'source-page', source, case)
    # The fictional seeder uses the exact frozen entry URL, even if later navigation changes it.
    url_sha = hashlib.sha256(archive.entry_url.encode('utf-8')).hexdigest()
    preview = terminal['result']['preview']
    if (summary.get('source_url_sha256') != url_sha or terminal.get('source_url_sha256') != url_sha
            or not isinstance(preview, dict) or preview.get('source_attempt') != attempt):
        raise ValueError('Compiled preview does not match the frozen source URL or copy attempt')
    result = summary.get('result')
    proof = dict(attempt_id=attempt, inventory_sha256=inventory_sha, summary_sha256=summary_sha)
    if (attempt != fixture['copy_id'] or attempt == terminal['attempt_id']
            or fixture.get('archive_inventory_sha256') != inventory_sha
            or fixture.get('manifest_sha256') != case['input_manifest_sha256']
            or summary.get('job_id') != fixture['job_id'] or summary.get('status') != 'complete'
            or summary.get('record_saved') is not True or summary.get('attempt_id') != attempt
            or summary.get('task_id') != attempt or not isinstance(result, dict)
            or result.get('task_id') != attempt or result.get('archive_written') is not True
            or result.get('archive_inventory_sha256') != inventory_sha
            or terminal.get('source_page') != proof or recovery.get('saved_source') != proof
            or recovery.get('terminal') != terminal['status']):
        raise ValueError('Compiled source copy differs from the saved or reopened preparation')


def check_manual_replay(row, preview):
    """Withhold Strata manual credit without a served response, keeping the native grade intact."""
    if row['outcome'] != 'verified_declared_manual_review':
        return
    served = preview['replay'].get('served')
    if type(served) is not int or served < 1:
        row['observed_workflow_completion'] = row['outcome']
        row['outcome'] = 'not_qualified'
        row['issues'] = [*row['issues'], 'Manual stop lacks evidence that replay served an archived response']


def verify_document_reopen(preview, recovery, screenshots):
    """Bind the reopened full-page image to the terminal review and retained PNG.

    An older receipt without a rendered observation gets no diagnostic.
    A match does not affect the answer grade or the application's review status.
    """
    if 'review_document_sha256' not in recovery:
        return False
    views = preview['views']
    view = views[-1] if views else {}
    summary = view.get('final_summary')
    if (view.get('kind') != 'page' or view.get('review_observation') is not True
            or not isinstance(summary, dict) or summary.get('scope') != 'offline_saved_summary'
            or 'overview_image' in summary or view.get('sha256') != recovery['review_document_sha256']):
        raise ValueError('Reopened page differs from the terminal review')
    width, height = grouped_png_size(retained_image(view, screenshots))
    document = summary.get('document_image')
    if (not isinstance(document, dict) or document.get('scope') != 'scrolling_root'
            or not exact_count(document.get('width'), width) or not exact_count(document.get('height'), height)):
        raise ValueError('Reopened page differs from the recorded document size or scope')
    return True


def verify_changed_entry_reopen(preview, recovery, screenshots):
    """Bind the reopened warning to its original image and terminal stop.

    Called after compiled source, lifecycle, replay and grade verification.
    Older receipts without a UI observation get no diagnostic. This does
    not validate the answer or change the workflow outcome.
    """
    if 'changed_entry_review' not in recovery:
        return False
    run = preview['rehearsal']
    views, steps, entries = preview['views'], run['sections'], run['fields']
    if (run.get('halted') is not True or not steps or not views
            or any(view.get('final_review') is True for view in views)):
        raise ValueError('Changed entry lacks an exclusive manual stop')
    stop = steps[-1]
    index = stop.get('changed_entry')
    if (stop.get('status') != 'stopped' or stop.get('reason') != 'field_changed'
            or not exact_count(stop.get('view'), len(views))
            or type(index) is not int or not 1 <= index <= len(entries)):
        raise ValueError('Changed entry stop does not identify a saved answer')
    field = entries[index - 1]
    start = field.get('view')
    if (type(start) is not int or not 1 <= start <= len(views)
            or field.get('native_verified') is not False or field.get('status') != 'changed_after_entry'
            or field.get('sensitive') or retained_image(field, screenshots) is None):
        raise ValueError('Missing invalidation or original field image')
    original = views[start - 1]
    key = control_key(field.get('control'), 5)
    matches = [item for item in original.get('fields', []) if control_key(item.get('control'), 5) == key]
    if (len(matches) != 1 or matches[0].get('kind') != field.get('kind')
            or matches[0].get('label') != field.get('label')):
        raise ValueError('Reopened field differs from the original question')
    # Only a contiguous conditional chain may refer back across saved views.
    if (len(steps) <= len(views) - start
            or any(type(original.get(k)) is not int or original[k] < 1 for k in ('scope_view', 'section'))
            or original['scope_view'] > start or original.get('kind') not in ('page', 'frame')):
        raise ValueError('Missing changed entry transitions')
    for offset in range(len(views) - start):
        step = steps[-2 - offset]
        end = len(views) - offset
        view = views[end - 1]
        if (step.get('status') != 'conditional_reinspection' or not exact_count(step.get('view'), end - 1)
                or not exact_count(step.get('next_view'), end) or view.get('kind') != original.get('kind')
                or not exact_count(view.get('scope_view'), original.get('scope_view'))
                or not exact_count(view.get('section'), original.get('section'))):
            raise ValueError('Changed entry crossed an unverified section boundary')
    expected = dict(entry=index, view=start, stopped_view=len(views), image_sha256=field['sha256'])
    if native_evidence_digest(recovery['changed_entry_review']) != native_evidence_digest(expected):
        raise ValueError('Reopened image or view does not match the changed entry')
    return True


def compiled_case_result(path, receipt, root, corpus, case, *, track_readbacks=False,
                         study=None, segment_sha256=None):
    """Regrade one bound case or account for an unfinished compiled attempt.

    Args:
        path: Finalized case receipt path.
        receipt: Parsed receipt with the case and build-source binding checked.
        root: Private directory containing the retained evidence.
        corpus: Independently frozen corpus used to validate the seeded inputs.
        case: Original frozen case selected by the receipt.
        track_readbacks: Include temporary fingerprints for a strict layout comparison.
        study: Independently rechecked evaluation identity, absent for development.
        segment_sha256: Digest of the verified evaluation segment containing this case.

    Returns:
        A case outcome and its model and runtime identities when scored.
        An unscored outcome carries any retained app and browser hashes.

    Raises:
        ValueError: Stages, identities or retained evidence disagree.
    """
    steps = receipt['steps']
    planned_steps = ['seed', 'build', 'ui']
    if (not isinstance(steps, list) or len(steps) > len(planned_steps)
            or [step['name'] for step in steps] != planned_steps[:len(steps)]
            or type(receipt['complete']) is not bool):
        raise ValueError('Invalid compiled controller stages')
    evaluation = receipt.get('evaluation')
    version = receipt.get('receipt_version', 1)
    controller = entry_controller(receipt)
    strata = version >= 5
    verify_study_receipt(receipt, study, segment_sha256)
    if strata and (case['partition'] != ('held_out' if study else 'development')
                   or case.get('source_kind') != 'fictional'):
        raise ValueError('Compiled Strata receipts require fictional cases in the selected partition')
    should_regrade = evaluation is not None or receipt['complete']
    binary_keys = ('app_sha256', 'browser_sha256')
    identity_bound = any(key in receipt for key in binary_keys) or (
        should_regrade and (version >= 2 or receipt['complete'] or 'ui_sha256' in receipt)
    )
    binary = None
    if identity_bound:
        if any(not isinstance(receipt.get(key), str) or not SHA.fullmatch(receipt[key])
               for key in binary_keys):
            raise ValueError('Compiled receipt lacks a valid binary or UI identity')
        binary = {key: receipt[key] for key in binary_keys}
    unfinished = {'outcome': 'harness_failure', 'collection_complete': False}
    if binary is not None:
        unfinished['binary_identity'] = binary
    interruptions = [step['interruption'] for step in steps if 'interruption' in step]
    if 'admission_refusal' in receipt:
        refusal = receipt['admission_refusal']
        if (should_regrade or interruptions or len(steps) == len(planned_steps)
                or any(not exact_count(step.get('exit_code'), 0) for step in steps)
                or not isinstance(refusal, dict)
                or set(refusal) != {'stage', 'available_bytes', 'required_bytes'}
                or refusal['stage'] != planned_steps[len(steps)]
                or any(type(refusal[k]) is not int for k in ('available_bytes', 'required_bytes'))
                or not 0 <= refusal['available_bytes'] < refusal['required_bytes'] < 2**64):
            raise ValueError('Invalid compiled admission refusal')
        unfinished['admission_refusal'] = refusal
        return unfinished, None, None
    if interruptions:
        stop = steps[-1].get('interruption')
        if (receipt['complete'] or evaluation is not None or interruptions != [stop]
                or not isinstance(stop, dict) or stop.get('reason') not in INTERRUPTION_REASONS
                or type(stop.get('owned_tree_drained')) is not bool):
            raise ValueError('Compiled interruption lacks its stop reason or worker lifecycle state')
        unfinished.update(interruption_reason=stop['reason'], owned_tree_drained=stop['owned_tree_drained'])
        return unfinished, None, None
    if not should_regrade:
        return unfinished, None, None
    if strata and 'package_manifest_sha256' not in receipt:
        raise ValueError('Scored compiled Strata receipt lacks a package manifest')
    if len(steps) != len(planned_steps) or not all(exact_count(step.get('exit_code'), 0) for step in steps):
        raise ValueError('Scored compiled receipt lacks completed build and UI stages')
    if identity_bound and (not isinstance(receipt.get('ui_sha256'), str)
                           or not SHA.fullmatch(receipt['ui_sha256'])):
        raise ValueError('Compiled receipt lacks a valid binary or UI identity')

    folder = path.parent
    _, fixture, _ = private_object(folder / 'fixture.private.json', root)
    truth_path, truth, truth_sha = private_object(folder / 'frozen-truth.private.json', root, MAX_BYTES)
    rebound = dict(case, candidate_snapshot_sha256=fixture['candidate_snapshot_sha256'])
    expected_truth = dict(corpus, cases=[rebound if item['id'] == case['id'] else item
                                        for item in corpus['cases']])
    seeded = compiled_binding(rebound, truth_sha)
    # Python container equality conflates JSON booleans with 0 and 1.
    if (native_evidence_digest(truth) != native_evidence_digest(expected_truth)
            or native_evidence_digest(receipt['seeded_case']) != native_evidence_digest(seeded)):
        raise ValueError('Compiled seeded truth differs beyond its candidate identity')
    profile = case['profile_sha256']
    if fixture.get('candidate_profile_sha256', profile if version < 3 else None) != profile:
        raise ValueError('Compiled fixture does not match the frozen candidate profile')
    _, terminal, terminal_sha = private_object(folder / 'terminal.private.json', root)
    _, recovery, recovery_sha = private_object(folder / 'recovery.private.json', root)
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
    manifest = saved_source / 'source-page/archive/replay.json'
    if strata:
        verify_compiled_source(saved_source, fixture, terminal, recovery, case)
    else:
        manifest, _, _ = private_object(manifest, root, MAX_BYTES)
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
    if strata:
        verify_strata_workspace(folder, receipt)
    regraded = grade_frozen_case(folder, binding, terminal, strata=strata, study=study)
    grade = regraded['case']
    workflow = grade['workflow_completion']
    captured_issue = receipt.get('preparation_archive_issue') if version >= 4 else None
    if version >= 4 and ('preparation_archive_issue' not in receipt or (
            captured_issue is not None and (workflow != 'verified_declared_final_review'
            or not isinstance(captured_issue, str) or not 1 <= len(captured_issue) <= 256))):
        raise ValueError('Compiled grade lacks a valid saved preparation check')
    qualified_at_collection = regraded['passed'] and captured_issue is None
    if (native_evidence_digest(regraded) != native_evidence_digest(evaluation)
            or receipt['complete'] is not qualified_at_collection):
        raise ValueError('Stored compiled grade disagrees with its native evidence')
    admission = terminal['result']['preview']['model_admission']
    expected_engine = 'Strata' if strata else 'llama.cpp'
    if strata:
        verify_entry_controller(receipt, terminal, grade)
    unused = strata and grade.get('model_unused') is True
    model = runtime = None
    if not unused:
        if admission.get('engine') != expected_engine or admission.get('mode') != 'private':
            raise ValueError('Compiled receipt lacks owned native inference')
        model = {'engine': expected_engine, 'model': admission['model'], 'digest': grade['model_digest']}
        runtime = runtime_identity(admission)
        if strata:
            runtime['model_entry_order_enabled'] = controller.model_entry_order
            runtime['detail_zoom_enabled'] = controller.detail_zoom
            if version >= 8:
                runtime['grouped_readback_enabled'] = controller.grouped_readback
    outcome = workflow if regraded['passed'] else 'not_qualified'
    issues = list(grade['journey']['issues'])
    if outcome != workflow:
        issues.append('Observed workflow used a model configuration outside the reviewed profile')
    if workflow == 'verified_declared_final_review':
        current_issue = preparation_archive_issue(record, terminal, snapshot, fixture['copy_id'])
        for issue in dict.fromkeys((captured_issue, current_issue)):
            if issue is not None:
                issues.append(issue)
                outcome = 'not_qualified'
    result = dict(outcome=outcome, observed_workflow_completion=workflow, collection_complete=True,
                  fields=grade['fields'], false_ready=grade['journey']['false_ready'], issues=issues,
                  critical_entry_or_uncertainty=grade['critical_entry_or_uncertainty'],
                  binary_identity=binary, native_evidence_sha256=native_evidence_digest(terminal),
                  original_candidate_verified=version >= 3)
    if strata:
        check_manual_replay(result, terminal['result']['preview'])
        if verify_changed_entry_reopen(terminal['result']['preview'], recovery, record / 'screenshots'):
            result['changed_entry_reopened'] = True
        if verify_document_reopen(terminal['result']['preview'], recovery, record / 'screenshots'):
            result['review_document_reopened'] = True
        result['model_unused'] = unused
        result['enlarged_text_details'] = grade.get('enlarged_text_details', 0)
        result['enlarged_readbacks'] = grade.get('enlarged_readbacks', 0)
        if version >= 8:
            result['receipt_version'] = version
            result['matched_text_readbacks'] = grade.get('matched_text_readbacks', 0)
            if track_readbacks and not unused:
                preview = terminal['result']['preview']
                result['recorded_entries'] = len(preview['rehearsal']['fields'])
                result['text_readbacks'] = text_readback_inputs(preview, record / 'screenshots')
        if not unused:
            result['strata'] = strata_observations(admission)
        result['entry_order'] = {key: grade[key] for key in (
            'model_ordered_views', 'reordered_prefix_views', 'planned_entries',
            'attempted_plan_entries', 'verified_plan_entries', 'discarded_after_refresh')}
    if version >= 3:
        result['native_attempt_id'] = terminal['attempt_id']
    return result, model, runtime


def summarize_compiled(corpus, corpus_digest, selected, rows, receipt_paths, partition, root,
                       expected_paths, *, track_readbacks=False, study=None, segments=None):
    """Combine compiled receipts and bind their retained execution identities.

    Args:
        corpus: Validated schema 6 corpus with exact candidate inputs.
        corpus_digest: Digest of the original frozen corpus file.
        selected: Mapping from case IDs to frozen cases in the partition.
        rows: Report rows indexed by case ID, updated with receipt outcomes.
        receipt_paths: Finalized case receipts to regrade.
        partition: Frozen partition reported by this run.
        root: Resolved private evidence root.
        expected_paths: Case ID expected for each receipt collected by directory.
        track_readbacks: Include temporary field fingerprints in regraded cases.
        study: Verified independent evaluation identity, if requested.
        segments: Verified manifests for the ordered evaluation directories.

    Returns:
        Panel report with build and controller identity for any received case,
        retained package and executable identities, and any scored model identity.
        The optional Playwright digest covers its package.json manifest.

    Raises:
        ValueError: Receipts repeat a case or use incompatible evidence or identities.
        OSError: A required receipt or evidence file cannot be read.
    """
    if corpus['schema'] != 6:
        raise ValueError('Compiled panels require exact saved candidate inputs')
    source = qualifier = candidate = runtime = binary = package = controller = playwright = None
    has_readback_setting = None
    for receipt_path in receipt_paths:
        path, receipt, receipt_digest = private_object(receipt_path, root)
        segment = segments[path.parent.parent] if study else None
        requested = entry_controller(receipt)
        recorded = 'grouped_readback_requested' in receipt
        if has_readback_setting is not None and recorded != has_readback_setting:
            raise ValueError('Compiled panel receipts mix grouped and legacy controller records')
        has_readback_setting = recorded
        if controller is not None and controller != requested:
            raise ValueError('Compiled panel receipts use different entry controllers')
        controller = requested
        sources = receipt['sources']
        required_sources = {'tools/qualify_preparation_ui.py'}
        if recorded:
            required_sources.update(('tools/form_corpus.py', 'tools/verify_grouped_pixels.py'))
        if study is not None:
            required_sources.update(('tools/evaluate_muse_panel.py', 'tools/compare_form_intakes.py',
                                     'tools/summarize_form_panel.py', 'tools/muse_profile.py',
                                     'tools/muse-development-panels.sha256', 'tools/muse-rehearsal.sha256'))
        if (receipt['scenario'] not in ('history', 'mixed', 'contacts')
                or not isinstance(sources, dict)
                or not required_sources.issubset(name.replace('\\', '/') for name in sources)
                or any(not isinstance(digest, str) or not SHA.fullmatch(digest) for digest in sources.values())):
            raise ValueError('Receipt is outside compiled native preparation')
        original = receipt['original_case']
        identity = original['id']
        if path in expected_paths and expected_paths[path] != identity:
            raise ValueError('Compiled panel receipt belongs to a different case directory')
        case = selected.get(identity)
        if (case is None or rows[identity]['outcome'] != 'missing_receipt'
                or native_evidence_digest(original) != native_evidence_digest(compiled_binding(case, corpus_digest))):
            raise ValueError('Compiled receipt binding is outside the frozen partition or repeats a case')
        digest = receipt['source_sha256']
        if (not SHA.fullmatch(digest) or (source is not None and source != digest)
                or (qualifier is not None and qualifier != sources)):
            raise ValueError('Compiled panel receipts use different or invalid build inputs')
        source, qualifier = digest, sources
        if 'playwright_sha256' in receipt:
            observed = receipt['playwright_sha256']
            if (not isinstance(observed, str) or not SHA.fullmatch(observed)
                    or (playwright is not None and playwright != observed)):
                raise ValueError('Compiled panel receipts use a different or invalid Playwright manifest')
            playwright = observed
        if 'package_manifest_sha256' in receipt:
            observed_package = receipt['package_manifest_sha256']
            if (not isinstance(observed_package, str) or not SHA.fullmatch(observed_package)
                    or (package is not None and package != observed_package)):
                raise ValueError('Compiled panel receipts use a different or invalid package manifest')
            package = observed_package
            rows[identity]['package_manifest_sha256'] = package
        outcome, model, effective_runtime = compiled_case_result(
            path, receipt, root, corpus, case, track_readbacks=track_readbacks, study=study,
            segment_sha256=segment.sha256 if segment else None)
        stages = stage_observations(receipt['steps'])
        if stages:
            outcome['stages'] = stages
        observed_binary = outcome.get('binary_identity')
        if observed_binary is not None:
            if binary is not None and binary != observed_binary:
                raise ValueError('Compiled panel receipts use different app or browser binaries')
            binary = observed_binary
        if model is not None:
            model['source_sha256'] = source
            if candidate is not None and (model != candidate or runtime != effective_runtime):
                raise ValueError('Compiled panel receipts use different effective runtime settings')
            candidate, runtime = model, effective_runtime
        rows[identity].update(outcome, receipt=path.relative_to(root).as_posix(), receipt_sha256=receipt_digest)
    if study is not None:
        for segment in segments.values():
            if segment.after_case and rows[segment.after_case].get('receipt_sha256') != segment.previous_receipt_sha256:
                raise ValueError('Independent segments do not match the previous final receipt')
    report = panel_result(corpus, corpus_digest, partition, rows, candidate, runtime)
    report['execution'] = 'compiled_windows_preparation'
    report['binary_identity'] = binary
    if study is not None:
        report['study'] = study.stamp()
        report['segments'] = [segment.sha256 for segment in segments.values()]
    if source is not None:
        # A manual stop or interrupted collection can have build evidence without any inference.
        report['compiled_identity'] = dict(source_sha256=source, qualifier_sha256=preparation_source_digest(qualifier),
                                           model_entry_order_requested=controller.model_entry_order,
                                           detail_zoom_requested=controller.detail_zoom)
        if has_readback_setting:
            report['compiled_identity']['grouped_readback_requested'] = controller.grouped_readback
        if playwright is not None:
            report['compiled_identity']['playwright_sha256'] = playwright
    if package is not None:
        report['package_manifest_sha256'] = package
    return report


def panel_segment_evidence(directory, root, cases, partition, corpus_digest, *, study=None, segments=None):
    """Find finalized receipts and unfinished allocations in a compiled segment.

    Args:
        directory: Directory containing the saved segment manifest.
        root: Resolved private evidence root.
        cases: Frozen corpus cases indexed by case ID.
        partition: Partition expected by the scorer.
        corpus_digest: Expected digest of the frozen corpus file.
        study: Optional recomputed independent evaluation identity.
        segments: Ordered verified manifests for an independent run, keyed by directory.

    Returns:
        Receipt paths mapped to case IDs, and unfinished case IDs mapped to
        their paths relative to the private root.

    Raises:
        ValueError: The directory, manifest or allocation differs from the
            expected frozen segment.
        OSError: A required directory or file cannot be read.
    """
    segment = panel_segment_selection(directory, root, cases, partition, corpus_digest, study=study)
    directory, planned = segment.directory, segment.cases
    receipts = {}
    unfinished = {}
    for case_id in planned:
        folder = panel_case_folder(directory, case_id)
        path = folder / RECEIPT_NAME
        if folder.is_symlink() or folder.is_junction() or path.is_symlink() or path.is_junction():
            raise ValueError('Redirected panel case directory or receipt')
        if path.exists():
            receipts[private_file(path, root)] = case_id
        elif folder.exists():
            if not folder.is_dir():
                raise ValueError('Panel case path is not a directory')
            unfinished[case_id] = folder.relative_to(root).as_posix()
    if study is not None:
        allocated = set(receipts.values()) | unfinished.keys()
        if (directory in segments or set(planned[:len(allocated)]) != allocated
                or len(unfinished) > 1 or unfinished and planned[len(allocated) - 1] not in unfinished):
            raise ValueError('Independent evaluation requires an uninterrupted prefix of allocated cases')
        segments[directory] = segment
    return receipts, unfinished


def direct_muse_binding(path, root, receipt, corpus, expected):
    """Allow only the launcher’s job binding of a frozen development contact profile."""
    case = expected['case']
    if (case.get('source_kind') != 'fictional' or case['partition'] != 'development'
            or receipt.get('development_only') is not True or receipt.get('strata_seed') is not None
            or receipt['model'] != STRATA_PROFILE['model']
            or receipt['digest'] != strata_assets()['weights_sha256']):
        raise ValueError('Direct Muse receipts require the fictional development profile')
    if 'original_binding' not in receipt:
        return expected
    if expected['schema'] != 6 or receipt['original_binding'] != expected:
        raise ValueError('Invalid original contact binding')
    _, fixture, digest = private_object(path.with_name('fixture.private.json'), root, MAX_BYTES)
    _, staged, sha = private_object(path.with_name('expected-candidate.private.json'), root, MAX_CANDIDATE_BYTES)
    contacts = fixture.get('frozen_contacts')
    packed = json.dumps(contacts, ensure_ascii=False, sort_keys=True, separators=(',', ':')).encode()
    if (digest != receipt.get('fixture_sha256') or fixture.get('collect_only') is not True
            or 'journey' in fixture or not isinstance(contacts, dict) or not contacts
            or hashlib.sha256(packed).hexdigest() != case['profile_sha256']
            or fixture.get('manifest_sha256') != case['input_manifest_sha256']
            or fixture.get('expected_candidate_snapshot_sha256') != sha
            or staged != dict(schema=5, source_profile_sha256=case['profile_sha256'],
                              contacts=contacts, job_id=fixture['source']['job_id'])):
        raise ValueError('Frozen contacts differ from their staged job input')
    replacement = dict(case, candidate_snapshot_sha256=sha)
    rebound = dict(corpus, cases=[replacement if item['id'] == case['id'] else item for item in corpus['cases']])
    fingerprint = hashlib.sha256(json.dumps(rebound, ensure_ascii=False).encode()).hexdigest()
    return dict(expected, case=replacement, corpus_sha256=fingerprint)


def direct_muse_runtime(receipt, admission, grade, row):
    """Verify direct Muse evidence without attributing an idle stop to the model."""
    if grade.get('development_only') is not True:
        raise ValueError('Missing development-only Strata grade')
    for key, flag in (('model_ordered_views', 'model_entry_order_requested'),
                      ('enlarged_text_details', 'detail_zoom_requested')):
        count = grade.get(key, 0)
        if type(count) is not int or count < 0 or bool(count) is not receipt[flag]:
            raise ValueError('Observed Strata comparison differs from its trial settings')
    if grade.get('model_unused') is True:
        if (receipt.get('model_unused') is not True or receipt.get('reported_model') is not None
                or receipt.get('verified_model') is not None or grade['verified_completions'] != 0
                or grade['workflow_completion'] != 'verified_declared_manual_review'):
            raise ValueError('An idle stop cannot claim a model or a completed application')
        row['model_unused'] = True
        return None
    expected = {key: grade[key] for key in ('model_engine', 'model_digest', 'projector_digest',
                'context_length', 'runtime_profile_digest', 'reasoning_effort', 'verified_completions')}
    if (admission.get('engine') != 'Strata' or grade['model_engine'] != 'Strata'
            or grade['model_digest'] != receipt['digest']
            or receipt.get('model_unused') or receipt.get('reported_model') != admission['model']
            or receipt.get('verified_model') != expected):
        raise ValueError('Strata result differs from the observed model')
    row['strata'] = strata_observations(admission)
    return runtime_identity(admission)


def summarize(corpus_path, receipt_paths, partition, root, *, compiled=False, receipt_directories=(),
              track_readbacks=False, study=None):
    """Account for every planned case and independently regrade its receipts.

    Args:
        corpus_path: Frozen whole-journey corpus under the private root.
        receipt_paths: Explicit finalized case receipts.
        partition: Frozen partition to report.
        root: Private directory containing the corpus, receipts and evidence.
        compiled: Whether the receipts came from the compiled Windows app.
        receipt_directories: Compiled segment directories to collect in addition
            to the explicit paths.
        track_readbacks: Collect in-memory field fingerprints for a compiled comparison.
        study: Require an ordered chain of independent evaluation segments.

    Returns:
        Counts for the entire frozen partition, individual outcomes, and
        retained model identity and effective runtime settings.

    Raises:
        ValueError: The corpus, evidence or reported identities disagree.
        OSError: A required receipt or evidence file cannot be read.
    """
    root = Path(root).resolve(strict=True)
    corpus, corpus_digest = read_corpus(private_file(corpus_path, root))
    cases, partitions = validate_corpus(corpus)
    if corpus['schema'] not in (5, 6):
        raise ValueError('Use a frozen whole-journey corpus')
    if study is not None:
        if not compiled or partition != 'held_out' or not receipt_directories or receipt_paths or track_readbacks:
            raise ValueError('Independent grading requires complete compiled segment directories')
        study.verify_inputs(cases, corpus_digest)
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
        observed = set()
        segments = {}
        previous = None
        for directory in receipt_directories:
            receipts, unfinished = panel_segment_evidence(directory, root, cases, partition, corpus_digest,
                                                         study=study, segments=segments)
            case_ids = set(receipts.values()) | unfinished.keys()
            if study is not None:
                segment = next(reversed(segments.values()))
                if segment.after_case != previous or len(segments) > 1 and previous is None:
                    raise ValueError('Independent segments must follow the previous final receipt without gaps')
                previous = None if unfinished else next(reversed(receipts.values()), None)
            if observed & case_ids:
                raise ValueError('Panel receipt directories contain collection evidence for the same case')
            observed.update(case_ids)
            collected.update(receipts)
            for case_id, folder in unfinished.items():
                rows[case_id].update(outcome='collection_without_receipt', case_directory=folder,
                                     collection_complete=False)
        return summarize_compiled(corpus, corpus_digest, selected, rows, [*receipt_paths, *collected],
                                  partition, root, collected, track_readbacks=track_readbacks,
                                  study=study, segments=segments)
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
        strata = receipt.get('engine') == 'Strata'
        if strata and case is not None:
            expected = direct_muse_binding(path, root, receipt, corpus, expected)
        if case is None or binding != expected or rows[identity]['outcome'] != 'missing_receipt':
            raise ValueError('Receipt binding is outside the frozen partition or repeats a case')
        sources = receipt['sources']
        engine = receipt.get('engine')
        if (receipt.get('source_scope') != 'working-tree-build-inputs-v1' or not isinstance(sources, dict)
                or not sources or any(not isinstance(digest, str) or not SHA.fullmatch(digest)
                                      for digest in sources.values())
                or engine not in ('llama.cpp', 'Strata') or not isinstance(receipt['digest'], str)
                or not SHA.fullmatch(receipt['digest']) or not receipt['model']
                or type(receipt['complete']) is not bool
                or grade.get('status') not in ('pending', 'accounted', 'interrupted', 'ungraded')):
            raise ValueError('Receipt lacks qualification source or model identity')
        source_digest = hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest()
        this_candidate = {'source_sha256': source_digest, 'model': receipt['model'],
                          'digest': receipt['digest'], 'engine': engine}
        if strata:
            for flag in ('model_entry_order_requested', 'detail_zoom_requested'):
                if type(receipt.get(flag)) is not bool:
                    raise ValueError('Unverified Strata comparison settings')
                this_candidate[flag] = receipt[flag]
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
        if not receipt['complete'] or grade['status'] in ('pending', 'ungraded'):
            row['outcome'] = 'harness_failure'
            continue
        tests = receipt['run']['tests']
        if (not exact_count(tests.get('executed_tests'), 1) or not exact_count(tests.get('ignored_tests'), 0)
                or not exact_count(receipt['run']['exit_code'], 0)):
            raise ValueError('Complete receipt lacks its unique passing native test')
        _, native, native_digest = private_object(path.with_name('automatic-rehearsal.private.json'), root)
        admission = native['model_admission']
        if native_digest != receipt['native_result_sha256']:
            raise ValueError('Native receipt or private model lifecycle does not match')
        regraded = evaluate_saved_preview(binding, native, compiled_strata=strata,
                                          evidence_root=path.parent / 'automatic-rehearsal/screenshots')
        if strata:
            if (native.get('rehearsal', {}).get('grouped_readback_enabled', False) is not False
                    or 'matched_text_readbacks' in regraded):
                raise ValueError('Grouped readback requires a compiled receipt')
            this_runtime = direct_muse_runtime(receipt, admission, regraded, row)
        else:
            observed = model_evidence(admission)
            if observed['model_digest'] != receipt['digest']:
                raise ValueError('Native receipt or private model lifecycle does not match')
            if receipt.get('verified_model') != observed or receipt.get('reported_model') != admission['model']:
                raise ValueError('The collected llama.cpp profile differs from its native evidence')
            this_runtime = runtime_identity(admission)
        if this_runtime is not None:
            if runtime is not None and runtime != this_runtime:
                raise ValueError('Panel receipts use different effective runtime settings')
            runtime = this_runtime
        if regraded != grade:
            raise ValueError('Stored grade disagrees with its native evidence')
        row.update(outcome=regraded['workflow_completion'], fields=regraded['fields'],
                   false_ready=regraded['journey']['false_ready'], issues=regraded['journey']['issues'],
                   critical_entry_or_uncertainty=regraded['critical_entry_or_uncertainty'],
                   native_evidence_sha256=native_evidence_digest(native))
        if strata:
            check_manual_replay(row, native)

    return panel_result(corpus, corpus_digest, partition, rows, candidate, runtime)


def publish_panel_summary(output: Path, summary: dict) -> None:
    """Publish a complete report at a new destination.

    Args:
        output: New file under the private target directory.
        summary: Independently regraded panel and any comparison.

    Raises:
        OSError: Staging or publication failed, or the destination exists.
        TypeError: The summary contains a value that JSON cannot encode.
    """
    with TemporaryDirectory(prefix='.panel-summary-', dir=output.parent) as directory:
        staged = Path(directory) / 'summary.json'
        with staged.open('x', encoding='utf-8') as stream:
            json.dump(summary, stream, indent=2)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        if os.name == 'nt':
            staged.rename(output)
        else:
            # POSIX rename can replace a report published by another process.
            os.link(staged, output)


def main():
    """Summarize or compare the retained independently scored form panel evidence.

    Returns:
        None; reports the exact bound scope and denominators.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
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
    parser.add_argument('--compare-grouped-readback', action='store_true',
                        help='Require a matched compiled development comparison with actual grouped strip reads')
    parser.add_argument('--archive-root', type=Path,
                        help='Verify every frozen archive before accounting for the selected partition')
    parser.add_argument('--release-intake', action='store_true',
                        help='Report the held-out release composition and any reused opening archives')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    if args.compare_grouped_readback and (
            not args.compiled or args.partition != 'development'
            or not (args.receipt or args.receipt_directory)
            or not (args.baseline_receipt or args.baseline_receipt_directory)):
        parser.error('--compare-grouped-readback requires --compiled --partition development and both receipt sets')
    if args.release_intake and (args.partition != 'held_out' or args.archive_root is None):
        parser.error('--release-intake requires --partition held_out and --archive-root')
    root = (REPO / 'target').resolve(strict=True)
    try:
        output = args.output.resolve()
        if not output.is_relative_to(root) or args.output.is_symlink() or args.output.is_junction():
            raise ValueError('Keep panel results private under target')
        intake = verify_archive_intake(args.corpus, args.archive_root, root) if args.archive_root else None
        summary = summarize(args.corpus, args.receipt, args.partition, root, compiled=args.compiled,
                            receipt_directories=args.receipt_directory, track_readbacks=args.compare_grouped_readback)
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
                                 compiled=args.compiled, receipt_directories=args.baseline_receipt_directory,
                                 track_readbacks=args.compare_grouped_readback)
            summary['comparison'] = compare_panels(baseline, summary)
        if args.compare_grouped_readback:
            issues = grouped_readback_issues(summary['comparison'])
            summary['comparison']['grouped_readback'] = dict(eligible=not issues, issues=issues)
            for row in summary['cases']:
                row.pop('text_readbacks', None)
                row.pop('recorded_entries', None)
        publish_panel_summary(output, summary)
    except (KeyError, OSError, TypeError, ValueError) as error:
        parser.exit(1, f'Panel qualification failed: {error}\n')
    printed_counts = dict(summary['counts'])
    if 'comparison' in summary:
        printed_counts['comparison'] = summary['comparison']['counts']
        printed_counts['comparison_by_expected'] = summary['comparison']['by_expected']
    if 'release_intake' in summary:
        intake = summary['release_intake']
        printed_counts['release_intake'] = {
            **intake, 'reused_entry_groups': len(intake['reused_entry_groups']),
        }
    if 'form_outcome_gate' in summary:
        printed_counts['form_outcome_gate'] = summary['form_outcome_gate']
    print(json.dumps(printed_counts))
    if args.compare_grouped_readback and not summary['comparison']['grouped_readback']['eligible']:
        parser.exit(1, 'Inconclusive grouped readback comparison. See comparison.grouped_readback.issues.\n')


if __name__ == '__main__':
    main()
