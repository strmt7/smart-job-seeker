"""Qualify native model Settings in a private, compiled Windows workspace."""

import argparse
import errno
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import stat
import subprocess
import sys
import tempfile

from owned_process import physical_reserve_bytes
from qualify_rehearsal import AdmissionRefused, QualificationInterrupted, run

REPO = Path(__file__).resolve().parents[1]
CATALOGUE = REPO / 'apps/web_app/native-model.json'
GIB = 1024 ** 3


def digest(path):
    """Fingerprint the exact local reviewed model or runtime file.

    Args:
        path: Existing file path.

    Returns:
        SHA-256 hex digest.
    """
    with path.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


class StagedInputs:
    """Track only newly staged inputs, never the workspace or its evidence."""

    def __init__(self, root):
        self.root = root.resolve(strict=True)
        self.files = {}
        self.drained = True

    def _identity(self, path):
        if not path.is_relative_to(self.root) or path.resolve(strict=True) != path:
            raise ValueError('Staged input escaped its private directory')
        info = path.lstat()
        if not stat.S_ISREG(info.st_mode) or not info.st_ino:
            raise ValueError('Staged input is not an ordinary identifiable file')
        return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns

    def track(self, path):
        """Register a freshly created copy or link after its last write."""
        self.files[path] = self._identity(path)

    def supervise(self, runner, *args, **kwargs):
        """Only release inputs after the existing supervisor confirms tree exit."""
        if not self.drained:
            raise RuntimeError('Previous worker exit was not confirmed')
        self.drained = False
        try:
            result = runner(*args, **kwargs)
        except AdmissionRefused:
            self.drained = True
            raise
        except QualificationInterrupted as error:
            self.drained = (error.result or {}).get('interruption', {}).get('owned_tree_drained') is True
            raise
        self.drained = True
        return result

    def finish(self):
        """Unlink unchanged staged files and report retained inputs without hiding run failures."""
        report = {'tracked': len(self.files), 'removed': 0, 'retained': 0,
                  'state': 'removed' if self.drained else 'retained_unconfirmed'}
        if not self.drained:
            report['retained'] = len(self.files)
            return report
        for path, expected in self.files.items():
            try:
                if self._identity(path) != expected:
                    raise ValueError('Staged file changed')
                path.unlink()
                report['removed'] += 1
            except FileNotFoundError:
                report['already_absent'] = report.get('already_absent', 0) + 1
            except (OSError, RuntimeError, ValueError):
                report['retained'] += 1
                report['state'] = 'retained_changed_or_busy'
        return report


def stage_reviewed_model(folder, model_directory, staged=None):
    """Stage the explicitly selected reviewed local model pair for settings qualification.

    Args:
        folder: Private qualification root.
        model_directory: Selected local model source.
        staged: Optional owner for post-run model link or copy cleanup.

    Returns:
        None; prepares the reviewed private model inputs.
    """
    catalogue = json.loads(CATALOGUE.read_bytes())
    if json.loads((model_directory / 'catalogue.json').read_bytes()) != catalogue:
        raise ValueError('Select an installed model pair from the reviewed native catalogue')
    cache = folder / 'appdata/smart-job-seeker-control/native-models' / catalogue['revision']
    cache.mkdir(parents=True)
    try:
        for artifact in [catalogue['weights'], catalogue['projector']]:
            source = model_directory / artifact['name']
            if (source.is_symlink() or source.is_junction() or not source.is_file()
                    or source.stat().st_size != artifact['size']):
                raise ValueError('The model file does not match the reviewed catalogue')
            destination = cache / artifact['name']
            try:
                # The native runtime locks and verifies each file before model load.
                os.link(source, destination)
            except OSError as error:
                if error.errno != errno.EXDEV and getattr(error, 'winerror', None) != 17:
                    raise
                if shutil.disk_usage(cache).free < artifact['size']:
                    raise ValueError('Insufficient disk space for the cross-volume model copy') from error
                shutil.copyfile(source, destination)
                if digest(destination) != artifact['sha256']:
                    raise ValueError('The copied model file differs from the reviewed catalogue')
            if staged is not None:
                staged.track(destination)
        shutil.copyfile(CATALOGUE, cache / 'catalogue.json')
    except BaseException:
        # mkdir above reserved a new private revision. A failed stage can be retried.
        shutil.rmtree(cache)
        raise


