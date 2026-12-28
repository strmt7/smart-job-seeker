"""Windows-only AppContainer browser worker. Standard library; no network broker.

The first stdin line is a checksum-bound engine/content specification. Later
lines are CDP commands. Browser traffic stays inside a zero-capability token;
only its debugging pipe crosses the boundary. This is experimental until the
complete rehearsal boundary has been qualified. Never use it on real forms yet.
"""
from __future__ import annotations

import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path, PurePosixPath
import re
import select
import shutil
import socket
import stat
import subprocess
import sys
import time
import uuid

MAX_FRAME = 16 * 1024 * 1024
MAX_CONFIG = 1024 * 1024
WAIT_TIMEOUT = 0x102
# The isolated test workspace can observe a live rehearsal. Its lock, Job,
# profiles and recovery inventory must never overlap the application's.
WORKSPACE_UI = __name__ == '__main__' and sys.argv[1:] == ['--workspace-ui']
ROLE = 'WorkspaceUI' if WORKSPACE_UI else 'Rehearsal'
PREFIX = f'SmartJobseeker.{ROLE}.'
CONTENT_SUFFIXES = {'.html', '.htm', '.js', '.mjs', '.css', '.json', '.png', '.jpg',
                    '.jpeg', '.svg', '.gif', '.webp', '.ico', '.woff', '.woff2',
                    '.ttf', '.otf', '.pdf', '.webmanifest', '.txt'}


class WorkerError(RuntimeError):
    """Messages are fixed diagnostics, never browser payloads or applicant text."""


class RecoveryBusy(WorkerError):
    """An original owned process is still active; do not admit another job."""


def relative_path(value):
    """Validate a worker inventory member path.

    Args:
        value: Recorded relative path text.

    Returns:
        Validated relative PurePosixPath.

    Raises:
        WorkerError: Invalid inventory path.
    """
    if not isinstance(value, str) or not value or len(value) > 240:
        raise WorkerError('invalid_relative_path')
    parts = value.split('/')
    if any(not part or part in ('.', '..') or part.endswith((' ', '.')) or
           re.search(r'[\\:*?"<>|\x00-\x1f]', part) or
           re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\..*)?', part)
           for part in parts):
        raise WorkerError('invalid_relative_path')
    return PurePosixPath(value)


def parse_json(raw, limit):
    """Read one bounded and unambiguous JSON protocol value.

    Args:
        raw: Input frame bytes or text.
        limit: Maximum frame length.

    Returns:
        Parsed JSON value.

    Raises:
        WorkerError: Invalid, ambiguous or oversized protocol JSON.
    """
    if not raw or len(raw) > limit:
        raise WorkerError('protocol_size_limit')
    try:
        def invalid(_):
            raise ValueError('nonfinite')
        def finite(raw):
            value = float(raw)
            if not math.isfinite(value):
                raise ValueError('nonfinite')
            return value
        def unique(pairs):
            result = {}
            for key, value in pairs:
                if key in result:
                    raise ValueError('duplicate key')
                result[key] = value
            return result
        # json.loads(bytes) also accepts UTF-16/32. The pipe contract is UTF-8
        # only, so decode explicitly instead of accepting ambiguous encodings.
        decoded = raw.decode('utf-8', errors='strict') if isinstance(raw, bytes) else raw
        return json.loads(decoded, parse_constant=invalid, parse_float=finite, object_pairs_hook=unique)
    except (ValueError, UnicodeError, RecursionError):
        raise WorkerError('invalid_protocol_json') from None


def validate_command(value):
    """Check the existing worker command envelope.

    Args:
        value: Parsed caller command.

    Returns:
        False for the close command; True for an admitted command envelope.

    Raises:
        WorkerError: Invalid command shape or session identity.
    """
    if value == {'op': 'close'}:
        return False
    if (not isinstance(value, dict) or not {'id', 'method', 'params'} <= value.keys()
            or value.keys() - {'id', 'method', 'params', 'sessionId'}
            or type(value['id']) is not int or not 0 < value['id'] < 2**53
            or not isinstance(value['method'], str)
            or len(value['method']) > 128
            or not re.fullmatch(r'[A-Za-z][A-Za-z0-9]*\.[A-Za-z][A-Za-z0-9]*', value['method'])
            or not isinstance(value['params'], dict)):
        raise WorkerError('invalid_cdp_command')
    session = value.get('sessionId')
    if 'sessionId' in value and (not isinstance(session, str) or not session or
                                 len(session) > 512 or any(ord(c) < 32 for c in session)):
        raise WorkerError('invalid_cdp_session')
    return True


def manifest(value):
    """Validate a bounded file manifest and its inventory identities.

    Args:
        value: Recorded relative path-to-digest mapping.

    Returns:
        Original admitted mapping.

    Raises:
        WorkerError: Invalid manifest or duplicate identity.
    """
    if not isinstance(value, dict) or not value or len(value) > 4096:
        raise WorkerError('invalid_file_manifest')
    seen = set()
    for name, digest in value.items():
        relative_path(name)
        folded = name.casefold()
        if folded in seen or not isinstance(digest, str) or not re.fullmatch('[a-f0-9]{64}', digest):
            raise WorkerError('invalid_file_manifest')
        seen.add(folded)
    return value


def source_root(value):
    """Resolve the existing supplied ordinary source directory.

    Args:
        value: Absolute local source directory text.

    Returns:
        Resolved source Path.

    Raises:
        WorkerError: Root fails the source policy.
    """
    if not isinstance(value, str) or not Path(value).is_absolute():
        raise WorkerError('source_root_must_be_absolute')
    root = Path(value)
    if root.is_symlink() or getattr(root, 'is_junction', lambda: False)() or not root.is_dir():
        raise WorkerError('invalid_source_root')
    return root.resolve(strict=True)


def copy_verified(root, files, destination, budget, content=False, replay=False):
    """Copy the exact bounded verified inventory into a new owned directory.

    Args:
        root: Admitted source root.
        files: Expected relative paths and content digests.
        destination: New destination directory.
        budget: Maximum cumulative copied bytes.
        content: Whether content-specific file policy applies.
        replay: Whether replay-specific content policy applies.

    Returns:
        Total copied bytes after matching content identity.

    Raises:
        WorkerError: Inventory, file identity or budget failed.
        OSError: Source read or destination write failed.
    """
    files = manifest(files)
    actual = set()
    total = 0
    for path in root.rglob('*'):
        if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
            raise WorkerError('source_reparse_point')
        if path.is_file():
            name = path.relative_to(root).as_posix()
            relative_path(name)
            actual.add(name)
            total += path.stat().st_size
            if content and path.suffix.lower() not in CONTENT_SUFFIXES and not (replay and path.suffix.lower()=='.bin'):
                raise WorkerError('unsupported_snapshot_file')
            if len(actual) > 4096 or total > budget:
                raise WorkerError('source_copy_budget_exceeded')
    if actual != set(files):
        raise WorkerError('source_inventory_mismatch')
    if shutil.disk_usage(destination.parent).free < total + 1024**3:
        raise WorkerError('source_copy_disk_budget_unavailable')
    destination.mkdir()
    copied = 0
    for name in sorted(files):
        source = root.joinpath(*relative_path(name).parts)
        target = destination.joinpath(*relative_path(name).parts)
        target.parent.mkdir(parents=True, exist_ok=True)
        digest = hashlib.sha256()
        with source.open('rb') as incoming, target.open('xb') as outgoing:
            if not stat.S_ISREG(os.fstat(incoming.fileno()).st_mode):
                raise WorkerError('source_is_not_regular_file')
            while chunk := incoming.read(64 * 1024):
                copied += len(chunk)
                if copied > budget:
                    raise WorkerError('source_copy_budget_exceeded')
                digest.update(chunk)
                outgoing.write(chunk)
        if digest.hexdigest() != files[name]:
            raise WorkerError('source_hash_mismatch')
    return copied


P = ct.c_void_p
SIZE = ct.c_size_t


class Startup(ct.Structure):
    _fields_ = [('cb', wt.DWORD), ('reserved', wt.LPWSTR), ('desktop', wt.LPWSTR),
                ('title', wt.LPWSTR), ('x', wt.DWORD), ('y', wt.DWORD), ('xs', wt.DWORD),
                ('ys', wt.DWORD), ('xc', wt.DWORD), ('yc', wt.DWORD), ('fill', wt.DWORD),
                ('flags', wt.DWORD), ('show', wt.WORD), ('reserved2', wt.WORD),
                ('reservedPtr', P), ('stdin', wt.HANDLE), ('stdout', wt.HANDLE), ('stderr', wt.HANDLE)]


class Extended(ct.Structure):
    _fields_ = [('startup', Startup), ('attributes', P)]


class Process(ct.Structure):
    _fields_ = [('process', wt.HANDLE), ('thread', wt.HANDLE), ('pid', wt.DWORD), ('tid', wt.DWORD)]


