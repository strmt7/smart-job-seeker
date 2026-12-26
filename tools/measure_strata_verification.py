"""Time one pass through Strata's three GGUF checks without loading a model.

The default uses tiny synthetic files. Use --installed only on an otherwise
idle Windows host. Counts cover bytes passed to the digest, excluding the
registration. They do not measure physical disk traffic or inference.
Installed verification stops between reads on 50% or higher CPU use,
worker memory pressure, unavailable observations or a 600-second deadline.
"""
import argparse
from contextlib import ExitStack
import ctypes
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import time
from types import SimpleNamespace

from muse_profile import WORKER_GIB, installed_directory

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / 'apps/web_app/src'))
try:
    import installed_strata as control
    import strata_runtime as worker
finally:
    sys.path.pop(0)


class Refused(RuntimeError):
    """Contain a fixed, path-free reason for declining or stopping the check."""


def cpu_times():
    """Return idle and total Windows CPU ticks for a single processor group."""
    kernel = ctypes.WinDLL('kernel32')
    kernel.GetActiveProcessorGroupCount.restype = ctypes.c_ushort
    if kernel.GetActiveProcessorGroupCount() != 1:
        raise Refused('cpu_scope_unavailable')
    idle, system, user = (ctypes.c_uint64() for _ in range(3))
    if not kernel.GetSystemTimes(ctypes.byref(idle), ctypes.byref(system), ctypes.byref(user)):
        raise Refused('cpu_counters_unavailable')
    return idle.value, system.value + user.value


def host_guard(stats):
    """Sample before opening the registration and between digest chunks."""
    if os.name != 'nt':
        raise Refused('windows_required')
    before = worker.available()
    stats.update(worker.memory_receipt(before), minimum_available_bytes=before[0],
                 minimum_free_commit_bytes=before[1], peak_cpu_percent=0, cpu_samples=0)
    previous = cpu_times()
    start = last = time.monotonic()

    def check():
        nonlocal previous, last
        now = time.monotonic()
        if now - start > 600:
            raise Refused('verification_deadline')
        if stats['cpu_samples'] and now - last < 0.25:
            return
        current = worker.available()
        stats['minimum_available_bytes'] = min(stats['minimum_available_bytes'], current[0])
        stats['minimum_free_commit_bytes'] = min(stats['minimum_free_commit_bytes'], current[1])
        if worker.memory_stop(before, current, WORKER_GIB):
            raise Refused('memory_pressure_or_changed_total')
        ticks = cpu_times()
        idle, total = ticks[0] - previous[0], ticks[1] - previous[1]
        if total <= 0 or not 0 <= idle <= total:
            raise Refused('cpu_counters_unavailable')
        busy = 100 * (total - idle) / total
        stats['peak_cpu_percent'] = max(stats['peak_cpu_percent'], round(busy, 2))
        stats['cpu_samples'] += 1
        if busy >= 50:
            raise Refused('cpu_busy')
        previous, last = ticks, now

    if worker.memory_stop(before, before, WORKER_GIB):
        raise Refused('memory_pressure_or_changed_total')
    time.sleep(0.25)
    check()
    return check


def registered_files(stack):
    """Keep the selected Muse registration open and resolve its pinned GGUFs."""
    if os.environ.get('SJS_STRATA_MODEL', control.MUSE) != control.MUSE:
        raise Refused('different_model_selected')
    profile = control.local_file(Path(installed_directory()) / f'strata-{control.MUSE}.json')
    raw = stack.enter_context(control.reader(profile)).read(65537)
    if len(raw) > 65536:
        raise Refused('invalid_registration')
    config = json.loads(raw, object_pairs_hook=worker.unique)
    if (not isinstance(config, dict) or config.get('model_name') != control.MUSE
            or config.get('backend') != 'hip' or config.get('arch') != 'muse-glimmer'
            or config.get('exe') != 'component:strata-glimmer'
            or config.get('before_load') or config.get('mcp_servers')
            or not isinstance(config.get('args'), list)
            or not all(isinstance(item, str) for item in config['args'])):
        raise Refused('invalid_registration')
    files = []
    for flag, pinned in (('--draft', control.DFLASH), ('--model', control.MUSE_WEIGHTS),
                         ('--mmproj', control.MUSE_PROJECTOR)):
        path = control.local_file(control.argument(config['args'], flag))
        if path.name != pinned[0] or path.stat().st_size != pinned[1]:
            raise Refused('unexpected_gguf')
        files.append((path.parent, pinned))
    return files


