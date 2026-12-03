"""Exercise optional converter bundling with fictional, small local files."""
import hashlib
import importlib.util
import io
import json
import os
import sys
from pathlib import Path
from runpy import run_path
import tempfile
import types
import zipfile
from unittest.mock import Mock, patch

script = Path(__file__).with_name('package-windows.py')
spec = importlib.util.spec_from_file_location('waypoint_packager', script)
packager = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packager)


def office_rows(arm_condition, filename='msvcp140.dll'):
    database = Mock()
    database.rows.side_effect = [
        [(1, 2, '#fixture.cab')],
        [('TARGETDIR', '', 'SourceDir'), ('runtime', 'TARGETDIR', 'InstallDir:System64')],
        [('x64', 'runtime', ''), ('arm64', 'runtime', arm_condition)],
        [('x64.dll', 'x64', 'short.dll|msvcp140.dll', 20, 1, 16384),
         ('arm64.dll', 'arm64', filename, 30, 2, 16384)],
    ]
    return database


project_office = run_path(str(script.with_name('office_msi.py')))['projection']
cabinet, files = project_office(office_rows('(ARM64CHECK.ABCD_1234 = "ARM64") AND (VC_REDIST=1)'),
                                packager.check_windows_bundle_path)
assert cabinet == 'fixture.cab'
assert files == {'x64.dll': ('System64/msvcp140.dll', 20), 'arm64.dll': (None, 30)}
for name in ['MSVCP140.DLL', '../outside.dll']:
    try:
        project_office(office_rows('', name), packager.check_windows_bundle_path)
    except ValueError:
        pass
    else:
        raise AssertionError('An ambiguous or invalid native payload destination was accepted')

# Check Windows extraction rules even when the host filesystem cannot create
# reserved names or distinguish two files solely by case.
for component in ('LibreOffice', 'Chromium'):
    seen = set()
    packager.check_windows_bundle_path('program/naïve #1.dat', seen, component)
    for invalid in ('program/NAÏVE #1.DAT', 'program/CON.txt', 'program/file.', 'program/a:b'):
        try:
            packager.check_windows_bundle_path(invalid, seen, component)
        except ValueError:
            pass
        else:
            raise AssertionError(f'{component} accepted incompatible path {invalid}')

target = script.resolve().parents[3] / 'target'
target.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(prefix='waypoint-publication-fixture-', dir=target) as temp:
    root = Path(temp)
    output = root / 'bundle.zip'
    try:
        with packager.publish_package(output) as archive:
            archive.writestr('stage.txt', b'fictional partial package')
            assert not output.exists()
            raise RuntimeError('packager interrupted')
    except RuntimeError as error:
        assert str(error) == 'packager interrupted'
    assert not list(root.iterdir())
    try:
        with packager.publish_package(output) as archive:
            archive.writestr('stage.txt', b'fictional package')
            output.write_bytes(b'other package')
    except ValueError as error:
        assert 'Another process created' in str(error)
    else:
        raise AssertionError('The package replaced a competing output')
    assert output.read_bytes() == b'other package'
    assert list(root.iterdir()) == [output]