def prepare(folder, package, build, model_directory, staged=None):
    """Prepare the owned compiled application and reviewed local runtime inputs.

    Args:
        folder: Private qualification root.
        package: Selected package input.
        build: Selected compiled build input.
        model_directory: Reviewed local model source.
        staged: Optional owner for the temporary executable, runtime and model inputs.

    Returns:
        Bound runtime paths and compiled app identity evidence.
    """
    manifest = json.loads((package / 'package-manifest.json').read_text('utf-8-sig'))
    build_receipt = json.loads((build / 'waypoint-build.json').read_text('utf-8-sig'))
    executable = build / 'waypoint_web.exe'
    library = build_receipt['openssl_dll']
    if (Path(library).name != library or build_receipt['sqlcipher'] is not True
            or digest(executable) != build_receipt['executable_sha256']
            or digest(build / library) != build_receipt['openssl_sha256']):
        raise ValueError('The compiled app or OpenSSL library differs from its build receipt')
    app = folder / 'SmartJobseeker.exe'
    shutil.copyfile(executable, app)
    if staged is not None:
        staged.track(app)
    shutil.copyfile(build / library, folder / library)
    if staged is not None:
        staged.track(folder / library)

    browser_file = 'dependencies/chromium/chrome-headless-shell.exe'
    browser = package / browser_file
    if digest(browser) != manifest['chromium_files'][browser_file]:
        raise ValueError('The headless browser differs from its package inventory')
    python_file = 'dependencies/python/python.exe'
    python = package / python_file
    if digest(python) != manifest['python_files'][python_file]:
        raise ValueError('The Python runtime differs from its package inventory')
    runtime = 'dependencies/llama-cpp/'
    inventory = manifest['llama_cpp_files']
    if runtime + 'llama-server.exe' not in inventory:
        raise ValueError('The native runtime is missing from the package inventory')
    (folder / runtime).mkdir(parents=True)
    for name, sha256 in inventory.items():
        if not name.startswith(runtime) or Path(name).parent.as_posix() != runtime.rstrip('/'):
            raise ValueError('Unexpected native runtime inventory path')
        shutil.copyfile(package / name, folder / name)
        if staged is not None:
            staged.track(folder / name)
        if digest(folder / name) != sha256:
            raise ValueError('The copied native runtime differs from its package inventory')

    if model_directory:
        stage_reviewed_model(folder, model_directory, staged)
    return {'browser': str(browser), 'python': str(python), 'app_sha256': digest(app),
            'gpu_check': bool(model_directory)}


