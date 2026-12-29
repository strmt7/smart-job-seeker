"""Run headless layout checks inside an owned, memory-bounded Windows process tree."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tempfile

from qualify_rehearsal import digest, run
from owned_process import available_physical_bytes

REPO = Path(__file__).resolve().parents[1]


def check_native_result(flow, result, *, source_assets=False, executable_sha256=None, quick=False):
    """Verify the observed UI layout result matches its exact compiled or source-asset qualification.

    Args:
        flow: Expected layout qualification scope.
        result: Observed layout result.
        source_assets: Whether source assets rather than compiled assets were admitted.
        executable_sha256: Optional bound compiled executable digest.
        quick: Whether the primary viewport matrix was intentionally omitted.

    Returns:
        None when the expected scope and result match.
    """
    if flow not in ('layout', 'viewport', 'visual-followups'):
        raise ValueError('Unknown layout qualification flow')
    if not isinstance(result, dict):
        raise RuntimeError('Invalid native qualification report')
    cleanup, cases = result.get('cleanup'), result.get('cases')
    if (not isinstance(cleanup, dict) or cleanup.get('errors') != []
            or cleanup.get('appExited') is not True or not isinstance(cases, list) or not cases):
        raise RuntimeError('Native qualification lacks rendered cases or confirmed cleanup')
    if flow == 'visual-followups':
        if (result.get('complete') is not True or result.get('error') or result.get('errors') != []
                or cleanup.get('contextClosed') is not True or cleanup.get('browserDisconnected') is not True):
            raise RuntimeError('Visual follow-up qualification or cleanup failed')
    else:
        if flow == 'layout' and result.get('browserZoom') is not True:
            raise RuntimeError('Browser zoom qualification requires an explicit zoom result')
        if flow == 'viewport' and result.get('browserZoom') is not False:
            raise RuntimeError('Expected an explicit viewport-only result')
        build = result.get('build')
        if not isinstance(build, dict) or build.get('compiledAssets') is not (not source_assets):
            raise RuntimeError('The rendered assets do not match the requested qualification scope')
        actual = build.get('executableSha256')
        if (not isinstance(actual, str) or not re.fullmatch(r'[a-f0-9]{64}', actual)
                or (executable_sha256 is not None and actual != executable_sha256)):
            raise RuntimeError('The rendered result does not identify the expected executable')
        if (result.get('completed') is not True or result.get('error')
                or result.get('failures') != [] or result.get('scriptErrors') != []):
            raise RuntimeError('Layout qualification did not pass')
        checks = result.get('accessibilityChecks')
        expected = set() if quick else {
            f'{size}@1:{view}'
            for size in ('320x568', '1280x960')
            for view in ('job', 'profile', 'documents', 'settings', 'applications')
        }
        if (not isinstance(checks, list) or len(checks) != len(expected)
                or any(not isinstance(item, dict) or not isinstance(item.get('label'), str)
                       or type(item.get('controls')) is not int or item['controls'] <= 0
                       or item.get('unnamed') != [] for item in checks)
                or {item['label'] for item in checks} != expected):
            raise RuntimeError('Layout qualification lacks the expected accessible-name observations')


def main():
    """Run local compiled UI layout and browser zoom qualification.

    Returns:
        None; retains the observed layout matrix.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    parser.add_argument('--flow', choices=['layout', 'viewport', 'visual-followups'], default='layout')
    parser.add_argument('--source-assets', action='store_true')
    parser.add_argument('--browser', type=Path)
    parser.add_argument('--executable', type=Path)
    parser.add_argument('--node', type=Path, help='Use this development Node executable instead of searching PATH')
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('Windows is required for owned layout qualification')
    node = args.node.resolve() if args.node else shutil.which('node')
    if not node or not Path(node).is_file():
        parser.error('Select a development Node executable with --node or add it to PATH')
    if args.quick and args.flow == 'visual-followups':
        parser.error('--quick is available only for layout qualification')
    uses_layout_script = args.flow != 'visual-followups'
    script = REPO / 'apps/web_app/scripts' / ('qualify-layout.cjs' if uses_layout_script else 'qualify-visual-followups.cjs')
    command = [str(node), str(script)]
    if args.flow == 'viewport':
        command.append('--geometry-only')
    for flag in ['quick', 'source_assets']:
        if getattr(args, flag):
            command.append('--' + flag.replace('_', '-'))
    expected_executable = None
    for key in ['browser', 'executable']:
        selected = getattr(args, key)
        if selected:
            selected = selected.resolve(strict=True)
            if not selected.is_file():
                parser.error('Select an executable file')
            command.extend(['--' + key, str(selected)])
            if key == 'executable' and uses_layout_script:
                expected_executable = digest(selected)
    folder = Path(tempfile.mkdtemp(prefix='layout-check-run-', dir=REPO / 'target'))
    sources = [REPO / name for name in ['tools/qualify_layout.py', 'tools/qualify_rehearsal.py',
        'tools/owned_process.py', 'apps/web_app/web/app.js', 'apps/web_app/web/workspace-navigation.js',
        'apps/web_app/web/index.html', 'apps/web_app/web/layout.js', 'apps/web_app/web/review-list.js', 'apps/web_app/web/preparation.js', 'apps/web_app/web/style.css',
        'apps/web_app/web/workspace-theme.css']]
    sources.append(script)
    hashes = lambda: {p.relative_to(REPO).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in sources}
    receipt = {'complete': False, 'started_at': datetime.now(timezone.utc).isoformat(),
               'sources': hashes(), 'flow':args.flow, 'source_assets':args.source_assets, 'quick':args.quick,
               'available_ram_before': available_physical_bytes()}
    try:
        env = os.environ.copy()
        env['WAYPOINT_LAYOUT_CONTAINED'] = '1'
        log = folder / 'native.private.log'
        receipt['run'] = run(command, env, log, 600)
        prefix = 'Layout evidence' if uses_layout_script else 'Visual follow-up evidence'
        matches = re.findall(r'^' + prefix + r': (.+)$', log.read_text(encoding='utf-8'), re.MULTILINE)
        if len(matches) != 1:
            raise RuntimeError('Missing layout evidence; inspect the private log')
        native = Path(matches[0].strip()).resolve(strict=True)
        if not native.is_relative_to((REPO / 'target').resolve(strict=True)):
            raise RuntimeError('Layout evidence escaped the private target folder')
        receipt['native'] = str(native)
        result_path = native / ('results.json' if uses_layout_script else 'result.private.json')
        raw_result = result_path.read_bytes()
        result = json.loads(raw_result)
        receipt['result_sha256'] = hashlib.sha256(raw_result).hexdigest()
        if receipt['run']['exit_code']:
            raise RuntimeError('Native qualification process failed; inspect retained evidence')
        check_native_result(args.flow, result, source_assets=args.source_assets,
                            executable_sha256=expected_executable, quick=args.quick)
        receipt['cases'] = len(result['cases'])
        if hashes() != receipt['sources']:
            raise RuntimeError('Layout controller source changed during qualification')
        receipt['complete'] = True
        summary = {key: receipt[key] for key in ('flow', 'cases', 'source_assets', 'quick', 'result_sha256')}
        if uses_layout_script:
            summary['browser_zoom'] = result['browserZoom']
            summary['executable_sha256'] = result['build']['executableSha256']
            summary['accessibility_checks'] = len(result['accessibilityChecks'])
            summary['accessible_controls_observed'] = sum(item['controls'] for item in result['accessibilityChecks'])
            receipt.update(summary)
        print(json.dumps(summary))
    except Exception as error:
        receipt['error'] = str(error)
        raise
    finally:
        receipt['ended_at'] = datetime.now(timezone.utc).isoformat()
        receipt['available_ram_after'] = available_physical_bytes()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')
        print('Layout qualification:', folder)


if __name__ == '__main__':
    main()