with tempfile.TemporaryDirectory(prefix='waypoint-build-identity-fixture-', dir=target) as temp:
    checkout = Path(temp) / 'source'
    build = Path(temp) / 'compiled'
    build.mkdir()
    for relative in ('Cargo.lock', 'apps/web_app/scripts/install-package.ps1', 'apps/web_app/README.md',
                     'docs/WEB_PROTOTYPE_CHECKPOINT.md', 'LICENSE', 'docs/SQLCIPHER_LICENSE.txt'):
        asset = checkout / relative
        asset.parent.mkdir(parents=True, exist_ok=True)
        asset.write_bytes((packager.REPO / relative).read_bytes())
    output = checkout / 'bundle.zip'
    exe, dll = build / 'waypoint_web.exe', build / 'libcrypto-fixture.dll'
    exe.write_bytes(b'fictional executable')
    dll.write_bytes(b'fictional OpenSSL DLL')
    (build / 'bin').mkdir()
    (build / 'bin' / dll.name).write_bytes(dll.read_bytes())
    (build / 'license.txt').write_text('fictional OpenSSL license', encoding='utf-8')
    build_receipt = build / 'waypoint-build.json'
    expected = dict(profile='release', sqlcipher=True, openssl_dll=dll.name,
                    openssl_root=str(build), executable_sha256=packager.file_sha256(exe),
                    openssl_sha256=packager.file_sha256(dll),
                    cargo_lock_sha256=packager.file_sha256(checkout / 'Cargo.lock'))
    receipt_bytes = json.dumps(expected).encode()
    build_receipt.write_bytes(receipt_bytes)

    def stage_python(archive, _):
        archive.writestr('app/dependencies/python/python.exe', b'fictional Python distribution')
        exe.write_bytes(b'rebuilt executable')
        dll.write_bytes(b'rebuilt DLL')
        build_receipt.write_bytes(b'replaced build receipt')

    def stage_vcrt(stage, _):
        assert stage.is_dir() and stage.parent == (checkout / 'target').resolve()
        return stage

    args = [str(script), '--output', str(output), '--build-dir', str(build), '--release', '--openssl-root', str(build),
            '--no-libreoffice', '--no-chromium', '--no-llama-cpp']
    metadata = json.dumps({'packages': [], 'workspace_members': []})
    assert not (checkout / 'target').exists()
    with (patch.object(sys, 'argv', args),
          patch.object(packager, 'REPO', checkout),
          patch.object(packager.subprocess, 'check_output', side_effect=['', metadata]),
          patch.object(packager, 'provision_vcrt', side_effect=stage_vcrt),
          patch.object(packager, 'add_vcrt', return_value={}),
          patch.object(packager, 'add_python_runtime', side_effect=stage_python),
          patch.object(packager, 'add_pdf_wheels')):
        packager.main()
    assert not list((checkout / 'target').iterdir())
    with zipfile.ZipFile(output) as archive:
        assert archive.testzip() is None
        manifest = json.loads(archive.read('app/package-manifest.json'))
        assert archive.read('app/build-receipt.json') == receipt_bytes
        for name, key in [('SmartJobseeker.exe', 'executable_sha256'), (dll.name, 'openssl_sha256')]:
            assert hashlib.sha256(archive.read('app/' + name)).hexdigest() == manifest[key] == expected[key]

with tempfile.TemporaryDirectory(prefix='waypoint-license-fixture-', dir=target) as temp:
    root = Path(temp) / 'crate'
    (root / 'native').mkdir(parents=True)
    (root / 'LICENSE').write_text('fictional wrapper license', encoding='utf-8')
    (root / 'native' / 'LICENSE-component').write_text('fictional native license', encoding='utf-8')
    (root / 'NOTICE-native.txt').write_text('fictional native notice', encoding='utf-8')
    files = packager.dependency_license_files(root, {})
    assert {path.relative_to(root).as_posix() for path in files} == {
        'LICENSE', 'native/LICENSE-component', 'NOTICE-native.txt'
    }
    outside = Path(temp) / 'outside.txt'
    outside.write_text('fictional external material', encoding='utf-8')
    try:
        packager.dependency_license_files(root, {'license-file': '../outside.txt'})
    except ValueError:
        pass
    else:
        raise AssertionError('A dependency license escaped its source package')
