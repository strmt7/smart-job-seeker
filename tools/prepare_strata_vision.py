"""Verify a shared Strata projector or resume its installation under target."""
import argparse
import os
from pathlib import Path
import runpy
import sys
import time
import urllib.request

REPO = Path(__file__).resolve().parents[1]
SOURCE = REPO / 'apps/web_app/src'
DOWNLOAD = runpy.run_path(str(SOURCE / 'native_model_download.py'))
FILES = DOWNLOAD['FILES']
VISION = runpy.run_path(str(SOURCE / 'strata_runtime.py'))['VISION']
PACK = {'repository': 'nokeepai/Qwen4-35B-A3B-Unbound-Strata',
        'revision': 'f8dbaf25e718a8d18cd386de8bc4e103eba79b3e'}


def prepare(directory, *, download=False):
    """Return a verified directory. Never download into the user-supplied pack."""
    name, size, sha256 = VISION
    part = dict(name=name, size=size, sha256=sha256)
    deadline = time.monotonic() + 1800
    shared = FILES['root'](directory)
    if os.path.lexists(shared / name):
        FILES['transfer'](FILES['under'](shared, name), part, deadline)
        return directory
    cache = REPO / 'target' / ('strata-vision-' + sha256)
    if not os.path.lexists(cache / name) and not download:
        raise ValueError('Vision weights missing. Pass --download to install the pinned projector.')
    cache.parent.mkdir(exist_ok=True)
    FILES['root'](cache.parent)
    cache.mkdir(exist_ok=True)
    stage = FILES['root'](cache)
    with FILES['cache_lock'](stage / 'install.lock'):
        if os.path.lexists(stage / name):
            FILES['transfer'](FILES['under'](stage, name), part, deadline)
        elif download:
            DOWNLOAD['check_space'](stage, size - DOWNLOAD['staged_size'](stage, part))
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), DOWNLOAD['ArtifactRedirect']())
            DOWNLOAD['stage_part'](opener, PACK, part, stage, deadline, report, None)
        else:
            raise ValueError('The verified projector is no longer available')
    return cache


def report(phase, count):
    """Keep the one-line path on stdout usable from PowerShell."""
    if phase == 'verifying' or count % DOWNLOAD['PROGRESS_BYTES'] == 0:
        print(f'{phase} {count}/{VISION[1]} bytes', file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pack', type=Path, required=True, help='Existing absolute model directory')
    parser.add_argument('--download', action='store_true', help='Fetch missing weights into the private cache')
    args = parser.parse_args()
    try:
        print(prepare(args.pack, download=args.download))
    except (OSError, ValueError) as error:
        raise SystemExit(f'Strata vision setup failed: {error}') from None


if __name__ == '__main__':
    main()