class Capabilities(ct.Structure):
    _fields_ = [('sid', P), ('capabilities', P), ('count', wt.DWORD), ('reserved', wt.DWORD)]


class SidAndAttributes(ct.Structure):
    _fields_ = [('sid', P), ('attributes', wt.DWORD)]


class SecurityAttributes(ct.Structure):
    _fields_ = [('length', wt.DWORD), ('descriptor', P), ('inherit', wt.BOOL)]


class BasicLimits(ct.Structure):
    _fields_ = [('processTime', ct.c_longlong), ('jobTime', ct.c_longlong), ('flags', wt.DWORD),
                ('minWorking', SIZE), ('maxWorking', SIZE), ('processLimit', wt.DWORD),
                ('affinity', SIZE), ('priority', wt.DWORD), ('scheduling', wt.DWORD)]


class IoCounters(ct.Structure):
    _fields_ = [(name, ct.c_ulonglong) for name in
                ['readOps', 'writeOps', 'otherOps', 'readBytes', 'writeBytes', 'otherBytes']]


class Limits(ct.Structure):
    _fields_ = [('basic', BasicLimits), ('io', IoCounters), ('processMemory', SIZE),
                ('jobMemory', SIZE), ('peakProcess', SIZE), ('peakJob', SIZE)]


class Accounting(ct.Structure):
    _fields_ = [('userTime', ct.c_longlong), ('kernelTime', ct.c_longlong),
                ('periodUser', ct.c_longlong), ('periodKernel', ct.c_longlong),
                ('faults', wt.DWORD), ('total', wt.DWORD), ('active', wt.DWORD), ('terminated', wt.DWORD)]


class MemoryStatus(ct.Structure):
    _fields_ = [('length', wt.DWORD), ('load', wt.DWORD)] + [(name, ct.c_ulonglong) for name in
        ['total_physical', 'available_physical', 'total_page', 'available_page',
         'total_virtual', 'available_virtual', 'available_extended']]


