"""Install one pinned model pair in the app's private cache."""
import http.client
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import sys
import time
import urllib.error
import urllib.parse
import urllib.request


FILES = runpy.run_path(str(Path(__file__).with_name('local_model_worker.py')))
GIB = 1024**3
CHUNK = 1024**2
DISK_RESERVE = 2 * GIB
TRANSFER_TIMEOUT = 8 * 60 * 60
READ_TIMEOUT = 30
PROGRESS_BYTES = 64 * CHUNK
RECORD = 'catalogue.json'


def approved_url(url):
    parsed = urllib.parse.urlsplit(url)
    host = parsed.hostname or ''
    return (parsed.scheme == 'https' and parsed.port in (None, 443)
            and parsed.username is None and parsed.password is None
            and (host in {'huggingface.co', 'cdn-lfs.hf.co', 'cdn-lfs.huggingface.co', 'cas-bridge.xethub.hf.co'}
                 or host.endswith('.cdn.hf.co')))


class ArtifactRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, fp, code, message, headers, url):
        if not approved_url(url):
            raise ValueError('The model source redirected outside the approved download hosts')
        return super().redirect_request(request, fp, code, message, headers, url)


class TransferInterrupted(Exception):
    """Some verified-range bytes may have reached the private partial file."""


def catalogue_parts(catalogue):
    if (not isinstance(catalogue, dict)
            or set(catalogue) != {'schema', 'repository', 'revision', 'license', 'weights', 'projector'}
            or catalogue['schema'] != 1 or catalogue['repository'] != 'unsloth/Qwen3.8-27B-GGUF'
            or catalogue['license'] != 'Apache-2.0'
            or not isinstance(catalogue['revision'], str) or not re.fullmatch('[a-f0-9]{40}', catalogue['revision'])):
        raise ValueError('The native model catalogue is invalid')
    parts = [catalogue['weights'], catalogue['projector']]
    for part in parts:
        if (not isinstance(part, dict) or set(part) != {'name', 'size', 'sha256'}
                or not isinstance(part['name'], str)
                or not re.fullmatch(r'[A-Za-z0-9_.-]+\.gguf', part['name'])
                or len(part['name']) > 120 or part['name'].startswith('.')
                or type(part['size']) is not int or not 0 < part['size'] <= 20 * GIB
                or not isinstance(part['sha256'], str) or not re.fullmatch('[a-f0-9]{64}', part['sha256'])):
            raise ValueError('A native model artifact descriptor is invalid')
    if parts[0]['name'].lower() == parts[1]['name'].lower() or sum(p['size'] for p in parts) > 20 * GIB:
        raise ValueError('The model pair exceeds its installation limits')
    return parts


def check_space(directory, remaining=0):
    if shutil.disk_usage(directory).free < remaining + DISK_RESERVE:
        raise ValueError('The model folder needs enough free space for the remaining files and a 2 GiB reserve')


def response_length(response, offset, full_size):
    headers = response.headers
    encodings = headers.get_all('Content-Encoding', [])
    lengths = headers.get_all('Content-Length', [])
    ranges = headers.get_all('Content-Range', [])
    size = full_size - offset
    if (encodings not in ([], ['identity']) or lengths != [str(size)]
            or headers.get_all('Transfer-Encoding', [])):
        raise ValueError('The model source returned an unexpected transfer size or encoding')
    if response.status == 206:
        if ranges != [f'bytes {offset}-{full_size - 1}/{full_size}']:
            raise ValueError('The model source returned the wrong byte range')
    elif response.status != 200 or offset != 0 or ranges:
        raise ValueError('The model source did not honor the requested resume offset')
    return size


def stream_part(opener, url, stream, part, deadline, progress, directory):
    offset = stream.seek(0, os.SEEK_END)
    headers = {'Accept-Encoding': 'identity', 'User-Agent': 'Smart-Jobseeker-verified-model-setup'}
    if offset:
        headers['Range'] = f'bytes={offset}-'
    try:
        response = opener.open(urllib.request.Request(url, headers=headers), timeout=READ_TIMEOUT)
    except urllib.error.HTTPError as error:
        with error:
            if error.code in {408, 429, 500, 502, 503, 504}:
                raise TransferInterrupted('The model source temporarily refused the request') from None
            raise ValueError(f'The model source returned HTTP {error.code}') from None
    except (OSError, http.client.HTTPException) as error:
        raise TransferInterrupted('The model source connection was interrupted') from error
    with response:
        if not approved_url(response.url):
            raise ValueError('The model source ended outside the approved download hosts')
        remaining = response_length(response, offset, part['size'])
        next_space_check = offset
        while remaining:
            if time.monotonic() >= deadline:
                raise ValueError('The model installation reached its time limit. Start it again to resume')
            if offset >= next_space_check:
                check_space(directory)
                next_space_check = offset + PROGRESS_BYTES
            try:
                data = response.read(min(remaining + 1, CHUNK))
            except (OSError, http.client.HTTPException) as error:
                raise TransferInterrupted('The model download was interrupted') from error
            if not data:
                raise TransferInterrupted('The model download ended early')
            if len(data) > remaining:
                raise ValueError('The model source exceeded the pinned artifact size')
            if stream.write(data) != len(data):
                raise OSError('The partial model could not be written completely')
            offset += len(data)
            remaining -= len(data)
            progress(offset)


