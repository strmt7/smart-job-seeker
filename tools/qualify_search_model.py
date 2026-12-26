"""Qualify Strata Qwen4 through loopback-only workspace, search and fit tasks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import tempfile
import time

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_model_preferences import GIB, REPO, digest
from qualify_rehearsal import run_with_private_scratch

ROUTES = frozenset({
    '/api/profile', '/api/facts', '/api/search-plan/start', '/api/search-plan/status',
    '/api/search-plan/current', '/api/search-plan/cancel',
})
PROFILE_ROUTES = frozenset({'/api/model-status', '/api/runtime-start/start', '/api/runtime-start/status'})
DOCUMENT_ROUTES = frozenset({'/api/documents/upload', '/api/documents/suggest', '/api/documents/suggest-status'})
# Development cases. The grade patterns stay outside every request to the app.
CASES = {
    'backend': (
        ['Built Rust backend services and maintained PostgreSQL databases.'],
        'Looking for remote backend engineering work.',
        [r'\brust\b', r'\bbackend\b|back.end', r'\bremote\b'],
        r'\b(front.end|frontend|full.stack|fullstack|senior|manager|lead|architect|python|java)\b',
    ),
    'lab': (
        ['Worked as a laboratory assistant preparing samples and logging results.'],
        'Find laboratory assistant jobs in Dublin.',
        [r'\blab(oratory)?\b', r'\b(dublin)\b', r'\bassistants?\b'],
        r'\b(medical|diagnostic|biological|clinical|senior|manager|chemist|phlebotomy)\b',
    ),
    'logistics': (
        ['Coordinated warehouse dispatch and scheduled deliveries.'],
        'Warehouse or dispatch coordinator positions in Rotterdam.',
        [r'\bwarehouse\b', r'\bdispatch', r'\brotterdam\b'],
        r'\b(driver|forklift|manager|director|senior|lead)\b',
    ),
    'print': (
        ['Operated offset presses and inspected print quality.'],
        'Print operator jobs in Bristol. Exclude sales and management.',
        [r'\bprint(ing)?\b', r'\bbristol\b', r'\b(operators?|press)\b'],
        r'\b(sales|manager|management|supervisor|senior|lead|digital|screen)\b',
    ),
    'travel': (
        ['Arranged travel bookings and processed ticket changes.'],
        'Travel reservations work in Perth, no sales roles or management.',
        [r'\btravel\b', r'\bperth\b', r'\b(reservations?|bookings?|ticket(ing)?)\b'],
        r'\b(sales|manager|management|lead|senior|cruise|airline|hotel)\b',
    ),
}


def prepare_python(folder):
    """Reuse a completed private environment or provision the locked Windows wheels."""
    if sys.version_info[:2] != (3, 13) or sys.maxsize < 2**32:
        raise ValueError('Use 64-bit Python 3.13 for setup or select --python')
    lock = REPO / 'tools/requirements/strata-search.txt'
    identity = digest(lock) + ':' + digest(Path(sys.executable))
    prefix = 'strata-python-'

    def run_step(name, command):
        receipt = {}
        try:
            run_with_private_scratch(command, dict(os.environ), folder / f'{name}.private.log',
                                     receipt, 180, 2 * GIB, 8 * GIB)
        finally:
            (folder / f'{name}.private.json').write_text(json.dumps(receipt), encoding='utf-8')
        return receipt['run']['exit_code'] == 0

    probe = ['-I', '-B', '-c', 'import tokenizers,sys; sys.exit(tokenizers.__version__ != "0.23.3")']
    for index, env in enumerate(folder.parent.glob(prefix + '*')):
        marker = env / 'ready.txt'
        python = env / 'Scripts/python.exe'
        if (env.resolve().parent == folder.parent and marker.is_file() and python.is_file()
                and marker.read_text(encoding='ascii') == identity
                and run_step(f'probe-{index}', [str(python), *probe])):
            return python
    env = Path(tempfile.mkdtemp(prefix=prefix, dir=folder.parent))
    python = env / 'Scripts/python.exe'
    launcher = [sys.executable, '-I', '-B', '-m']
    if not run_step('venv', [*launcher, 'venv', '--without-pip', str(env)]):
        raise RuntimeError('Private tokenizer environment creation failed')
    command = [*launcher, 'pip', '--isolated', '--disable-pip-version-check', '--no-cache-dir',
               '--python', str(python), 'install', '--no-input', '--only-binary=:all:',
               '--require-hashes', '--timeout', '15', '--retries', '1', '-r', str(lock)]
    if not run_step('install', command) or not run_step('verify', [str(python), *probe]):
        raise RuntimeError('Private tokenizer setup failed. Inspect the setup logs or select --python')
    if identity != digest(lock) + ':' + digest(Path(sys.executable)):
        raise RuntimeError('Tokenizer setup inputs changed during installation')
    (env / 'ready.txt').write_text(identity, encoding='ascii')
    return python


def grade(case, queries):
    """Report lexical checks only. These cannot establish semantic correctness."""
    _, _, required, unsupported = CASES[case]
    if not isinstance(queries, list) or not 1 <= len(queries) <= 10 or not all(
            isinstance(q, str) and 3 <= len(q.strip()) <= 120 for q in queries):
        raise ValueError('Missing or malformed search phrases')
    phrases = [q.casefold() for q in queries]
    missing = [term for term in required if not any(re.search(term, q) for q in phrases)]
    flags = sum(bool(re.search(unsupported, q)) for q in phrases)
    private = sum(any(word in q for word in ('testperson', 'fictionname', '@', '://')) for q in phrases)
    return {'missing': missing, 'unsupported_phrases': flags, 'private_phrases': private,
            'distinct': len(set(phrases)), 'total': len(phrases),
            'passed': not (missing or flags or private) and len(set(phrases)) == len(phrases)}


def assess(folder, app, env, report, lifecycle):
    """Reuse the frozen fit workflow and optionally repeat with changed evidence."""
    import qualify_fit_workflow as fit
    if 'SJS_STRATA_INSTALL' not in env:
        env['SJS_STRATA_FIT'] = '1'

    def open_workspace(log, observer):
        return headless_workspace(app, folder, env, log, observer, fit.ROUTES)

    fit.replay_case(folder, open_workspace, report, engine='Strata', with_model=True, check_licence=lifecycle)


def check_profile(request, report, *, unconfigured):
    """Verify the active session through Settings without changing a saved model.

    The unconfigured case must fail before loading a model. A full success
    requires distinct text and visual receipts and a confirmed worker exit.
    """
    status = request('/api/model-status', method='GET')
    report['profile'] = status
    if (status['engine'] != 'Strata' or status['model'] != 'Qwen4-35B-A3B-Unbound-Compact'
            or status['requested_context_tokens'] != 65536 or status['last_check'] is not None
            or status['checking'] is not False):
        raise ValueError('Unexpected workspace profile')
    task = request('/api/runtime-start/start', {'engine': 'Strata'})['task_id']
    terminal = wait_for_report(request, '/api/runtime-start/status', task, timeout=630)
    report['check'] = terminal
    if unconfigured:
        if (terminal.get('status') != 'failed' or 'result' in terminal
                or terminal.get('error') != 'Set SJS_STRATA_PYTHON to an absolute local path'):
            raise ValueError('The unconfigured profile did not fail before loading')
    else:
        if terminal.get('status') != 'complete':
            raise RuntimeError('Workspace model check failed')
        result = terminal['result']
        frames = result['frames']
        if (result['engine'] != 'Strata' or result['model'] != status['model']
                or result['context_tokens'] != 65536 or result['backend'] != 'HIP'
                or result['reasoning_effort'] != 'xhigh' or result['reasoning_present'] is not True
                or result['stopped'] is not True or result['vision_verified'] is not True
                or result['verified_completions'] != 2 or result['invalid_completions'] != 0
                or len(frames) != 2 or frames[0]['task'] != 'workspace_probe'
                or [frame['sequence'] for frame in frames] != [1, 2]
                or 'png_sha256' in frames[0] or frames[1]['image_tokens'] != result['image_tokens']
                or result['image_tokens'] <= 0
                or frames[1]['png_sha256'] != digest(REPO / 'apps/web_app/tests/fictional-form.png')):
            raise ValueError('Incomplete workspace generation evidence')
    if request('/api/model-status', method='GET') != status:
        raise ValueError('The session check changed the configured model status')
    report['grade'] = {'passed': True, 'model_checked': not unconfigured}


def check_document(request, report):
    """Review a fictional bilingual document, retain the first outcome and verify replay."""
    text = 'Implemented PostgreSQL backups for customer records.\nΣχεδίασα αναφορές πωλήσεων με SQL.'
    data = text.encode('utf-8')
    source = hashlib.sha256(data).hexdigest()
    document = request('/api/documents/upload', data, headers={
        'X-Document-Name': 'qualifications.txt', 'Content-Type': 'text/plain'})
    start = {'id': document['id'], 'request_id': 'b-' + os.urandom(16).hex()}
    admitted = request('/api/documents/suggest', start)
    if admitted['document_id'] != document['id'] or admitted['document_sha256'] != source:
        raise ValueError('The review did not bind the uploaded bytes')
    scope = {'task_id': admitted['task_id'], 'document_id': document['id']}
    deadline = time.monotonic() + 930
    while True:
        result = request('/api/documents/suggest-status', scope)
        if result['status'] != 'running':
            break
        if time.monotonic() >= deadline:
            raise RuntimeError('Document check timed out')
        time.sleep(1)
    report['review'] = result
    if result['status'] != 'complete':
        raise RuntimeError('Document review did not complete')
    inference = result['inference']
    if (result['document_sha256'] != source or result['document_id'] != document['id']
            or inference['engine'] != 'Strata' or inference['model'] != 'Qwen4-35B-A3B-Unbound-Compact'
            or inference['context_tokens'] != 65536 or inference['reasoning_effort'] != 'xhigh'
            or inference['reasoning_present'] is not True or inference['stopped'] is not True
            or inference['verified_completions'] != 1 or 'vision_sha256' in inference
            or inference['frames'][0]['task'] != 'document_excerpts'):
        raise ValueError('Review lacks source or text-only generation evidence')
    if request('/api/documents/suggest', start) != admitted or request('/api/documents/suggest-status', scope) != result:
        raise RuntimeError('The original document review was not recovered exactly')
    excerpts = result['excerpts']
    report['grade'] = {'model_checked': True, 'passed': (
        not result['truncated'] and not result['failed_sections'] and not result['rejected_excerpts']
        and all(item and item in text for item in excerpts)
        and all(any(phrase in item for item in excerpts)
                for phrase in ('PostgreSQL backups', 'αναφορές πωλήσεων με SQL')))}


def execute(folder, settings, report):
    """Run the active model probe and planner against one private fictional profile."""
    case = settings['case']
    env = private_environment(folder, folder / 'workspace')
    app = Path(settings['app'])
    if digest(app) != settings['app_sha256']:
        raise ValueError('Compiled build changed')
    if 'install' in settings:
        # Keep the application profile and candidate workspace isolated. Only
        # expose the location of the existing read-only Control profile.
        env['SJS_STRATA_INSTALL'] = settings['install']
    elif case != 'workspace-unconfigured':
        env.update(SJS_STRATA_ENGINE=settings['engine'], SJS_STRATA_PACK=settings['pack'],
                   SJS_STRATA_PYTHON=settings['python'])
        if case.startswith('workspace'):
            env['SJS_STRATA_PROFILE'] = '1'
        if case == 'workspace':
            env['SJS_STRATA_VISION_DIR'] = settings['vision']
    else:
        env['SJS_STRATA_PROFILE'] = '1'
    if case == 'workspace-document':
        with headless_workspace(app, folder, env, 'app', report, DOCUMENT_ROUTES) as request:
            check_document(request, report)
        return
    if case in ('workspace', 'workspace-unconfigured'):
        with headless_workspace(app, folder, env, 'app', report, PROFILE_ROUTES) as request:
            check_profile(request, report, unconfigured=case == 'workspace-unconfigured')
            if 'install' in settings:
                evidence = report['check']['result']
                if (evidence.get('version') != '0.1.94' or evidence.get('control_version') != '0.1.96'
                        or evidence.get('listener_closed') is not True):
                    raise ValueError('The installed Strata worker was not verified')
        return
    if case == 'fit':
        return assess(folder, app, env, report, settings["lifecycle"])
    if 'install' not in settings:
        env['SJS_STRATA_SEARCH'] = '1'
    facts, instruction, _, _ = CASES[case]
    with headless_workspace(app, folder, env, 'app', report, ROUTES) as request:
        profile = request('/api/profile', method='GET')
        request('/api/profile', {'_expected_profile_revision': profile['profile_revision'],
                                 'first_name': 'Testperson', 'last_name': 'Fictionname',
                                 'instructions': instruction})
        for fact in facts:
            request('/api/facts', {'text': fact})
        if settings['lifecycle']:
            first = request('/api/search-plan/start', {})['task_id']
            report['stop'] = request('/api/search-plan/cancel', {'task_id': first})
            stopped = wait_for_report(request, '/api/search-plan/status', first)
            report['cancelled'] = stopped
            if (report['stop']['status'] != 'stopping' or stopped['status'] != 'cancelled'
                    or 'queries' in stopped or 'inference' in stopped):
                raise RuntimeError('Cancelled search did not release its result cleanly')
        task = request('/api/search-plan/start', {})['task_id']
        plan = wait_for_report(request, '/api/search-plan/status', task, timeout=630)
        report['plan'] = plan
        if plan['status'] != 'complete':
            raise RuntimeError('Search planning failed')
        observed = plan['inference']
        if (observed['engine'] != 'Strata' or observed['stopped'] is not True
                or observed['context_tokens'] != 65536 or observed['reasoning_effort'] != 'xhigh'
                or observed['reasoning_present'] is not True or observed['verified_completions'] != 1):
            raise ValueError('Missing Strata runtime evidence')
        if not request('/api/search-plan/current', {'input_digest': plan['input_digest']})['current']:
            raise RuntimeError('The completed plan has stale inputs')
        report['grade'] = grade(case, plan['queries'])
        if settings['lifecycle']:
            request('/api/facts', {'text': 'Updated fictional qualification after planning.'})
            report['stale'] = request('/api/search-plan/status', {'task_id': task})
            current = request('/api/search-plan/current', {'input_digest': plan['input_digest']})
            if (current['current'] is not False or report['stale']['status'] != 'stale'
                    or 'queries' in report['stale']):
                raise RuntimeError('An outdated plan remained available after a fact change')


def main():
    """Stage an isolated app and retain results including failed or interrupted runs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', type=Path, default=REPO / 'target/debug')
    parser.add_argument('--case', choices=[*CASES, 'fit', 'workspace', 'workspace-unconfigured',
                                           'workspace-document'], default='backend')
    parser.add_argument('--vision', type=Path, help='Directory containing the verified workspace projector')
    parser.add_argument('--lifecycle', action='store_true', help='Verify search cancellation and stale inputs, or re-score the changed fit profile')
    parser.add_argument('--engine', type=Path)
    parser.add_argument('--installed', action='store_true', help='Use the installed Strata Control profile')
    parser.add_argument('--pack', type=Path)
    parser.add_argument('--python', type=Path, help='Use an existing tokenizer interpreter instead of private setup')
    parser.add_argument('--worker', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('Windows qualification only')
    if args.worker:
        folder = args.worker.resolve(strict=True)
        if (folder.parent != (REPO / 'target').resolve() or not folder.name.startswith('search-model-')
                or os.environ.get('SJS_SEARCH_OWNER') != folder.name):
            parser.error('Use the qualification supervisor')
        report = {}
        try:
            execute(folder, json.loads((folder / 'inputs.private.json').read_bytes()), report)
        finally:
            (folder / 'result.private.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
        return
    if args.case.startswith('workspace') and args.lifecycle:
        parser.error('Lifecycle comparisons require a search or fit case')
    if args.installed and (args.engine or args.pack or args.vision or args.python or args.case == 'workspace-unconfigured'):
        parser.error('Installed Control uses only its registered model profile')
    if not args.installed and args.case != 'workspace-unconfigured' and not all([args.engine, args.pack]):
        parser.error('Select --engine and --pack')
    app = (args.build / 'waypoint_web.exe').resolve(strict=True)
    build = json.loads((args.build / 'waypoint-build.json').read_text('utf-8-sig'))
    if digest(app) != build['executable_sha256'] or not build['sqlcipher']:
        raise ValueError('Expected a current Windows SQLCipher build')
    folder = Path(tempfile.mkdtemp(prefix='search-model-', dir=REPO / 'target'))
    print(folder, flush=True)
    inputs = dict(case=args.case, lifecycle=args.lifecycle, harness_sha256=digest(Path(__file__)),
                  app=str(app), app_sha256=build['executable_sha256'])
    if args.installed:
        install = Path(os.environ.get('SJS_STRATA_INSTALL') or Path(os.environ['LOCALAPPDATA']) / 'Strata/install')
        inputs['install'] = str(install.resolve(strict=True))
    elif args.case != 'workspace-unconfigured':
        inputs.update(engine=str(args.engine.resolve(strict=True)), pack=str(args.pack.resolve(strict=True)),
                      python=str(args.python.resolve(strict=True) if args.python else prepare_python(folder)))
    if args.case == 'workspace' and not args.installed:
        inputs['vision'] = str((args.vision or args.pack).resolve(strict=True))
    (folder / 'inputs.private.json').write_text(json.dumps(inputs, indent=2), encoding='utf-8')
    owner = {}
    deadline = (3060 if args.lifecycle else 1560) if args.case == "fit" else 720
    if args.case == 'workspace-document':
        deadline = 1140
    try:
        run_with_private_scratch([sys.executable, '-B', __file__, '--worker', str(folder)],
                                 {**os.environ, 'SJS_SEARCH_OWNER': folder.name},
                                 folder / 'worker.private.log', owner, deadline,
                                 (23 if args.installed else 18) * GIB, 8 * GIB)
    finally:
        (folder / 'owner.private.json').write_text(json.dumps(owner, indent=2), encoding='utf-8')
    if owner['run']['exit_code'] or digest(app) != inputs['app_sha256']:
        raise SystemExit('Qualification failed. Inspect private receipts.')
    report = json.loads((folder / 'result.private.json').read_bytes())
    print(json.dumps(report['grade']))
    if not report['grade']['passed']:
        raise SystemExit('Model output needs review')


if __name__ == '__main__':
    main()