class MeasuredFiles(ExitStack):
    """Observe the worker's real blocking file reads without replacing its digest."""

    def __init__(self, observed, check):
        super().__init__()
        self.observed = observed
        self.check = check

    def enter_context(self, stream):
        handle = super().enter_context(stream)

        def readinto(buffer):
            self.check()
            count = handle.readinto(buffer)
            if count is None:
                raise Refused('incomplete_byte_accounting')
            self.observed['bytes_read'] += count
            return count

        return SimpleNamespace(fileno=handle.fileno, readable=handle.readable, readinto=readinto)


def measure(files, observed, check=lambda: None):
    """Time one client's verification and retain partial counts on failure."""
    observed.update(hold_calls=0, verified_files=0, bytes_read=0)
    start = time.perf_counter_ns()
    try:
        with MeasuredFiles(observed, check) as stack:
            for base, artifact in files:
                check()
                before = observed['bytes_read']
                observed['hold_calls'] += 1
                worker.hold(stack, base, *artifact)
                if observed['bytes_read'] - before != artifact[1]:
                    raise Refused('incomplete_byte_accounting')
                observed['verified_files'] += 1
            check()
    finally:
        observed['elapsed_ns'] = time.perf_counter_ns() - start


def synthetic_files(folder):
    """Stage small inputs and independently check rejection of wrong size and hash."""
    data = b'fictional verification input\n' * 16384
    files = []
    for name in ('draft', 'weights', 'projector'):
        content = name.encode() + data
        (folder / name).write_bytes(content)
        files.append((folder, (name, len(content), hashlib.sha256(content).hexdigest())))
    (folder / 'invalid').write_bytes(b'x')
    for size, digest in ((2, hashlib.sha256(b'x').hexdigest()), (1, '0' * 64)):
        with ExitStack() as stack:
            try:
                worker.hold(stack, folder, 'invalid', size, digest)
            except ValueError:
                continue
            raise Refused('invalid_fixture_accepted')
    return files


def main(argv=None):
    """Print one path-free JSON result and return nonzero on refusal or failure."""
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('--installed', action='store_true', help='Read the registered Muse GGUFs once')
    parser.add_argument('--tiles', type=int, choices=range(1, 7), default=6,
                        help='Project one client per page tile without repeating the reads')
    args = parser.parse_args(argv)
    report = dict(mode='installed_muse' if args.installed else 'synthetic',
                  byte_source='digest_input', passed=False, observed={})
    try:
        with ExitStack() as stack:
            if args.installed:
                report['host'] = {}
                check = host_guard(report['host'])
                measure(registered_files(stack), report['observed'], check)
            else:
                target = REPO / 'target'
                target.mkdir(exist_ok=True)
                if target.is_symlink() or target.is_junction():
                    raise Refused('unexpected_scratch_root')
                folder = stack.enter_context(tempfile.TemporaryDirectory(dir=target, prefix='verification-'))
                files = synthetic_files(Path(folder))
                report['synthetic_size_and_digest_rejected'] = True
                measure(files, report['observed'])
        report['projected'] = {
            mode: dict(clients=n, hold_calls=n * report['observed']['hold_calls'],
                       logical_bytes=n * report['observed']['bytes_read'])
            for mode, n in (('one_client', 1), ('fresh_per_tile', args.tiles))
        }
        report['passed'] = True
    except Refused as error:
        report['reason'] = str(error)
    except (OSError, ValueError, RuntimeError):
        report['reason'] = 'verification_failed' if report['observed'] else 'input_or_counters_unavailable'
    print(json.dumps(report, allow_nan=False))
    return 0 if report['passed'] else 1


if __name__ == '__main__':
    raise SystemExit(main())