with tempfile.TemporaryDirectory(prefix='waypoint-package-fixture-', dir=target) as temp:
    root = Path(temp) / 'office'
    (root / 'program').mkdir(parents=True)
    (root / 'LICENSE.html').write_text('fictional license', encoding='utf-8')
    (root / 'program' / 'soffice.com').write_bytes(b'fictional executable')
    (root / 'program' / 'naïve #1.dat').write_bytes(b'fictional data')
    program_files = Path(temp) / 'program-files'
    local_app = Path(temp) / 'local-app'
    (program_files / 'LibreOffice' / 'program').mkdir(parents=True)
    (program_files / 'LibreOffice' / 'program' / 'soffice.com').write_bytes(b'incomplete')
    user_office = local_app / 'Programs' / 'LibreOffice'
    (user_office / 'program').mkdir(parents=True)
    (user_office / 'program' / 'soffice.com').write_bytes(b'fictional executable')
    (user_office / 'LICENSE.txt').write_text('fictional license', encoding='utf-8')
    env = {'PROGRAMFILES': str(program_files), 'LOCALAPPDATA': str(local_app)}
    assert packager.discover_libreoffice(env) == user_office
    (program_files / 'LibreOffice' / 'LICENSE.html').write_text('fictional license', encoding='utf-8')
    assert packager.discover_libreoffice(env) == program_files / 'LibreOffice'
    assert packager.discover_libreoffice({}) is None
    assert packager.select_libreoffice(False, None, {}) is None  # requires provisioning
    assert packager.select_libreoffice(True, None, {}) is None
    assert packager.select_libreoffice(False, str(root), {}) == root
    assert packager.select_libreoffice(False, None, env) is None  # host packages never alter the default bundle
    msi = Path(temp) / 'fixture.msi'
    packager.copy_verified_office_msi(io.BytesIO(b'fixture'), msi, hashlib.sha256(b'fixture').hexdigest())
    assert msi.read_bytes() == b'fixture'
    try:
        packager.copy_verified_office_msi(io.BytesIO(b'wrong'), Path(temp) / 'bad.msi', hashlib.sha256(b'fixture').hexdigest())
    except ValueError as error:
        assert 'pinned SHA-256' in str(error)
    else:
        raise AssertionError('A mismatched installer was accepted')
    old_limit = packager.OFFICE_MSI_MAX_BYTES
    packager.OFFICE_MSI_MAX_BYTES = 2
    try:
        try:
            packager.copy_verified_office_msi(io.BytesIO(b'large'), Path(temp) / 'large.msi', hashlib.sha256(b'large').hexdigest())
        except ValueError as error:
            assert 'size limit' in str(error)
        else:
            raise AssertionError('An oversized installer was accepted')
    finally:
        packager.OFFICE_MSI_MAX_BYTES = old_limit
    if sys.platform == 'win32':
        stage = Path(temp) / 'bad-installer-stage'
        stage.mkdir()
        try:
            packager.provision_libreoffice(stage, msi)
        except ValueError as error:
            assert 'pinned SHA-256' in str(error)
        else:
            raise AssertionError('Provisioning accepted a mismatched installer')
        assert not (stage / 'waypoint-libreoffice.msi').exists()
        assert not (stage / 'office').exists()
        original_copy = packager.copy_verified_office_msi
        def copy_fixture(source, destination):
            return original_copy(source, destination, hashlib.sha256(b'fixture').hexdigest())

        stage = Path(temp) / 'successful-installer-stage'
        stage.mkdir()
        def fake_extract(pinned, office, check_path):
            assert pinned.read_bytes() == b'fixture' and office == stage / 'office'
            assert check_path is packager.check_windows_bundle_path
            office.mkdir()
            (office / 'program').mkdir()
            (office / 'program' / 'soffice.com').write_bytes(b'fixture')
            (office / 'LICENSE.html').write_text('fixture', encoding='utf-8')

        with patch.object(packager, 'copy_verified_office_msi', side_effect=copy_fixture), \
             patch.object(packager.shutil, 'disk_usage', return_value=types.SimpleNamespace(free=5 * 1024**3)), \
             patch.object(packager, 'run_path', return_value={'extract': fake_extract}), \
             patch.object(packager.subprocess, 'run') as launch:
            assert packager.provision_libreoffice(stage, msi) == stage / 'office'
            launch.assert_not_called()
        assert not (stage / 'waypoint-libreoffice.msi').exists()
        assert msi.read_bytes() == b'fixture'

        stage = Path(temp) / 'incomplete-extraction-stage'
        stage.mkdir()
        with patch.object(packager, 'copy_verified_office_msi', side_effect=copy_fixture), \
             patch.object(packager.shutil, 'disk_usage', return_value=types.SimpleNamespace(free=5 * 1024**3)), \
             patch.object(packager, 'run_path', return_value={'extract': Mock(side_effect=ValueError('cabinet failed'))}):
            try:
                packager.provision_libreoffice(stage, msi)
            except ValueError as error:
                assert 'cabinet failed' in str(error)
            else:
                raise AssertionError('Incomplete extraction was accepted')
        assert (stage / 'waypoint-libreoffice.msi').read_bytes() == b'fixture'
        assert not (stage / 'office').exists()
    configured = {'WAYPOINT_SOFFICE': str(root / 'program' / 'soffice.com'), **env}
    assert packager.discover_libreoffice(configured) == root
    path_env = {'PATH': os.pathsep.join([str(program_files / 'LibreOffice' / 'missing'), str(root / 'program')]), **env}
    assert packager.discover_libreoffice(path_env) == root
    invalid = {'WAYPOINT_SOFFICE': str(Path(temp) / 'missing' / 'program' / 'soffice.com'), **env}
    assert packager.discover_libreoffice(invalid) == program_files / 'LibreOffice'
    output = Path(temp) / 'bundle.zip'
    with zipfile.ZipFile(output, 'w') as archive:
        inventory = packager.add_libreoffice(archive, packager.discover_libreoffice(path_env))
    with zipfile.ZipFile(output) as archive:
        assert len(inventory) == 3
        for name, digest in inventory.items():
            assert hashlib.sha256(archive.read('app/' + name)).hexdigest() == digest
    (root / 'LICENSE.html').unlink()
    try:
        with zipfile.ZipFile(output, 'w') as archive:
            packager.add_libreoffice(archive, root)
    except ValueError as error:
        assert 'license' in str(error)
    else:
        raise AssertionError('A distribution without a license was accepted')

