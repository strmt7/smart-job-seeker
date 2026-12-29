"""Run the compiled workspace against a fictional review owner inside an isolated browser."""
import argparse
import json
import os
import re
from pathlib import Path
import shutil
import sys
import tempfile

from muse_profile import WORKER_GIB
from owned_process import available_physical_bytes, physical_reserve_bytes
from qualify_rehearsal import REPO, digest, inventory, run, run_with_private_scratch, test_denominator
from qualify_private_rehearsal import source_snapshot, verify_worker_memory


def recorded_rescan(directory, engine_sha256):
    """Return only the review lifecycle replies of a current, independently reopened trial."""
    root = (REPO / 'target').resolve(strict=True)
    directory = directory.resolve(strict=True)
    if directory.parent != root or not directory.name.startswith('rendered-form-vision-run-'):
        raise ValueError('Select a rendered form run under target')
    receipt = directory / 'result.private.json'
    if receipt.is_symlink() or receipt.resolve(strict=True).parent != directory:
        raise ValueError('Unexpected receipt path')
    trial = json.loads(receipt.read_bytes())
    counts = {'executed_tests': 1, 'ignored_tests': 0}
    if (trial['complete'] is not True or trial['suite'] != 'rendered-form-vision'
            or trial['engine'] != 'Strata' or trial['browser_sha256'] != engine_sha256
            or trial['tests'] != counts or trial['reopen']['tests'] != counts
            or trial['launcher_sha256'] != digest(REPO / 'tools/qualify_history_drafts.py')
            or trial['sources'] != source_snapshot(REPO)):
        raise ValueError('The selected source, browser or completed cancellation run does not match')
    native = Path(trial['native']).resolve(strict=True)
    path = native / 'results.private.json'
    if (native.parent != root or not native.name.startswith('rendered-form-vision-native-')
            or path.is_symlink() or path.resolve(strict=True).parent != native
            or digest(path) != trial['result_sha256']):
        raise ValueError('The native result changed or left its private folder')
    stop = json.loads(path.read_bytes())['mapping']['cancellation']
    if (stop['browser_closed'] is not True or stop['first_token'] is not True
            or stop['scratch_removed'] is not True or stop['observed_non_read_requests'] != 0
            or stop['result']['status'] != 'failed' or stop['workspace']['requested']['status'] != 'stopping'):
        raise ValueError('Cancellation evidence is incomplete')
    return {**stop['workspace'], 'result': stop['result']}, trial['result_sha256']


PAGE_CASES = ('form.html', 'listing.html', 'closed.html')


REGIONAL_CASES = ('locations.html', 'branches.html')
RANKING_CASES = ('partnership.html', 'workshops.html')


def stage_page_cases(folder, engine, engine_files, *, regional=False, ranking=False):
    """Stage only the selected fictional pages. Bind all files before starting the offline browser."""
    cases = REGIONAL_CASES if regional else PAGE_CASES
    source = REPO / 'apps/web_app/tests' / ('regional-pages' if regional else 'page-advice')
    if ranking:
        cases = RANKING_CASES
        source = REPO / 'apps/web_app/tests/link-ranking'
    if source.resolve(strict=True) != source or {path.name for path in source.iterdir()} != set(cases):
        raise ValueError('Unexpected page advice fixtures')
    files = {}
    content = folder / 'content'
    content.mkdir()
    for name in cases:
        item = source / name
        if not item.is_file() or item.is_symlink() or item.stat().st_size > 32_000:
            raise ValueError('Invalid page advice fixture')
        files[name] = digest(item)
        shutil.copyfile(item, content / name)
        if digest(content / name) != files[name]:
            raise ValueError('Page advice fixtures changed while staging')
    manifest = folder / 'pages.private.json'
    manifest.write_text(json.dumps(dict(schema=1, engine_root=str(engine), engine_files=engine_files,
                                        content_root=str(content), content_files=files,
                                        entry=cases[0], seconds=480)), encoding='utf-8')
    return manifest


def page_job_budget(env, available, reserve):
    """Reserve the engine only when it fits. Otherwise forbid private startup before loading."""
    gib = 1024**3
    cold = (WORKER_GIB + 1) * gib
    if available >= reserve + cold:
        return cold
    env['WAYPOINT_STRATA_SHARED_ONLY'] = '1'
    # Same isolated build and browser as an ordinary review. The verified
    # listener is outside the Job and checks cold load or warm pressure itself.
    return 8 * gib


