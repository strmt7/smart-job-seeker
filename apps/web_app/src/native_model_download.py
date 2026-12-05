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
    """Check whether a model artifact URL belongs to the approved HTTPS sources.

    Args:
        url: Requested or redirected model URL.

    Returns:
        True for an admitted source under the existing policy.

    Raises:
        ValueError: URL authority or port is malformed.
    """
    parsed = urllib.parse.urlsplit(url)
    host = parsed.hostname or ''
    return (parsed.scheme == 'https' and parsed.port in (None, 443)
            and parsed.username is None and parsed.password is None
            and (host in {'huggingface.co', 'cdn-lfs.hf.co', 'cdn-lfs.huggingface.co', 'cas-bridge.xethub.hf.co'}
                 or host.endswith('.cdn.hf.co')))


class ArtifactRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, request, fp, code, message, headers, url):
        """Allow the standard redirect handler only after validating the new artifact destination.

        Args:
            request: Original artifact request.
            fp: Original response stream.
            code: Redirect response status.
            message: Response message.
            headers: Response headers.
            url: Redirect destination URL.

        Returns:
            Standard handler redirect request or None.

        Raises:
            ValueError: Redirect destination is outside the approved source policy.
        """
        if not approved_url(url):
            raise ValueError('The model source redirected outside the approved download hosts')
        return super().redirect_request(request, fp, code, message, headers, url)


class TransferInterrupted(Exception):
    """Some verified-range bytes may have reached the private partial file."""


def catalogue_parts(catalogue):
    """Validate the pinned model catalogue and its ordered paired descriptors.

    Args:
        catalogue: Reviewed model catalogue dictionary.

    Returns:
        The weights and projector descriptors in that order.

    Raises:
        ValueError: Catalogue identity, entries or total size are invalid.
    """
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
    """Require enough disk space for remaining model bytes and the existing reserve.

    Args:
        directory: Local staging filesystem path.
        remaining: Remaining artifact bytes.

    Returns:
        None when the space requirement is met.

    Raises:
        ValueError: Available space is below the required reserve.
    """
    if shutil.disk_usage(directory).free < remaining + DISK_RESERVE:
        raise ValueError('The model folder needs enough free space for the remaining files and a 2 GiB reserve')


def response_length(response, offset, full_size):
    """Validate the response metadata against the exact remaining pinned artifact range.

    Args:
        response: Open artifact response.
        offset: Existing partial-file byte count.
        full_size: Pinned total artifact size in bytes.

    Returns:
        Number of remaining bytes expected in the response.

    Raises:
        ValueError: Response range, length or encoding differs from the request.
    """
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
    """Transfer one bounded requested artifact range into an existing private partial file.

    Args:
        opener: Approved download opener.
        url: Pinned artifact URL.
        stream: Owned partial-file stream.
        part: Expected artifact descriptor.
        deadline: Monotonic transfer deadline.
        progress: Callback receiving total bytes for this part.
        directory: Staging directory for space checks.

    Returns:
        None when all remaining bytes were transferred; content verification remains separate.

    Raises:
        TransferInterrupted: Temporarily interrupted transfer.
        ValueError: Invalid response, unexpected size or deadline.
        OSError: Partial file write failed.
    """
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
    """Resume copying a selected existing local artifact into the private partial file.

    Args:
        path: Admitted local source path.
        stream: Owned partial output stream.
        part: Pinned artifact descriptor.
        deadline: Monotonic copy deadline.
        report: Callback receiving phase and byte count.
        directory: Private staging directory.

    Returns:
        None when the exact expected size is copied.

    Raises:
        ValueError: Source size or storage budget differs.
        TimeoutError: Deadline reached.
        OSError: Incomplete read or write.
    """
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
    """Check the retained catalogue record against the expected exact catalogue.

    Args:
        directory: Private model or staging directory.
        catalogue: Expected catalogue dictionary.

    Returns:
        None when records match.

    Raises:
        ValueError: The stored record is invalid or differs.
    """
    path = FILES['under'](directory, RECORD)
    if json.loads(FILES['bounded'](path, 4096)) != catalogue:
        raise ValueError('An unrecognized native model folder was preserved')


def check_inventory(directory, parts, staging):
    """Check staged or completed model directory membership.

    Args:
        directory: Private model directory.
        parts: Pinned artifact descriptors.
        staging: Whether partial artifacts are still permitted.

    Returns:
        None when inventory membership satisfies the expected state.

    Raises:
        ValueError: Unexpected or missing completed files.
    """
    expected = {RECORD, *(part['name'] for part in parts)}
    if staging:
        expected.update(part['name'] + '.partial' for part in parts)
    files = {entry.name for entry in directory.iterdir()}
    if not files <= expected or (not staging and files != expected):
        raise ValueError('The model folder contains unexpected or missing files')


def prepare_stage(root, catalogue):
    """Prepare or reopen only the matching private model staging transaction.

    Args:
        root: Admitted model cache root.
        catalogue: Expected pinned catalogue.

    Returns:
        Validated staging directory Path.

    Raises:
        ValueError: Directory identity or saved catalogue is not recognized.
    """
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
    """Return the retained byte count for one staged model artifact.

    Args:
        stage: Matching staging directory.
        part: Pinned artifact descriptor.

    Returns:
        Completed or partial byte count, or zero when absent.

    Raises:
        ValueError: Conflicting or oversized retained files.
    """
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
    """Verify a staged artifact against its pinned descriptor.

    Args:
        path: Admitted artifact path.
        part: Expected artifact size and digest.
        deadline: Monotonic verification deadline.

    Returns:
        True for a matching digest; False for content mismatch. Other failures propagate.

    Raises:
        TimeoutError: Verification deadline reached.
    """
    try:
        FILES['transfer'](path, part, deadline)
    except FILES['ModelIntegrityError']:
        return False
    return True


def stage_part(opener, catalogue, part, stage, deadline, report, source):
    """Prepare and verify one model part using the matching private transaction.

    Args:
        opener: Approved download opener for remote source, if used.
        catalogue: Expected catalogue.
        part: Pinned artifact descriptor.
        stage: Admitted staging directory.
        deadline: Shared monotonic setup deadline.
        report: Progress callback.
        source: Optional admitted local artifact path.

    Returns:
        None when the verified staged part is complete.

    Raises:
        ValueError: Source, staging or content verification failed.
        OSError: File operation failed.
    """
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
    """Verify an existing model pair or publish a newly verified private pair.

    Args:
        catalogue: Pinned model catalogue.
        directory: Selected local cache root.
        progress: Callback receiving phase, completed bytes and total bytes.
        opener: Optional approved model download opener.
        source: Optional reviewed local weights/projector paths.

    Returns:
        True when the already-installed pair was verified; False after publishing a new pair.

    Raises:
        ValueError: Catalogue, source, staging or content checks failed.
        OSError: Local file or cache operation failed.
    """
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
    """Read the bounded installer request and emit progress and terminal receipts.

    Returns:
        None on successful completion.

    Raises:
        SystemExit: Installer request or operation failed.
    """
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
