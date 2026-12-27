"""Run an owned local runtime against a hash-bound fictional saved form.

No shared model is loaded, unloaded or replaced. Native worker/job ownership
contains the real local model, browser and test process; no live form is used.
"""
from __future__ import annotations
import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.parse import urlsplit

from muse_profile import EntryController, WORKER_GIB, installed_directory, qualification_budget
from owned_process import available_physical_bytes, physical_reserve_bytes
from form_corpus import (STRATA_PROFILE, bind_case, case_passed, evaluate_saved_preview,
                         model_evidence, read_corpus, strata_assets)
from qualify_rehearsal import QualificationInterrupted, run, test_denominator
from qualify_history_ui import RamSamples
from verify_grouped_pixels import grouped_pixels_available

REPO = Path(__file__).resolve().parents[1]
TEST = 'recorded_preview::tests::automatic_private_model_rehearsal'
GIB = 1024**3
# Mirrors the per-answer archive bound in recorded_preview.rs.
CHECKPOINT_LIMIT_BYTES = 512 * 1024
CHECKPOINT_NAME = re.compile(r'progress-entries-([0-9]{3,})\.json')
SOURCE_INPUTS = (
    'Cargo.toml', 'Cargo.lock', 'rust-toolchain', 'rust-toolchain.toml', '.cargo',
    'apps/web_app', 'crates', 'third_party/libsqlite3-sys',
    'tools/qualify_private_rehearsal.py', 'tools/owned_process.py',
    'tools/qualify_rehearsal.py', 'tools/qualify_history_ui.py', 'tools/form_corpus.py', 'tools/verify_grouped_pixels.py',
    'tools/native_qualification_profile.py', 'tools/muse_profile.py', 'tools/muse-rehearsal.sha256',
)


def digest(path):
    """Fingerprint an exact local private qualification artifact.

    Args:
        path: Existing artifact path.

    Returns:
        SHA-256 hex digest.
    """
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def fictional_archive(case, url):
    """Check both the frozen source declaration and the saved entry point."""
    location = urlsplit(url)
    return (case['source_kind'] == 'fictional' and location.scheme == 'https'
            and (location.hostname or '').endswith('.invalid'))


def stage_contacts(folder, candidate, binding, corpus, manifest, profile, job, url):
    """Bind the frozen contact facts to this job before the browser or model starts."""
    case = binding['case']
    if not fictional_archive(case, url):
        raise ValueError('Contact staging requires a fictional offline archive')
    snapshot, snapshot_digest = read_corpus(candidate)
    if snapshot_digest != case['candidate_snapshot_sha256']:
        raise ValueError('Frozen contacts changed during staging')
    if (not isinstance(snapshot, dict) or snapshot.get('schema') != 5
            or set(snapshot) - {'schema', 'contacts', 'documents', 'source_profile_sha256', 'job_id'}
            or snapshot.get('documents', []) != [] or snapshot.get('job_id', job) != job
            or not isinstance(snapshot.get('contacts'), dict) or not snapshot['contacts']):
        raise ValueError('Expected a contact-only snapshot for this job')
    packed = json.dumps(snapshot['contacts'], sort_keys=True, ensure_ascii=False, separators=(',', ':'))
    fingerprint = hashlib.sha256(packed.encode()).hexdigest()
    if fingerprint != snapshot.get('source_profile_sha256') or fingerprint != case['profile_sha256']:
        raise ValueError('Frozen contact profile does not match the case')
    # Match the native Snapshot field order and omit empty document selections.
    # Rust independently stages these inputs and checks the exact digest before inference.
    contacts = json.loads(packed)
    staged = dict(schema=5, source_profile_sha256=fingerprint, contacts=contacts, job_id=job)
    path = folder / 'expected-candidate.private.json'
    path.write_bytes(json.dumps(staged, ensure_ascii=False, indent=2).encode())
    truth, original_digest = read_corpus(corpus)
    if original_digest != binding['corpus_sha256']:
        raise ValueError('Frozen corpus changed during contact staging')
    selected = next(row for row in truth['cases'] if row['id'] == case['id'])
    selected['candidate_snapshot_sha256'] = digest(path)
    rebound = folder / 'contact-truth.private.json'
    rebound.write_bytes(json.dumps(truth, ensure_ascii=False).encode())
    return contacts, bind_case(rebound, case['id'], manifest, profile, candidate_snapshot=path)


