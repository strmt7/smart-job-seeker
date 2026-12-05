"""Read the verified LibreOffice archive using Windows' data extraction APIs."""

from contextlib import closing, contextmanager
import ctypes
from ctypes import wintypes
import os
import re

MAX_FILES = 50000
MAX_BYTES = 2 * 1024**3
MAX_CAB_BYTES = 512 * 1024**2
LOAD_LIBRARY_SEARCH_SYSTEM32 = 0x0800
ERROR_NO_MORE_ITEMS = 259
FILEOP_ABORT = 0
FILEOP_DOIT = 1
FILEOP_SKIP = 2
SPFILENOTIFY_FILEINCABINET = 17
SPFILENOTIFY_NEEDNEWCABINET = 18
ERROR_INVALID_DATA = 13
MAX_PATH = 260
# Conditions from Microsoft's runtime merge modules. The distribution
# contains both architectures, so the x64 image omits the ARM64 alternatives.
ARM64_RUNTIME = re.compile(r'\(ARM64CHECK\.[0-9A-F_]+ = "ARM64"\) AND \(VC_REDIST=1\)')


class Database:
    """A read-only MSI database. Handles belong to the calling process."""

    def __init__(self, path):
        """Initialize read-only Windows MSI API bindings for one verified archive.

        Args:
            path: Existing verified MSI file path.

        Returns:
            None; the database is opened only on context entry.

        Raises:
            OSError: Required Windows library could not be loaded.
        """
        self.api = ctypes.WinDLL('msi.dll', winmode=LOAD_LIBRARY_SEARCH_SYSTEM32)
        handle = wintypes.UINT
        string = wintypes.LPCWSTR
        number = ctypes.POINTER(wintypes.UINT)
        signatures = {
            'MsiOpenDatabaseW': (handle, [string, string, number]),
            'MsiDatabaseOpenViewW': (handle, [handle, string, number]),
            'MsiViewExecute': (handle, [handle, handle]),
            'MsiViewFetch': (handle, [handle, number]),
            'MsiRecordGetInteger': (ctypes.c_int, [handle, handle]),
            'MsiRecordGetStringW': (handle, [handle, handle, wintypes.LPWSTR, number]),
            'MsiRecordReadStream': (handle, [handle, handle, ctypes.c_void_p, number]),
            'MsiCloseHandle': (handle, [handle]),
        }
        for name, (result, arguments) in signatures.items():
            function = getattr(self.api, name)
            function.restype = result
            function.argtypes = arguments
        self.path = path
        self.handle = handle()
        self.buffer = ctypes.create_unicode_buffer(1024)

    @staticmethod
    def check(code, operation):
        """Convert a nonzero Windows MSI status into an operation failure.

        Args:
            code: Native status code.
            operation: Operation label.

        Returns:
            None for success.

        Raises:
            ValueError: Native operation failed.
        """
        if code:
            raise ValueError(f'LibreOffice archive {operation} failed ({code})')

    def __enter__(self):
        # MSIDBOPEN_READONLY is NULL. Opening a database does not open an
        # installation session or execute any actions from the MSI tables.
        """Open the archive database in read-only mode.

        Returns:
            The opened database wrapper.

        Raises:
            ValueError: Native database open failed.
        """
        self.check(self.api.MsiOpenDatabaseW(str(self.path), None, ctypes.byref(self.handle)), 'open')
        return self

    def __exit__(self, *_):
        """Close the owned MSI database handle.

        Args:
            _: Context exit details, not used.

        Returns:
            None.
        """
        self.api.MsiCloseHandle(self.handle)

    @contextmanager
    def records(self, statement):
        """Open and execute a read-only MSI query with owned view and record handles.

        Args:
            statement: Existing bounded MSI query.

        Returns:
            Context manager yielding the bounded record iterator.

        Raises:
            ValueError: Native query or record read failed.
        """
        view = wintypes.UINT()
        self.check(self.api.MsiDatabaseOpenViewW(self.handle, statement, ctypes.byref(view)), 'view')
        try:
            self.check(self.api.MsiViewExecute(view, 0), 'query')
            with closing(self._rows(view)) as records:
                yield records
        finally:
            self.api.MsiCloseHandle(view)

    def _rows(self, view):
        for index in range(MAX_FILES + 1):
            record = wintypes.UINT()
            status = self.api.MsiViewFetch(view, ctypes.byref(record))
            if status == ERROR_NO_MORE_ITEMS:
                return
            self.check(status, 'row read')
            try:
                if index == MAX_FILES:
                    raise ValueError('LibreOffice archive table exceeds its row limit')
                yield record
            finally:
                self.api.MsiCloseHandle(record)

    def string(self, record, field):
        """Read one bounded MSI record string field.

        Args:
            record: Owned MSI record handle.
            field: One-based field number.

        Returns:
            Text from the reusable native buffer.

        Raises:
            ValueError: Native field read failed.
        """
        size = wintypes.UINT(len(self.buffer))
        self.check(self.api.MsiRecordGetStringW(record, field, self.buffer, ctypes.byref(size)), 'text read')
        return self.buffer.value

    def rows(self, statement, layout):
        """Collect bounded typed MSI query rows.

        Args:
            statement: Existing MSI query.
            layout: Field type sequence, s for text and i for integer.

        Returns:
            List of row tuples in query order.

        Raises:
            ValueError: Native query or row limit failed.
        """
        readers = {'s': self.string, 'i': self.api.MsiRecordGetInteger}
        with self.records(statement) as records:
            return [tuple(readers[kind](record, field)
                          for field, kind in enumerate(layout, 1)) for record in records]

    def copy_stream(self, name, destination):
        """Copy the named embedded cabinet stream to a newly created local file.

        Args:
            name: Cabinet stream name.
            destination: New output file path.

        Returns:
            None; writes only the selected matching stream.

        Raises:
            ValueError: Stream missing or read invalid.
            OSError: Output creation or write failed.
        """
        with self.records('SELECT `Name`, `Data` FROM `_Streams`') as records:
            for record in records:
                if self.string(record, 1) == name:
                    self._write_stream(record, destination)
                    return
        raise ValueError('The LibreOffice archive is missing its embedded cabinet')

    def _write_stream(self, record, destination):
        size = wintypes.UINT(0)
        read = self.api.MsiRecordReadStream
        self.check(read(record, 2, None, ctypes.byref(size)), 'cabinet size')
        remaining = size.value
        if not 0 < remaining <= MAX_CAB_BYTES:
            raise ValueError('The LibreOffice cabinet exceeds its size budget')
        buffer = ctypes.create_string_buffer(1024 * 1024)
        with destination.open('xb') as output:
            while remaining:
                size.value = min(remaining, len(buffer))
                self.check(read(record, 2, buffer, ctypes.byref(size)), 'cabinet read')
                if not 0 < size.value <= remaining:
                    raise ValueError('The LibreOffice cabinet stream is incomplete')
                output.write(memoryview(buffer)[:size.value])
                remaining -= size.value


