"""Run explicit headless, fictional-only Windows browser qualification.

Supply a current chrome-headless-shell-win64 directory and local Python. The
tool does not download engines, alter shared caches or enable real-site work.
All configuration, screenshots and logs stay in the ignored target directory.
"""
from __future__ import annotations

import argparse
import base64
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from owned_process import (CREATE_SUSPENDED, MIB, ChildContainment, admit_child_memory_bytes,
                           available_physical_bytes, physical_reserve_bytes, resolve_memory_budget_mib,
                           resume_owned_child, windows_session_id)
from internet_canary import InternetCanary

REPO = Path(__file__).resolve().parents[1]
LOG_LIMIT_BYTES = 8 * 1024**2
INTERRUPTION_REASONS = frozenset({
    'host_ram_reserve', 'host_ram_unavailable', 'deadline', 'native_log_limit',
    'command_log_limit', 'operator_interrupt',
})
FIXTURE = '''<!doctype html><meta charset="utf-8"><title>Fictional rehearsal</title>
<label for="name">Applicant name</label><input id="name">
<button type="button" id="next" onclick="document.querySelector('#section').hidden=false">Continue</button>
<section id="section" hidden><label for="email">Email</label><input id="email">
<label for="resume">Fictional PDF</label><input id="resume" type="file" accept=".pdf,application/pdf"></section>'''


def fictional_pdf(page_width: int = 612, content: bytes = b"") -> bytes:
    """A valid blank one-page PDF; no external document package or real CV."""
    data = bytearray(b'%PDF-1.4\n%\xe2\xe3\xcf\xd3\n')
    objects = [b'<< /Type /Catalog /Pages 2 0 R >>',
               b'<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
               f'<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_width} 792] /Resources << >> /Contents 4 0 R >>'.encode('ascii'),
               f'<< /Length {len(content)} >>\nstream\n'.encode() + content + b'endstream']
    offsets = [0]
    for number, value in enumerate(objects, 1):
        offsets.append(len(data))
        data.extend(f'{number} 0 obj\n'.encode() + value + b'\nendobj\n')
    xref = len(data)
    data.extend(b'xref\n0 5\n0000000000 65535 f \n')
    for offset in offsets[1:]:
        data.extend(f'{offset:010d} 00000 n \n'.encode())
    data.extend(f'trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n'.encode())
    return bytes(data)


def digest(path: Path) -> str:
    """Fingerprint an exact retained qualification file.

    Args:
        path: Existing file path.

    Returns:
        SHA-256 hex digest.
    """
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def inventory(root: Path) -> dict[str, str]:
    """Collect the bounded local qualification artifact digest inventory.

    Args:
        root: Owned input directory.

    Returns:
        Mapping of relative paths to digests.
    """
    if not root.is_absolute() or root.is_symlink() or root.is_junction() or not root.is_dir():
        raise ValueError('Engine must be an absolute directory without a reparse point')
    files: dict[str, str] = {}
    total = 0
    for path in root.rglob('*'):
        if path.is_symlink() or path.is_junction():
            raise ValueError('Engine contains a reparse point')
        if path.is_file():
            total += path.stat().st_size
            if len(files) >= 4096 or total > 600 * 1024**2:
                raise ValueError('Engine inventory exceeds the qualification budget')
            files[path.relative_to(root).as_posix()] = digest(path)
    if not {'chrome-headless-shell.exe', 'icudtl.dat'} <= files.keys():
        raise ValueError('Incomplete headless-shell engine')
    return files


class QualificationInterrupted(RuntimeError):
    def __init__(self, reason: str, message: str, **observations: int):
        """Retain an interrupted qualification reason and observed denominators.

        Args:
            reason: Machine-readable interruption reason.
            message: Human-facing diagnostic.
            observations: Retained integer observation counts.

        Returns:
            None; initializes the interruption with its observed denominator.
        """
        super().__init__(message)
        self.details = {'reason': reason, **observations}
        self.result: dict | None = None


