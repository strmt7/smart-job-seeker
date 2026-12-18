"""Qualify Strata Qwen4 on fictional, loopback-only search and fit tasks."""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import tempfile

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_model_preferences import GIB, REPO, digest
from qualify_rehearsal import run_with_private_scratch

ROUTES = frozenset({
    '/api/profile', '/api/facts', '/api/search-plan/start', '/api/search-plan/status',
    '/api/search-plan/current', '/api/search-plan/cancel',
})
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
    env['SJS_STRATA_FIT'] = '1'

    def open_workspace(log, observer):
        return headless_workspace(app, folder, env, log, observer, fit.ROUTES)

    fit.replay_case(folder, open_workspace, report, engine='Strata', with_model=True, check_licence=lifecycle)


def execute(folder, settings, report):
    """Run the active model probe and planner against one private fictional profile."""
    case = settings['case']
    env = private_environment(folder, folder / 'workspace')
    app = Path(settings['app'])
    if digest(app) != settings['app_sha256']:
        raise ValueError('Compiled build changed')
    env.update(SJS_STRATA_ENGINE=settings['engine'],
               SJS_STRATA_PYTHON=settings['python'], SJS_STRATA_PACK=settings['pack'])
    if case == 'fit':
        return assess(folder, app, env, report, settings["lifecycle"])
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
    parser.add_argument('--case', choices=[*CASES, 'fit'], default='backend')
    parser.add_argument('--lifecycle', action='store_true', help='Verify search cancellation and stale inputs, or re-score the changed fit profile')
    parser.add_argument('--engine', type=Path)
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
    if not all([args.engine, args.pack]):
        parser.error('Select --engine and --pack')
    app = (args.build / 'waypoint_web.exe').resolve(strict=True)
    build = json.loads((args.build / 'waypoint-build.json').read_text('utf-8-sig'))
    if digest(app) != build['executable_sha256'] or not build['sqlcipher']:
        raise ValueError('Expected a current Windows SQLCipher build')
    folder = Path(tempfile.mkdtemp(prefix='search-model-', dir=REPO / 'target'))
    print(folder, flush=True)
    inputs = dict(case=args.case, lifecycle=args.lifecycle, harness_sha256=digest(Path(__file__)), app=str(app),
                  app_sha256=build['executable_sha256'], engine=str(args.engine.resolve(strict=True)),
                  pack=str(args.pack.resolve(strict=True)),
                  python=str(args.python.resolve(strict=True) if args.python else prepare_python(folder)))
    (folder / 'inputs.private.json').write_text(json.dumps(inputs, indent=2), encoding='utf-8')
    owner = {}
    deadline = (3060 if args.lifecycle else 1560) if args.case == "fit" else 720
    try:
        run_with_private_scratch([sys.executable, '-B', __file__, '--worker', str(folder)],
                                 {**os.environ, 'SJS_SEARCH_OWNER': folder.name},
                                 folder / 'worker.private.log', owner, deadline,
                                 18 * GIB, 8 * GIB)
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