def long_name(value):
    """Select the long name from a pinned MSI short/long name field.

    Args:
        value: MSI file or directory name.

    Returns:
        Validated final name component.

    Raises:
        ValueError: The field is malformed or contains path separators.
    """
    names = value.split('|')
    if len(names) > 2 or not all(names) or '/' in value or '\\' in value:
        raise ValueError('The LibreOffice archive contains an invalid file or directory name')
    return names[-1]


def source_directory(identifier, directories, cached):
    """Resolve the MSI source directory chain and cache each resolved prefix.

    Args:
        identifier: Directory row ID.
        directories: Mapping of IDs to parent and MSI name fields.
        cached: Mutable mapping of already resolved directory tuples.

    Returns:
        Resolved relative path-component tuple.

    Raises:
        ValueError: Missing, cyclic or excessively deep directory hierarchy.
    """
    chain = {}
    while identifier not in cached:
        if identifier not in directories or identifier in chain or len(chain) >= 64:
            raise ValueError('The LibreOffice archive has an invalid directory hierarchy')
        parent, names = directories[identifier]
        source = long_name(names.split(':', 1)[-1])
        chain[identifier] = source
        identifier = parent
    parts = cached[identifier]
    for identifier, name in reversed(chain.items()):
        if name != '.':
            parts = (*parts, name)
        cached[identifier] = parts
    return parts