class Windows:
    def __init__(self):
        """Initialize the Windows APIs and current account identity used by the isolated rehearsal owner.

        Returns:
            None; owns native API bindings and associated configuration.

        Raises:
            OSError: Required Windows APIs cannot be loaded.
        """
        if sys.platform != 'win32' or ct.sizeof(P) != 8:
            raise WorkerError('requires_64bit_windows')
        import msvcrt
        self.msvcrt = msvcrt
        self.kernel = ct.WinDLL('kernel32', use_last_error=True)
        self.userenv = ct.WinDLL('userenv', use_last_error=True)
        self.advapi = ct.WinDLL('advapi32', use_last_error=True)
        self.ole = ct.WinDLL('ole32', use_last_error=True)
        self.shell = ct.WinDLL('shell32', use_last_error=True)
        self._loopback_query = None
        declarations = [
            ('userenv', 'CreateAppContainerProfile', ct.c_long, [wt.LPCWSTR, wt.LPCWSTR, wt.LPCWSTR, P, wt.DWORD, ct.POINTER(P)]),
            ('userenv', 'DeleteAppContainerProfile', ct.c_long, [wt.LPCWSTR]),
            ('userenv', 'GetAppContainerFolderPath', ct.c_long, [wt.LPCWSTR, ct.POINTER(P)]),
            ('advapi', 'ConvertSidToStringSidW', wt.BOOL, [P, ct.POINTER(P)]),
            ('advapi', 'ConvertStringSecurityDescriptorToSecurityDescriptorW', wt.BOOL, [wt.LPCWSTR, wt.DWORD, ct.POINTER(P), P]),
            ('advapi', 'FreeSid', P, [P]),
            ('advapi', 'OpenProcessToken', wt.BOOL, [wt.HANDLE, wt.DWORD, ct.POINTER(wt.HANDLE)]),
            ('advapi', 'GetTokenInformation', wt.BOOL, [wt.HANDLE, wt.DWORD, P, wt.DWORD, ct.POINTER(wt.DWORD)]),
            ('advapi', 'EqualSid', wt.BOOL, [P, P]),
            ('advapi', 'GetSecurityDescriptorDacl', wt.BOOL, [P, ct.POINTER(wt.BOOL), ct.POINTER(P), ct.POINTER(wt.BOOL)]),
            ('advapi', 'SetNamedSecurityInfoW', wt.DWORD, [wt.LPWSTR, ct.c_int, wt.DWORD, P, P, P, P]),
            ('kernel', 'InitializeProcThreadAttributeList', wt.BOOL, [P, wt.DWORD, wt.DWORD, ct.POINTER(SIZE)]),
            ('kernel', 'UpdateProcThreadAttribute', wt.BOOL, [P, wt.DWORD, SIZE, P, SIZE, P, P]),
            ('kernel', 'DeleteProcThreadAttributeList', None, [P]),
            ('kernel', 'CreateProcessW', wt.BOOL, [wt.LPCWSTR, wt.LPWSTR, P, P, wt.BOOL, wt.DWORD, P, wt.LPCWSTR, P, ct.POINTER(Process)]),
            ('kernel', 'CreatePipe', wt.BOOL, [ct.POINTER(wt.HANDLE), ct.POINTER(wt.HANDLE), ct.POINTER(SecurityAttributes), wt.DWORD]),
            ('kernel', 'PeekNamedPipe', wt.BOOL, [wt.HANDLE, P, wt.DWORD, P, ct.POINTER(wt.DWORD), P]),
            ('kernel', 'SetHandleInformation', wt.BOOL, [wt.HANDLE, wt.DWORD, wt.DWORD]),
            ('kernel', 'CloseHandle', wt.BOOL, [wt.HANDLE]),
            ('kernel', 'ResumeThread', wt.DWORD, [wt.HANDLE]),
            ('kernel', 'WaitForSingleObject', wt.DWORD, [wt.HANDLE, wt.DWORD]),
            ('kernel', 'TerminateProcess', wt.BOOL, [wt.HANDLE, wt.UINT]),
            ('kernel', 'CreateJobObjectW', wt.HANDLE, [P, wt.LPCWSTR]),
            ('kernel', 'OpenJobObjectW', wt.HANDLE, [wt.DWORD, wt.BOOL, wt.LPCWSTR]),
            ('kernel', 'SetInformationJobObject', wt.BOOL, [wt.HANDLE, ct.c_int, P, wt.DWORD]),
            ('kernel', 'QueryInformationJobObject', wt.BOOL, [wt.HANDLE, ct.c_int, P, wt.DWORD, P]),
            ('kernel', 'TerminateJobObject', wt.BOOL, [wt.HANDLE, wt.UINT]),
            ('kernel', 'OpenProcess', wt.HANDLE, [wt.DWORD, wt.BOOL, wt.DWORD]),
            ('kernel', 'GetCurrentProcess', wt.HANDLE, []),
            ('kernel', 'GetProcessId', wt.DWORD, [wt.HANDLE]),
            ('kernel', 'GetProcessTimes', wt.BOOL, [wt.HANDLE, ct.POINTER(wt.FILETIME), ct.POINTER(wt.FILETIME), ct.POINTER(wt.FILETIME), ct.POINTER(wt.FILETIME)]),
            ('kernel', 'CreateDirectoryW', wt.BOOL, [wt.LPCWSTR, ct.POINTER(SecurityAttributes)]),
            ('kernel', 'MoveFileExW', wt.BOOL, [wt.LPCWSTR, wt.LPCWSTR, wt.DWORD]),
            ('kernel', 'IsProcessInJob', wt.BOOL, [wt.HANDLE, wt.HANDLE, ct.POINTER(wt.BOOL)]),
            ('kernel', 'LocalFree', P, [P]),
            ('kernel', 'GetProcessHeap', wt.HANDLE, []),
            ('kernel', 'HeapFree', wt.BOOL, [wt.HANDLE, wt.DWORD, P]),
            ('kernel', 'GlobalMemoryStatusEx', wt.BOOL, [ct.POINTER(MemoryStatus)]),
            ('kernel', 'CreateMutexW', wt.HANDLE, [P, wt.BOOL, wt.LPCWSTR]),
            ('kernel', 'ReleaseMutex', wt.BOOL, [wt.HANDLE]),
            ('ole', 'CoInitializeEx', ct.c_long, [P, wt.DWORD]),
            ('ole', 'CoUninitialize', None, []),
            ('ole', 'CoTaskMemFree', None, [P]),
            ('shell', 'SHGetKnownFolderPath', ct.c_long, [P, wt.DWORD, wt.HANDLE, ct.POINTER(P)]),
        ]
        for library, name, result, arguments in declarations:
            function = getattr(getattr(self, library), name)
            function.restype, function.argtypes = result, arguments
            setattr(self, name, function)
        token = wt.HANDLE()
        self.check(self.OpenProcessToken(self.GetCurrentProcess(), 8, ct.byref(token)), 'user_token_open_failed')
        try:
            used = wt.DWORD()
            self.GetTokenInformation(token, 1, None, 0, ct.byref(used))
            if not ct.sizeof(P) <= used.value <= 65536:
                raise WorkerError('user_token_size_invalid')
            buffer = ct.create_string_buffer(used.value)
            self.check(self.GetTokenInformation(token, 1, buffer, used, ct.byref(used)), 'user_token_query_failed')
            self.user_sid = self.sid_text(ct.cast(buffer, ct.POINTER(P)).contents.value)
        finally:
            self.CloseHandle(token)

    def local_appdata(self):
        # Recovery must agree with Windows' AppContainer storage location even
        # when the parent redirects its application environment.
        """Resolve the current account local application data directory.

        Returns:
            Validated existing local directory Path.

        Raises:
            WorkerError: Account directory cannot be resolved.
        """
        local_id = ct.create_string_buffer(
            uuid.UUID('F1B32785-6FBA-4FCF-9D55-7B8E7F157091').bytes_le, 16)
        location = P()
        if self.CoInitializeEx(None, 2) < 0:  # COINIT_APARTMENTTHREADED
            raise WorkerError('recovery_shell_initialization_failed')
        try:
            if self.SHGetKnownFolderPath(ct.byref(local_id), 0, None, ct.byref(location)) < 0 or not location.value:
                raise WorkerError('recovery_local_appdata_unavailable')
            local = Path(ct.wstring_at(location))
            if not local.is_absolute() or not local.is_dir():
                raise WorkerError('recovery_local_appdata_unavailable')
            return local.resolve(strict=True)
        finally:
            self.CoTaskMemFree(location)
            self.CoUninitialize()

    @staticmethod
    def check(value, diagnostic):
        """Check a native operation result and preserve its error diagnostic.

        Args:
            value: Native operation result.
            diagnostic: Operation label.

        Returns:
            Original successful native result.

        Raises:
            WorkerError: Native operation failed.
        """
        if not value:
            raise WorkerError(diagnostic + ':' + str(ct.get_last_error()))
        return value

    def token(self, process, sid):
        """Verify the owned process token against its expected isolated account identity.

        Args:
            process: Owned process handle.
            sid: Expected isolation identity.

        Returns:
            None when the token matches the required isolation policy.

        Raises:
            WorkerError: Token or isolation identity check failed.
        """
        token = wt.HANDLE()
        self.check(self.OpenProcessToken(process, 8, ct.byref(token)), 'token_open_failed')
        try:
            used, container = wt.DWORD(), wt.DWORD()
            self.check(self.GetTokenInformation(token, 29, ct.byref(container), ct.sizeof(container), ct.byref(used)), 'token_query_failed')
            if container.value != 1:
                raise WorkerError('token_is_not_appcontainer')
            for kind in [30, 31]:
                self.GetTokenInformation(token, kind, None, 0, ct.byref(used))
                if not 4 <= used.value <= 65536:
                    raise WorkerError('token_information_size_invalid')
                buffer = ct.create_string_buffer(used.value)
                self.check(self.GetTokenInformation(token, kind, buffer, used, ct.byref(used)), 'token_query_failed')
                if kind == 30 and ct.cast(buffer, ct.POINTER(wt.DWORD)).contents.value != 0:
                    raise WorkerError('token_has_capabilities')
                if kind == 31 and not self.EqualSid(ct.cast(buffer, ct.POINTER(P)).contents.value, sid):
                    raise WorkerError('token_appcontainer_identity_changed')
        finally:
            self.CloseHandle(token)

    def require_no_loopback_exemption(self, sid):
        """Read the OS exemption table for this exact AppContainer SID."""
        query = self._loopback_query
        if query is None:
            try:
                firewall = ct.WinDLL('FirewallAPI.dll', winmode=0x800)
                query = firewall.NetworkIsolationGetAppContainerConfig
            except (OSError, AttributeError):
                raise WorkerError('appcontainer_network_policy_unavailable') from None
            query.restype = wt.DWORD
            query.argtypes = [ct.POINTER(wt.DWORD), ct.POINTER(ct.POINTER(SidAndAttributes))]
            self._loopback_query = query
        heap = self.check(self.GetProcessHeap(), 'appcontainer_policy_heap_unavailable')
        count, entries = wt.DWORD(), ct.POINTER(SidAndAttributes)()
        error = query(ct.byref(count), ct.byref(entries))
        exempt = False
        invalid = bool(count.value and not entries)
        freed = True
        if entries:
            try:
                for index in range(count.value):
                    entry = entries[index].sid
                    if not entry:
                        invalid = True
                        continue
                    try:
                        if not error and self.EqualSid(entry, sid):
                            exempt = True
                    finally:
                        freed = bool(self.HeapFree(heap, 0, entry)) and freed
            finally:
                freed = bool(self.HeapFree(heap, 0, ct.cast(entries, P))) and freed
        if error:
            raise WorkerError('appcontainer_network_policy_query_failed:' + str(error))
        if invalid or not freed:
            raise WorkerError('appcontainer_network_policy_inventory_failed')
        if exempt:
            raise WorkerError('appcontainer_loopback_exemption_present')

    def sid_text(self, sid):
        """Convert the supplied native account identity into its string representation.

        Args:
            sid: Native account identity pointer.

        Returns:
            Account identity text; temporary native allocation is released.

        Raises:
            WorkerError: Identity conversion failed.
        """
        raw = P()
        self.check(self.ConvertSidToStringSidW(sid, ct.byref(raw)), 'sid_string_failed')
        try:
            return ct.wstring_at(raw)
        finally:
            self.LocalFree(raw)

    def identity(self, process):
        """Read the exact native process identity for owned lifecycle tracking.

        Args:
            process: Owned process handle.

        Returns:
            Process ID and exact creation-time string.

        Raises:
            WorkerError: Native process identity cannot be read.
        """
        created, exited, kernel, user = (wt.FILETIME() for _ in range(4))
        self.check(self.GetProcessTimes(process, ct.byref(created), ct.byref(exited), ct.byref(kernel), ct.byref(user)), 'process_time_query_failed')
        pid = self.GetProcessId(process)
        self.check(pid, 'process_identity_failed')
        return {'pid': pid, 'created': str((created.dwHighDateTime << 32) | created.dwLowDateTime)}

    def identity_alive(self, identity):
        """Check whether the exact recorded process identity is still active.

        Args:
            identity: Retained process ID and creation time.

        Returns:
            True only for a matching active process, or False when absent.
        """
        handle = self.OpenProcess(0x100000 | 0x1000, False, identity['pid'])
        if not handle:
            if ct.get_last_error() == 87:  # ERROR_INVALID_PARAMETER: no such PID.
                return False
            raise WorkerError('recovery_process_identity_unavailable')
        try:
            if self.identity(handle) != identity:
                return False  # Reused PID; never touch its new owner.
            result = self.WaitForSingleObject(handle, 0)
            if result not in (0, 258):
                raise WorkerError('recovery_process_wait_failed')
            return result == 258
        finally:
            self.CloseHandle(handle)

    def acquire_admission(self):
        """Acquire the existing exclusive account rehearsal admission.

        Returns:
            Owned mutex handle; caller releases and closes it.

        Raises:
            WorkerError: Admission is unavailable or already held.
        """
        handle = self.CreateMutexW(None, False, f'Global\\SmartJobseeker.{ROLE}Admission.' + self.user_sid)
        self.check(handle, 'rehearsal_admission_failed')
        # An abandoned mutex is acquired normally after its owning thread dies.
        result = self.WaitForSingleObject(handle, 0)
        if result not in (0, 0x80):
            self.CloseHandle(handle)
            raise WorkerError('another_rehearsal_is_active' if result == 258 else 'rehearsal_admission_failed')
        return handle

    def available_ram(self):
        """Read the current available physical memory observation.

        Returns:
            Available physical bytes.

        Raises:
            WorkerError: Native memory observation failed.
        """
        status = MemoryStatus()
        status.length = ct.sizeof(status)
        self.check(self.GlobalMemoryStatusEx(ct.byref(status)), 'memory_inspection_failed')
        return status.available_physical


def profile_id(name):
    """Extract the admitted rehearsal profile identity from its owned name.

    Args:
        name: Recorded profile name.

    Returns:
        Stable profile identity string.

    Raises:
        WorkerError: Profile name is invalid.
    """
    if not isinstance(name, str) or not re.fullmatch(re.escape(PREFIX) + '[a-f0-9]{32}', name):
        raise WorkerError('invalid_recovery_profile')
    return name[len(PREFIX):]


def job_name(user_sid, name):
    """Return the scoped identity of the owned Windows rehearsal job.

    Args:
        user_sid: Original account identity.
        name: Owned profile name.

    Returns:
        Scoped job identity text.

    Raises:
        WorkerError: Invalid profile identity.
    """
    return f'Global\\SmartJobseeker.{ROLE}Job.' + user_sid + '.' + profile_id(name)


