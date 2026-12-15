"""Bounded artifact checks and process exit verification for native inference.

Standard library only. No model download, inference, credential access or
writes to model artifacts. Called through the owned native worker.
"""
from __future__ import annotations

import contextlib
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys
import time

GIB = 1024**3


def plain(path: Path, directory=False):
    """Check the expected ordinary local file or directory type.

    Args:
        path: Existing model path.
        directory: Whether the path must be a directory.

    Returns:
        File stat result for a matching ordinary entry.

    Raises:
        ValueError: Path type or reparse-point check failed.
        OSError: Path cannot be read.
    """
    info = path.lstat()
    if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
        raise ValueError('Model paths must not use reparse points')
    if not (stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode)):
        raise ValueError('Model path has the wrong file type')
    return info


def root(path):
    """Resolve the selected absolute local model root.

    Args:
        path: Selected local directory.

    Returns:
        Resolved directory Path.

    Raises:
        ValueError: The path is not an admitted local root.
        OSError: It cannot be resolved.
    """
    path = Path(path)
    drive = path.drive[4:] if path.drive.startswith('\\\\?\\') else path.drive
    if not path.is_absolute() or '..' in path.parts or (os.name == 'nt' and not re.fullmatch(r'[A-Za-z]:', drive)):
        raise ValueError('Model storage must use an absolute local folder')
    if os.name == 'nt' and not path.drive.startswith('\\\\?\\'):
        path = Path('\\\\?\\' + str(path))
    plain(path, True)
    resolved = path.resolve(strict=True)
    if os.name == 'nt' and not re.fullmatch(r'[A-Za-z]:', resolved.drive.removeprefix('\\\\?\\')):
        raise ValueError('Model storage must resolve to a local drive')
    return resolved


def under(base: Path, relative: str):
    """Resolve an existing model inventory member beneath its admitted root.

    Args:
        base: Resolved local model folder.
        relative: Inventory member name with slash-separated components.

    Returns:
        Validated existing Path within the root.

    Raises:
        ValueError: Relative path, type or containment is invalid.
    """
    parts = relative.split('/')
    if not parts or any(not p or p in ('.', '..') or any(c in p for c in '\\:*?"<>|') for p in parts):
        raise ValueError('Invalid model inventory path')
    path = base
    for index, part in enumerate(parts):
        path /= part
        plain(path, index < len(parts) - 1)
    if not path.resolve(strict=True).is_relative_to(base):
        raise ValueError('Model path escaped its folder')
    return path


