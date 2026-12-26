"""Native process-tree shutdown, including a controller killed before finally runs.

Only fictional sleeping Python workers are launched. A separate outer job owns
the whole experiment, including failure paths; it stays open during assertions
so it cannot make a broken inner kill-on-close implementation appear to pass.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
    from owned_process import ChildContainment, CREATE_SUSPENDED, admit_child_memory_bytes, resume_owned_child
    import qualify_rehearsal


def spawn(mode, folder):
    return subprocess.Popen(
        [sys.executable, '-B', str(Path(__file__).resolve()), mode, str(folder)],
        stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW | CREATE_SUSPENDED,
    )


def fixture(mode, folder):
    if mode in ('--qualification', '--qualification-interrupt'):
        reserve = 6 * 1024**3

        def available():
            if not (folder / 'stop').is_file():
                return 2 * reserve
            if mode == '--qualification-interrupt':
                signal.raise_signal(signal.SIGINT)
            return reserve - 1

        with patch.object(qualify_rehearsal, 'physical_reserve_bytes', return_value=reserve), \
                patch.object(qualify_rehearsal, 'available_physical_bytes', side_effect=available):
            try:
                qualify_rehearsal.run(
                    [sys.executable, '-B', str(Path(__file__).resolve()), '--branch', str(folder)],
                    os.environ.copy(), folder / 'native.log', 20, 128 * 1024**2,
                    host_reserve_bytes=reserve,
                )
            except qualify_rehearsal.QualificationInterrupted as stopped:
                (folder / 'interruption.json').write_text(json.dumps(stopped.result), encoding='utf-8')
                return
        raise RuntimeError('The qualification interruption was not observed')
    if mode == '--leaf':
        time.sleep(30)
        return
    child = spawn('--leaf' if mode == '--branch' else '--branch', folder)
    job = None
    try:
        if mode == '--controller':
            job = ChildContainment(child, 128 * 1024**2)
        resume_owned_child(child)
        if mode == '--branch':
            pending = folder / 'ready.tmp'
            pending.write_text(json.dumps([os.getpid(), child.pid]), encoding='utf-8')
            pending.replace(folder / 'ready.json')
            time.sleep(30)
        else:
            deadline = time.monotonic() + 20
            while not (folder / 'stop').exists():
                if time.monotonic() >= deadline:
                    raise TimeoutError('Lifecycle fixture controller expired')
                time.sleep(.01)
    finally:
        if job is not None:
            job.close()
        elif child.poll() is None:
            child.kill()
        child.wait(timeout=5)


@unittest.skipUnless(os.name == 'nt', 'Windows job objects required')
class NativeOwnedLifecycle(unittest.TestCase):
    def exercise(self, abrupt, interruption_reason=None):
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        kernel.OpenProcess.restype = wintypes.HANDLE
        kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
        kernel.WaitForSingleObject.restype = wintypes.DWORD
        kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        kernel.CloseHandle.restype = wintypes.BOOL
        handles = []
        outer = None
        with tempfile.TemporaryDirectory(prefix='sjs-owned-lifecycle-') as temp:
            folder = Path(temp)
            budget = admit_child_memory_bytes(256 * 1024**2)
            mode = {
                'host_ram_reserve': '--qualification', 'operator_interrupt': '--qualification-interrupt',
                None: '--controller',
            }[interruption_reason]
            controller = spawn(mode, folder)
            try:
                outer = ChildContainment(controller, budget)
                resume_owned_child(controller)
                deadline = time.monotonic() + 10
                while not (folder / 'ready.json').exists():
                    self.assertIsNone(controller.poll(), 'Controller exited before readiness')
                    self.assertLess(time.monotonic(), deadline, 'Owned workers never became ready')
                    time.sleep(.01)
                # Retain handles to these exact instances: PID reuse cannot
                # turn another process's state into apparent cleanup evidence.
                pids = json.loads((folder / 'ready.json').read_text(encoding='utf-8'))
                self.assertEqual(len(set(pids)), 2)
                for pid in pids:
                    handle = kernel.OpenProcess(0x00100000, False, pid)  # SYNCHRONIZE only
                    self.assertTrue(handle, 'Cannot observe owned descendant exit')
                    handles.append(handle)
                    self.assertEqual(kernel.WaitForSingleObject(handle, 0), 258, 'Descendant not live')
                if abrupt:
                    controller.kill()  # TerminateProcess: no Python finally/atexit
                else:
                    (folder / 'stop').write_bytes(b'')
                code = controller.wait(timeout=6)
                if abrupt:
                    self.assertNotEqual(code, 0)
                else:
                    self.assertEqual(code, 0)
                if interruption_reason:
                    result = json.loads((folder / 'interruption.json').read_bytes())
                    expected = {'reason': interruption_reason, 'owned_tree_drained': True}
                    if interruption_reason == 'host_ram_reserve':
                        expected.update(available_bytes=6 * 1024**3 - 1, required_bytes=6 * 1024**3)
                    self.assertEqual(result['interruption'], expected)
                    self.assertNotEqual(result['exit_code'], 0)
                for handle in handles:
                    self.assertEqual(kernel.WaitForSingleObject(handle, 5000), 0,
                                     'Owned descendant survived controller shutdown')
            finally:
                try:
                    if outer is not None:
                        outer.close()
                    elif controller.poll() is None:
                        controller.kill()
                finally:
                    try:
                        controller.wait(timeout=5)
                    finally:
                        closed = [bool(kernel.CloseHandle(handle)) for handle in handles]
                        self.assertTrue(all(closed), 'Observation handle did not close')

    def test_normal_close_drains_children_and_grandchildren(self):
        self.exercise(abrupt=False)

    def test_forced_controller_exit_drains_children_and_grandchildren(self):
        self.exercise(abrupt=True)

    def test_qualification_ram_interruption_drains_owned_descendants(self):
        self.exercise(abrupt=False, interruption_reason='host_ram_reserve')

    def test_operator_interrupt_drains_owned_descendants(self):
        self.exercise(abrupt=False, interruption_reason='operator_interrupt')

    def test_failed_qualification_child_releases_private_scratch_after_exit(self):
        script = """