def validate_identity(value):
    """Validate the recorded process identity for ownership comparison.

    Args:
        value: Recorded process identity data.

    Returns:
        Original admitted identity dictionary.

    Raises:
        WorkerError: Invalid process identity.
    """
    if (not isinstance(value, dict) or set(value) != {'pid', 'created'} or
            type(value['pid']) is not int or not 0 < value['pid'] <= 0xffffffff or
            not isinstance(value['created'], str) or not re.fullmatch('[1-9][0-9]{0,19}', value['created']) or
            int(value['created']) > 0xffffffffffffffff):
        raise WorkerError('invalid_recovery_identity')
    return value


def capture_scope(value):
    """Validate an optional original capture recovery reference.

    Args:
        value: Retained capture scope or None.

    Returns:
        Original admitted scope or None.

    Raises:
        WorkerError: Invalid recovery scope.
    """
    if value is not None and (not isinstance(value, str) or not re.fullmatch('[a-f0-9]{32}', value)):
        raise WorkerError('invalid_capture_recovery_scope')
    return value


def validate_receipt(value, user_sid):
    """Validate the recorded recovery receipt against its expected account and owned identities.

    Args:
        value: Recorded recovery receipt.
        user_sid: Expected account identity.

    Returns:
        Original admitted receipt.

    Raises:
        WorkerError: Receipt, scope or ownership identity is invalid.
    """
    keys = {'schema', 'mechanism', 'profile', 'user_sid', 'worker', 'browser', 'job'}
    if (not isinstance(value, dict) or set(value) not in (keys, keys | {'capture_scope'}) or type(value['schema']) is not int or
            value['schema'] != 1 or value['mechanism'] != 'windows-job-list-v1' or
            value['user_sid'] != user_sid):
        raise WorkerError('invalid_recovery_receipt')
    if 'capture_scope' in value and capture_scope(value['capture_scope']) is None:
        raise WorkerError('invalid_capture_recovery_scope')
    profile_id(value['profile'])
    validate_identity(value['worker'])
    if value['browser'] is not None:
        validate_identity(value['browser'])
    if value['job'] != job_name(user_sid, value['profile']):
        raise WorkerError('invalid_recovery_job')
    return value


def reject_reparse(path):
    """Reject a path that is not eligible for ordinary recovery traversal.

    Args:
        path: Existing path under review.

    Returns:
        None for an ordinary entry.

    Raises:
        WorkerError: Recovery reparse point detected.
    """
    if path.is_symlink() or getattr(path.lstat(), 'st_file_attributes', 0) & 0x400:
        raise WorkerError('recovery_reparse_point')


def bounded_entries(root):
    """List the bounded immediate recovery inventory.

    Args:
        root: Existing owned inventory directory.

    Returns:
        List of immediate entries.

    Raises:
        WorkerError: Inventory exceeds its bound.
    """
    result = []
    for entry in root.iterdir():
        if len(result) >= 256:
            raise WorkerError('recovery_inventory_budget_exceeded')
        result.append(entry)
    return result


def profile_usage(root, max_entries=10000, max_bytes=1024**3):
    """Bounded metadata-only walk; never follow a reparse point."""
    pending = [root]
    count = total = 0
    while pending:
        folder = pending.pop()
        try:
            reject_reparse(folder)
            with os.scandir(folder) as entries:
                for entry in entries:
                    count += 1
                    if count > max_entries:
                        raise WorkerError('profile_storage_entry_budget_exceeded')
                    try:
                        info = entry.stat(follow_symlinks=False)
                    except FileNotFoundError:
                        continue  # Browser temporary files may disappear.
                    if stat.S_ISLNK(info.st_mode) or getattr(info, 'st_file_attributes', 0) & 0x400:
                        raise WorkerError('profile_storage_reparse_point')
                    if stat.S_ISDIR(info.st_mode):
                        pending.append(Path(entry.path))
                    elif stat.S_ISREG(info.st_mode):
                        total += info.st_size
                        if total > max_bytes:
                            raise WorkerError('profile_storage_byte_budget_exceeded')
                    else:
                        raise WorkerError('unsupported_profile_storage_entry')
        except FileNotFoundError:
            if folder == root:
                raise WorkerError('profile_storage_unavailable') from None
    return total


class RecoveryState:
    """Private write-ahead ownership records. Never store applicant data here.

    Every caller must hold the per-user global admission mutex. Recovery can
    query old jobs/processes, but has no API that terminates a process by PID.
    """
    @staticmethod
    def directory(local):
        """Return the designated account-local rehearsal recovery state directory.

        Args:
            local: Current account local application data directory.

        Returns:
            Recovery directory Path.
        """
        return local / 'SmartJobseeker' / ('workspace-ui-state-v1' if WORKSPACE_UI else 'rehearsal-state-v1')

    @classmethod
    def has_scope(cls, local, scope):
        # The caller has drained the owning process tree. A different capture
        # can create its own records while this scope is checked.
        """Check whether the bounded recovery inventory includes the specified capture scope.

        Args:
            local: Current account local application data directory.
            scope: Retained capture identity.

        Returns:
            True when a matching recovery member is present.

        Raises:
            WorkerError: Recovery inventory is invalid.
        """
        root = cls.directory(local)
        try:
            for directory in (root.parent, root):
                reject_reparse(directory)
                if not directory.is_dir():
                    raise WorkerError('invalid_recovery_directory')
            return any(path.name.startswith(scope + '-') for path in bounded_entries(root))
        except FileNotFoundError:
            return False

    def __init__(self, api, local=None):
        """Initialize the current account recovery state owner.

        Args:
            api: Windows API owner.
            local: Optional verified current account local folder.

        Returns:
            None; initializes validated recovery directory.

        Raises:
            WorkerError: Recovery directory ownership is invalid.
        """
        self.api = api
        self.local = api.local_appdata() if local is None else local
        self.root = self.directory(self.local)
        parent = self.root.parent
        parent.mkdir(exist_ok=True)
        reject_reparse(parent)
        descriptor = P()
        api.check(api.ConvertStringSecurityDescriptorToSecurityDescriptorW(
            'D:P(A;OICI;FA;;;' + api.user_sid + ')(A;OICI;FA;;;SY)',
            1, ct.byref(descriptor), None), 'recovery_security_descriptor_failed')
        try:
            security = SecurityAttributes(ct.sizeof(SecurityAttributes), descriptor, False)
            if not api.CreateDirectoryW(str(self.root), ct.byref(security)) and ct.get_last_error() != 183:
                raise WorkerError('recovery_directory_create_failed')
            reject_reparse(self.root)
            present, defaulted, dacl = wt.BOOL(), wt.BOOL(), P()
            api.check(api.GetSecurityDescriptorDacl(descriptor, ct.byref(present), ct.byref(dacl), ct.byref(defaulted)), 'recovery_dacl_failed')
            if not present.value or not dacl:
                raise WorkerError('recovery_dacl_missing')
            # Protect this one application-owned directory, not the surrounding
            # user profile or unrelated application's data.
            if api.SetNamedSecurityInfoW(str(self.root), 1, 4 | 0x80000000, None, None, dacl, None):
                raise WorkerError('recovery_directory_protection_failed')
        finally:
            api.LocalFree(descriptor)

    def path(self, name, scope=None):
        """Return the exact recovery receipt path for the admitted profile and scope.

        Args:
            name: Owned profile name.
            scope: Optional retained capture scope.

        Returns:
            Scoped recovery receipt Path.

        Raises:
            WorkerError: Profile or scope is invalid.
        """
        prefix = (capture_scope(scope) + '-') if scope is not None else ''
        return self.root / (prefix + profile_id(name) + '.json')

    def save(self, value):
        """Persist the exact validated owned recovery receipt.

        Args:
            value: Current owned profile, process and scope receipt.

        Returns:
            None; publishes the matching receipt.

        Raises:
            WorkerError: Receipt identity is invalid.
            OSError: Receipt write failed.
        """
        validate_receipt(value, self.api.user_sid)
        if len(bounded_entries(self.root)) >= 256:
            raise WorkerError('recovery_inventory_budget_exceeded')
        path = self.path(value['profile'], value.get('capture_scope'))
        if path.exists():
            reject_reparse(path)
        temporary = self.root / (path.stem + '.' + uuid.uuid4().hex + '.tmp')
        raw = json.dumps(value, separators=(',', ':')).encode('utf-8')
        if len(raw) > 4096:
            raise WorkerError('recovery_record_budget_exceeded')
        with temporary.open('xb') as stream:
            stream.write(raw)
            stream.flush()
            os.fsync(stream.fileno())
        self.api.check(self.api.MoveFileExW(str(temporary), str(path), 1 | 8), 'recovery_record_commit_failed')

    def forget(self, name, scope=None):
        """Remove only the matching receipt after owned cleanup has completed.

        Args:
            name: Owned profile name.
            scope: Optional retained capture scope.

        Returns:
            None; removes the scoped record when present.

        Raises:
            OSError: Receipt removal failed.
        """
        path = self.path(name, scope)
        if path.exists():
            reject_reparse(path)
            path.unlink()

    def job_active(self, name):
        """Check whether the named owned rehearsal job still has active processes.

        Args:
            name: Owned job identity.

        Returns:
            True for active owned processes.

        Raises:
            WorkerError: Native job accounting cannot be verified.
        """
        handle = self.api.OpenJobObjectW(4, False, name)  # JOB_OBJECT_QUERY only.
        if not handle:
            if ct.get_last_error() == 2:
                return False
            raise WorkerError('recovery_job_unavailable')
        try:
            accounting = Accounting()
            self.api.check(self.api.QueryInformationJobObject(handle, 1, ct.byref(accounting), ct.sizeof(accounting), None), 'recovery_job_query_failed')
            return accounting.active != 0
        finally:
            self.api.CloseHandle(handle)

    def remove_profile(self, name):
        # Derive the only permitted location; receipt data never supplies paths.
        """Remove the exact verified inactive owned profile through the native owner.

        Args:
            name: Owned profile name.

        Returns:
            None after the profile is removed or already absent.

        Raises:
            WorkerError: Ownership, inventory or cleanup cannot be verified.
        """
        package = self.local / 'Packages' / name
        if package.exists():
            reject_reparse(package)
            scanned = 0
            for path in package.rglob('*'):
                reject_reparse(path)
                scanned += 1
                if scanned > 10000:
                    raise WorkerError('recovery_profile_inventory_budget_exceeded')
        result = self.api.DeleteAppContainerProfile(name)
        # ERROR_FILE_NOT_FOUND is an idempotent result for an uncreated profile.
        if result < 0 and (result & 0xffffffff) != 0x80070002:
            raise WorkerError('recovery_profile_delete_failed')
        if (package / 'AC').exists():
            raise WorkerError('recovery_profile_files_retained')

    def recover(self, scope=None):
        """Recover bounded inactive owned rehearsal records while retaining unknown or corrupt ownership.

        Args:
            scope: Optional exact capture recovery scope.

        Returns:
            Recovered and retained receipt counts.

        Raises:
            RecoveryBusy: An original process or job remains active.
            WorkerError: Recovery budget or inventory failed.
        """
        prefix = (capture_scope(scope) + '-') if scope is not None else None
        entries = bounded_entries(self.root)
        recovered = retained = 0
        deadline = time.monotonic() + 10
        for path in sorted(entries):
            if prefix is not None and not path.name.startswith(prefix):
                continue
            if time.monotonic() >= deadline:
                raise WorkerError('recovery_time_budget_exceeded')
            try:
                reject_reparse(path)
                if re.fullmatch('(?:[a-f0-9]{32}-)?[a-f0-9]{32}\\.[a-f0-9]{32}\\.tmp', path.name) and path.is_file():
                    # Uncommitted staging files cannot precede profile creation.
                    # With the admission mutex held no other writer is active.
                    path.unlink()
                    continue
                if not re.fullmatch('(?:[a-f0-9]{32}-)?[a-f0-9]{32}\\.json', path.name) or not path.is_file():
                    raise WorkerError('unknown_recovery_entry')
                with path.open('rb') as stream:
                    value = validate_receipt(parse_json(stream.read(4097), 4096), self.api.user_sid)
                recorded_scope = value.get('capture_scope')
                if path != self.path(value['profile'], recorded_scope) or (scope is not None and scope != recorded_scope):
                    raise WorkerError('recovery_record_name_mismatch')
                if self.api.identity_alive(value['worker']):
                    raise RecoveryBusy('recovery_worker_still_active')
                wait_until = min(deadline, time.monotonic() + 3)
                while self.job_active(value['job']) or (value['browser'] is not None and self.api.identity_alive(value['browser'])):
                    if time.monotonic() >= wait_until:
                        raise RecoveryBusy('recovery_browser_still_active')
                    time.sleep(.02)
                self.remove_profile(value['profile'])
                self.forget(value['profile'], recorded_scope)
                recovered += 1
            except RecoveryBusy:
                raise
            except (WorkerError, OSError, ValueError):
                # Unknown/corrupt ownership never authorizes deletion. Surface
                # the pending denominator without blocking independent work.
                retained += 1
        return {'recovered': recovered, 'retained': retained}