def open_model_file(path, *, writable=False, create=False):
    """Open a regular file without following the final path or sharing writes."""
    if create and not writable:
        raise ValueError('Only a private output file can be created')
    access = os.O_RDWR if writable else os.O_RDONLY
    mode = 'r+b' if writable else 'rb'
    buffering = 0 if writable else -1
    if os.name != 'nt':
        flags = access | getattr(os, 'O_NOFOLLOW', 0)
        if create:
            flags |= os.O_CREAT | os.O_EXCL
        descriptor = os.open(path, flags, 0o600)
    else:
        import msvcrt
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        create_file = kernel.CreateFileW
        create_file.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
        create_file.restype = wintypes.HANDLE
        close = kernel.CloseHandle
        close.argtypes = [wintypes.HANDLE]
        close.restype = wintypes.BOOL
        desired = 0xC0000000 if writable else 0x80000000
        handle = create_file(str(path), desired, 0 if writable else 1, None, 1 if create else 3, 0x08200000, None)
        if handle == ctypes.c_void_p(-1).value:
            raise OSError('Model file could not be opened safely')
        try:
            descriptor = msvcrt.open_osfhandle(handle, access | os.O_BINARY)
        except BaseException:
            if not close(handle):
                raise OSError('Model file handle could not be closed') from None
            raise
    file = os.fdopen(descriptor, mode, buffering=buffering)
    info = os.fstat(file.fileno())
    if not stat.S_ISREG(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
        file.close()
        raise ValueError('Model file changed type while opening')
    return file


def reader(path):
    """Open an existing local model file for read-only access.

    Args:
        path: Admitted existing artifact path.

    Returns:
        Owned binary file handle; caller closes it.

    Raises:
        OSError: File cannot be opened.
    """
    return open_model_file(path)


def bounded(path, limit):
    """Read bounded nonempty model metadata.

    Args:
        path: Admitted metadata file.
        limit: Maximum permitted bytes.

    Returns:
        Metadata bytes within the supplied limit.

    Raises:
        ValueError: Data is absent or exceeds its budget.
    """
    with reader(path) as stream:
        data = stream.read(limit + 1)
    if not data or len(data) > limit:
        raise ValueError('Model metadata exceeds its bounds')
    return data


class ModelIntegrityError(ValueError):
    """The artifact has the expected file type but fails its content binding."""


def transfer(source, descriptor, deadline, destination=None, *, fingerprint=False):
    """Hash one exact-sized local artifact and optionally write a new copy.

    Args:
        source: Admitted source path.
        descriptor: Expected size and, unless fingerprinting, SHA-256.
        deadline: Monotonic verification deadline.
        destination: Optional new destination path.
        fingerprint: Require GGUF header and compute its identity instead of a pinned comparison.

    Returns:
        SHA-256 hex digest of the bytes read.

    Raises:
        ValueError: File size or GGUF identity is invalid.
        ModelIntegrityError: Content differs from the descriptor.
        TimeoutError: Byte or time budget reached.
    """
    digest = hashlib.sha256()
    count = 0
    with reader(source) as stream:
        if os.fstat(stream.fileno()).st_size != descriptor['size']:
            raise ValueError('Model file size changed')
        if fingerprint:
            if stream.read(4) != b'GGUF':
                raise ValueError('Both selected model files must be GGUF artifacts')
            stream.seek(0)
        with destination.open('xb') if destination else contextlib.nullcontext() as target:
            while data := stream.read(1024**2):
                count += len(data)
                if count > descriptor['size'] or time.monotonic() > deadline:
                    raise TimeoutError('Model preparation exceeded its byte or time budget')
                digest.update(data)
                if target:
                    target.write(data)
            if target:
                target.flush()
                os.fsync(target.fileno())
    sha256 = digest.hexdigest()
    if count != descriptor['size'] or (not fingerprint and sha256 != descriptor['sha256']):
        raise ModelIntegrityError('Model content does not match its manifest')
    return sha256


def model_files(request, pinned):
    """Validate the exact pair of model artifact descriptors and their local paths.

    Args:
        request: Worker request with two file descriptors.
        pinned: Whether each descriptor must contain the expected digest.

    Returns:
        Ordered pairs of validated file paths and descriptors.

    Raises:
        ValueError: Inventory, paths or total size are invalid.
    """
    files = request['files']
    if not isinstance(files, list) or len(files) != 2:
        raise ValueError('Expected a native model and projector')
    selected = []
    for item in files:
        fields = {'path', 'size', 'sha256'} if pinned else {'path', 'size'}
        if (not isinstance(item, dict) or set(item) != fields
                or not isinstance(item['path'], str)
                or (pinned and (not isinstance(item['sha256'], str) or not re.fullmatch('[a-f0-9]{64}', item['sha256'])))
                or type(item['size']) is not int or not 0 < item['size'] <= 20 * GIB):
            raise ValueError('Invalid native model artifact descriptor')
        path = Path(item['path'])
        selected.append((under(root(path.parent), path.name), item))
    if sum(item['size'] for _, item in selected) > 20 * GIB:
        raise ValueError('Native model artifacts exceed their verification budget')
    return selected


def verify_model_files(request):
    """Hash the two read-locked artifacts supplied by the native model owner."""
    selected = model_files(request, pinned=True)
    deadline = time.monotonic() + 600
    for path, item in selected:
        transfer(path, item, deadline)
    return {'verified': len(selected)}


def fingerprint_model_files(request):
    """Fingerprint the ordered read-locked local weights and vision projector.

    Args:
        request: Worker request with the two selected artifact descriptors.

    Returns:
        Receipt with the two SHA-256 digests in input order.

    Raises:
        ValueError: Invalid descriptor or GGUF content.
        TimeoutError: Shared verification deadline reached.
    """
    selected = model_files(request, pinned=False)
    deadline = time.monotonic() + 600
    return {'sha256': [transfer(path, item, deadline, fingerprint=True) for path, item in selected]}


@contextlib.contextmanager
def cache_lock(path):
    """Acquire an exclusive local model cache lock for the duration of its caller.

    Args:
        path: Lock file within the admitted directory.

    Returns:
        Context manager yielding while the lock is held.

    Raises:
        OSError: Lock cannot be acquired or opened.
    """
    if os.path.lexists(path):
        plain(path)
    with path.open('a+b') as lock:
        if os.fstat(lock.fileno()).st_size == 0:
            lock.write(b'0')
            lock.flush()
        lock.seek(0)
        if os.name == 'nt':
            import msvcrt
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def process_state(request):
    """Creation metadata can survive exit; a native wait signal proves exit."""
    if os.name != 'nt' or type(request['pid']) is not int or not 0 < request['pid'] <= 0xffffffff:
        raise ValueError('Native process inspection requires Windows and a valid PID')
    if type(request['created']) is not int or request['created'] <= 0:
        raise ValueError('Native process inspection requires its creation identity')
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    open_process = kernel.OpenProcess
    open_process.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    open_process.restype = wintypes.HANDLE
    times = kernel.GetProcessTimes
    times.argtypes = [wintypes.HANDLE, *([ctypes.POINTER(wintypes.FILETIME)] * 4)]
    times.restype = wintypes.BOOL
    wait = kernel.WaitForSingleObject
    wait.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    wait.restype = wintypes.DWORD
    exit_code = kernel.GetExitCodeProcess
    exit_code.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    exit_code.restype = wintypes.BOOL
    close = kernel.CloseHandle
    close.argtypes = [wintypes.HANDLE]
    close.restype = wintypes.BOOL
    handle = open_process(0x1000 | 0x00100000, False, request['pid'])
    if not handle:
        if ctypes.get_last_error() in (87, 1168):
            return {'pid': request['pid'], 'exited': True, 'reason': 'not_present'}
        raise OSError('Native process exit could not be inspected')
    try:
        created, exited, kernel_time, user_time = (wintypes.FILETIME() for _ in range(4))
        if not times(handle, ctypes.byref(created), ctypes.byref(exited), ctypes.byref(kernel_time), ctypes.byref(user_time)):
            raise OSError('Native process creation identity is unavailable')
        token = (created.dwHighDateTime << 32) | created.dwLowDateTime
        if token != request['created']:
            return {'pid': request['pid'], 'exited': True, 'reason': 'pid_reused'}
        state = wait(handle, 0)
        if state == 258:
            return {'pid': request['pid'], 'exited': False, 'reason': 'running'}
        if state != 0:
            raise OSError('Native process wait state is unavailable')
        code = wintypes.DWORD()
        if not exit_code(handle, ctypes.byref(code)):
            raise OSError('Native process exit code is unavailable')
        return {'pid': request['pid'], 'exited': True, 'reason': 'signaled', 'exit_code': code.value}
    finally:
        if not close(handle):
            raise OSError('Native process inspection handle could not be closed')


def dispatch(request):
    """Dispatch one validated local-model worker request to its owning action.

    Args:
        request: Worker request dictionary.

    Returns:
        Action-specific result receipt.

    Raises:
        ValueError: Unsupported action or request shape.
    """
    action = request.get('action')
    if action == 'verify-model-files' and set(request) == {'action', 'files'}:
        return verify_model_files(request)
    if action == 'fingerprint-model-files' and set(request) == {'action', 'files'}:
        return fingerprint_model_files(request)
    if action == 'process' and set(request) == {'action', 'pid', 'created'}:
        return process_state(request)
    raise ValueError('Unsupported model worker action')


def serve(handle_request, *, limit=16 * 1024):
    """Read one bounded JSON worker request and emit its result or sanitized error.

    Args:
        handle_request: Callable handling the parsed request.
        limit: Maximum input bytes selected by the embedded worker.

    Returns:
        None on success; writes a JSON response to stdout.

    Raises:
        SystemExit: Worker request or operation failed.
    """
    try:
        raw = sys.stdin.buffer.read(limit + 1)
        if not raw or len(raw) > limit:
            raise ValueError('Model worker request exceeds its bounds')
        request = json.loads(raw)
        if not isinstance(request, dict):
            raise ValueError('Invalid model worker request')
        print(json.dumps({'ok': True, 'result': handle_request(request)}))
    except (OSError, ValueError, KeyError, TypeError, TimeoutError) as error:
        if isinstance(error, OSError) and not isinstance(error, TimeoutError):
            message = f'Local model file operation failed (OS error {error.errno}); check the model folder'
        else:
            message = str(error)
        print(json.dumps({'ok': False, 'error': message[:600]}))
        sys.exit(1)


if __name__ == '__main__':
    serve(dispatch)