def source_snapshot(root):
    """Bind tracked and new working-tree inputs within the build scope."""
    result = subprocess.run(
        ['git', '--no-optional-locks', '-c', 'core.longpaths=true', '-C', str(root),
         'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', *SOURCE_INPUTS],
        check=True, capture_output=True, timeout=15,
    )
    paths = sorted(set(result.stdout.decode('utf-8').split('\0')) - {''})
    snapshot = {}
    for relative in paths:
        path = root / relative
        if path.is_symlink() or path.is_junction():
            raise ValueError('Qualification source scope contains a redirected path')
        if not path.exists():
            continue
        if not path.resolve(strict=True).is_relative_to(root) or not path.is_file():
            raise ValueError('Qualification source scope contains an unexpected path')
        snapshot[str(Path(relative))] = digest(path)
    return snapshot


def failed_strata_diagnostic(log):
    """Extract only known stop counters from a failed test. Never use these to grade."""
    with log.open('rb') as stream:
        stream.seek(max(0, os.fstat(stream.fileno()).st_size - 65536))
        lines = stream.read(65536).splitlines()
    prefix = b'called `Result::unwrap()` on an `Err` value: "'
    errors = [line[len(prefix):-1] for line in lines if line.startswith(prefix) and line.endswith(b'"')]
    if len(errors) != 1:
        return None
    error = errors[0].decode('ascii', errors='replace')
    memory = re.fullmatch(r'Strata stopped after available (physical RAM|system commit) '
                          r'fell by more than (10|12|16) GiB', error)
    if memory:
        return dict(kind='host_memory_delta', resource=memory[1], threshold_gib=int(memory[2]))
    match = re.fullmatch(
        r'Generation ([0-9]{1,10}): Strata generation stopped without a final answer '
        r'\((length|cancel|nonfinite|unknown), ([0-9]{1,5})/([0-9]{1,5}) tokens, '
        r'prompt=([0-9]{1,5}), image=([0-9]{1,5}), context=([0-9]{1,6}), '
        r'(no_closing_think|invalid_think_boundary|after_closing_think=([0-9]{1,5})), '
        r'repeated_tail=([0-9]{1,5}), period=([0-9]{1,5})\)', error)
    if not match:
        return None
    return dict(kind='generation_stop', sequence=int(match[1]), reason=match[2],
                generated_tokens=int(match[3]), output_limit=int(match[4]), prompt_tokens=int(match[5]),
                image_tokens=int(match[6]), context_tokens=int(match[7]), boundary=match[8].split('=')[0],
                tokens_after_boundary=int(match[9]) if match[9] else None,
                repeated_tail_tokens=int(match[10]), period_tokens=int(match[11]))


def partial_checkpoints(folder):
    """Index retained observations after the controller confirms process exit."""
    answers = folder / 'automatic-rehearsal/answers'
    result = {'checkpoints': [], 'unreadable_checkpoints': 0}
    if not answers.exists():
        return result
    if not answers.is_dir() or answers.resolve(strict=True) != answers:
        raise ValueError('The entry checkpoint directory changed')
    for path in sorted(answers.glob('progress-entries-*.json')):
        try:
            name = CHECKPOINT_NAME.fullmatch(path.name)
            if name is None or not path.is_file() or path.resolve(strict=True) != path:
                raise ValueError('Invalid checkpoint file identity')
            with path.open('rb') as stream:
                raw = stream.read(CHECKPOINT_LIMIT_BYTES + 1)
            if len(raw) > CHECKPOINT_LIMIT_BYTES:
                raise ValueError('Checkpoint exceeds the native archive limit')
            entry = json.loads(raw)
            index = int(name[1])
            if (not isinstance(entry, dict) or entry.get('schema') != 2
                    or entry.get('scope') != 'partial_entry_checkpoint'
                    or entry.get('final_review') is not False
                    or type(entry.get('entry_index')) is not int
                    or index < 1 or entry['entry_index'] != index
                    or path.name != f'progress-entries-{index:03}.json'
                    or not isinstance(entry.get('fields'), list) or len(entry['fields']) != 1
                    or not isinstance(entry['fields'][0], dict)):
                raise ValueError('Checkpoint is outside the partial entry contract')
        except (OSError, ValueError):
            result['unreadable_checkpoints'] += 1
            continue
        result['checkpoints'].append({
            'file': path.relative_to(folder).as_posix(),
            'entry_index': index, 'sha256': hashlib.sha256(raw).hexdigest(),
        })
    result['checkpoints'].sort(key=lambda checkpoint: checkpoint['entry_index'])
    return result


