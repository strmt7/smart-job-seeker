"""Run two independently isolated fictional views under one rehearsal admission.

The owning process keeps the per-account mutex until both containers close.
Only JSON byte frames travel over the authenticated local Windows pipe.
"""
import json
from multiprocessing.connection import Client, Listener
import os
from pathlib import Path
import runpy
import sys
import threading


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


def controller(path, script):
    """Serialize recovery and keep the original worker's policy for each browser."""
    worker = runpy.run_path(script)
    api = worker['Windows']()
    admission = api.acquire_admission()
    stopped = threading.Event()
    failures = []

    class Profile(worker['Container']):
        def prepare(self, config):
            self.state = state
            self.recovery = recovery
            return self.prepare_admitted(config)

    def serve_ui():
        try:
            while not stopped.wait(.1):
                if not path.exists():
                    continue
                address, encoded = json.loads(path.read_bytes())
                prefix = r'\\.\pipe\smart-jobseeker-ui-'
                if (not address.startswith(prefix) or len(bytes.fromhex(address[len(prefix):])) != 16
                        or len(bytes.fromhex(encoded)) != 32):
                    raise ValueError('Invalid UI pipe')
                with Client(address, family='AF_PIPE', authkey=bytes.fromhex(encoded)) as connection:
                    worker['run'](Profile(api), connection)
                break
        except Exception as error:
            failures.append(error)

    companion = threading.Thread(target=serve_ui, daemon=True)
    try:
        state = worker['RecoveryState'](api)
        recovery = state.recover()
        companion.start()
        worker['run'](Profile(api))
    finally:
        stopped.set()
        if companion.ident:
            companion.join(12)
        if companion.is_alive():
            # Exiting the owner closes the kill-on-close jobs and abandons
            # admission. Retain the recovery receipts for the next launch.
            os._exit(1)
        api.ReleaseMutex(admission)
        api.CloseHandle(admission)
        path.unlink(missing_ok=True)
    if failures:
        raise RuntimeError('Companion browser did not complete') from failures[0]


if __name__ == '__main__':
    sys.setrecursionlimit(4096)
    if len(sys.argv) == 1:
        relay(handoff())
    elif len(sys.argv) == 2:
        controller(handoff(), sys.argv[1])
    else:
        raise ValueError('Unexpected UI qualification arguments')