def ensure_host_reserve(required_bytes: int | None = None):
    """Stop only our contained qualification when external RAM pressure rises."""
    if required_bytes is None:
        required_bytes = physical_reserve_bytes()
    available = available_physical_bytes()
    if available < required_bytes:
        raise QualificationInterrupted(
            'host_ram_reserve', 'Qualification stopped at the host RAM reserve',
            available_bytes=available, required_bytes=required_bytes,
        )


class AdmissionRefused(RuntimeError):
    """The supervisor declined a run before launching any child."""

    def __init__(self, available_bytes: int, required_bytes: int):
        """Retain the actual admission sample and minimum free RAM for this launch."""
        self.details = dict(available_bytes=available_bytes, required_bytes=required_bytes)
        super().__init__(f'Insufficient host RAM before launch ({available_bytes} bytes available, '
                         f'{required_bytes} required including reserve)')


def run(command: list[str], environment: dict[str, str], log: Path, seconds: int = 240,
        memory_limit_bytes: int = 4 * 1024**3, *,
        host_reserve_bytes: int | None = None, watched_logs: tuple[Path, ...] = (),
        minimum_build_mib: int | None = None) -> dict:
    """Run an owned qualification command and return its exit and resource observations.

    Args:
        command: Executable followed by arguments, run from the repository root.
        environment: Complete child process environment. If it sets CARGO_BUILD_JOBS,
            a single-job request from the parent also applies to nested builds.
        log: New file for combined standard output and error.
        seconds: Deadline in seconds for the command.
        memory_limit_bytes: Aggregate commit budget for the owned Windows job.
        host_reserve_bytes: Required available host memory, in bytes.
        watched_logs: Native logs checked against the per-file output budget.
        minimum_build_mib: For single-worker Cargo builds with an explicit
            reserve, allow a smaller Job down to this many MiB. Other stages
            require their full budget.

    Returns:
        Exit status, elapsed seconds, process memory observations and log digest.

    Raises:
        AdmissionRefused: Host RAM cannot support the launch. No child was started.
        QualificationInterrupted: The active command stopped at a budget or
            an operator interrupt. Its result includes the owned teardown outcome.
    """
    if type(seconds) is not int or seconds < 1:
        raise ValueError('Command timeout must be a positive integer')
    if minimum_build_mib is not None and (
            type(minimum_build_mib) is not int or minimum_build_mib < 2048
            or host_reserve_bytes is None or environment.get('CARGO_BUILD_JOBS') != '1'):
        raise ValueError('A flexible build requires one Cargo job, an explicit reserve and at least 2048 MiB')
    if host_reserve_bytes is None:
        budget = admit_child_memory_bytes(memory_limit_bytes)
        reserve = physical_reserve_bytes()
    else:
        if (type(host_reserve_bytes) is not int or host_reserve_bytes <= 0
                or type(memory_limit_bytes) is not int or memory_limit_bytes <= 0):
            raise ValueError('Invalid production-profile RAM budget')
        reserve = max(host_reserve_bytes, physical_reserve_bytes())
        budget = memory_limit_bytes
    available = available_physical_bytes()
    if minimum_build_mib is not None:
        # Size and admit from one sample. The live guard stays active for the whole child tree.
        minimum = minimum_build_mib * MIB
        if minimum > budget:
            raise ValueError('Build minimum exceeds the job ceiling')
        required = max(minimum * 2, reserve + minimum)
        if available < required:
            raise AdmissionRefused(available, required)
        shared = resolve_memory_budget_mib(available // MIB, minimum_build_mib) * MIB
        budget = min(budget, shared, available - reserve)
    if budget + reserve > available:
        raise AdmissionRefused(available, budget + reserve)
    if 'CARGO_BUILD_JOBS' in environment and os.environ.get('CARGO_BUILD_JOBS') == '1':
        environment = {**environment, 'CARGO_BUILD_JOBS': '1'}
    if os.name == 'nt' and windows_session_id() != 0:
        environment = {**environment, 'WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY': '1'}
    containment = None
    peak = None
    peak_error = None
    interruption = None
    cleanup_error = None
    code = None
    started = time.monotonic()
    with log.open('xb') as output:
        process = subprocess.Popen(command, cwd=REPO, env=environment, stdin=subprocess.DEVNULL,
                                   stdout=output, stderr=subprocess.STDOUT,
                                   creationflags=subprocess.CREATE_NO_WINDOW | CREATE_SUSPENDED)
        try:
            containment = ChildContainment(process, budget)
            resume_owned_child(process)
            memory_checked = 0.0
            while process.poll() is None:
                if time.monotonic() - memory_checked >= .5:
                    try:
                        ensure_host_reserve(reserve)
                    except QualificationInterrupted:
                        raise
                    except (OSError, RuntimeError) as error:
                        raise QualificationInterrupted(
                            'host_ram_unavailable', 'Qualification could not observe host RAM',
                            required_bytes=reserve,
                        ) from error
                    if any(path.is_file() and path.stat().st_size > LOG_LIMIT_BYTES for path in watched_logs):
                        raise QualificationInterrupted(
                            'native_log_limit', 'Qualification native log budget exceeded',
                            limit_bytes=LOG_LIMIT_BYTES,
                        )
                    memory_checked = time.monotonic()
                if time.monotonic() - started > seconds:
                    raise QualificationInterrupted(
                        'deadline', 'Qualification time budget exceeded', limit_seconds=seconds,
                    )
                if log.stat().st_size > LOG_LIMIT_BYTES:
                    raise QualificationInterrupted(
                        'command_log_limit', 'Qualification command log budget exceeded',
                        limit_bytes=LOG_LIMIT_BYTES,
                    )
                time.sleep(.05)
        except QualificationInterrupted as error:
            interruption = error
        except KeyboardInterrupt:
            interruption = QualificationInterrupted('operator_interrupt', 'Qualification interrupted by the operator')
        finally:
            try:
                try:
                    if containment is not None:
                        try:
                            peak = containment.peak_job_commit_bytes()
                        except RuntimeError as error:
                            peak_error = str(error)
                        finally:
                            containment.close()
                    elif process.poll() is None:
                        process.kill()
                finally:
                    code = process.wait(timeout=5)
            except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
                if interruption is None:
                    raise
                cleanup_error = error
    result: dict[str, object] = {
        'command': command, 'exit_code': code, 'seconds': round(time.monotonic() - started, 3),
        'job_memory_limit': budget, 'peak_job_commit_bytes': peak,
        'job_memory_observation_error': peak_error, 'log_sha256': digest(log),
    }
    if interruption is not None:
        stop: dict[str, object] = {
            **interruption.details, 'owned_tree_drained': cleanup_error is None,
        }
        result['interruption'] = stop
        interruption.result = result
        if cleanup_error is not None:
            stop['cleanup_error_type'] = type(cleanup_error).__name__
            raise interruption from cleanup_error
        raise interruption
    return result


def run_with_private_scratch(command, environment, log, receipt, seconds, budget, reserve):
    """Release newly allocated scratch after the controller verifies tree exit."""
    folder = log.parent.resolve(strict=True)
    scratch = tempfile.TemporaryDirectory(prefix='scratch-', dir=folder, delete=False)
    scratch_path = Path(scratch.name)
    scratch_identity = scratch_path.stat()
    scratch_status = {'directory': scratch_path.name, 'state': 'retained_unconfirmed'}
    receipt['scratch'] = scratch_status
    env = {**environment, 'TEMP': str(scratch_path), 'TMP': str(scratch_path)}
    drained = False
    try:
        receipt['run'] = run(command, env, log, seconds, memory_limit_bytes=budget,
                             host_reserve_bytes=reserve)
        drained = True
    except QualificationInterrupted as error:
        if error.result is not None:
            receipt['run'] = error.result
            drained = error.result.get('interruption', {}).get('owned_tree_drained') is True
        raise
    finally:
        # The controller creates this log exclusively before starting any child.
        if drained or ('run' not in receipt and not os.path.lexists(log)):
            try:
                resolved = scratch_path.resolve()
                if resolved != scratch_path or resolved.parent != folder:
                    raise RuntimeError('Qualification scratch path changed')
                if os.path.lexists(scratch_path) and not os.path.samestat(scratch_identity, scratch_path.lstat()):
                    raise RuntimeError('Qualification scratch ownership changed')
                scratch.cleanup()
                if os.path.lexists(scratch_path):
                    raise RuntimeError('Qualification scratch still exists')
            except (OSError, RuntimeError) as error:
                scratch_status.update(state='cleanup_failed', error_type=type(error).__name__)
                raise
            scratch_status['state'] = 'removed'


def test_denominator(text: str, kind: str, expected: int) -> dict[str, int]:
    """A zero exit code or a renamed filter must never count as live coverage."""
    text = re.sub(r'\x1b\[[0-9;]*m', '', text)
    if kind == 'rust':
        rows = re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', text)
        if len(rows) != 1:
            raise RuntimeError('Missing or ambiguous Rust test denominator')
        passed, failed, ignored = map(int, rows[0])
        if passed != expected or failed or ignored:
            raise RuntimeError('Unexpected Rust test denominator')
    elif kind == 'python':
        rows = re.findall(r'Ran (\d+) tests? in ', text)
        if len(rows) != 1 or int(rows[0]) != expected or not re.search(r'(?m)^OK\s*$', text):
            raise RuntimeError('Missing, skipped or unexpected Python test denominator')
        passed, ignored = expected, 0
    else:
        raise ValueError('Unknown qualification runner')
    return {'executed_tests': passed, 'ignored_tests': ignored}


def cleanup_control_runtime(folder: Path):
    """Close the owned control runtime resources for the completed qualification.

    Args:
        folder: Private qualification root.

    Returns:
        None; completes the owned cleanup or reports failure.
    """
    control = folder / 'control-engine'
    if control.exists():
        if (not control.is_dir() or control.is_symlink() or control.is_junction()
                or control.resolve().parent != folder.resolve()):
            raise RuntimeError('Control-runtime cleanup path changed')
        shutil.rmtree(control)


def finish_evidence(evidence: dict, folder: Path, canary=None):
    """Finalize retained qualification evidence including any explicitly admitted canary cleanup.

    Args:
        evidence: Mutable observation receipt.
        folder: Private qualification root.
        canary: Optional owned ephemeral receiver.

    Returns:
        None; retains final cleanup and observation scope.
    """
    try:
        if canary is not None:
            if not evidence.get('complete'):
                try:
                    evidence['internet_receiver_on_failure'] = canary.snapshot()
                except RuntimeError:
                    evidence['internet_receiver_on_failure'] = {'inspection': 'unavailable'}
            canary.close()
            evidence['internet_receiver_deleted'] = True
    except RuntimeError:
        evidence['complete'] = False
        evidence['internet_receiver_deleted'] = False
        raise
    finally:
        try:
            cleanup_control_runtime(folder)
            evidence['control_cleanup_complete'] = True
        except (RuntimeError, OSError):
            evidence['complete'] = False
            evidence['control_cleanup_complete'] = False
            raise
        finally:
            evidence['ended_at'] = datetime.now(timezone.utc).isoformat()
            (folder / 'result.private.json').write_text(json.dumps(evidence, indent=2), encoding='utf-8')


RECORDED_CASES = {
    'scrolling-review': 'recorded_review_captures_the_scrolling_root_and_rechecks_its_footer',
    'retained-answers': 'recorded_long_form_retained_answer_matrix',
    'localized-answers': 'recorded_long_form_localized_answers',
    'changed-answer': 'recorded_retained_middle_answer_blocks_entry_when_changed_or_replaced',
    'nested-attachments': 'planned_navigation_verifies_attachment_bytes_in_a_nested_frame',
    'parent-change': 'mixed_form_refuses_parent_change_on_hover',
}


def recorded_inputs(folder: Path, engine: Path, files: dict[str, str], case: str) -> Path:
    """Create one isolated test's input tree. Never reuse another case's paths or digest."""
    content = folder / 'content'
    content.mkdir()
    entry = content / 'index.html'
    entry.write_text(FIXTURE, encoding='utf-8')
    config = dict(schema=1, engine_root=str(engine), engine_files=files,
                  content_root=str(content), content_files={entry.name: digest(entry)},
                  entry=entry.name, seconds=90)
    if case == 'nested-attachments':
        attachments = folder / 'rehearsal-attachments'
        attachments.mkdir()
        names = ('sample-resume.pdf', 'sample-cover-letter.pdf')
        for name, width in zip(names, (612, 595), strict=True):
            (attachments / name).write_bytes(fictional_pdf(page_width=width))
        config.update(schema=2, attachments=dict(
            root=str(attachments), files={name: digest(attachments / name) for name in names}))
    path = folder / 'configuration.private.json'
    path.write_text(json.dumps(config), encoding='utf-8')
    return path


def qualify_form_case(engine: Path, python: Path, files: dict[str, str], case: str | None) -> int:
    """Run one named, isolated form check under the standard Windows job."""
    target = REPO / 'target'
    shell = shutil.which('pwsh')
    if not shell or not engine.resolve(strict=True).is_relative_to(target.resolve(strict=True)):
        raise ValueError('Form checks require PowerShell 7 and an engine under target')
    test = RECORDED_CASES[case] if case else 'isolated_long_form_checks_late_changes'
    build = REPO / 'apps/web_app/scripts/build-windows.ps1'
    command = [shell, '-NoProfile', '-NonInteractive', '-File', str(build),
               '-Test', '-TestFilter', test, '-Ignored', '-NoCapture']
    environment = {k: v for k, v in os.environ.items() if not k.startswith(('WAYPOINT_', 'SJS_STRATA_'))}
    environment.update(WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY='1', CARGO_BUILD_JOBS='1',
                       CARGO_INCREMENTAL='0', CARGO_TERM_COLOR='never', PYTHONUTF8='1')
    sources = [Path(__file__), build, REPO / 'apps/web_app/src/form_preview.rs',
               REPO / 'apps/web_app/tests/form-long-review.html', REPO / 'crates/waypoint_browser/src/lib.rs',
               REPO / 'crates/waypoint_browser/src/single_choice.js',
               REPO / 'crates/waypoint_browser/src/rehearsal_worker.py',
               REPO / 'apps/web_app/src/suggestions.rs', REPO / 'crates/waypoint_browser/src/form_label_context.rs']
    if case:
        command.append('-BrowserLibrary')
        sources = [Path(__file__), build, REPO / 'tools/owned_process.py', REPO / 'Cargo.lock',
                   REPO / 'crates/waypoint_applications/src/driver.rs',
                   REPO / 'crates/waypoint_browser/Cargo.toml']
        sources.extend(p for p in (REPO / 'crates/waypoint_browser/src').rglob('*')
                       if p.suffix in {'.rs', '.js', '.py'})
    else:
        environment.update(WAYPOINT_HISTORY_DRAFT_CONTAINED='1',
                           WAYPOINT_NATIVE_VISION_BROWSER=str(engine), WAYPOINT_PDF_PYTHON=str(python))
    hashes = {p.relative_to(REPO).as_posix(): digest(p) for p in sources}
    folder = Path(tempfile.mkdtemp(dir=target, prefix='long-check-'))
    print(folder, flush=True)
    log = folder / 'native.private.log'
    receipt = {'complete': False, 'test': test, 'engine_files': files, 'source_sha256': hashes}
    try:
        if case:
            config = recorded_inputs(folder, engine, files, case)
            receipt['config_sha256'] = digest(config)
            environment.update(WAYPOINT_REHEARSAL_CONFIG=str(config), WAYPOINT_REHEARSAL_PYTHON=str(python),
                               WAYPOINT_REHEARSAL_CONFIG_SHA256=receipt['config_sha256'])
        run_with_private_scratch(command, environment, log, receipt, 360,
                                 (4 if case else 12) * 1024**3, physical_reserve_bytes())
        if receipt['run']['exit_code'] or inventory(engine) != files or any(
                digest(REPO / path) != value for path, value in hashes.items()):
            raise RuntimeError('Form check failed or inputs changed. Inspect ' + str(log))
        text = log.read_text(encoding='utf-8')
        if case and (digest(config) != receipt['config_sha256']
                     or f'test recorded_navigation_qualification::{test} ...' not in text):
            raise RuntimeError('Recorded form configuration changed or test identity is missing')
        receipt['tests'] = test_denominator(text, 'rust', 1)
        receipt['complete'] = True
        return 0
    finally:
        (folder / 'receipt.private.json').write_text(json.dumps(receipt), encoding='utf-8')


def main() -> int:
    """Run the explicitly selected isolated rehearsal qualification.

    Returns:
        Zero on successful qualification.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--engine', type=Path, required=True)
    parser.add_argument('--python', type=Path, default=Path(sys.executable))
    selected = parser.add_mutually_exclusive_group()
    selected.add_argument('--long-form-only', action='store_true',
                          help='Prefill three blanks among 130 fictional controls and reject a late discrepancy offline')
    selected.add_argument('--recorded-case', choices=RECORDED_CASES,
                          help='Run one saved-form browser test with fresh fictional inputs')
    parser.add_argument('--network-controls', action='store_true',
        help='Run the matched unrestricted browser comparisons on a dedicated Windows runner (session 0)')
    parser.add_argument('--public-egress', action='store_true',
        help='Include the public HTTPS comparison on a dedicated Windows runner; fictional markers only')
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('This qualification requires 64-bit Windows')
    session_id = windows_session_id()
    network_controls = args.network_controls or args.public_egress
    if (args.long_form_only or args.recorded_case) and network_controls:
        parser.error('Isolated form checks cannot run network controls')
    if network_controls and session_id != 0:
        parser.error('Unrestricted browser controls require a non-interactive Windows session (session 0).')
    if not args.python.is_absolute() or not args.python.is_file():
        parser.error('Python must be an explicit absolute executable')
    files = inventory(args.engine)
    if args.long_form_only or args.recorded_case:
        return qualify_form_case(args.engine, args.python, files, args.recorded_case)
    cargo = shutil.which('cargo')
    if not cargo:
        parser.error('Cargo is required for the Rust integration checks')
    target = REPO / 'target'
    target.mkdir(exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix='rehearsal-qualification-', dir=target))
    worker_path = REPO / 'crates/waypoint_browser/src/rehearsal_worker.py'
    content = folder / 'content'
    content.mkdir()
    (content / 'index.html').write_text(FIXTURE, encoding='utf-8')
    (content / 'fictional.pdf').write_bytes(fictional_pdf())
    config = {'schema': 1, 'engine_root': str(args.engine), 'engine_files': files,
              'content_root': str(content), 'content_files': {name: digest(content / name)
                  for name in ['index.html', 'fictional.pdf']},
              'entry': 'index.html', 'seconds': 90}
    path = folder / 'configuration.private.json'
    path.write_text(json.dumps(config), encoding='utf-8')
    environment = os.environ.copy()
    environment.pop('WAYPOINT_BROWSER', None)
    environment.update(WAYPOINT_REHEARSAL_CONFIG=str(path), WAYPOINT_REHEARSAL_CONFIG_SHA256=digest(path),
                       WAYPOINT_REHEARSAL_PYTHON=str(args.python), PYTHONUTF8='1', CARGO_BUILD_JOBS='2')
    if not network_controls:
        environment['WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY'] = '1'
    sources = [REPO / 'crates/waypoint_browser' / item for item in [
        'Cargo.toml', 'src/cdp.rs', 'src/lib.rs', 'src/single_choice.js', 'src/rehearsal.rs', 'src/rehearsal_worker.py', 'src/rehearsal_replay.py',
        'tests/rehearsal_live.rs', 'tests/test_rehearsal_windows.py', 'tests/support/rehearsal_network.rs',
        'tests/support/loopback.rs']]
    sources.append(REPO / 'crates/waypoint_browser/tests/support/rehearsal_relay.rs')
    sources += [Path(__file__), REPO / 'Cargo.lock', REPO / 'tools/owned_process.py', REPO / 'tools/internet_canary.py']
    evidence = {'schema': 1, 'source_sha256': {p.relative_to(REPO).as_posix(): digest(p) for p in sources},
                'started_at': datetime.now(timezone.utc).isoformat(),
                'config_sha256': digest(path), 'results': [], 'complete': False,
                'windows_session_id': session_id, 'network_controls': network_controls,
                'scope': ('fictional local forms with matched unrestricted controls'
                          if network_controls else 'isolated fictional forms and lifecycle checks')}
    receipt = folder / 'result.private.json'
    canary = None
    try:
        if network_controls:
            control = folder / 'control-engine'
            spec = importlib.util.spec_from_file_location('qualification_copy_worker', worker_path)
            if spec is None or spec.loader is None:
                raise ValueError('The verified copy worker could not be loaded')
            worker = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(worker)
            worker.copy_verified(args.engine, files, control, 600 * 1024**2)
            environment['WAYPOINT_BROWSER'] = str(control / 'chrome-headless-shell.exe')
        if args.public_egress:
            canary = InternetCanary.create()
            spec_path = folder / 'internet-canary.private.json'
            canary.write_spec(spec_path)
            environment.update(WAYPOINT_INTERNET_CANARY_CONFIG=str(spec_path),
                               WAYPOINT_INTERNET_CANARY_SHA256=digest(spec_path))
        browser_command = [cargo, 'test', '-p', 'waypoint_browser', '--test', 'rehearsal_live']
        if not network_controls:
            browser_command.append('isolated_driver_fills_navigates_captures_and_removes_profile')
        browser_command += ['--', '--ignored', '--test-threads=1']
        if network_controls and not args.public_egress:
            browser_command += ['--skip', 'public_https_canary_observations']
        expected_browser = (5 if args.public_egress else 4) if network_controls else 1
        commands = [
            ('rust', expected_browser, browser_command),
            ('rust', 1, [cargo, 'test', '-p', 'waypoint_browser', '--lib', 'consumer_failure_recovers_the_profile_before_releasing_admission', '--', '--ignored', '--test-threads=1']),
            ('python', 8, [str(args.python), '-X', 'utf8', '-B', str(REPO / 'crates/waypoint_browser/tests/test_rehearsal_windows.py'), '-v']),
        ]
        for index, (kind, expected, command) in enumerate(commands):
            log = folder / f'check-{index}.private.log'
            result = run(command, environment, log)
            evidence['results'].append(result)
            if result['exit_code']:
                raise RuntimeError('Qualification failed; inspect the private log: ' + str(log))
            result.update(test_denominator(log.read_text(encoding='utf-8'), kind, expected))
        encoded = (folder / 'driver-screenshot.base64').read_text(encoding='ascii')
        screenshot = folder / 'driver-screenshot.png'
        screenshot.write_bytes(base64.b64decode(encoded, validate=True))
        resources = folder / 'worker-resources.private.json'
        resource_bytes = resources.read_bytes()
        if len(resource_bytes) > 16 * 1024:
            raise RuntimeError('Resource observations exceed their budget')
        sessions = json.loads(resource_bytes)['closed_sessions']
        if len(sessions) < (3 if network_controls else 1):
            raise RuntimeError('Missing normal-close resource denominator')
        evidence['worker_resources'] = {
            'scope': 'browser-job commit peaks and periodic samples for normal closes; not full host/GPU peaks',
            'sessions': len(sessions), 'sha256': digest(resources),
            'maximum_job_peak_commit_bytes': max(s['peak_job_commit_bytes'] for s in sessions),
            'minimum_sampled_available_ram_bytes': min(s['minimum_sampled_available_ram_bytes'] for s in sessions),
            'maximum_sampled_profile_bytes': max(s['maximum_sampled_profile_bytes'] for s in sessions),
        }
        if inventory(args.engine) != files:
            raise RuntimeError('Source runtime changed during qualification')
        evidence['source_runtime_unchanged'] = True
        if canary is not None:
            observations = json.loads((folder / 'internet-browser.private.json').read_text(encoding='utf-8'))
            evidence['internet_egress'] = canary.verify(observations)
        if evidence['source_sha256'] != {p.relative_to(REPO).as_posix(): digest(p) for p in sources}:
            raise RuntimeError('Qualification source changed during execution')
        evidence.update(complete=True, screenshot_sha256=digest(screenshot))
    finally:
        finish_evidence(evidence, folder, canary)
    print('Headless qualification passed; private evidence: ' + str(receipt))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