def unused_model_stop(result, manifest):
    """Describe an observed pre-inference barrier without grading the failed run.

    Args:
        result: Unqualified native preview.
        manifest: Requested archive digest.

    Returns:
        A small diagnostic with no page text, or None for ambiguous failures.
    """
    if (not isinstance(result, dict) or result.get('manifest_sha256') != manifest
            or result.get('model_admission') != {'mode': 'unused', 'session_closed': True}):
        return None
    run, views = result.get('rehearsal'), result.get('views')
    if (not isinstance(run, dict) or run.get('halted') is not True or run.get('fields') != []
            or not isinstance(views, list) or not all(isinstance(view, dict) for view in views)):
        return None
    steps = run.get('sections')
    if not isinstance(steps, list) or not steps or not isinstance(steps[-1], dict):
        return None
    stop = steps[-1]
    index = stop.get('view')
    if (stop.get('status') != 'stopped' or stop.get('reason') != 'page_needs_review'
            or type(index) is not int or not 1 <= index <= len(views)):
        return None
    entry = views[index - 1].get('independent_entry')
    barriers = stop.get('barriers')
    if (not isinstance(entry, dict) or entry.get('blocked') is not True
            or not isinstance(barriers, list) or not barriers or entry.get('barriers') != barriers
            or entry.get('barrier_count') != len(barriers)):
        return None
    return {'reason': 'page_needs_review', 'view': index, 'barrier_count': len(barriers),
            'saved_frame_views': sum(view.get('kind') == 'frame' for view in views)}


def verify_worker_memory(admission, job_budget):
    """The outer Job contains the server only when this run launched it."""
    worker = admission.get('ram_budget_gib')
    shared = admission.get('connection') == 'shared' and admission.get('listener_closed') is False
    owned = admission.get('connection') == 'owned' and admission.get('listener_closed') is True
    if (type(worker) is not int or worker != WORKER_GIB
            or admission.get('ram_reserve_bytes') != physical_reserve_bytes()
            or admission.get('admission_limit') != 3
            or not (shared or (owned and (worker + 1) * GIB <= job_budget))):
        raise RuntimeError('Unverified Strata rehearsal memory budget')
    return worker


def verify_unused_stop(evaluation):
    """Only credit an independently graded empty manual stop with zero inference."""
    if (evaluation.get('development_only') is not True or evaluation.get('model_unused') is not True
            or evaluation.get('workflow_completion') != 'verified_declared_manual_review'
            or evaluation.get('model_engine') is not None
            or type(evaluation.get('verified_completions')) is not int or evaluation['verified_completions'] != 0
            or not case_passed(evaluation)):
        raise RuntimeError('Unverified stop before inference')


