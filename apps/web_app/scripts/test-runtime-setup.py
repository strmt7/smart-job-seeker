"""Offline adversarial checks for the runtime repair worker; no host installation."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import types
import zipfile
import unittest
from unittest.mock import patch


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


worker = load('runtime_repair', 'runtime-setup.py')
package = load('runtime_package', 'package-windows.py')


class RepairTests(unittest.TestCase):
    def test_version_probe_uses_private_profiles_and_filters_runtime_overrides(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            version = types.SimpleNamespace(returncode=0, stdout=b'client 1.2.3')
            no_window = 0x08000000
            with (patch.object(worker.subprocess, 'CREATE_NO_WINDOW', no_window, create=True),
                  patch.object(worker.subprocess, 'run', return_value=version) as invoke):
                self.assertEqual(worker.probe(root / 'fictional.exe', 'llama-cpp', root), 'client 1.2.3')
            environment = invoke.call_args.kwargs['env']
            self.assertEqual(invoke.call_args.args, ([str(root / 'fictional.exe'), '--version'],))
            self.assertEqual(invoke.call_args.kwargs['creationflags'], no_window)
            self.assertLessEqual({key.upper() for key in environment},
                                 {'SYSTEMROOT','WINDIR','USERPROFILE','APPDATA','LOCALAPPDATA','TEMP','TMP'})
            for name in ['USERPROFILE','APPDATA','LOCALAPPDATA','TEMP','TMP']:
                self.assertTrue(Path(environment[name]).is_relative_to(root))
    def test_native_archive_and_vcrt_use_the_same_verified_sink(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            archive = root / 'server.zip'
            server = 'llama-server.exe'
            content = b'fictional native server'
            with zipfile.ZipFile(archive, 'w') as output:
                output.writestr(server, content)
            native = dict(package.RUNTIME_CATALOG['llama_cpp'], bytes=archive.stat().st_size,
                          sha256=worker.digest(archive),
                          files={server: hashlib.sha256(content).hexdigest()})
            version = f"(build {native['version'][1:]}, commit {native['commit'][:9]})"
            vcrt = root / 'vcrt'
            vcrt.mkdir()
            (vcrt / 'vcruntime140.dll').write_bytes(b'fictional dll')
            msvc = dict(package.RUNTIME_CATALOG['msvc'],
                        files={'vcruntime140.dll': worker.digest(vcrt / 'vcruntime140.dll')})
            add_native = package.add_llama_cpp
            with patch.dict(package.RUNTIME_CATALOG, msvc=msvc, llama_cpp=native), \
                 patch.object(package, 'add_llama_cpp', side_effect=lambda sink, stage: add_native(sink, stage, archive)), \
                 patch.object(package, 'provision_vcrt', return_value=vcrt), \
                 patch.object(worker, 'probe', return_value=version):
                result = worker.install(package, 'llama-cpp', root)
            self.assertEqual(result['tool'], 'llama-cpp')
            inventory = json.loads((root / 'output/inventory.json').read_text())
            worker.verify_inventory(root / 'output', inventory['files'])
            native_root = root / 'output/app/dependencies/llama-cpp'
            self.assertTrue((native_root / 'LICENSE').is_file())
            self.assertEqual((native_root / server).read_bytes(), content)
            self.assertEqual((native_root / 'vcruntime140.dll').read_bytes(), b'fictional dll')

    def test_output_sink_rejects_escape_windows_aliases_and_case_duplicates(self):
        with tempfile.TemporaryDirectory() as directory:
            sink = worker.DirectoryArchive(Path(directory), package.check_windows_bundle_path)
            for name in ['../bad', '/app/x', 'app/../bad', 'app/C:/bad', 'app/CON.txt',
                         'app/bad.', 'app/bad ', 'app/a\\b', 'app/a\x00b']:
                with self.subTest(name=name), self.assertRaises(ValueError):
                    sink.writestr(name, b'bad')
            sink.writestr('app/one', b'first')
            with self.assertRaises(ValueError):
                sink.writestr('app/ONE', b'replacement')
            self.assertEqual((Path(directory) / 'app/one').read_bytes(), b'first')

    def test_readback_detects_corruption_omissions_and_extra_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            sink = worker.DirectoryArchive(root, package.check_windows_bundle_path)
            sink.writestr('app/file', b'good')
            hashes = {'file': hashlib.sha256(b'good').hexdigest()}
            worker.verify_inventory(root, hashes)
            (root / 'app/file').write_bytes(b'bad')
            with self.assertRaises(ValueError):
                worker.verify_inventory(root, hashes)
            (root / 'app/file').write_bytes(b'good')
            (root / 'app/extra').write_bytes(b'extra')
            with self.assertRaises(ValueError):
                worker.verify_inventory(root, hashes)
            with self.assertRaises(ValueError):
                worker.verify_inventory(root, {})

    def test_unknown_components_and_low_disk_do_not_create_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaises(ValueError):
                worker.install(package, '../browser', root)
            with patch.object(worker.shutil, 'disk_usage', return_value=types.SimpleNamespace(free=0)):
                with self.assertRaises(ValueError):
                    worker.install(package, 'browser', root)
            self.assertFalse((root / 'output').exists())

    def test_real_packager_browser_inventory_streams_to_directory(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            engine = root / 'engine'
            engine.mkdir()
            for name in ['chrome-headless-shell.exe', 'LICENSE.headless_shell', 'icudtl.dat']:
                (engine / name).write_bytes(('fictional ' + name).encode())
            with patch.object(package, 'provision_chromium', return_value=engine), \
                 patch.object(worker, 'probe', return_value='Fictional engine 1'):
                result = worker.install(package, 'browser', root)
            self.assertEqual(result['files'], 3)
            manifest = json.loads((root / 'output/inventory.json').read_text())
            self.assertEqual(manifest['tool'], 'browser')
            worker.verify_inventory(root / 'output', manifest['files'])
            with patch.object(package, 'provision_chromium', return_value=engine):
                with self.assertRaises(FileExistsError):
                    worker.install(package, 'browser', root)

    def test_failed_probe_never_writes_activation_inventory(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            engine = root / 'engine'
            engine.mkdir()
            for name in ['chrome-headless-shell.exe', 'LICENSE.headless_shell']:
                (engine / name).write_bytes(b'fictional')
            with patch.object(package, 'provision_chromium', return_value=engine), \
                 patch.object(worker, 'probe', side_effect=ValueError('failed probe')):
                with self.assertRaisesRegex(ValueError, 'failed probe'):
                    worker.install(package, 'browser', root)
            self.assertFalse((root / 'output/inventory.json').exists())

    def test_vcrt_and_office_notices_use_the_same_directory_sink(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            office, vcrt = root / 'office', root / 'vcrt'
            (office / 'program').mkdir(parents=True)
            vcrt.mkdir()
            (office / 'program/soffice.com').write_bytes(b'fictional converter')
            (office / 'LICENSE.html').write_bytes(b'fictional license')
            spec = dict(package.RUNTIME_CATALOG['msvc'])
            spec['files'] = {'vcruntime140.dll': hashlib.sha256(b'fictional dll').hexdigest()}
            (vcrt / 'vcruntime140.dll').write_bytes(b'fictional dll')
            with patch.dict(package.RUNTIME_CATALOG, msvc=spec), \
                 patch.object(package, 'provision_libreoffice', return_value=office), \
                 patch.object(package, 'provision_vcrt', return_value=vcrt), \
                 patch.object(worker, 'probe', return_value='Fictional office 1'):
                result = worker.install(package, 'office', root)
            self.assertEqual(result['tool'], 'office')
            self.assertEqual(result['relative'], 'program/soffice.com')
            self.assertTrue((root / 'output/app/licenses/MSVC_RUNTIME_LICENSE.docx').is_file())
            self.assertEqual((root / 'output/app/program/vcruntime140.dll').read_bytes(), b'fictional dll')


if __name__ == '__main__':
    unittest.main()