print('Fictional LibreOffice bundle and license checks passed.')

with tempfile.TemporaryDirectory(prefix='waypoint-chromium-fixture-', dir=target) as temp:
    root = Path(temp) / 'browser'
    root.mkdir()
    (root / 'chrome.exe').write_bytes(b'fictional browser')
    (root / 'LICENSES.chromium.html').write_text('fictional notices', encoding='utf-8')
    (root / 'resources.pak').write_bytes(b'fictional resources')
    output = Path(temp) / 'browser.zip'
    with zipfile.ZipFile(output, 'w') as archive:
        inventory = packager.add_chromium(archive, root)
    with zipfile.ZipFile(output) as archive:
        assert len(inventory) == 3
        for name, digest in inventory.items():
            assert hashlib.sha256(archive.read('app/' + name)).hexdigest() == digest
    (root / 'LICENSES.chromium.html').unlink()
    try:
        with zipfile.ZipFile(output, 'w') as archive:
            packager.add_chromium(archive, root)
    except ValueError as error:
        assert 'LICENSES.chromium.html' in str(error)
    else:
        raise AssertionError('A browser without notices was accepted')
print('Fictional Chromium bundle and notice checks passed.')

with tempfile.TemporaryDirectory(prefix='waypoint-browser-bootstrap-fixture-', dir=target) as temp:
    root = Path(temp)
    def browser_zip(entries):
        output = io.BytesIO()
        with zipfile.ZipFile(output, 'w') as source:
            for name, data in entries:
                source.writestr('engine/' + name, data)
        return output.getvalue()
    entries = [('chrome-headless-shell.exe', b'fixture'), ('icudtl.dat', b'fixture'), ('LICENSE.headless_shell', b'fictional notices')]
    for index, variant in enumerate([entries, entries + [('../outside', b'bad')], entries + [('ICUDTL.DAT', b'alias')]]):
        data = browser_zip(variant)
        package = root / f'engine-{index}.zip'
        package.write_bytes(data)
        stage = root / f'stage-{index}'
        stage.mkdir()
        spec = {'url': 'unused', 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(), 'archive_prefix': 'engine/', 'max_unpacked_bytes': 1024}
        if index == 0:
            browser = packager.provision_chromium(stage, package, spec=spec)
            with zipfile.ZipFile(root / 'browser.zip', 'w') as archive:
                assert len(packager.add_chromium(archive, browser)) == 3
            spec['sha256'] = '0' * 64
            retry = root / 'corrupt-stage'
            retry.mkdir()
            try:
                packager.provision_chromium(retry, package, spec=spec)
            except ValueError:
                assert not list((retry / 'chromium').iterdir())
            else:
                raise AssertionError('Corrupted browser accepted')
        else:
            try:
                packager.provision_chromium(stage, package, spec=spec)
            except ValueError:
                assert not list((stage / 'chromium').iterdir())
            else:
                raise AssertionError('Invalid browser path accepted')