class Container:
    def __init__(self, api):
        """Initialize one owned rehearsal container and lifecycle state.

        Args:
            api: Windows API owner.

        Returns:
            None; initializes owned handles and cleanup state.
        """
        self.api, self.name = api, PREFIX + uuid.uuid4().hex
        self.sid, self.folder, self.job = P(), None, None
        self.process = Process()
        self.fds, self.child_fds = [], []
        self.read_fd = self.write_fd = None
        self.created = False
        self.admission = None
        self.checked_pids = set()
        self.state = None
        self.receipt = None
        self.recovery = {'recovered': 0, 'retained': 0}
        self.peak_commit = None

    def prepare(self, config):
        """Prepare the exact admitted isolated rehearsal engine and profile.

        Args:
            config: Validated rehearsal configuration.

        Returns:
            Verified engine binary and isolation identity.

        Raises:
            WorkerError: Ownership or preparation checks failed.
        """
        api = self.api
        self.admission = api.acquire_admission()
        self.state = RecoveryState(api)
        self.recovery = self.state.recover()
        return self.prepare_admitted(config)

    def prepare_admitted(self, config):
        """Create a fresh isolated profile after the owner has locked and recovered the account."""
        api = self.api
        scope = capture_scope(os.environ.get('WAYPOINT_REHEARSAL_CAPTURE_ID'))
        if api.available_ram() < 6 * 1024**3:
            raise WorkerError('rehearsal_requires_6_gib_available_ram')
        self.receipt = {'schema': 1, 'mechanism': 'windows-job-list-v1', 'profile': self.name,
                        'user_sid': api.user_sid, 'worker': api.identity(api.GetCurrentProcess()),
                        'browser': None, 'job': job_name(api.user_sid, self.name)}
        if scope is not None:
            self.receipt['capture_scope'] = scope
        self.state.save(self.receipt)
        if api.CreateAppContainerProfile(self.name, 'Smart Jobseeker rehearsal', 'Private offline browser rehearsal', None, 0, ct.byref(self.sid)) < 0:
            self.state.forget(self.name, scope)
            self.receipt = None
            raise WorkerError('profile_create_failed')
        self.created = True
        raw = P()
        api.check(api.ConvertSidToStringSidW(self.sid, ct.byref(raw)), 'profile_sid_failed')
        try:
            sid_text = ct.wstring_at(raw)
        finally:
            api.LocalFree(raw)
        location = P()
        if api.GetAppContainerFolderPath(sid_text, ct.byref(location)) < 0:
            raise WorkerError('profile_folder_failed')
        try:
            self.folder = Path(ct.wstring_at(location)).resolve()
        finally:
            api.CoTaskMemFree(location)
        expected = (self.state.local / 'Packages' / self.name / 'AC').resolve()
        if self.folder != expected:
            raise WorkerError('profile_folder_mismatch')
        api.require_no_loopback_exemption(self.sid)
        engine = self.folder / 'engine'
        copy_verified(source_root(config['engine_root']), config['engine_files'], engine, 600 * 1024**2)
        binary = engine / 'chrome-headless-shell.exe'
        if not binary.is_file() or not (engine / 'icudtl.dat').is_file():
            raise WorkerError('headless_engine_incomplete')
        return binary, sid_text

    def stage_content(self, config):
        """Stage the matching verified recorded content into the owned rehearsal profile.

        Args:
            config: Validated rehearsal configuration.

        Returns:
            Owned staged content directory.

        Raises:
            WorkerError: Content inventory, scope or identity failed.
        """
        content = self.folder / 'content'
        copy_verified(source_root(config['content_root']), config['content_files'], content, 64 * 1024**2, True, config['schema'] in (2,3))
        if 'attachments' in config:
            attachments = config['attachments']
            copy_verified(source_root(attachments['root']), attachments['files'],
                          self.folder / 'attachments', 10 * 1024**2, True)
        entry = str(relative_path(config['entry']))
        if entry not in config['content_files'] or Path(entry).suffix.lower() not in ('.html', '.htm'):
            raise WorkerError('invalid_snapshot_entry')
        return content

    def launch(self, binary, sid_text, *, hide_scrollbars=False):
        """Launch the verified browser with its existing isolated ownership and process budget.

        Args:
            binary: Verified browser executable.
            sid_text: Expected profile isolation identity.
            hide_scrollbars: Existing optional display setting.

        Returns:
            Owned read and write descriptors for the browser transport.

        Raises:
            WorkerError: Browser launch or ownership check failed.
        """
        api = self.api
        descriptor = P()
        api.check(api.ConvertStringSecurityDescriptorToSecurityDescriptorW(
            'D:(A;;GA;;;OW)(A;;GA;;;SY)(A;;GA;;;' + sid_text + ')S:(ML;;NW;;;LW)',
            1, ct.byref(descriptor), None), 'pipe_security_failed')
        try:
            security = SecurityAttributes(ct.sizeof(SecurityAttributes), descriptor, True)
            def pipe_pair():
                reader, writer = wt.HANDLE(), wt.HANDLE()
                api.check(api.CreatePipe(ct.byref(reader), ct.byref(writer), ct.byref(security), 65536), 'pipe_create_failed')
                try:
                    read_fd = api.msvcrt.open_osfhandle(reader.value, os.O_BINARY | os.O_RDONLY)
                except BaseException:
                    api.CloseHandle(reader); api.CloseHandle(writer)
                    raise
                self.fds.append(read_fd)
                try:
                    write_fd = api.msvcrt.open_osfhandle(writer.value, os.O_BINARY | os.O_WRONLY)
                except BaseException:
                    api.CloseHandle(writer)
                    raise
                self.fds.append(write_fd)
                return read_fd, write_fd
            child_read, self.write_fd = pipe_pair()
            self.read_fd, child_write = pipe_pair()
        finally:
            api.LocalFree(descriptor)
        self.child_fds = [child_read, child_write]
        for fd in self.fds:
            api.check(api.SetHandleInformation(api.msvcrt.get_osfhandle(fd), 1, int(fd in self.child_fds)), 'pipe_inheritance_failed')
        stderr = os.open(self.folder / 'browser-errors.log', os.O_BINARY | os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        self.fds.append(stderr)
        self.child_fds.append(stderr)
        os.set_handle_inheritable(api.msvcrt.get_osfhandle(stderr), True)
        handles = (wt.HANDLE * 3)(*(api.msvcrt.get_osfhandle(fd) for fd in self.child_fds))
        ct.set_last_error(0)
        job = api.CreateJobObjectW(None, self.receipt['job'])
        api.check(job, 'job_create_failed')
        if ct.get_last_error() == 183:
            api.CloseHandle(job)
            raise WorkerError('job_identity_already_exists')
        self.job = job
        limits = Limits()
        limits.basic.flags, limits.basic.processLimit = 0x2000 | 0x200 | 0x8 | 0x20, 16
        limits.basic.priority = 0x4000
        limits.jobMemory = 2 * 1024**3
        api.check(api.SetInformationJobObject(self.job, 9, ct.byref(limits), ct.sizeof(limits)), 'job_limits_failed')
        length = SIZE()
        api.InitializeProcThreadAttributeList(None, 3, 0, ct.byref(length))
        attributes = ct.create_string_buffer(length.value)
        api.check(api.InitializeProcThreadAttributeList(attributes, 3, 0, ct.byref(length)), 'attributes_initialize_failed')
        try:
            capabilities = Capabilities(self.sid, None, 0, 0)
            api.check(api.UpdateProcThreadAttribute(attributes, 0, 0x20009, ct.byref(capabilities), ct.sizeof(capabilities), None, None), 'security_attribute_failed')
            api.check(api.UpdateProcThreadAttribute(attributes, 0, 0x20002, handles, ct.sizeof(handles), None, None), 'handle_attribute_failed')
            jobs = (wt.HANDLE * 1)(self.job)
            # PROC_THREAD_ATTRIBUTE_JOB_LIST: membership is established by
            # CreateProcess itself, eliminating the later-assignment crash gap.
            api.check(api.UpdateProcThreadAttribute(attributes, 0, 0x2000d, jobs, ct.sizeof(jobs), None, None), 'atomic_job_attribute_failed')
            startup = Extended()
            startup.startup.cb, startup.startup.flags = ct.sizeof(startup), 0x101
            startup.startup.stdin, startup.startup.stdout, startup.startup.stderr = handles
            startup.attributes = ct.cast(attributes, P)
            args = [str(binary), '--headless=new', '--no-sandbox', '--no-first-run',
                    '--site-per-process',
                    '--enable-logging=stderr',
                    # Consistent full-tile rendering for exact screenshot checks in offline replay.
                    '--disable-partial-raster', '--num-raster-threads=1',
                    '--disable-gpu', '--disable-background-networking', '--disable-extensions', '--no-proxy-server',
                    '--disable-sync', '--no-default-browser-check', '--window-size=1280,900',
                    '--user-data-dir=' + str(self.folder / 'browser'), '--remote-debugging-pipe',
                    '--log-file=' + str(self.folder / 'browser-diagnostics.log'),
                    f'--remote-debugging-io-pipes={handles[0]},{handles[1]}', 'about:blank']
            if hide_scrollbars:
                # Match the scrollbar layout used when Chromium captures beyond the viewport.
                args.insert(-1, '--hide-scrollbars')
            command = ct.create_unicode_buffer(subprocess.list2cmdline(args))
            temp = self.folder / 'Temp'
            temp.mkdir(exist_ok=True)
            environment = {'SystemRoot': os.environ['SystemRoot'], 'WINDIR': os.environ['SystemRoot'],
                           'PATH': str(Path(os.environ['SystemRoot']) / 'System32'),
                           'LOCALAPPDATA': str(self.folder), 'APPDATA': str(self.folder),
                           'USERPROFILE': str(self.folder), 'TEMP': str(temp), 'TMP': str(temp)}
            environment['CHROME_LOG_FILE'] = str(self.folder / 'browser-diagnostics.log')
            block = ct.create_unicode_buffer('\0'.join(f'{key}={value}' for key, value in sorted(environment.items())) + '\0\0')
            api.check(api.CreateProcessW(str(binary), command, None, None, True,
                0x08000000 | 0x80000 | 4 | 0x400 | 0x4000, block, str(binary.parent),
                ct.byref(startup), ct.byref(self.process)), 'browser_create_failed')
            owned = wt.BOOL()
            api.check(api.IsProcessInJob(self.process.process, self.job, ct.byref(owned)), 'job_membership_failed')
            if not owned.value:
                raise WorkerError('browser_not_in_atomic_job')
            self.receipt['browser'] = api.identity(self.process.process)
            self.state.save(self.receipt)
            api.token(self.process.process, self.sid)
            if api.ResumeThread(self.process.thread) == 0xffffffff:
                raise WorkerError('browser_resume_failed')
            for fd in self.child_fds:
                os.close(fd)
                self.fds.remove(fd)
            self.child_fds = []
        finally:
            api.DeleteProcThreadAttributeList(attributes)

    def audit_children(self):
        # The job forbids breakaway. Verify the identity of every observed live
        # descendant as well as the suspended root; never kill by a loose PID.
        """Audit the owned job process inventory and isolation evidence.

        Returns:
            None; updates observations or raises on an unverified child.

        Raises:
            WorkerError: Owned child accounting or isolation check failed.
        """
        buffer = ct.create_string_buffer(8 + 128 * ct.sizeof(SIZE))
        self.api.check(self.api.QueryInformationJobObject(self.job, 3, buffer, ct.sizeof(buffer), None), 'job_inventory_failed')
        count = ct.cast(ct.addressof(buffer) + 4, ct.POINTER(wt.DWORD)).contents.value
        if count > 128:
            raise WorkerError('job_inventory_overflow')
        pids = (SIZE * count).from_address(ct.addressof(buffer) + 8)
        for pid in pids:
            handle = self.api.OpenProcess(0x1000, False, pid)
            if not handle:
                # A process may have exited since the snapshot; query again
                # before accepting that explanation.
                fresh = ct.create_string_buffer(ct.sizeof(buffer))
                self.api.check(self.api.QueryInformationJobObject(self.job, 3, fresh, ct.sizeof(fresh), None), 'job_inventory_failed')
                n = ct.cast(ct.addressof(fresh) + 4, ct.POINTER(wt.DWORD)).contents.value
                if n > 128 or pid in (SIZE * n).from_address(ct.addressof(fresh) + 8):
                    raise WorkerError('descendant_token_unavailable')
                continue
            try:
                owned = wt.BOOL()
                self.api.check(self.api.IsProcessInJob(handle, self.job, ct.byref(owned)), 'job_membership_failed')
                if owned.value:
                    self.api.token(handle, self.sid)
                    self.checked_pids.add(int(pid))
            finally:
                self.api.CloseHandle(handle)

    def available(self, fd):
        """Read availability on the owned browser pipe.

        Args:
            fd: Existing pipe descriptor.

        Returns:
            Available byte count, or None when closed.

        Raises:
            WorkerError: Native pipe observation failed.
        """
        available = wt.DWORD()
        if not self.api.PeekNamedPipe(self.api.msvcrt.get_osfhandle(fd), None, 0, None, ct.byref(available), None):
            if ct.get_last_error() in (109, 232):
                return None
            raise WorkerError('pipe_inspection_failed')
        return available.value

    def close(self):
        """Close owned resources and report any incomplete cleanup.

        Returns:
            List of cleanup errors; empty when all owned cleanup completed.
        """
        errors = []
        api = self.api
        if self.job:
            if not api.TerminateJobObject(self.job, 1):
                errors.append('job_termination_failed')
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                accounting = Accounting()
                if not api.QueryInformationJobObject(self.job, 1, ct.byref(accounting), ct.sizeof(accounting), None):
                    errors.append('job_shutdown_inventory_failed')
                    break
                if accounting.active == 0:
                    break
                time.sleep(.02)
            else:
                errors.append('job_shutdown_incomplete')
            observed_limits = Limits()
            if api.QueryInformationJobObject(self.job, 9, ct.byref(observed_limits), ct.sizeof(observed_limits), None):
                self.peak_commit = int(observed_limits.peakJob)
            api.CloseHandle(self.job)
            self.job = None
        if self.process.process:
            api.TerminateProcess(self.process.process, 1)
            if api.WaitForSingleObject(self.process.process, 3000) != 0:
                errors.append('browser_shutdown_incomplete')
            api.CloseHandle(self.process.process)
            self.process.process = None
        if self.process.thread:
            api.CloseHandle(self.process.thread)
            self.process.thread = None
        for fd in self.fds:
            try:
                os.close(fd)
            except OSError:
                errors.append('pipe_close_failed')
        self.fds = []
        if self.created:
            if not errors:
                try:
                    self.state.remove_profile(self.name)
                    self.state.forget(self.name, self.receipt.get('capture_scope'))
                    self.receipt = None
                    self.created = False
                except (WorkerError, OSError):
                    errors.append('profile_cleanup_incomplete')
            else:
                errors.append('profile_recovery_pending')
        if self.sid:
            api.FreeSid(self.sid)
            self.sid = P()
        if self.admission:
            api.ReleaseMutex(self.admission)
            api.CloseHandle(self.admission)
            self.admission = None
        return errors


def read_pipe(owner, fd, pending):
    """Read available bytes into the bounded pending protocol buffer.

    Args:
        owner: Owned worker pipe controller.
        fd: Read descriptor.
        pending: Mutable pending frame buffer.

    Returns:
        False if the pipe is unavailable, otherwise True.

    Raises:
        WorkerError: Pending frame exceeds its bound.
    """
    available = owner.available(fd)
    if available is None:
        return False
    if available:
        pending.extend(os.read(fd, min(available, 65536)))
    if len(pending) > MAX_FRAME:
        raise WorkerError('protocol_size_limit')
    return True


def frames(pending, separator):
    """Yield complete parsed frames and retain an incomplete tail.

    Args:
        pending: Mutable pending byte buffer.
        separator: Existing frame delimiter.

    Returns:
        Iterator of parsed complete protocol values.

    Raises:
        WorkerError: Malformed or oversized frame.
    """
    while separator in pending:
        end = pending.index(separator)
        raw = bytes(pending[:end])
        del pending[:end + 1]
        yield parse_json(raw, MAX_FRAME)


def send_cdp(owner, value):
    """Write one bounded protocol message to the owned browser pipe.

    Args:
        owner: Owned browser pipe controller.
        value: Existing protocol message.

    Returns:
        None after the complete write.

    Raises:
        WorkerError: Protocol frame or write failed.
    """
    wire = json.dumps(value, ensure_ascii=True, separators=(',', ':')).encode('ascii') + b'\0'
    if len(wire) > MAX_FRAME or os.write(owner.write_fd, wire) != len(wire):
        raise WorkerError('protocol_write_failed')


LOOPBACK_ERRORS = {
    'net::ERR_NETWORK_ACCESS_DENIED': 'access_denied',
    'net::ERR_CONNECTION_TIMED_OUT': 'connection_timed_out',
}


def attest_browser_loopback(owner, browser):
    """Probe direct loopback from a fresh tab before mounting content or replay."""
    deadline = time.monotonic() + 15
    command_id = 0

    def call(method, params, session=None, listener=None):
        nonlocal command_id
        command_id += 1
        command = {'id': command_id, 'method': method, 'params': params}
        if session is not None:
            command['sessionId'] = session
        send_cdp(owner, command)
        while time.monotonic() < deadline:
            if listener is not None and select.select([listener], [], [], 0)[0]:
                raise WorkerError('appcontainer_loopback_connection_observed')
            if not read_pipe(owner, owner.read_fd, browser):
                raise WorkerError('appcontainer_network_probe_pipe_closed')
            for response in frames(browser, b'\0'):
                if not isinstance(response, dict):
                    raise WorkerError('appcontainer_network_probe_invalid_reply')
                if 'id' not in response:
                    continue  # Navigation and target events can precede replies.
                if (response['id'] != command_id or response.get('sessionId') != session
                        or not isinstance(response.get('result'), dict) or 'error' in response):
                    raise WorkerError('appcontainer_network_probe_invalid_reply')
                return response['result']
            time.sleep(.005)
        phase = method if listener is None else (
            'ipv6' if listener.family == socket.AF_INET6 else 'ipv4'
        )
        raise WorkerError('appcontainer_network_probe_timed_out:' + phase)

    context = call('Target.createBrowserContext', {'disposeOnDetach': True}).get('browserContextId')
    if not isinstance(context, str) or not context:
        raise WorkerError('appcontainer_network_probe_context_unavailable')
    target = call('Target.createTarget', {
        'url': 'about:blank', 'browserContextId': context,
    }).get('targetId')
    if not isinstance(target, str) or not target:
        raise WorkerError('appcontainer_network_probe_target_unavailable')
    session = call('Target.attachToTarget', {'targetId': target, 'flatten': True}).get('sessionId')
    if not isinstance(session, str) or not session:
        raise WorkerError('appcontainer_network_probe_session_unavailable')

    def probe(family, address, authority):
        try:
            listener = socket.socket(family, socket.SOCK_STREAM)
        except OSError as error:
            if family == socket.AF_INET6 and getattr(error, 'winerror', None) == 10047:
                return 'loopback_unavailable'
            raise
        with listener:
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
            try:
                listener.bind((address, 0))
            except OSError as error:
                if family == socket.AF_INET6 and getattr(error, 'winerror', None) in (10047, 10049):
                    return 'loopback_unavailable'
                raise
            listener.listen(1)
            listener.settimeout(1)
            port = listener.getsockname()[1]
            # Positive control from the owner to the same live, exclusively
            # bound receiver. The confined browser supplies no test data.
            with socket.create_connection((address, port), timeout=1):
                connection, _ = listener.accept()
                connection.close()
            reply = call('Page.navigate', {'url': f'http://{authority}:{port}/isolation-check'},
                         session, listener)
            if select.select([listener], [], [], 0)[0]:
                raise WorkerError('appcontainer_loopback_connection_observed')
            result = LOOPBACK_ERRORS.get(reply.get('errorText'))
            if result is None or not reply.get('frameId') or reply.get('isDownload'):
                raise WorkerError('appcontainer_loopback_denial_unverified')
            return result

    ipv4 = probe(socket.AF_INET, '127.0.0.1', '127.0.0.1')
    ipv6 = probe(socket.AF_INET6, '::1', '[::1]')
    call('Target.disposeBrowserContext', {'browserContextId': context})
    inventory = call('Target.getBrowserContexts', {}).get('browserContextIds')
    if not isinstance(inventory, list) or context in inventory:
        raise WorkerError('appcontainer_network_probe_context_not_closed')
    owner.api.require_no_loopback_exemption(owner.sid)
    return {'loopback_exempt': False, 'ipv4': ipv4, 'ipv6': ipv6}


def emit(value):
    """Emit one bounded worker receipt to the caller.

    Args:
        value: Worker result or progress receipt.

    Returns:
        None after writing and flushing the record.

    Raises:
        WorkerError: Receipt exceeds its frame budget.
    """
    raw = json.dumps(value, ensure_ascii=True, separators=(',', ':')).encode('ascii')
    if len(raw) > MAX_FRAME:
        raise WorkerError('protocol_size_limit')
    sys.stdout.buffer.write(raw + b'\n')
    sys.stdout.buffer.flush()


def validate_config(config):
    """Validate the supplied rehearsal configuration envelope and bounded session inputs.

    Args:
        config: Parsed worker configuration.

    Returns:
        Original admitted configuration.

    Raises:
        WorkerError: Configuration or inventory scope is invalid.
    """
    required = {'schema', 'engine_root', 'engine_files', 'content_root', 'content_files', 'entry', 'seconds'}
    if (not isinstance(config, dict) or type(config.get('schema')) is not int
            or config['schema'] not in (1,2,3)
            or set(config) - {'attachments'} != required | ({'replay_manifest'} if config['schema'] in (2,3) else set())):
        raise WorkerError('invalid_worker_configuration')
    if WORKSPACE_UI and (config['schema'] != 1 or os.environ.get('WAYPOINT_REHEARSAL_CAPTURE_ID')):
        raise WorkerError('workspace_ui_requires_static_content')
    if 'attachments' in config:
        attachments = config['attachments']
        if (config['schema'] != 2 or not isinstance(attachments, dict)
                or set(attachments) != {'root', 'files'}
                or not isinstance(attachments['root'], str)):
            raise WorkerError('invalid_attachment_inventory')
        files = manifest(attachments['files'])
        if len(files) > 5 or any(not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9_.-]{0,95}\.pdf', name)
                                 for name in files):
            raise WorkerError('invalid_attachment_inventory')
    if config['schema'] in (2,3):
        name=str(relative_path(config['replay_manifest']))
        if not isinstance(config['content_files'], dict) or not name.endswith('.json') or name not in config['content_files']:
            raise WorkerError('invalid_replay_manifest')
    if type(config['seconds']) is not int or not 5 <= config['seconds'] <= 3600:
        raise WorkerError('invalid_session_budget')
    return config