def copy_part(path, stream, part, deadline, report, directory):
    offset = stream.seek(0, os.SEEK_END)
    next_space_check = offset
    report('copying', offset)
    with FILES['reader'](path) as reader:
        if os.fstat(reader.fileno()).st_size != part['size']:
            raise ValueError('The existing Qwen file differs from its reviewed size')
        reader.seek(offset)
        while offset < part['size']:
            if time.monotonic() >= deadline:
                raise TimeoutError('The model copy exceeded its time limit')
            remaining = part['size'] - offset
            if offset >= next_space_check:
                check_space(directory, remaining)
                next_space_check = offset + PROGRESS_BYTES
            data = reader.read(min(remaining, CHUNK))
            if not data or stream.write(data) != len(data):
                raise OSError('The existing Qwen file could not be copied completely')
            offset += len(data)
            report('copying', offset)


def read_catalogue(directory, catalogue):
    path = FILES['under'](directory, RECORD)
    if json.loads(FILES['bounded'](path, 4096)) != catalogue:
        raise ValueError('An unrecognized native model folder was preserved')


def check_inventory(directory, parts, staging):
    expected = {RECORD, *(part['name'] for part in parts)}
    if staging:
        expected.update(part['name'] + '.partial' for part in parts)
    files = {entry.name for entry in directory.iterdir()}
    if not files <= expected or (not staging and files != expected):
        raise ValueError('The model folder contains unexpected or missing files')


def prepare_stage(root, catalogue):
    stage = root / ('.stage-' + catalogue['revision'])
    stage.mkdir(exist_ok=True)
    FILES['plain'](stage, True)
    if stage.resolve(strict=True).parent != root:
        raise ValueError('The native model staging folder changed')
    record = stage / RECORD
    if not os.path.lexists(record):
        if any(stage.iterdir()):
            raise ValueError('An unrecognized native model staging folder was preserved')
        with record.open('xb') as writer:
            writer.write(json.dumps(catalogue, sort_keys=True).encode())
            writer.flush()
            os.fsync(writer.fileno())
    read_catalogue(stage, catalogue)
    return stage


def staged_size(stage, part):
    complete = stage / part['name']
    partial = stage / (part['name'] + '.partial')
    if os.path.lexists(complete):
        if os.path.lexists(partial) or FILES['plain'](complete).st_size != part['size']:
            raise ValueError('A staged model file differs from the expected inventory')
        return part['size']
    if os.path.lexists(partial):
        size = FILES['plain'](partial).st_size
        if size > part['size']:
            raise ValueError('The partial model exceeds its pinned size')
        return size
    return 0


def verify(path, part, deadline):
    try:
        FILES['transfer'](path, part, deadline)
    except FILES['ModelIntegrityError']:
        return False
    return True


def stage_part(opener, catalogue, part, stage, deadline, report, source):
    complete = stage / part['name']
    if os.path.lexists(complete):
        if not verify(complete, part, deadline):
            raise ValueError('A complete staged model file failed verification and was preserved')
        return
    partial = stage / (part['name'] + '.partial')
    present = os.path.lexists(partial)
    if present:
        FILES['plain'](partial)
    url = f"https://huggingface.co/{catalogue['repository']}/resolve/{catalogue['revision']}/{part['name']}"
    with FILES['open_model_file'](partial, writable=True, create=not present) as stream:
        offset = stream.seek(0, os.SEEK_END)
        if os.fstat(stream.fileno()).st_nlink != 1 or offset > part['size']:
            raise ValueError('The partial model changed during setup')
        if source is not None:
            if offset < part['size']:
                copy_part(source, stream, part, deadline, report, stage)
        else:
            interrupted = 0
            while offset < part['size']:
                report('downloading', offset)
                try:
                    stream_part(opener, url, stream, part, deadline, lambda count: report('downloading', count), stage)
                except TransferInterrupted:
                    os.fsync(stream.fileno())
                    interrupted += 1
                    if interrupted >= 3 or time.monotonic() >= deadline:
                        raise ValueError('The download was interrupted. Start it again to resume') from None
                    time.sleep(interrupted)
                offset = stream.seek(0, os.SEEK_END)
        os.fsync(stream.fileno())
    report('verifying', part['size'])
    if not verify(partial, part, deadline):
        # Release only the rejected bytes in this app-owned transaction.
        with FILES['open_model_file'](partial, writable=True) as stream:
            if os.fstat(stream.fileno()).st_nlink != 1:
                raise ValueError('The partial model changed during setup')
            stream.truncate(0)
            os.fsync(stream.fileno())
        if source is not None:
            raise ValueError('The local copy failed SHA-256 verification. Check the source files or use the download option')
        raise ValueError('The download failed SHA-256 verification. Start it again to download this file')
    if os.path.lexists(complete):
        raise ValueError('The staged destination changed during model verification')
    partial.rename(complete)


