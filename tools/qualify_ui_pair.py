"""Run two independently isolated fictional views under one rehearsal admission.

The owning process keeps the per-account mutex until both containers close.
Only JSON byte frames travel over the authenticated local Windows pipe.
"""
import json
from multiprocessing.connection import Client, Listener
import os
from pathlib import Path
import runpy
import subprocess
import sys
import threading
import time


def handoff():
    """Require the launcher's disposable per-run directory."""
    path = Path(os.environ['WAYPOINT_UI_HANDOFF']).resolve(strict=False)
    target = Path(__file__).resolve().parents[1] / 'target'
    if (path.parent.parent != target or not path.parent.name.startswith('rendered-form-vision-run-')
            or path.name != 'ui-pair.private'):
        raise ValueError('Missing isolated workspace handoff')
    return path


def relay(path):
    """Connect Playwright's standard streams to its single owned Windows pipe."""
    key = os.urandom(32)
    address = r'\\.\pipe\smart-jobseeker-ui-' + os.urandom(16).hex()
    with Listener(address, family='AF_PIPE', authkey=key) as listener:
        scratch = path.with_suffix('.tmp')
        try:
            with scratch.open('xb') as file:
                file.write(json.dumps([address, key.hex()]).encode('ascii'))
            scratch.rename(path)
            channel = listener.accept()
        finally:
            scratch.unlink(missing_ok=True)
            path.unlink(missing_ok=True)
    with channel:
        def forward():
            pending = bytearray()
            while True:
                block = os.read(0, 65536)
                if not block:
                    return
                pending.extend(block)
                if len(pending) > 16 * 1024**2:
                    raise ValueError('Oversized browser command')
                while b'\n' in pending:
                    line, _, pending = pending.partition(b'\n')
                    channel.send_bytes(line)
                    if json.loads(line).get('op') == 'close':
                        return

        writer = threading.Thread(target=forward, daemon=True)
        writer.start()
        while True:
            data = channel.recv_bytes(16 * 1024**2)
            sys.stdout.buffer.write(data + b'\n')
            sys.stdout.buffer.flush()
            if json.loads(data).get('type') in ('closed', 'worker_error'):
                break
        writer.join(3)
        if writer.is_alive():
            raise RuntimeError('UI relay did not finish')


def controller(path, command):
    """Own both profiles outside either relay so they can close in either order."""
    source = Path(__file__).resolve().parents[1] / 'crates/waypoint_browser/src'
    worker = runpy.run_path(str(source / 'rehearsal_worker.py'))
    api = worker['Windows']()
    roles = {'form': path.with_name('form-pair.private'), 'workspace': path}
    finished = []
    failures = []
    threads = []

    class Profile(worker['Container']):
        def prepare(self, config):
            self.state = state
            self.recovery = recovery
            return self.prepare_admitted(config)

    def serve(role, handoff_file):
        try:
            address, encoded = json.loads(handoff_file.read_bytes())
            prefix = r'\\.\pipe\smart-jobseeker-ui-'
            if (not address.startswith(prefix) or len(bytes.fromhex(address[len(prefix):])) != 16
                    or len(bytes.fromhex(encoded)) != 32):
                raise ValueError('Invalid UI pipe')
            with Client(address, family='AF_PIPE', authkey=bytes.fromhex(encoded)) as connection:
                worker['run'](Profile(api), connection)
            finished.append(role)
        except Exception as error:
            failures.append((role, type(error).__name__))

    # The outer qualification Job contains this owner, the build/test tree
    # and both nested browser Jobs. Never hold admission during compilation.
    if any(os.path.lexists(file) for file in roles.values()):
        raise RuntimeError('Unexpected browser handoff')
    admission = None
    try:
        with subprocess.Popen(command, stdin=subprocess.DEVNULL,
                              creationflags=subprocess.CREATE_NO_WINDOW) as test:
            while test.poll() is None:
                for role, file in list(roles.items()):
                    if not file.exists():
                        continue
                    if admission is None:
                        admission = api.acquire_admission()
                        state = worker['RecoveryState'](api)
                        recovery = state.recover()
                    thread = threading.Thread(target=serve, args=(role, file), daemon=True)
                    thread.start()
                    threads.append(thread)
                    del roles[role]
                time.sleep(.05)
        for thread in threads:
            thread.join(12)
        if any(thread.is_alive() for thread in threads):
            # Close owned jobs on process exit and leave recovery records intact.
            os._exit(1)
        if failures or roles or sorted(finished) != ['form', 'workspace']:
            raise RuntimeError(f'Incomplete isolated browser pair: {finished}, {failures}')
        if test.returncode:
            raise RuntimeError('Workspace test failed')
        path.with_name('pair-closed.json').write_text(json.dumps(finished), encoding='ascii')
    finally:
        if admission is not None:
            api.ReleaseMutex(admission)
            api.CloseHandle(admission)
        for name in ('ui-pair.private', 'form-pair.private'):
            path.with_name(name).unlink(missing_ok=True)


if __name__ == '__main__':
    sys.setrecursionlimit(4096)
    if len(sys.argv) == 1:
        relay(handoff())
    elif len(sys.argv) == 2 and Path(sys.argv[1]).name == 'rehearsal_worker.py':
        relay(handoff().with_name('form-pair.private'))
    elif (len(sys.argv) > 2 and sys.argv[1] == '--own'
          and os.environ.get('WAYPOINT_HISTORY_DRAFT_CONTAINED') == '1'):
        controller(handoff(), sys.argv[2:])
    else:
        raise ValueError('Unexpected UI qualification arguments')