def projection(database, check_path):
    """Resolve the pinned cabinet's MSI File, Component and Directory rows."""
    media = database.rows('SELECT `DiskId`, `LastSequence`, `Cabinet` FROM `Media`', 'iis')
    if len(media) != 1 or media[0][0] != 1 or not media[0][2].startswith('#'):
        raise ValueError('LibreOffice setup requires one embedded cabinet')
    _, last_sequence, cabinet = media[0]
    cabinet = cabinet[1:]
    if not cabinet:
        raise ValueError('The LibreOffice archive has no cabinet name')

    directories = {key: (parent, name) for key, parent, name in database.rows(
        'SELECT `Directory`, `Directory_Parent`, `DefaultDir` FROM `Directory`', 'sss')}
    if directories.get('TARGETDIR') != ('', 'SourceDir'):
        raise ValueError('The LibreOffice archive has an unsupported source root')
    components = {key: (directory, condition) for key, directory, condition in database.rows(
        'SELECT `Component`, `Directory_`, `Condition` FROM `Component`', 'sss')}
    rows = database.rows(
        'SELECT `File`, `Component_`, `FileName`, `FileSize`, `Sequence`, `Attributes` '
        'FROM `File` ORDER BY `Sequence`', 'sssiii')
    if not rows or last_sequence != len(rows):
        raise ValueError('The LibreOffice cabinet does not cover the file inventory')

    cached = {'TARGETDIR': ()}
    files, seen, parents = {}, set(), set()
    total = 0
    for sequence, (identity, component, name, size, position, attributes) in enumerate(rows, 1):
        if (not identity or identity in files or component not in components or size < 0
                or position != sequence or not attributes & 0x4000 or attributes & 0x2000):
            raise ValueError('The LibreOffice archive has an unsupported file record')
        total += size
        if total > MAX_BYTES:
            raise ValueError('LibreOffice archive exceeds the unpacked size limit')
        directory_id, condition = components[component]
        directory = source_directory(directory_id, directories, cached)
        if ARM64_RUNTIME.fullmatch(condition):
            if directory != ('System64',):
                raise ValueError('An ARM64 runtime has an unexpected location in the LibreOffice archive')
            files[identity] = (None, size)
            continue
        relative = '/'.join((*directory, long_name(name)))
        check_path(relative, seen, 'LibreOffice cabinet')
        parents.update('/'.join(directory[:index]).casefold() for index in range(1, len(directory) + 1))
        files[identity] = (relative, size)
    if seen & parents:
        raise ValueError('A LibreOffice file conflicts with a directory')
    return cabinet, files


class CabinetMember(ctypes.Structure):
    _fields_ = [
        ('name', wintypes.LPCWSTR),
        ('size', wintypes.DWORD),
        ('error', wintypes.DWORD),
        ('date', wintypes.WORD),
        ('time', wintypes.WORD),
        ('attributes', wintypes.WORD),
        ('target', wintypes.WCHAR * MAX_PATH),
    ]


def expand_cabinet(cabinet, scratch, office, files):
    """Decompress only the expected IDs into paths chosen by this process."""
    api = ctypes.WinDLL('setupapi.dll', use_last_error=True, winmode=LOAD_LIBRARY_SEARCH_SYSTEM32)
    callback = ctypes.WINFUNCTYPE(wintypes.UINT, ctypes.c_void_p, wintypes.UINT,
                                 ctypes.c_size_t, ctypes.c_size_t)
    iterate = api.SetupIterateCabinetW
    iterate.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, callback, ctypes.c_void_p]
    iterate.restype = wintypes.BOOL
    selected, visited = {}, set()
    failure = None

    @callback
    def member(_, notification, data, _unused):
        nonlocal failure
        if notification == SPFILENOTIFY_NEEDNEWCABINET:
            failure = ValueError('Unexpected continuation cabinet in the LibreOffice archive')
            return ERROR_INVALID_DATA
        if notification != SPFILENOTIFY_FILEINCABINET:
            return 0
        try:
            entry = ctypes.cast(data, ctypes.POINTER(CabinetMember)).contents
            name = entry.name
            if name not in files or name in visited or entry.size != files[name][1]:
                raise ValueError('The LibreOffice cabinet differs from its file inventory')
            visited.add(name)
            if files[name][0] is None:
                return FILEOP_SKIP
            # SetupAPI's target field has a fixed Win32 path buffer. Use flat
            # names here and put files in their final directories after readback.
            destination = scratch / f'{len(selected):05x}'
            target = str(destination)
            if len(target.encode('utf-16-le')) >= 2 * MAX_PATH:
                raise ValueError('The private LibreOffice staging path is too long for cabinet extraction')
            entry.target = target
            selected[name] = destination
            return FILEOP_DOIT
        except Exception as error:
            failure = error
            return FILEOP_ABORT

    success = iterate(str(cabinet), 0, member, None)
    error = ctypes.get_last_error()
    if failure:
        raise failure
    if not success:
        raise ValueError(f'LibreOffice cabinet extraction failed ({error})')
    if visited != files.keys():
        raise ValueError('The LibreOffice cabinet did not contain every declared file')
    for name, source in selected.items():
        relative, size = files[name]
        if not source.is_file() or source.stat().st_size != size:
            raise ValueError('An extracted LibreOffice file has the wrong size')
        destination = office / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        os.replace(source, destination)


def extract(msi, office, check_path):
    """Extract a previously verified MSI into a new private directory."""
    msi = msi.resolve(strict=True)
    cabinet = msi.with_name('office.cab')
    scratch = msi.with_name('office-cabinet')
    with Database(msi) as database:
        stream, files = projection(database, check_path)
        required = {'program/soffice.com', 'LICENSE.html'}
        if not required.issubset(relative for relative, _ in files.values()):
            raise ValueError('The LibreOffice archive is missing converter files or its license')
        database.copy_stream(stream, cabinet)
    scratch.mkdir()
    office.mkdir()
    expand_cabinet(cabinet, scratch, office, files)
    scratch.rmdir()
    cabinet.unlink()
