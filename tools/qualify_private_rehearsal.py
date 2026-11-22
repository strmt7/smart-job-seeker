"""Run either owned local engine against a hash-bound fictional saved form.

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
import runpy
import shutil
import subprocess
import tempfile
from urllib.error import URLError
from urllib.request import ProxyHandler, build_opener

from owned_process import available_physical_bytes
from form_corpus import bind_case, case_passed, evaluate_saved_preview, model_evidence
from qualify_rehearsal import QualificationInterrupted, run, test_denominator
from qualify_history_ui import RamSamples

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
    'tools/qualify_rehearsal.py', 'tools/qualify_history_ui.py', 'tools/form_corpus.py',
)


def local(path):
    with build_opener(ProxyHandler({})).open('http://127.0.0.1:11434' + path, timeout=3) as response:
        data = response.read(1024**2 + 1)
    if len(data) > 1024**2:
        raise ValueError('Local model metadata exceeded its bounds')
    return json.loads(data)


def idle_shared_runtime():
    """Observe a stopped or idle shared runtime without starting it."""
    try:
        inventory = local('/api/ps')
    except URLError as error:
        if isinstance(error.reason, ConnectionRefusedError):
            return {'state': 'not_listening'}
        raise
    if not isinstance(inventory, dict) or inventory.get('models') != []:
        raise ValueError('The shared model inventory is active or unverified')
    version = local('/api/version')
    if not isinstance(version, dict) or not isinstance(version.get('version'), str) or not version['version']:
        raise ValueError('The shared runtime version is unverified')
    return {'state': 'observed_empty', 'version': version}


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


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


def resolve_model(store, name):
    worker = runpy.run_path(str(REPO / 'apps/web_app/src/local_model_worker.py'))
    return worker['resolve_choice']({'model': name, 'directory': str(store)})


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixture', type=Path, required=True)
    parser.add_argument('--browser-bundle', type=Path,
                        help='Alternate local Chromium bundle with the exact engine inventory in the fixture')
    parser.add_argument('--engine', choices=('ollama', 'llama.cpp'), default='ollama')
    parser.add_argument('--model', help='Model name for the retained Ollama baseline')
    parser.add_argument('--digest', help='Manifest digest for the retained Ollama baseline')
    parser.add_argument('--model-store', type=Path, help='Reviewed Ollama model store')
    parser.add_argument('--cache-root', type=Path, help='Private Ollama cache under target')
    parser.add_argument('--native-appdata', type=Path,
                        help='Private APPDATA under target with the installed llama.cpp package and managed GGUF')
    parser.add_argument('--job-memory-gib', type=int,
                        help='Override the aggregate test-job limit, subject to host admission')
    parser.add_argument('--host-reserve-gib', type=int, default=6,
                        help='Keep this much physical memory available during the test (minimum 3)')
    parser.add_argument('--timeout-seconds', type=int,
                        help='Override the outer timeout for setup, rehearsal and cleanup')
    parser.add_argument('--trace-native', action='store_true',
                        help='Keep retained Ollama vision traces privately under target')
    parser.add_argument('--corpus', type=Path, help='Private frozen case truth under target')
    parser.add_argument('--case-id', help='Case ID in --corpus')
    parser.add_argument('--candidate-snapshot', type=Path,
                        help='Exact native candidate snapshot frozen for a schema 6 case')
    args = parser.parse_args()
    if os.name != 'nt': parser.error('Windows native qualification only')
    native = args.engine == 'llama.cpp'
    native_appdata = None
    native_catalogue = None
    if native:
        if (not args.native_appdata or any((args.model, args.digest, args.model_store, args.cache_root))
                or args.trace_native):
            parser.error('llama.cpp requires --native-appdata and uses the pinned native model and runtime')
        native_appdata = args.native_appdata.resolve(strict=True)
        if (not native_appdata.is_relative_to(REPO / 'target') or not native_appdata.is_dir()
                or args.native_appdata.is_symlink() or args.native_appdata.is_junction()):
            parser.error('Select an ordinary private APPDATA directory under target')
        native_catalogue = json.loads((REPO / 'apps/web_app/native-model.json').read_bytes())
    elif args.native_appdata or not all((args.model, args.digest, args.model_store)):
        parser.error('the Ollama baseline requires --model, --digest and --model-store')
    if bool(args.corpus) != bool(args.case_id):
        parser.error('--corpus and --case-id are required together')
    if args.candidate_snapshot is not None and args.corpus is None:
        parser.error('--candidate-snapshot requires --corpus and --case-id')
    if args.host_reserve_gib < 3 or (args.job_memory_gib is not None and args.job_memory_gib < 1):
        parser.error('Set a positive job allocation and a host reserve of at least 3 GiB')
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
    reserve_bytes = args.host_reserve_gib * GIB
    available_budget = available_physical_bytes() - reserve_bytes
    measured_job_gib = 22 if native else 16
    job_budget = min(measured_job_gib * GIB, available_budget) if args.job_memory_gib is None else args.job_memory_gib * GIB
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
            if not candidate_snapshot.is_relative_to(REPO / 'target') or not isinstance(value.get('checked_history'), dict):
                parser.error('Schema 6 collection requires checked fictional history and a frozen snapshot under target')
        elif value.get('checked_history') is not None or value.get('include_fictional_contacts'):
            parser.error('Explicit candidate input needs a frozen schema 6 snapshot')
        binding = bind_case(corpus, args.case_id, manifest, profile, candidate_snapshot=candidate_snapshot)
        if value['manifest_sha256'] != binding['case']['input_manifest_sha256']:
            parser.error('Fixture has a different manifest from the frozen case')
    try:
        shared_before = idle_shared_runtime()
    except (OSError, ValueError) as error:
        parser.error(f'Could not confirm that the shared model runtime is idle: {error}')
    if not native:
        model_store = args.model_store.resolve(strict=True)
        if not model_store.is_dir() or model_store.is_symlink() or model_store.is_junction():
            parser.error('Select a regular local model store')
        try:
            choice = resolve_model(model_store, args.model)
        except (OSError, ValueError, KeyError, TypeError) as error:
            parser.error(f'Could not resolve the selected local model from its store: {error}')
        if choice['digest'] != args.digest:
            parser.error('Installed local model does not match the requested manifest')
    folder = Path(tempfile.mkdtemp(prefix='private-rehearsal-qualification-', dir=REPO / 'target'))
    manifest_bytes = manifest.read_bytes()
    if hashlib.sha256(manifest_bytes).hexdigest() != value['manifest_sha256']:
        parser.error('The saved manifest differs from the requested archive')
    url = json.loads(manifest_bytes)['entry_url']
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
    if binding is not None:
        payload['collect_only'] = True
        if candidate_snapshot is not None:
            payload['expected_candidate_snapshot_sha256'] = binding['case']['candidate_snapshot_sha256']
    cache = None
    payload.update(url=url, engine=args.engine)
    if not native:
        cache = args.cache_root.resolve(strict=True) if args.cache_root else folder / 'model-cache'
        if not cache.is_relative_to(REPO / 'target') or cache.is_symlink() or cache.is_junction():
            parser.error('Qualification caches must stay under target without reparse points')
        payload['selection'] = {'choice': choice, 'cache_root': str(cache)}
    input_path = folder / 'fixture.private.json'
    input_path.write_text(json.dumps(payload), encoding='utf-8')
    report = {'complete': False, 'started_at': datetime.now(timezone.utc).isoformat(),
        'scope': 'Fictional saved archive with owned local model admission', 'engine': args.engine,
        'model': native_catalogue['weights']['name'] if native else args.model,
        'digest': native_catalogue['weights']['sha256'] if native else args.digest,
        'source_scope': 'working-tree-build-inputs-v1',
        'sources': source_snapshot(REPO), 'fixture_sha256': digest(input_path),
        'source_fixture_sha256': hashlib.sha256(fixture_bytes).hexdigest(), 'shared_before': shared_before,
        'host_reserve_bytes': reserve_bytes, 'timeout_seconds': timeout}
    if binding is not None:
        report['evaluation'] = {'status': 'pending', 'binding': binding}
    memory = RamSamples()
    memory.thread.start()
    try:
        shell = shutil.which('pwsh') or shutil.which('powershell')
        if not shell: raise RuntimeError('Windows PowerShell is unavailable')
        environment = {**os.environ, 'WAYPOINT_AUTO_MODEL_FIXTURE': str(input_path),
            'WAYPOINT_AUTO_MODEL_FIXTURE_SHA256': report['fixture_sha256'],
            'CARGO_BUILD_JOBS': '2', 'RUST_TEST_THREADS': '1', 'CARGO_TERM_COLOR': 'never'}
        environment.pop('WAYPOINT_OWNED_VISION_REPORT', None)
        environment.pop('WAYPOINT_OWNED_RUNTIME_TRACE', None)
        if native:
            scratch = folder / 'scratch'
            scratch.mkdir()
            environment.update(APPDATA=str(native_appdata), TEMP=str(scratch), TMP=str(scratch),
                               WAYPOINT_PDF_PYTHON=str(Path(value['python']).resolve(strict=True)))
        watched_logs = ()
        if args.trace_native:
            environment.update(WAYPOINT_OWNED_VISION_REPORT=str(folder / 'native-vision.private.json'),
                               WAYPOINT_OWNED_RUNTIME_TRACE='1')
            watched_logs = (folder / 'ollama-native.private.log',)
        log = folder / 'native.private.log'
        report['run'] = run([shell, '-NoProfile', '-NonInteractive', '-File', str(REPO / 'apps/web_app/scripts/build-windows.ps1'),
            '-Test', '-TestFilter', TEST, '-Ignored', '-NoCapture'], environment, log, timeout,
            memory_limit_bytes=job_budget, host_reserve_bytes=reserve_bytes, watched_logs=watched_logs)
        if report['run']['exit_code']:
            retained = folder / 'automatic-rehearsal.private.json'
            if retained.is_file():
                report['unqualified_result_sha256'] = digest(retained)
            raise RuntimeError('Automatic private-model qualification failed; inspect ' + str(folder))
        report['run']['tests'] = test_denominator(log.read_text(encoding='utf-8', errors='replace'), 'rust', 1)
        if report['sources'] != source_snapshot(REPO):
            raise RuntimeError('Qualification source changed during execution')
        if (digest(input_path) != report['fixture_sha256']
                or digest(fixture) != report['source_fixture_sha256']
                or digest(manifest) != value['manifest_sha256']):
            raise RuntimeError('Qualification fixture or archive changed during execution')
        report['shared_after'] = idle_shared_runtime()
        if report['shared_after'] != shared_before:
            raise RuntimeError('Shared runtime state changed during qualification')
        result_path = folder / 'automatic-rehearsal.private.json'
        result = json.loads(result_path.read_bytes())
        admission = result['model_admission']
        if admission['mode'] != 'private' or admission['session_closed'] is not True:
            raise RuntimeError('Private runtime lifecycle was not confirmed')
        observed = model_evidence(admission)
        if native:
            expected_binding = (native_catalogue['weights']['sha256'], native_catalogue['projector']['sha256'])
            observed_binding = (observed['model_digest'], observed.get('projector_digest'))
        else:
            expected_binding = (args.digest, args.model)
            observed_binding = (observed['model_digest'], admission.get('model'))
        if (observed.get('model_engine', 'ollama') != args.engine or observed_binding != expected_binding
                or result.get('manifest_sha256') != value['manifest_sha256']):
            raise RuntimeError('Private model or archive observation differs from the request')
        report.update(reported_model=admission['model'], verified_model=observed)
        report['native_result_sha256'] = digest(result_path)
        report['complete'] = True
        if binding is not None:
            if bind_case(corpus, args.case_id, manifest, profile, candidate_snapshot=candidate_snapshot) != binding:
                raise RuntimeError('Frozen corpus inputs changed during qualification')
            evaluation = evaluate_saved_preview(binding, result,
                evidence_root=folder / 'automatic-rehearsal/screenshots')
            report['evaluation'] = evaluation
            if not case_passed(evaluation):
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
            report['ended_at'] = datetime.now(timezone.utc).isoformat()
            if cache is not None:
                report['cache_retained'] = cache.exists()
            pending = folder / 'result.pending'
            with pending.open('x', encoding='utf-8') as output:
                json.dump(report, output, indent=2)
                output.flush()
                os.fsync(output.fileno())
            pending.replace(folder / 'result.private.json')
            print('Private rehearsal qualification:', folder)


if __name__ == '__main__':
    main()