def install(catalogue, directory, progress, opener=None, *, source=None):
    parts = catalogue_parts(catalogue)
    roles = ('weights', 'projector')
    if source is not None and (
            not isinstance(source, dict) or set(source) != set(roles)
            or any(not isinstance(value, str) or not value for value in source.values())):
        raise ValueError('Choose the weights and vision projector files')
    root = FILES['root'](directory)
    deadline = time.monotonic() + TRANSFER_TIMEOUT
    total = sum(part['size'] for part in parts)
    with FILES['cache_lock'](root / 'install.lock'):
        final = root / catalogue['revision']
        if os.path.lexists(final):
            FILES['plain'](final, True)
            read_catalogue(final, catalogue)
            check_inventory(final, parts, False)
            progress('verifying', total, total)
            if not all(verify(FILES['under'](final, part['name']), part, deadline) for part in parts):
                raise ValueError('The installed model failed verification and was preserved')
            return True
        inputs = {}
        if source is not None:
            try:
                for role, part in zip(roles, parts):
                    path = Path(source[role])
                    path = FILES['under'](FILES['root'](path.parent), path.name)
                    if path.stat().st_size != part['size']:
                        raise ValueError('A selected Qwen file differs from its reviewed size')
                    inputs[role] = path
            except FileNotFoundError:
                raise ValueError('A selected Qwen file could not be found') from None
        else:
            opener = opener or urllib.request.build_opener(urllib.request.ProxyHandler({}), ArtifactRedirect())
        stage = prepare_stage(root, catalogue)
        check_inventory(stage, parts, True)
        sizes = [staged_size(stage, part) for part in parts]
        check_space(root, total - sum(sizes))
        for index, (role, part) in enumerate(zip(roles, parts)):
            verified_bytes = sum(candidate['size'] for candidate in parts[:index])
            ahead = sum(sizes[index + 1:])
            last_report = -PROGRESS_BYTES
            reported_phase = None

            def report(phase, count):
                nonlocal last_report, reported_phase
                count += verified_bytes + ahead
                if count - last_report >= PROGRESS_BYTES or reported_phase != phase:
                    progress(phase, count, total)
                    last_report, reported_phase = count, phase

            stage_part(opener, catalogue, part, stage, deadline, report, inputs.get(role))
        progress('verifying', total, total)
        check_inventory(stage, parts, False)
        if os.path.lexists(final):
            raise ValueError('Another model installation published this revision')
        stage.rename(final)
        return False


def main():
    try:
        raw = sys.stdin.buffer.read(16385)
        if not raw or len(raw) > 16384:
            raise ValueError('The model installer request exceeds its bounds')
        request = json.loads(raw)
        if not isinstance(request, dict) or set(request) != {'catalogue', 'directory', 'source'}:
            raise ValueError('The model installer request is invalid')
        def progress(phase, completed, total):
            print(json.dumps({'phase': phase, 'completed': completed, 'total': total}), flush=True)
        existed = install(request['catalogue'], request['directory'], progress, source=request['source'])
        print(json.dumps({'ok': True, 'already_installed': existed}), flush=True)
    except (ValueError, KeyError, TypeError) as error:
        print(json.dumps({'ok': False, 'error': str(error)[:400]}), flush=True)
        raise SystemExit(1)
    except TimeoutError:
        print(json.dumps({'ok': False, 'error': 'Model verification reached its time limit. Start it again to resume'}), flush=True)
        raise SystemExit(1)
    except OSError:
        print(json.dumps({'ok': False, 'error': 'The model files could not be read or written. Check the drives and folder access'}), flush=True)
        raise SystemExit(1)


if __name__ == '__main__':
    main()