def main():
    """Run the selected owned isolated rehearsal qualification.

    Returns:
        None; retains native and cleanup evidence.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path, required=True)
    parser.add_argument('--browser-bundle', type=Path,
                        help='Alternate local Chromium bundle with the exact engine inventory in the fixture')
    backend = parser.add_mutually_exclusive_group(required=True)
    backend.add_argument('--strata', action='store_true',
                         help='Use Strata with a frozen fictional development case (schema 5 or 6)')
    backend.add_argument('--native-appdata', type=Path,
                        help='Private APPDATA under target with the installed llama.cpp package and managed GGUF')
    parser.add_argument('--model-entry-order', action='store_true',
                        help='Let Strata order already resolved answers in the saved rehearsal')
    parser.add_argument('--strata-detail-zoom', action='store_true',
                        help='Double aligned pre-entry text details that fit the vision budget (development only)')
    parser.add_argument('--strata-seed', type=int,
                        help='Reserved for earlier Lite reproductions. Installed Muse uses greedy sampling')
    parser.add_argument('--job-memory-gib', type=int,
                        help='Override the aggregate test-job limit, subject to host admission')
    parser.add_argument('--host-reserve-gib', type=int, default=0,
                        help='Optional larger reserve in GiB. Always retain 10% of visible physical RAM.')
    parser.add_argument('--timeout-seconds', type=int,
                        help='Override the outer timeout for setup, rehearsal and cleanup')
    parser.add_argument('--corpus', type=Path, help='Private frozen case truth under target')
    parser.add_argument('--case-id', help='Case ID in --corpus')
    parser.add_argument('--candidate-snapshot', type=Path,
                        help='Exact native candidate snapshot frozen for a schema 6 case')
    args = parser.parse_args()
    controller = EntryController.from_args(args)
    if controller.model_entry_order and not args.strata:
        parser.error('--model-entry-order requires --strata')
    if controller.detail_zoom and not args.strata:
        parser.error('--strata-detail-zoom requires --strata')
    if args.strata_seed is not None:
        parser.error('Installed Muse uses greedy sampling. Omit --strata-seed')
    if os.name != 'nt': parser.error('Windows native qualification only')
    if args.strata:
        if not args.corpus or not args.case_id:
            parser.error('Strata requires a frozen journey with --corpus and --case-id')
        if not grouped_pixels_available():
            parser.error('Strata review checks need Pillow==13.0.0 in the qualification interpreter')
        try:
            install = installed_directory()
        except ValueError as error:
            parser.error(str(error))
        engine = 'Strata'
        model_name = STRATA_PROFILE['model']
        assets = strata_assets()
        expected_binding = (assets['weights_sha256'], assets['vision_sha256'])
    else:
        native_appdata = args.native_appdata.resolve(strict=True)
        if (not native_appdata.is_relative_to(REPO / 'target') or not native_appdata.is_dir()
                or args.native_appdata.is_symlink() or args.native_appdata.is_junction()):
            parser.error('Select an ordinary private APPDATA directory under target')
        engine = 'llama.cpp'
        native_catalogue = json.loads((REPO / 'apps/web_app/native-model.json').read_bytes())
        model_name = native_catalogue['weights']['name']
        expected_binding = (native_catalogue['weights']['sha256'], native_catalogue['projector']['sha256'])
    if bool(args.corpus) != bool(args.case_id):
        parser.error('--corpus and --case-id are required together')
    if args.candidate_snapshot is not None and args.corpus is None:
        parser.error('--candidate-snapshot requires --corpus and --case-id')
    if args.host_reserve_gib < 0 or (args.job_memory_gib is not None and args.job_memory_gib < 1):
        parser.error('Set a positive job allocation and a nonnegative host reserve')
    if args.timeout_seconds is not None and args.timeout_seconds < 1:
        parser.error('The outer timeout must be a positive number of seconds')
    fixture = args.fixture.resolve(strict=True)
    if not fixture.is_relative_to(REPO / 'target') or fixture.stat().st_size > 128 * 1024:
        parser.error('Use a bounded fictional fixture under target')
    fixture_bytes = fixture.read_bytes()
    value = json.loads(fixture_bytes)
    if not value['source']['rehearse']: parser.error('Fictional saved-copy rehearsal is required')
    seconds = value['config']['seconds']
    if type(seconds) is not int or not 5 <= seconds <= 3600:
        parser.error('Invalid saved rehearsal duration')
    timeout = args.timeout_seconds or max(1000, seconds + 300)
    reserve_bytes = max(physical_reserve_bytes(), args.host_reserve_gib * GIB)
    available = available_physical_bytes()
    available_budget = available - reserve_bytes
    if args.job_memory_gib is not None:
        job_budget = args.job_memory_gib * GIB
    elif args.strata:
        job_budget = qualification_budget(available, reserve_bytes)
    else:
        job_budget = min(22 * GIB, available_budget)
    if not 0 < job_budget <= available_budget:
        parser.error('Available physical RAM cannot accommodate the requested job and host reserve')
    source = Path(value['source']['directory']).resolve(strict=True)
    if not source.is_relative_to(REPO / 'target'): parser.error('Source copy must remain private under target')
    manifest = source / 'source-page/archive/replay.json'
    profile = REPO / 'apps/web_app/data/rehearsal-profile.json'
    candidate_snapshot = None
    binding = None
    if args.corpus:
        corpus = args.corpus.resolve(strict=True)
        if not corpus.is_relative_to(REPO / 'target'):
            parser.error('Frozen case truth must stay private under target')
        if value.get('journey') is not None:
            parser.error('Corpus collection requires a fixture without a journey oracle')
        if value['source'].get('candidate_snapshot_sha256') is not None:
            parser.error('The native fixture must stage its own candidate input')
        if args.candidate_snapshot is not None:
            if args.candidate_snapshot.is_symlink() or args.candidate_snapshot.is_junction():
                parser.error('Select an ordinary frozen candidate snapshot')
            candidate_snapshot = args.candidate_snapshot.resolve(strict=True)
            if not candidate_snapshot.is_relative_to(REPO / 'target'):
                parser.error('Schema 6 collection requires a frozen snapshot under target')
            if 'checked_history' in value and not isinstance(value['checked_history'], dict):
                parser.error('Invalid checked history')
            if value.get('include_fictional_contacts') and 'checked_history' not in value:
                parser.error('Contact-only fixtures must use the frozen contacts')
        elif value.get('checked_history') is not None or value.get('include_fictional_contacts'):
            parser.error('Explicit candidate input needs a frozen schema 6 snapshot')
        binding = bind_case(corpus, args.case_id, manifest, profile, candidate_snapshot=candidate_snapshot)
        if args.strata and binding['schema'] not in (5, 6):
            parser.error('Strata requires schema 5 or 6 journey evidence')
        if value['manifest_sha256'] != binding['case']['input_manifest_sha256']:
            parser.error('Fixture has a different manifest from the frozen case')
    manifest_bytes = manifest.read_bytes()
    if hashlib.sha256(manifest_bytes).hexdigest() != value['manifest_sha256']:
        parser.error('The saved manifest differs from the requested archive')
    url = json.loads(manifest_bytes)['entry_url']
    if args.strata:
        case = binding['case']
        if (case['partition'] != 'development' or not fictional_archive(case, url)
                or value['source']['rehearse'] is not True
                or value['source'].get('public_research', False) is not False):
            parser.error('Strata requires a fictional development case with public research disabled')
    folder = Path(tempfile.mkdtemp(prefix='private-rehearsal-qualification-', dir=REPO / 'target'))
    payload = {key: value[key] for key in ['source', 'python', 'config', 'manifest_sha256']}
    if args.browser_bundle:
        bundle = args.browser_bundle.resolve(strict=True)
        if not bundle.is_dir() or args.browser_bundle.is_symlink() or args.browser_bundle.is_junction():
            parser.error('Select an ordinary local browser bundle')
        # The browser worker verifies every file against the original inventory.
        payload['config']['engine_root'] = str(bundle)
    for key in ('journey', 'checked_history', 'include_fictional_contacts'):
        if key in value:
            payload[key] = value[key]
    grading = binding
    if binding is not None:
        payload['collect_only'] = True
        if candidate_snapshot is not None:
            if 'checked_history' not in value:
                payload['frozen_contacts'], grading = stage_contacts(
                    folder, candidate_snapshot, binding, corpus, manifest, profile, value['source']['job_id'], url)
            payload['expected_candidate_snapshot_sha256'] = grading['case']['candidate_snapshot_sha256']
    payload['url'] = url
    input_path = folder / 'fixture.private.json'
    input_path.write_text(json.dumps(payload), encoding='utf-8')
    report = {'complete': False, 'started_at': datetime.now(timezone.utc).isoformat(),
        'scope': 'Fictional saved archive with owned local model admission', 'engine': engine,
        'model': model_name, 'digest': expected_binding[0],
        'source_scope': 'working-tree-build-inputs-v1',
        'sources': source_snapshot(REPO), 'fixture_sha256': digest(input_path),
        'source_fixture_sha256': hashlib.sha256(fixture_bytes).hexdigest(),
        'host_reserve_bytes': reserve_bytes, 'job_budget_bytes': job_budget, 'timeout_seconds': timeout}
    if binding is not None:
        report['evaluation'] = {'status': 'pending', 'binding': grading}
        if grading != binding:
            report['original_binding'] = binding
    memory = RamSamples()
    memory.thread.start()
    try:
        shell = shutil.which('pwsh') or shutil.which('powershell')
        if not shell: raise RuntimeError('Windows PowerShell is unavailable')
        environment = {**os.environ, 'WAYPOINT_AUTO_MODEL_FIXTURE': str(input_path),
            'WAYPOINT_AUTO_MODEL_FIXTURE_SHA256': report['fixture_sha256'],
            'CARGO_BUILD_JOBS': '2', 'RUST_TEST_THREADS': '1', 'CARGO_TERM_COLOR': 'never'}
        scratch = folder / 'scratch'
        scratch.mkdir()
        # A shell used to launch the workspace must not change the comparison arm.
        environment.pop('SJS_STRATA_PROFILE', None)
        controller.apply_environment(environment)
        report['model_entry_order_requested'] = controller.model_entry_order
        report['detail_zoom_requested'] = controller.detail_zoom
        environment.pop('WAYPOINT_STRATA_REHEARSAL_SEED', None)
        if args.strata:
            environment.pop('WAYPOINT_STRATA_FORM_BUDGET_GIB', None)
            environment['WAYPOINT_REHEARSAL_JOB_BYTES'] = str(job_budget)
            report['strata_seed'] = args.strata_seed
            if args.strata_seed is not None:
                environment['WAYPOINT_STRATA_REHEARSAL_SEED'] = str(args.strata_seed)
            environment['SJS_STRATA_INSTALL'] = install
            environment['SJS_STRATA_REHEARSAL'] = '1'
            native_appdata = scratch / 'appdata'
            native_appdata.mkdir()
            report['development_only'] = True
        else:
            environment.pop('SJS_STRATA_REHEARSAL', None)
        environment.update(APPDATA=str(native_appdata), TEMP=str(scratch), TMP=str(scratch),
                           WAYPOINT_PDF_PYTHON=str(Path(value['python']).resolve(strict=True)))
        log = folder / 'native.private.log'
        report['run'] = run([shell, '-NoProfile', '-NonInteractive', '-File', str(REPO / 'apps/web_app/scripts/build-windows.ps1'),
            '-Test', '-TestFilter', TEST, '-Ignored', '-NoCapture'], environment, log, timeout,
            memory_limit_bytes=job_budget, host_reserve_bytes=reserve_bytes)
        if report['run']['exit_code']:
            if args.strata and log.is_file():
                diagnostic = failed_strata_diagnostic(log)
                if diagnostic:
                    report['failure_diagnostic'] = diagnostic
            retained = folder / 'automatic-rehearsal.private.json'
            if retained.is_file():
                report['unqualified_result_sha256'] = digest(retained)
                try:
                    stop = unused_model_stop(json.loads(retained.read_bytes()), value['manifest_sha256'])
                except (ValueError, RecursionError):
                    stop = None
                if stop:
                    report['pre_inference_stop'] = stop
                    raise RuntimeError(f"Page needs review at view {stop['view']} before inference. "
                                       f"Qualification failed. Inspect {folder}")
            raise RuntimeError('Automatic private-model qualification failed; inspect ' + str(folder))
        report['run']['tests'] = test_denominator(log.read_text(encoding='utf-8', errors='replace'), 'rust', 1)
        if report['sources'] != source_snapshot(REPO):
            raise RuntimeError('Qualification source changed during execution')
        if (digest(input_path) != report['fixture_sha256']
                or digest(fixture) != report['source_fixture_sha256']
                or digest(manifest) != value['manifest_sha256']):
            raise RuntimeError('Qualification fixture or archive changed during execution')
        result_path = folder / 'automatic-rehearsal.private.json'
        result = json.loads(result_path.read_bytes())
        admission = result['model_admission']
        unused = args.strata and binding is not None and admission['mode'] == 'unused'
        if (not unused and admission['mode'] != 'private') or admission['session_closed'] is not True:
            raise RuntimeError('Private runtime lifecycle was not confirmed')
        if (not unused and admission.get('engine') != engine) or result.get('manifest_sha256') != value['manifest_sha256']:
            raise RuntimeError('Private model or archive observation differs from the request')
        if binding is not None:
            if bind_case(corpus, args.case_id, manifest, profile, candidate_snapshot=candidate_snapshot) != binding:
                raise RuntimeError('Frozen corpus inputs changed during qualification')
            evaluation = evaluate_saved_preview(grading, result,
                evidence_root=folder / 'automatic-rehearsal/screenshots', strata_seed=args.strata_seed,
                compiled_strata=args.strata)
            report['evaluation'] = evaluation
        if args.strata:
            if evaluation.get('development_only') is not True:
                raise RuntimeError('Missing Strata development evidence')
            rehearsal = result.get('rehearsal', {})
            if (not isinstance(rehearsal, dict) or rehearsal.get('grouped_readback_enabled', False) is not False
                    or 'matched_text_readbacks' in evaluation):
                raise RuntimeError('Grouped readback requires a compiled receipt')
            ordered = evaluation.get('model_ordered_views', 0)
            if type(ordered) is not int or ordered < 0 or bool(ordered) != controller.model_entry_order:
                raise RuntimeError('Observed model entry ordering differs from the requested trial')
            zooms = evaluation.get('enlarged_text_details', 0)
            if type(zooms) is not int or zooms < 0 or bool(zooms) != controller.detail_zoom:
                raise RuntimeError('Observed detail scaling differs from the requested trial')
        if unused:
            verify_unused_stop(evaluation)
            report.update(model_unused=True, reported_model=None, verified_model=None)
        else:
            if args.strata:
                report['worker_budget_gib'] = verify_worker_memory(admission, job_budget)
                observed = {key: evaluation[key] for key in ('model_engine', 'model_digest', 'projector_digest',
                    'context_length', 'runtime_profile_digest', 'reasoning_effort', 'verified_completions')}
            else:
                observed = model_evidence(admission)
            observed_binding = (observed['model_digest'], observed.get('projector_digest'))
            if observed.get('model_engine') != engine or observed_binding != expected_binding:
                raise RuntimeError('Private model or archive observation differs from the request')
            report.update(reported_model=admission['model'], verified_model=observed)
        report['native_result_sha256'] = digest(result_path)
        report['complete'] = True
        if binding is not None and not case_passed(evaluation):
            raise RuntimeError('The frozen case did not meet its outcome gate; inspect ' + str(folder))
    except QualificationInterrupted as stop:
        if stop.result is not None:
            report['run'] = stop.result
            if binding is not None:
                report['evaluation']['status'] = 'interrupted'
            if stop.result['interruption']['owned_tree_drained']:
                try:
                    report['partial_evidence'] = partial_checkpoints(folder)
                except (OSError, ValueError) as error:
                    report['partial_evidence'] = {'unavailable': type(error).__name__}
        raise
    finally:
        try:
            report['memory'] = memory.finish()
        except RuntimeError:
            report['complete'] = False
            report['memory'] = {'status': 'sampler_shutdown_unverified'}
            raise
        finally:
            if report.get('evaluation', {}).get('status') == 'pending':
                report['evaluation']['status'] = 'ungraded'
            report['ended_at'] = datetime.now(timezone.utc).isoformat()
            pending = folder / 'result.pending'
            with pending.open('x', encoding='utf-8') as output:
                json.dump(report, output, indent=2)
                output.flush()
                os.fsync(output.fileno())
            pending.replace(folder / 'result.private.json')
            print('Private rehearsal qualification:', folder)


if __name__ == '__main__':
    main()
