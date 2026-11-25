"""Fictional, tiny model blobs; no downloads or real inference."""
import hashlib
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[2]


def model_worker(name):
    spec = importlib.util.spec_from_file_location(name, REPO / f'apps/web_app/src/{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


NATIVE = model_worker('local_model_worker')


class LocalModelWorkerTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='model-cache-unit-', dir=REPO / 'target')
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()
        self.assertEqual(self.root.parent, (REPO / 'target').resolve())
        self.weights = self.root / 'weights.gguf'
        self.projector = self.root / 'projector.gguf'
        self.weights.write_bytes(b'GGUF fictional language model')
        self.projector.write_bytes(b'GGUF fictional vision projector')

    def test_native_verification_reads_both_files_and_refuses_same_size_corruption(self):
        files = []
        for path in (self.weights, self.projector):
            raw = path.read_bytes()
            files.append({'path': str(path), 'size': len(raw), 'sha256': hashlib.sha256(raw).hexdigest()})
        self.assertEqual(NATIVE.verify_model_files({'files': files}), {'verified': 2})
        Path(files[1]['path']).write_bytes(b'x' * files[1]['size'])
        with self.assertRaisesRegex(ValueError, 'does not match'):
            NATIVE.verify_model_files({'files': files})

    def test_native_dispatch_rejects_comparison_operations(self):
        cases = [
            {'action': 'prepare'},
            {'action': 'resolve'},
            {'action': 'listener', 'port': 1234, 'pid': os.getpid()},
            {'action': 'endpoint', 'port': 1234},
        ]
        for request in cases:
            with self.subTest(action=request['action']), self.assertRaisesRegex(
                ValueError, 'Unsupported model worker action'
            ):
                NATIVE.dispatch(request)

    @unittest.skipUnless(os.name == 'nt', 'native Windows process wait state')
    def test_terminated_process_with_an_open_handle_is_exited(self):
        import ctypes
        from ctypes import wintypes
        import subprocess
        import sys
        kernel=ctypes.WinDLL('kernel32',use_last_error=True)
        kernel.OpenProcess.argtypes=[wintypes.DWORD,wintypes.BOOL,wintypes.DWORD]
        kernel.OpenProcess.restype=wintypes.HANDLE
        kernel.GetProcessTimes.argtypes=[wintypes.HANDLE,*([ctypes.POINTER(wintypes.FILETIME)]*4)]
        kernel.GetProcessTimes.restype=wintypes.BOOL
        kernel.CloseHandle.argtypes=[wintypes.HANDLE]
        kernel.CloseHandle.restype=wintypes.BOOL
        child=subprocess.Popen([sys.executable,'-I','-c','import time;time.sleep(30)'],stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=subprocess.CREATE_NO_WINDOW)
        handle=None
        try:
            handle=kernel.OpenProcess(0x1000|0x00100000,False,child.pid)
            self.assertTrue(handle)
            created,exited,kernel_time,user_time=(wintypes.FILETIME() for _ in range(4))
            self.assertTrue(kernel.GetProcessTimes(handle,ctypes.byref(created),ctypes.byref(exited),ctypes.byref(kernel_time),ctypes.byref(user_time)))
            token=(created.dwHighDateTime<<32)|created.dwLowDateTime
            request={'pid':child.pid,'created':token}
            self.assertFalse(NATIVE.process_state(request)['exited'])
            child.kill();child.wait(timeout=5)
            # The inspection handle deliberately retains the process object.
            # Creation identity stays available, but the wait is signaled.
            state=NATIVE.process_state(request)
            self.assertTrue(state['exited']);self.assertEqual(state['reason'],'signaled')
        finally:
            if child.poll() is None:child.kill()
            child.wait(timeout=5)
            if handle:self.assertTrue(kernel.CloseHandle(handle))


if __name__ == '__main__':
    unittest.main()