def relay_delay(active, moved, previous):
    """Choose seconds until the next pipe check, retaining idle backoff without spinning.

    Only host commands admit a burst. Within one, drain available chunks and
    check for the reply immediately. Back off on each empty pass. Browser
    events alone cannot keep an idle worker in the high-frequency path.
    """
    if not active:
        return .005
    if moved:
        return 0
    return min(.005, max(.0001, previous * 2))


def run(owner=None, channel=None):
    """Run the owned isolated rehearsal and report its terminal cleanup outcome.

    Returns:
        None; emits progress, completion and cleanup evidence to the caller.

    Raises:
        WorkerError: Rehearsal or cleanup could not complete.
    """
    raw = channel.recv_bytes(MAX_CONFIG) if channel else sys.stdin.buffer.readline(MAX_CONFIG + 1)
    config = validate_config(parse_json(raw, MAX_CONFIG))
    if owner is None:
        owner = Container(Windows())
    api = owner.api

    def send_host(value):
        if channel is None:
            emit(value)
            return
        data = json.dumps(value, ensure_ascii=True, separators=(',', ':')).encode('ascii')
        if len(data) > MAX_FRAME:
            raise WorkerError('protocol_size_limit')
        channel.send_bytes(data)

    outcome = None
    cleanup = []
    min_available = None
    max_profile_bytes = 0
    archive = broker = replay_module = None
    policy_checks = 0

    def check_network_policy():
        nonlocal policy_checks
        api.require_no_loopback_exemption(owner.sid)
        policy_checks += 1

    def observe_replay_policy():
        owner.audit_children()
        check_network_policy()
        if api.WaitForSingleObject(owner.process.process, 0) != WAIT_TIMEOUT:
            raise WorkerError('replay_browser_liveness_unverified')
        return {'browser_pid': owner.process.pid, 'profile_name': owner.name,
                'manifest_sha256': archive.manifest_sha256,
                'sample': policy_checks, 'loopback_exempt': False}

    try:
        binary, sid_text = owner.prepare(config)
        owner.launch(binary, sid_text, hide_scrollbars=config['schema'] == 2)
        owner.audit_children()
        browser = bytearray()
        network_isolation = attest_browser_loopback(owner, browser)
        content = owner.stage_content(config)
        if config['schema'] in (2,3):
            spec=importlib.util.spec_from_file_location('smart_jobseeker_replay',Path(__file__).with_name('rehearsal_replay.py'))
            replay_module=importlib.util.module_from_spec(spec)
            spec.loader.exec_module(replay_module)
            archive=replay_module.Archive(content,config['replay_manifest'],config['content_files'],config['entry'])
        owner.audit_children()
        check_network_policy()
        if api.WaitForSingleObject(owner.process.process, 0) != WAIT_TIMEOUT:
            raise WorkerError('browser_liveness_unverified_before_ready')
        ready={'type': 'ready', 'schema': config['schema'], 'appcontainer': True, 'capabilities': 0,
              'network_isolation': network_isolation,
              'pid': owner.process.pid, 'content_root': str(content), 'entry': config['entry'],
              'entry_url': archive.entry_url if archive else (content / config['entry']).as_uri(),
              'profile_name': owner.name,
              'job_memory_limit': 2 * 1024**3,
              'recovered_profiles': owner.recovery['recovered'],
              'recovery_pending': owner.recovery['retained']}
        if archive:
            ready['replay']={'manifest_sha256':archive.manifest_sha256,'resources':len(archive.resources)}
        send_host(ready)
        def send(value):
            check_network_policy()
            send_cdp(owner, value)
        if archive:
            broker=replay_module.Broker(archive,send,send_host,discovery=config['schema']==3,
                                        network_isolation=network_isolation,
                                        observe_replay_policy=observe_replay_policy)
        host_fd = None if channel else sys.stdin.fileno()
        host = bytearray()
        deadline = time.monotonic() + config['seconds']
        audit_at = resource_at = storage_at = 0
        active_until = 0
        delay = 0
        closing = False
        while not closing:
            if time.monotonic() >= deadline:
                raise WorkerError('session_budget_exhausted')
            if time.monotonic() >= audit_at:
                owner.audit_children()
                audit_at = time.monotonic() + .1
            if time.monotonic() >= resource_at:
                check_network_policy()
                available_ram = api.available_ram()
                min_available = available_ram if min_available is None else min(min_available, available_ram)
                if available_ram < 2 * 1024**3:
                    raise WorkerError('host_memory_pressure')
                if (owner.folder / 'browser-errors.log').stat().st_size > 2 * 1024**2:
                    raise WorkerError('browser_diagnostic_budget_exceeded')
                log = owner.folder / 'browser-diagnostics.log'
                if log.exists() and log.stat().st_size > 2 * 1024**2:
                    raise WorkerError('browser_diagnostic_budget_exceeded')
                resource_at = time.monotonic() + .5
            if time.monotonic() >= storage_at:
                max_profile_bytes = max(max_profile_bytes, profile_usage(owner.folder))
                if shutil.disk_usage(owner.folder).free < 512 * 1024**2:
                    raise WorkerError('host_disk_pressure')
                storage_at = time.monotonic() + 2
            moved = False
            for fd, pending, separator, is_host in [
                (host_fd, host, b'\n', True), (owner.read_fd, browser, b'\0', False)
            ]:
                before = len(pending)
                if is_host and channel is not None:
                    if not channel.poll():
                        continue
                    pending.extend(channel.recv_bytes(MAX_FRAME))
                    pending.extend(b'\n')
                elif not read_pipe(owner, fd, pending):
                    closing = True
                    break
                moved |= len(pending) > before
                for value in frames(pending, separator):
                    if is_host:
                        if not validate_command(value):
                            closing = True
                            break
                        active_until = time.monotonic() + .05
                        if not broker or broker.host(value):
                            send(value)
                    else:
                        if not isinstance(value, dict):
                            raise WorkerError('invalid_browser_message')
                        if not broker or broker.browser(value):
                            send_host(value)
            delay = relay_delay(time.monotonic() < active_until, moved, delay)
            if delay and not closing:
                time.sleep(delay)
        check_network_policy()
    except (WorkerError, OSError, KeyError, TypeError, ValueError) as error:
        outcome = 'isolated_browser_operation_failed'
        if (isinstance(error, getattr(replay_module, 'ReplayError', ()))
                and re.fullmatch(r'[a-z][a-z0-9_-]{0,79}', str(error))):
            raise WorkerError(str(error)) from error
        raise
    finally:
        cleanup = owner.close()
        if cleanup:
            send_host({'type': 'worker_error', 'code': 'cleanup_incomplete', 'details': cleanup})
        elif outcome is None:
            send_host({'type': 'closed', 'cleanup_complete': True, 'audited_processes': len(owner.checked_pids),
                  'peak_job_commit_bytes': owner.peak_commit,
                  'maximum_sampled_profile_bytes': max_profile_bytes,
                  'minimum_sampled_available_ram_bytes': min_available})
    if cleanup:
        raise WorkerError('cleanup_incomplete')


if __name__ == '__main__':
    sys.setrecursionlimit(4096)
    try:
        if len(sys.argv) in (2, 3) and sys.argv[1] == '--recover':
            scope = capture_scope(sys.argv[2] if len(sys.argv) == 3 else None)
            api = Windows()
            local = api.local_appdata()
            result = {'recovered': 0, 'retained': 0}
            if scope is None or RecoveryState.has_scope(local, scope):
                admission = api.acquire_admission()
                try:
                    result = RecoveryState(api, local).recover(scope)
                finally:
                    api.ReleaseMutex(admission)
                    api.CloseHandle(admission)
            report = {'type': 'recovery', 'schema': 1, **result}
            if scope is not None:
                report['capture_scope'] = scope
            emit(report)
        elif sys.argv[1:] and not WORKSPACE_UI:
            raise WorkerError('unsupported_worker_arguments')
        else:
            run()
    except (WorkerError, OSError, KeyError, TypeError, ValueError) as error:
        code = str(error) if isinstance(error, WorkerError) else type(error).__name__
        try:
            emit({'type': 'worker_error', 'code': code[:160]})
        except (BrokenPipeError, OSError):
            pass
        raise SystemExit(1) from None