def page_receipts(log):
    """Verify the case order and retain only fixture names and image digests from graded test output."""
    results = []
    for line in log.splitlines():
        _, marker, raw = line.partition('Page advice {')
        if marker:
            row = json.loads('{' + raw)
            if not re.fullmatch(r'[0-9a-f]{64}', str(row.get('image_sha256', ''))):
                raise RuntimeError('Invalid page image digest')
            results.append(dict(fixture=row['fixture'], image_sha256=row['image_sha256']))
    if tuple(case['fixture'] for case in results) != PAGE_CASES:
        raise RuntimeError('Missing or repeated page advice cases')
    return results


def regional_receipts(log):
    """Keep both measurements, including a viewport that missed a job below the fold."""
    rows = []
    for line in log.splitlines():
        _, marker, raw = line.partition('Regional advice {')
        if not marker:
            continue
        row = json.loads('{' + raw)
        if (row['document_match'] is not True or type(row['viewport_match']) is not bool
                or row['writes'] != 0 or row['viewport_hash'] == row['document_hash']
                or not all(re.fullmatch(r'[0-9a-f]{64}', row[key]) for key in ('viewport_hash', 'document_hash'))):
            raise RuntimeError('Invalid regional page evidence')
        rows.append({key: row[key] for key in ('fixture', 'viewport_hash', 'document_hash',
                                               'viewport_match', 'document_match', 'writes')})
    if tuple(row['fixture'] for row in rows) != REGIONAL_CASES:
        raise RuntimeError('Missing or repeated regional page cases')
    return rows


def ranking_receipts(log):
    """Keep distinct grades for whole-page status, ranked labels and native identity."""
    rows = []
    for line in log.splitlines():
        _, marker, raw = line.partition('Link advice {')
        if marker:
            row = json.loads('{' + raw)
            if (not re.fullmatch(r'[0-9a-f]{64}', row['image_sha256']) or row['writes'] != 0
                    or any(row[key] is not True for key in ('visual', 'ranked', 'unchanged', 'replaced'))):
                raise RuntimeError('Unverified employer ranking')
            rows.append({key: row[key] for key in ('fixture', 'image_sha256', 'eligible', 'writes',
                                                    'visual', 'ranked', 'unchanged', 'replaced')})
    if (tuple(row['fixture'] for row in rows) != RANKING_CASES
            or [row['eligible'] for row in rows] != [12, 3]
            or len({row['image_sha256'] for row in rows}) != len(rows)):
        raise RuntimeError('Missing or repeated employer pages')
    return rows