def check_settings(folder):
    """Run the scoped model preference and current-settings qualification.

    Args:
        folder: Private qualification root.

    Returns:
        None; records qualification observations.
    """
    from playwright.sync_api import expect, sync_playwright

    fixture = json.loads((folder / 'fixture.private.json').read_bytes())
    env = {key: value for key, value in os.environ.items()
           if not key.startswith('WAYPOINT_')}
    for key, name in {'APPDATA': 'appdata', 'LOCALAPPDATA': 'localappdata',
                      'USERPROFILE': 'profile', 'TEMP': 'temp', 'TMP': 'temp'}.items():
        location = folder / name
        location.mkdir(exist_ok=True)
        env[key] = str(location)
    env.update(WAYPOINT_WORKSPACE_DIR=str(folder / 'workspace'), WAYPOINT_PDF_PYTHON=fixture['python'])
    report = {'complete': False, 'gpu_check': fixture['gpu_check'], 'widths': [], 'errors': []}
    app = folder / 'SmartJobseeker.exe'
    with (folder / 'app-stderr.private.log').open('xb') as stderr:
        child = subprocess.Popen(
            [str(app), '--headless'], env=env, cwd=folder, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, stderr=stderr, creationflags=subprocess.CREATE_NO_WINDOW,
        )
        port = None
        try:
            opening, ready = child.stdout.readline(512), child.stdout.readline(512)
            match = re.fullmatch(rb'Smart Jobseeker: (http://127\.0\.0\.1:(\d+)/#([a-f0-9]{64}))\r?\n', ready)
            if not opening.startswith(b'Smart Jobseeker opening: ') or not match:
                raise RuntimeError('The isolated workspace did not start')
            address, port, token = (item.decode('ascii') for item in match.groups())
            origin = f'http://127.0.0.1:{port}'
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(
                    executable_path=fixture['browser'], headless=True,
                    args=['--disable-gpu', '--enable-automation'],
                )
                try:
                    command = browser.new_browser_cdp_session().send('Browser.getBrowserCommandLine')
                    assert '--remote-debugging-pipe' in command['arguments']
                    assert not any(arg.startswith('--remote-debugging-port') for arg in command['arguments'])
                    context = browser.new_context(viewport={'width': 1360, 'height': 950}, locale='en-US')
                    context.route('**/*', lambda route:
                                  route.continue_() if route.request.url.startswith(origin + '/') else route.abort())
                    page = context.new_page()
                    page.on('pageerror', lambda error: report['errors'].append(type(error).__name__))
                    page.goto(address, wait_until='domcontentloaded')
                    headers = {'X-Workspace-Token': token}
                    for route in ('model-inventory', 'model-comparison/status', 'model-preferences', 'model-start/active'):
                        response = context.request.get(f'{origin}/api/{route}', headers=headers)
                        assert response.status == 400 and response.json() == {'error': 'unknown endpoint'}
                    page.locator('nav[aria-label="Workspace sections"] a[href="#settings-section"]').click()
                    if page.locator('#local-tools').get_attribute('open') is None:
                        page.locator('#local-tools > summary').click()
                    status = page.locator('#native-runtime-info')
                    expect(status).to_contain_text('65,536 tokens requested')
                    assert page.locator('[data-runtime-start]').count() == 1
                    install_choice = page.locator('#model-install-choice')
                    assert install_choice.locator('option').evaluate_all(
                        '(options) => options.map(option => option.value)') == ['native-qwen', 'native-qwen-import']
                    local_files = page.locator('#model-install-source')
                    expect(local_files).to_be_hidden()
                    install_choice.select_option('native-qwen-import')
                    expect(local_files).to_be_visible()
                    if not fixture['gpu_check']:
                        install = page.locator('#model-install')
                        info = page.locator('#model-install-info')
                        install.click()
                        expect(info).to_contain_text('Enter paths for the weights and vision projector')
                        for role in ('weights', 'projector'):
                            path = folder / f'fictional {role}.gguf'
                            path.write_bytes(b'GGUF fixture')
                            page.locator(f'#model-install-{role}').fill(str(path))
                        install.click()
                        expect(info).to_contain_text('differs from its reviewed size', timeout=20_000)
                        for role in ('weights', 'projector'):
                            assert (folder / f'fictional {role}.gguf').read_bytes() == b'GGUF fixture'
                            page.locator(f'#model-install-{role}').clear()
                        report['explicit_import_rejected_unreviewed_files'] = True
                    if fixture['gpu_check']:
                        page.locator('#runtime-start').click()
                        message = page.locator('#runtime-start-info')
                        expect(message).to_contain_text('The model passed both checks', timeout=220_000)
                        value = context.request.get(f'{origin}/api/model-status', headers=headers).json()
                        result = value['last_check']['result']
                        catalogue = json.loads(CATALOGUE.read_bytes())
                        assert result['engine'] == 'llama.cpp' and result['context_tokens'] == 65_536
                        assert result['reasoning_effort'] == 'xhigh' and result['stopped']
                        assert result['vision_verified'] and result['verified_completions'] >= 2
                        assert result['weights_sha256'] == catalogue['weights']['sha256']
                        assert result['projector_sha256'] == catalogue['projector']['sha256']
                        report['native_check'] = result
                        expect(status).to_contain_text('Text and vision verified')
                    for width in (1360, 320):
                        page.set_viewport_size({'width': width, 'height': 950})
                        status.scroll_into_view_if_needed()
                        assert status.evaluate('e => e.scrollWidth <= e.clientWidth + 1')
                        assert page.evaluate('document.documentElement.scrollWidth <= innerWidth + 1')
                        status.screenshot(path=folder / f'settings-{width}.private.png', animations='disabled')
                        assert local_files.evaluate('e => e.scrollWidth <= e.clientWidth + 1')
                        local_files.screenshot(path=folder / f'import-{width}.private.png', animations='disabled')
                        report['widths'].append(width)
                    assert report['errors'] == []
                    context.close()
                finally:
                    browser.close()
        finally:
            if child.stdin is not None:
                child.stdin.close()
            report['app_exit_code'] = child.wait(timeout=30)
            with socket.socket() as probe:
                probe.settimeout(1)
                report['workspace_listener_closed'] = port is not None and probe.connect_ex(('127.0.0.1', int(port))) != 0
            (folder / 'settings.private.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
    assert report['app_exit_code'] == 0 and report['workspace_listener_closed']
    report['complete'] = True
    (folder / 'settings.private.json').write_text(json.dumps(report, indent=2), encoding='utf-8')


def main():
    """Run the explicitly selected model preference qualification.

    Returns:
        None; retains exact observed settings evidence.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--package', type=Path, help='Extracted Windows bundle app directory')
    parser.add_argument('--build', type=Path, default=REPO / 'target/debug')
    parser.add_argument('--model-directory', type=Path, help='Reuse a reviewed native model pair for a GPU check')
    parser.add_argument('--worker', type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('This qualification requires Windows')
    if args.worker:
        folder = args.worker.resolve(strict=True)
        if (os.environ.get('SJS_SETTINGS_QUALIFICATION') != '1'
                or folder.parent != (REPO / 'target').resolve() or not folder.name.startswith('native-cutover-')):
            parser.error('Run the qualification through its process supervisor')
        check_settings(folder)
        return
    if not args.package:
        parser.error('--package is required')
    folder = Path(tempfile.mkdtemp(prefix='native-cutover-', dir=REPO / 'target'))
    print(f'Native Settings evidence: {folder}', flush=True)
    staged = StagedInputs(folder)
    config = {**os.environ, 'SJS_SETTINGS_QUALIFICATION': '1'}
    result = None
    try:
        fixture = prepare(folder, args.package.resolve(strict=True), args.build.resolve(strict=True),
                          args.model_directory.resolve(strict=True) if args.model_directory else None, staged)
        (folder / 'fixture.private.json').write_text(json.dumps(fixture), encoding='utf-8')
        result = staged.supervise(run, [sys.executable, '-B', __file__, '--worker', str(folder)], config,
                     folder / 'worker.private.log', 280 if fixture['gpu_check'] else 75,
                     (22 if fixture['gpu_check'] else 4) * GIB, host_reserve_bytes=physical_reserve_bytes())
        if fixture['app_sha256'] != digest(folder / 'SmartJobseeker.exe'):
            raise RuntimeError('Staged application changed during qualification')
    except QualificationInterrupted as error:
        result = error.result
        raise
    finally:
        owner = {**(result or {}), 'staging': staged.finish()}
        (folder / 'owner.private.json').write_text(json.dumps(owner, indent=2), encoding='utf-8')
    if result['exit_code'] != 0:
        raise SystemExit('Native Settings qualification failed. Inspect the private receipts.')
    if owner['staging']['retained']:
        raise RuntimeError('Private inputs retained. Inspect the Settings owner receipt.')
    assert json.loads((folder / 'settings.private.json').read_bytes())['complete']


if __name__ == '__main__':
    main()