import os
from pathlib import Path
scratch = Path(os.environ['TEMP'])
assert scratch == Path(os.environ['TMP'])
profile = scratch / 'fictional-runtime-profile'
profile.mkdir()
(profile / 'generated-test-data').write_text('test data')
print('Created fictional scratch before forced exit', flush=True)
os._exit(7)
"""
        with tempfile.TemporaryDirectory(prefix='sjs-native-scratch-') as temp:
            folder = Path(temp)
            receipt = {}
            log = folder / 'native.log'
            with patch.object(qualify_rehearsal, 'physical_reserve_bytes', return_value=6 * 1024**3), \
                    patch.object(qualify_rehearsal, 'available_physical_bytes', return_value=8 * 1024**3):
                qualify_rehearsal.run_with_private_scratch(
                    [sys.executable, '-B', '-c', script], os.environ, log, receipt,
                    seconds=10, budget=128 * 1024**2, reserve=6 * 1024**3,
                )
            self.assertEqual(receipt['run']['exit_code'], 7)
            self.assertEqual(receipt['scratch']['state'], 'removed')
            self.assertFalse((folder / receipt['scratch']['directory']).exists())
            self.assertIn('Created fictional scratch before forced exit', log.read_text())

    def test_ram_admission_refusal_releases_unused_private_scratch(self):
        with tempfile.TemporaryDirectory(prefix='sjs-native-scratch-') as temp:
            folder = Path(temp)
            receipt = {}
            log = folder / 'native.log'
            reserve = 6 * 1024**3
            with patch.object(qualify_rehearsal, 'available_physical_bytes', return_value=reserve):
                with self.assertRaisesRegex(RuntimeError, 'Insufficient host RAM'):
                    qualify_rehearsal.run_with_private_scratch(
                        [sys.executable, '-B', '-c', 'raise SystemExit(1)'], {}, log, receipt,
                        seconds=10, budget=128 * 1024**2, reserve=reserve,
                    )
            self.assertFalse(log.exists())
            self.assertEqual(receipt['scratch']['state'], 'removed')
            self.assertFalse((folder / receipt['scratch']['directory']).exists())

    def test_interruption_releases_only_verified_drained_scratch(self):
        for drained in (False, True):
            with self.subTest(drained=drained), tempfile.TemporaryDirectory(prefix='sjs-native-scratch-') as temp:
                folder = Path(temp)
                receipt = {}
                stopped = qualify_rehearsal.QualificationInterrupted('deadline', 'Test deadline')
                stopped.result = {'interruption': {'owned_tree_drained': drained}}

                def interrupt(command, environment, log, *args, **kwargs):
                    (Path(environment['TEMP']) / 'fictional-profile').write_text('test data')
                    raise stopped

                with patch.object(qualify_rehearsal, 'run', side_effect=interrupt):
                    with self.assertRaises(qualify_rehearsal.QualificationInterrupted) as error:
                        qualify_rehearsal.run_with_private_scratch(
                            [], {}, folder / 'native.log', receipt, seconds=10, budget=1, reserve=1,
                        )
                self.assertIs(error.exception, stopped)
                self.assertEqual(receipt['run'], stopped.result)
                status = receipt['scratch']
                self.assertEqual(status['state'], 'removed' if drained else 'retained_unconfirmed')
                self.assertEqual((folder / status['directory']).exists(), not drained)


if __name__ == '__main__':
    if len(sys.argv) == 3 and sys.argv[1] in {
        '--controller', '--branch', '--leaf', '--qualification', '--qualification-interrupt',
    }:
        fixture(sys.argv[1], Path(sys.argv[2]))
    else:
        unittest.main()