def native_review(engine, scenario):
    """Run a single named offline check. Only page advice uses installed Muse inference."""
    tests = {
        'career': 'career_group_replacement_retires_review_before_entry',
        'embedded': 'embedded_owner_replacement_retires_review',
        'origin': 'separate_origin_review_classifies_widgets',
        'owners': 'rendered_job_links_belong_to_the_selected_opening',
        'links': 'rendered_link_checks_use_native_form_owners',
        'regional': 'regional_page_advice_matches_the_selected_city',
        'ranking': 'native_link_ranking_checks_employers_and_reloads',
        'advice': 'native_page_advice_checks_form_listing_and_closure',
    }
    test = tests[scenario]
    embedded, origin, links = scenario == 'embedded', scenario == 'origin', scenario == 'links'
    advice = scenario in ('regional', 'advice', 'ranking')
    shell = shutil.which('pwsh') or shutil.which('powershell')
    if not shell or sys.platform != 'win32':
        raise RuntimeError('The native rehearsal requires Windows PowerShell or pwsh')
    target = (REPO / 'target').resolve(strict=True)
    if not engine.is_relative_to(target) or engine.resolve(strict=True) != engine:
        raise ValueError('Select the ordinary private browser directory under target')
    folder = Path(tempfile.mkdtemp(prefix='career-native-', dir=target))
    print('Native review evidence:', folder, flush=True)
    appdata = folder / 'appdata'
    appdata.mkdir()
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith(('WAYPOINT_', 'SJS_STRATA_', 'LLAMA_ARG_', 'GGML_'))}
    env.update(WAYPOINT_REVIEW_CONTAINED='1', WAYPOINT_CAREER_PROBE=str(folder),
               WAYPOINT_NATIVE_VISION_BROWSER=str(engine), WAYPOINT_LIVE_REVIEW_UI='1',
               WAYPOINT_PDF_PYTHON=sys.executable, APPDATA=str(appdata), CARGO_BUILD_JOBS='2',
               CARGO_NET_OFFLINE='true', CARGO_TERM_COLOR='never', PYTHONUTF8='1')
    log = folder / 'native.private.log'
    command = [shell, '-NoProfile', '-NonInteractive', '-File',
               str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
               test, '-Ignored', '-NoCapture']
    receipt = {'complete': False, 'sources': source_snapshot(REPO), 'engine': inventory(engine)}
    try:
        if advice:
            manifest = stage_page_cases(folder, engine, receipt['engine'], regional=scenario == 'regional',
                                        ranking=scenario == 'ranking')
            receipt['fixture_sha256'] = digest(manifest)
            env.update(WAYPOINT_NATIVE_PAGE_FIXTURE=str(manifest),
                       WAYPOINT_NATIVE_PAGE_FIXTURE_SHA256=receipt['fixture_sha256'],
                       SJS_STRATA_PROFILE='1', CARGO_BUILD_JOBS='1')
            if 'SJS_STRATA_INSTALL' in os.environ:
                env['SJS_STRATA_INSTALL'] = os.environ['SJS_STRATA_INSTALL']
        reserve = physical_reserve_bytes()
        budget = page_job_budget(env, available_physical_bytes(), reserve) if advice else 8 * 1024**3
        receipt.update(job_budget_bytes=budget, host_reserve_bytes=reserve,
                       shared_only='WAYPOINT_STRATA_SHARED_ONLY' in env)
        run_with_private_scratch(command, env, log, receipt, 3 * 960 if advice else 900,
                                 budget, reserve)
        if receipt['run']['exit_code']:
            raise RuntimeError('Native review probe failed. See the retained log.')
        output = log.read_text(encoding='utf-8')
        receipt['tests'] = test_denominator(output, 'rust', 1)
        if receipt['sources'] != source_snapshot(REPO) or receipt['engine'] != inventory(engine):
            raise RuntimeError('Native review probe inputs changed')
        if advice:
            if digest(manifest) != receipt['fixture_sha256']:
                raise RuntimeError('Page manifest changed during the check')
            results = {'ranking': ranking_receipts, 'regional': regional_receipts, 'advice': page_receipts}[scenario](output)
            marker = {'ranking': 'Link advice {', 'regional': 'Regional advice {', 'advice': 'Page advice {'}[scenario]
            for line in output.splitlines():
                _, found, data = line.partition(marker)
                if found:
                    verify_worker_memory(json.loads('{' + data)['inference'], budget)
            receipt.update(complete=True, cases=results)
            return
        rows = json.loads((folder / 'results.private.json').read_bytes())
        if scenario == 'owners':
            expected = [dict(phase=phase, destination=f'https://example.org/{path}' if path else None, writes=0)
                        for phase, path in (('above', 'west'), ('below', 'east'), ('adjacent', 'studio'),
                                            ('greek', 'two'), ('absent', None), ('alias', None),
                                            ('conflict', None), ('same', None),
                                            ('city-first', 'birch'), ('employer-first', 'aspen'),
                                            ('absent-company', None), ('absent-region', None),
                                            ('hidden-action', None), ('misleading-label', None),
                                            ('hidden-company', None), ('hidden-rival', None),
                                            ('hidden-city', None), ('visible', 'edit'),
                                            ('plain-company', 'north'), ('plain-city', 'south'),
                                            ('adjacent-action', None))]
            expected.extend(dict(phase=company, suggestion=f'https://example.org/{path}', writes=0)
                            for company, path in (('Birch', 'alpha'), ('Aspen', 'beta')))
            if rows != expected:
                raise RuntimeError('Incomplete job link checks')
            receipt.update(complete=True, cases=rows)
            return
        if links:
            expected = [dict(phase=phase, fields=2, relation=relation, writes=0) for phase, relation in (
                ('together', 'same_form'), ('apart', 'separate_forms'), ('unowned', 'unknown'), ('file_only', None))]
            expected.extend(dict(phase=phase, document=whole, writes=0) for phase, whole in (
                ('whole', True), ('tall', True), ('oversized', False)))
            if len({digest(folder / f"{case['phase']}.png") for case in expected[:4]}) != 1:
                raise RuntimeError('Form ownership cases differ visually')
        elif origin:
            expected = [dict(phase='external', child_verified=1, parent_untouched=True,
                             foreign_refusals=2, writes=0)]
            expected.extend(dict(phase=p, detected=p != 'info', manual=True, parent_fields=1, writes=0)
                            for p in ('native', 'info', 'widget'))
            receipt['restored_sha256'] = digest(folder / 'restored.png')
        elif embedded:
            expected = [dict(phase='unchanged', filled=1, focus_verified=True, stale_focus_refused=True),
                        dict(phase='sibling', filled=1), dict(phase='owner', refusals=2, untouched=2, navigation_refused=True),
                        dict(phase='form', refusals=2, untouched=2, navigation_refused=True),
                        dict(phase='during_scan', sidebar_preserved=True, owner_retired=True, untouched=2),
                        dict(phase='question_edit', label_refreshed=True, untouched=2),
                        dict(phase='late_listing', requested=2, verified=1, other_attempts=0, retry_refused=True),
                        dict(phase='expiry', interruptions=1, indexed=1, archive_preserved=True),
                        dict(phase='shadow', stable=True, guidance_changed=True)]
        else:
            expected = [dict(phase=p, untouched=7, refusals=2) for p in ('pending', 'selected')]
            expected.append(dict(phase='stable', untouched=5, filled=2))
            expected.append(dict(phase='return', rescans=2, rejected_batches=2, verified=2))
            expected.append(dict(phase='instructions', rescans=2, rejected_batches=2, progress_retained=True, other_context_changes=2))
            expected.append(dict(phase='wizard', rescans=2, rejected_batches=2, preserved_edits=1, archived_batches=1))
            expected.append(dict(phase='destinations', late_change_refused=True, conflict_excluded=True))
        if rows != expected:
            raise RuntimeError('Missing native replacement checks')
        for row in rows if origin or links else rows[:4 if embedded else 2]:
            if origin or links:
                row['image_sha256'] = digest(folder / f"{row['phase']}.png")
                continue
            before, after = [digest(folder / f"{row['phase']}-{state}.png") for state in ('before', 'after')]
            if before != after:
                raise RuntimeError('Remount changed the page image')
            row['image_sha256'] = before
        receipt.update(complete=True, cases=rows)
    finally:
        (folder / 'receipt.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


def stage_restart(folder, environment, observation):
    """Leave a child-interrupted, private workspace for two application launches."""
    target = (REPO / 'target').resolve(strict=True)
    workspace = Path(tempfile.mkdtemp(prefix='visual-exit-', dir=target))
    shell = shutil.which('pwsh') or shutil.which('powershell')
    if not shell:
        raise RuntimeError('Missing Windows PowerShell or pwsh')
    evidence = {'workspace': workspace.name}
    env = dict(environment, WAYPOINT_RESTART_FIXTURE=str(workspace), CARGO_INCREMENTAL='0',
               CARGO_BUILD_JOBS='2', CARGO_NET_OFFLINE='true', CARGO_TERM_COLOR='never')
    if observation:
        source = observation.resolve(strict=True)
        if not source.relative_to(target).parts[0].startswith('rendered-form-vision-native-'):
            raise ValueError('Expected a private fictional contact observation')
        evidence['observation_sha256'] = digest(source)
        env.update(WAYPOINT_VISUAL_RECOVERY_INPUT=str(source),
                   WAYPOINT_VISUAL_RECOVERY_SHA256=evidence['observation_sha256'])
    command = [shell, '-NoProfile', '-NonInteractive', '-File',
               str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test',
               '-TestFilter', 'stage_visual_restart', '-Ignored', '-NoCapture']
    log = folder / 'stage.private.log'
    run_with_private_scratch(command, env, log, evidence, 900, 8 * 1024**3, physical_reserve_bytes())
    if evidence['run']['exit_code'] or not (workspace / 'jobs.encrypted.sqlite3').is_file():
        raise RuntimeError('Restart fixture did not leave an encrypted workspace')
    evidence['tests'] = test_denominator(log.read_text(encoding='utf-8'), 'rust', 1)
    environment['WAYPOINT_RESTART_FIXTURE'] = str(workspace)
    return evidence


def main():
    """Bind the engine and build, own the process tree and retain each outcome under target."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--browser-bundle', type=Path, required=True)
    scenario = parser.add_mutually_exclusive_group()
    scenario.add_argument('--rescan-run', type=Path, help='Replay the verified --cancel-rescan run directory')
    scenario.add_argument('--review-list', action='store_true', help='Save and reopen a fictional review list across two isolated contexts')
    scenario.add_argument('--contact-scope', action='store_true', help='Check field caption geometry without a model')
    scenario.add_argument('--comparison-order', action='store_true', help='Exercise comparison ordering offline')
    scenario.add_argument('--form-panel', type=Path, help='Preflight the frozen fictional form panel offline')
    scenario.add_argument('--saved-handoff', action='store_true', help='Render saved frame stops and final review offline')
    scenario.add_argument('--career-redraw', action='store_true', help='Replace repeated editors during pending history review')
    scenario.add_argument('--native-regional-pages', dest='native', action='store_const', const='regional',
                          help='Compare Muse viewport and full document readings for same-title jobs')
    scenario.add_argument('--native-page-advice', dest='native', action='store_const', const='advice',
                          help='Check Muse on fictional pages in an isolated offline browser')
    scenario.add_argument('--native-link-owners', dest='native', action='store_const', const='owners', help='Check repeated application links offline')
    scenario.add_argument('--native-link-ranking', dest='native', action='store_const', const='ranking',
                          help='Check Muse on two isolated multi-employer pages and reject stale suggestions')
    scenario.add_argument('--native-link-checks', dest='native', action='store_const', const='links', help='Compare native form owners on identical pages')
    scenario.add_argument('--native-origin-review', dest='native', action='store_const', const='origin', help='Check separate-origin frame classification offline')
    scenario.add_argument('--native-embedded-review', dest='native', action='store_const', const='embedded', help='Verify inline frame replacement and shadow-root guidance offline')
    scenario.add_argument('--native-career-redraw', dest='native', action='store_const', const='career', help='Remount an employment row in an isolated native replay')
    scenario.add_argument('--restart', action='store_true', help='Reopen interrupted visual review in a retained tab')
    parser.add_argument('--observation', type=Path, help='Use a saved fictional visual result with --restart')
    parser.add_argument('--executable', type=Path, default=REPO / 'target/debug/waypoint_web.exe')
    parser.add_argument('--playwright', type=Path, default=REPO / 'target/layout-qa/node_modules/playwright-core')
    args = parser.parse_args()
    if args.observation and not args.restart:
        parser.error('--observation requires --restart')
    if args.native:
        return native_review(args.browser_bundle.absolute(), args.native)
    node = shutil.which('node')
    if not node or sys.platform != 'win32':
        parser.error('Requires Windows and Node.js')
    engine = args.browser_bundle.absolute()
    standalone = args.contact_scope or args.career_redraw or args.saved_handoff or args.form_panel or args.comparison_order
    executable = args.executable.resolve(strict=not standalone)
    playwright = args.playwright.resolve(strict=True)
    script = REPO / 'apps/web_app/scripts/qualify-review.cjs'
    worker = REPO / 'crates/waypoint_browser/src/rehearsal_worker.py'
    inputs = [Path(__file__), script, script.with_name('isolated-playwright.cjs'), worker, playwright / 'package.json']
    if args.form_panel:
        panel = args.form_panel.resolve(strict=True)
        if panel.parent != (REPO / 'target').resolve(strict=True) or not panel.name.startswith('form-development-panel-'):
            parser.error('Select a frozen development panel directly under target')
        corpus = panel / 'corpus.private.json'
        inputs.extend([REPO / 'tools/qualify_form_development_panel.cjs', corpus])
    elif args.comparison_order:
        inputs.append(script.with_name('qualify-comparison-order.cjs'))
        inputs.extend(REPO / 'apps/web_app/web' / name for name in
                      ('index.html', 'layout.js', 'app.js', 'style.css', 'workspace-theme.css'))
    elif args.career_redraw or args.saved_handoff:
        inputs.append(script.with_name('qualify-saved-handoff.cjs' if args.saved_handoff else 'qualify-career-redraw.cjs'))
        inputs.extend(REPO / 'apps/web_app/web' / name for name in
                      ('app.js', 'source-copy.js' if args.saved_handoff else 'history-mapping.js',
                       'style.css', 'workspace-theme.css'))
    elif args.contact_scope:
        inputs.extend([script.with_name('qualify-contact-scope.cjs'),
                       worker.with_name('field_label_context.js')])
        inputs.extend(REPO / f'apps/web_app/tests/fictional-form-vision/contact-{kind}.html'
                      for kind in ('sections', 'regions'))
    else:
        inputs.append(executable)
    sources = [digest(file) for file in inputs]
    folder = Path(tempfile.mkdtemp(prefix='review-ui-', dir=REPO / 'target'))
    print('Review evidence:', folder, flush=True)
    content = folder / 'content'
    content.mkdir()
    entry = content / 'index.html'
    entry.write_text('<!doctype html><title>Isolated workspace check</title>', encoding='utf-8')
    config = dict(schema=1, engine_root=str(engine), engine_files=inventory(engine),
                  content_root=str(content), content_files={entry.name: digest(entry)},
                  entry=entry.name, seconds=100)
    (folder / 'browser.private.json').write_text(json.dumps(config), encoding='utf-8')
    receipt = {'complete': False, 'inputs': dict(zip(map(str, inputs), sources)),
               'configuration': digest(folder / 'browser.private.json')}
    try:
        if args.rescan_run:
            replies, receipt['native_result_sha256'] = recorded_rescan(
                args.rescan_run, config['engine_files']['chrome-headless-shell.exe'])
            (folder / 'replay.private.json').write_text(json.dumps(replies), encoding='utf-8')
        environment = {k: v for k, v in os.environ.items()
                       if not k.upper().startswith(('WAYPOINT_', 'SJS_STRATA_', 'LLAMA_ARG_', 'GGML_'))}
        environment['WAYPOINT_REVIEW_CONTAINED'] = '1'
        if args.restart:
            receipt['stage'] = stage_restart(folder, environment, args.observation)
        command = [node, str(script), str(folder), str(executable), str(playwright), sys.executable, str(worker)]
        if args.form_panel:
            command.extend(['--form-panel', str(panel)])
        elif args.restart:
            command.append('--restart')
        elif args.review_list:
            command.append('--review-list')
        elif args.contact_scope:
            command.append('--contact-scope')
        elif args.comparison_order:
            command.append('--comparison-order')
        elif args.career_redraw:
            command.append('--career-redraw')
        elif args.saved_handoff:
            command.append('--saved-handoff')
        receipt['run'] = run(command, environment, folder / 'native.private.log', 140)
        if receipt['run']['exit_code'] or [digest(file) for file in inputs] != sources:
            raise RuntimeError('Review UI check failed or inputs changed')
        result = json.loads((folder / 'results.private.json').read_bytes())
        if (result['closed']['cleanup_complete'] is not True or result['errors']
                or result['ready']['capabilities'] != 0 or result['ready']['appcontainer'] is not True
                or result['ready']['network_isolation']['loopback_exempt'] is not False):
            raise RuntimeError('Missing isolation or cleanup evidence')
        if args.form_panel:
            panel_result = folder / 'browser-preflight.private.json'
            preflight = json.loads(panel_result.read_bytes())
            expected = json.loads(corpus.read_bytes())['cases']
            if (result['exits'] != [0] or not expected or preflight['corpus_sha256'] != digest(corpus)
                    or preflight['cases'] != result['cases']
                    or [case['case'] for case in result['cases']] != [case['id'] for case in expected]
                    or any(case.get('passed') is not True for case in result['cases'])):
                raise RuntimeError('Incomplete fictional panel preflight')
            receipt['screenshots'] = {}
            for case in result['cases']:
                image = folder / (case['case'] + '.png')
                if digest(image) != case['terminal_sha256']:
                    raise RuntimeError('Changed panel screenshot')
                receipt['screenshots'][image.name] = case['terminal_sha256']
            receipt['preflight_sha256'] = digest(panel_result)
        elif args.review_list:
            if (result['exits'] != [0, 0] or [case['width'] for case in result['cases']] != [1440, 390]
                    or any(case['settled'] is not True or case['detailsMatched'] is not True or case['batchReceipt'] is not True
                           for case in result['cases'])
                    or not {'index.html', 'app.js', 'review-list.js', 'preparation.js', 'workspace-theme.css'} <= result['assets'].keys()
                    or not {'POST /api/jobs/review-list', 'POST /api/jobs/review-list/save', 'POST /api/preparation/start', 'POST /api/preparation/status'} <= set(result['routes'])):
                raise RuntimeError('Incomplete saved review list evidence')
            receipt['screenshots'] = {name: digest(folder / name) for name in ('1440-list.png', '390-list.png', '1440-drafts.png', '390-drafts.png')}
        elif args.comparison_order:
            widths = [1440, 1120, 920, 851, 768, 390, 320, 246]
            if (result['exits'] != [0] or result['routes'] or result['cases'] != widths):
                raise RuntimeError('Incomplete offline comparison evidence')
            receipt['screenshots'] = {name: digest(folder / name) for name in
                                      ('1440-order.png', '320-order.png', '1440-links.png', '320-links.png')}
        elif args.restart:
            if (result['exits'] != [0, 0, 0] or len(result['cases']) != 1
                    or result['cases'][0].get('reopened') is not True
                    or result['cases'][0].get('polls') != 1 or result['cases'][0].get('lost') is not True
                    or not {'index.html', 'app.js', 'workspace-theme.css'} <= result['assets'].keys()):
                raise RuntimeError('Missing workspace restart evidence')
            receipt['screenshots'] = {name: digest(folder / name) for name in
                                      ('1440-recovered.png', '1440-reopened.png', '1440-retired.png')}
        elif args.saved_handoff:
            expected = [{'width': width, 'scenario': name, 'selected': view}
                        for width in (1440, 390) for name, view in
                        [('required', 2), ('legacy', 2), ('final', 3), ('incomplete', 3),
                         ('entry-image', 2), ('documents', 2), ('empty', 1),
                         ('image-check', 2), ('changed-entry', 2), ('conditional-change', 2),
                         ('image-rtl', 2), ('image-grouped', 2),
                         ('account-wall', 2)]]
            if result['exits'] != [0] or result['cases'] != expected:
                raise RuntimeError('Missing saved handoff evidence')
            receipt['screenshots'] = {p.name: digest(p) for case in expected
                                      for p in (folder / f"{case['width']}-{case['scenario']}.png",)}
        elif args.career_redraw:
            expected = [{'width': width, 'phase': phase, 'values': ['', 'Manual edit'],
                         'retired': True, 'referenceOnly': True}
                        for width in (1440, 390) for phase in ('pending', 'selected')]
            if result['exits'] != [0] or result['cases'] != expected:
                raise RuntimeError('Incomplete repeated career editor evidence')
            receipt['screenshots'] = {p.name: digest(p) for width in (1440, 390)
                                      for p in (folder / f'{width}-choices.png', folder / f'{width}-retired.png',
                                                folder / f'{width}-notes.png')}
        elif args.contact_scope:
            ids = ['contact-sections', 'contact-regions']
            if (result['exits'] != [0] or [case['id'] for case in result['cases']] != ids
                    or result['invalid'] != dict(hidden=False, ambiguous=False, missing=False)
                    or any(len(case['rows']) != 4 or any(row[name] is not True
                           for row in case['rows'] for name in ('caption', 'label', 'control', 'stable'))
                           for case in result['cases'])):
                raise RuntimeError('Incomplete contact scope evidence')
            receipt['screenshots'] = {name: digest(folder / f'{name}.png') for name in ids}
        elif (result['exits'] != [0, 0]
                or not {'index.html', 'app.js', 'workspace-theme.css'} <= result['assets'].keys()
                or [case['width'] for case in result['cases']] != [1440, 390]
                or any(case['settled'] is not True or case['restoredDisabled'] is not True
                       or case['editorsFit'] is not True or case['selectionScoped'] is not True
                       or case['exposed'] is not True or case['stops'] != 2 or case['polls'] < 2
                       for case in result['cases'])):
            raise RuntimeError('Incomplete review UI evidence')
        else:
            receipt['screenshots'] = {
                p.name: digest(p) for width in (1440, 390) for view in ('initial', 'restored', 'settled', 'editors')
                for p in (folder / f'{width}-{view}.png',)}
        receipt['result_sha256'] = digest(folder / 'results.private.json')
        receipt['complete'] = True
    finally:
        (folder / 'receipt.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