print('Automatic browser provisioning, hash and Windows-path checks passed.')

with tempfile.TemporaryDirectory(prefix='waypoint-vcrt-bundle-fixture-', dir=target) as temp:
    root = Path(temp)
    files = {}
    for name in packager.RUNTIME_CATALOG['msvc']['files']:
        content = b'fictional runtime ' + name.encode()
        (root / name).write_bytes(content)
        files[name] = hashlib.sha256(content).hexdigest()
    catalog = dict(packager.RUNTIME_CATALOG)
    catalog['msvc'] = dict(catalog['msvc'], files=files)
    with patch.object(packager, 'RUNTIME_CATALOG', catalog):
        with zipfile.ZipFile(root / 'vcrt.zip', 'w') as archive:
            inventory = packager.add_vcrt(archive, root, with_office=True, with_llama_cpp=True)
            assert len(inventory) == 36
        with zipfile.ZipFile(root / 'vcrt.zip') as archive:
            for name, digest in inventory.items():
                assert hashlib.sha256(archive.read('app/' + name)).hexdigest() == digest
            assert 'app/licenses/MSVC_RUNTIME_LICENSE.docx' in archive.namelist()
        (root / 'msvcp140.dll').write_bytes(b'damaged')
        try:
            with zipfile.ZipFile(root / 'damaged.zip', 'w') as archive:
                packager.add_vcrt(archive, root, with_office=True, with_llama_cpp=True)
        except ValueError:
            pass
        else:
            raise AssertionError('Damaged Microsoft runtime accepted')
print('App-local Microsoft runtime and original license checks passed.')

# Exercise the same archive admission the native installer and repair use.
with tempfile.TemporaryDirectory(prefix='waypoint-llama-bundle-fixture-', dir=target) as temp:
    root = Path(temp)
    filename = 'llama-server.exe'
    content = b'fictional server'
    upstream = root / 'source.zip'
    output = root / 'bundle.zip'
    spec = dict(packager.RUNTIME_CATALOG['llama_cpp'])

    def create_runtime(entries, **overrides):
        with zipfile.ZipFile(upstream, 'w') as archive:
            for name, data in entries:
                archive.writestr(name, data)
        return dict(spec, bytes=upstream.stat().st_size,
                    sha256=hashlib.sha256(upstream.read_bytes()).hexdigest(),
                    max_unpacked_bytes=4096, **overrides)

    expected_files = {filename: hashlib.sha256(content).hexdigest()}
    accepted = create_runtime([(filename, content)], files=expected_files)
    with patch.dict(packager.RUNTIME_CATALOG, llama_cpp=accepted):
        with zipfile.ZipFile(output, 'w') as archive:
            hashes = packager.add_llama_cpp(archive, root, upstream)
        with zipfile.ZipFile(output) as archive:
            assert set(archive.namelist()) == {'app/' + name for name in hashes}
            for name, digest in hashes.items():
                assert hashlib.sha256(archive.read('app/' + name)).hexdigest() == digest

    for entries, error in [
        ([('other.exe', content)], 'missing pinned'),
        ([(filename, b'changed')], 'differs from its inventory'),
        ([(filename, content), ('LLAMA-SERVER.EXE', content)], 'unsupported llama.cpp file path'),
        ([(filename, content), ('../escape.dll', content)], 'flat layout'),
        ([(filename, content), ('extra.dll', b'x' * 4096)], 'contents exceed'),
    ]:
        altered = create_runtime(entries, files=expected_files)
        with patch.dict(packager.RUNTIME_CATALOG, llama_cpp=altered), zipfile.ZipFile(output, 'w') as archive:
            try:
                packager.add_llama_cpp(archive, root, upstream)
            except ValueError as refusal:
                assert error in str(refusal).lower(), refusal
            else:
                raise AssertionError(f'Invalid native runtime accepted: {error}')
print('Fictional llama.cpp bundle integrity checks passed.')
