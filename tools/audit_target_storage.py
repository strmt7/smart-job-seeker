"""Read-only inventory of build outputs or a previous checkout. Skip linked entries."""

import argparse
import ctypes
import json
import os
from pathlib import Path
import shutil
import stat


def allocation_reader():
    """Measure data allocation, excluding directory entries, metadata and named streams."""
    if os.name != "nt":
        return lambda path, info: info.st_blocks * 512
    from ctypes import wintypes as win

    class StandardInfo(ctypes.Structure):
        _fields_ = [("allocation", ctypes.c_int64), ("length", ctypes.c_int64),
                    ("links", win.DWORD), ("deleting", win.BOOLEAN), ("directory", win.BOOLEAN)]

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    open_file = kernel.CreateFileW
    open_file.argtypes = [win.LPCWSTR, win.DWORD, win.DWORD, win.LPVOID, win.DWORD, win.DWORD, win.HANDLE]
    open_file.restype = win.HANDLE
    standard = kernel.GetFileInformationByHandleEx
    standard.argtypes = [win.HANDLE, ctypes.c_int, ctypes.POINTER(StandardInfo), win.DWORD]
    standard.restype = win.BOOL
    close = kernel.CloseHandle
    close.argtypes = [win.HANDLE]
    close.restype = win.BOOL
    query = kernel.GetCompressedFileSizeW
    query.argtypes = [ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_uint32)]
    query.restype = ctypes.c_uint32

    def allocated(path, info):
        # GetCompressedFileSizeW returns length for ordinary files, missing
        # cluster rounding and NTFS files resident in their MFT record.
        if not info.st_file_attributes & (stat.FILE_ATTRIBUTE_COMPRESSED | stat.FILE_ATTRIBUTE_SPARSE_FILE):
            # Metadata only, share read/write/delete, OPEN_EXISTING, OPEN_REPARSE_POINT.
            handle = open_file(path, 0, 7, None, 3, 0x00200000, None)
            if handle == win.HANDLE(-1).value:
                raise ctypes.WinError(ctypes.get_last_error())
            try:
                data = StandardInfo()
                if not standard(handle, 1, ctypes.byref(data), ctypes.sizeof(data)):  # FileStandardInfo
                    raise ctypes.WinError(ctypes.get_last_error())
                if (data.directory or data.deleting or data.length != info.st_size
                        or data.links != info.st_nlink or data.allocation < 0):
                    raise OSError("Unstable file during allocation check")
                return data.allocation
            finally:
                close(handle)
        high = ctypes.c_uint32()
        ctypes.set_last_error(0)
        low = query(path, ctypes.byref(high))
        if low == 0xFFFFFFFF and ctypes.get_last_error():
            raise ctypes.WinError(ctypes.get_last_error())
        return (high.value << 32) | low

    return allocated


def linked(info):
    return stat.S_ISLNK(info.st_mode) or bool(
        getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    )


def totals():
    """Create counters shared by the tree and each selected file type."""
    return dict(files=0, logical_bytes=0, small_logical_bytes=0,
                large_link_aliases=0, large_allocated_bytes=0)


def inventory(root, minimum=1024**2):
    """Count all lengths and measure distinct large files by volume and file ID."""
    root = Path(root).absolute()
    if linked(root.lstat()) or not root.is_dir():
        raise ValueError("Expected an ordinary target directory")
    allocated = allocation_reader()
    # Keep identities only for multi-link files. Full inventories can contain
    # millions of single-link compiler outputs.
    allocations = {}
    groups = {ext: totals() for ext in (".dll", ".gguf", ".duckdb", ".db", ".pdb")}
    seen = {ext: set() for ext in groups}
    counts = dict(totals(), skipped_links=0, errors=0, minimum_large_bytes=minimum,
                  by_extension=groups)
    start = str(root)
    if os.name == "nt" and not start.startswith("\\\\?\\"):
        start = "\\\\?\\UNC\\" + start[2:] if start.startswith("\\\\") else "\\\\?\\" + start
    pending = [start]
    while pending:
        folder = pending.pop()
        try:
            with os.scandir(folder) as entries:
                for entry in entries:
                    try:
                        info = entry.stat(follow_symlinks=False)
                        if linked(info):
                            counts["skipped_links"] += 1
                        elif stat.S_ISDIR(info.st_mode):
                            pending.append(entry.path)
                        elif stat.S_ISREG(info.st_mode):
                            ext = os.path.splitext(entry.name)[1].lower()
                            buckets = (counts, groups[ext]) if ext in groups else (counts,)
                            for bucket in buckets:
                                bucket["files"] += 1
                                bucket["logical_bytes"] += info.st_size
                                if info.st_size < minimum:
                                    bucket["small_logical_bytes"] += info.st_size
                            if info.st_size < minimum:
                                continue
                            # Windows DirEntry.stat can omit the file ID.
                            info = os.stat(entry.path, follow_symlinks=False)
                            if linked(info) or not info.st_ino or not stat.S_ISREG(info.st_mode):
                                counts["errors"] += 1
                                continue
                            key = (info.st_dev, info.st_ino)
                            if key in allocations:
                                size, remaining = allocations[key]
                                if remaining <= 0 or info.st_nlink <= 1:
                                    counts["errors"] += 1
                                    continue
                                allocations[key] = (size, remaining - 1)
                                counts["large_link_aliases"] += 1
                            else:
                                size = allocated(entry.path, info)
                                if info.st_nlink > 1:
                                    allocations[key] = (size, info.st_nlink - 1)
                                counts["large_allocated_bytes"] += size
                            # A single file may have names in multiple groups.
                            if ext in groups:
                                if key in seen[ext]:
                                    groups[ext]["large_link_aliases"] += 1
                                else:
                                    if info.st_nlink > 1:
                                        seen[ext].add(key)
                                    groups[ext]["large_allocated_bytes"] += size
                    except OSError:
                        counts["errors"] += 1
        except OSError:
            counts["errors"] += 1
    # Missing names may also be inaccessible or skipped. Never claim these
    # bytes would be reclaimed by removing the scanned tree.
    counts["large_unseen_link_bytes"] = sum(
        size for size, remaining in allocations.values() if remaining > 0
    )
    counts["free_bytes"] = shutil.disk_usage(root).free
    return counts


def rollback_directory(path, checkout):
    """Bind the old directory to a sibling junction pointing at this physical checkout."""
    path = Path(path)
    if not path.is_absolute() or path.name != checkout.name + ".nvme-transfer":
        raise ValueError("Expected an absolute path to this checkout's .nvme-transfer folder")
    alias = path.with_name(checkout.name)
    if not linked(alias.lstat()) or not alias.samefile(checkout) or linked(path.lstat()):
        raise ValueError("Rollback must be an ordinary folder beside the linked active checkout")
    return path


def main(argv=None):
    """Audit target, one run, or an explicitly identified pre-migration checkout."""
    parser = argparse.ArgumentParser(description=__doc__)
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument("--run", help="Inspect only this directory name under target")
    scope.add_argument("--rollback", help="Absolute path of the original .nvme-transfer folder")
    parser.add_argument("--all-sizes", action="store_true",
                        help="Measure allocation and hard links even below 1 MiB (slower)")
    args = parser.parse_args(argv)
    root = Path(__file__).resolve().parents[1] / "target"
    try:
        if args.rollback is not None:
            root = rollback_directory(args.rollback, root.parent)
        elif args.run is not None:
            if (not args.run or args.run.rstrip(". ") != args.run
                    or any(c in args.run for c in "/\\:") or Path(args.run).name != args.run):
                parser.error("--run requires a single directory name")
            if linked(root.lstat()):
                parser.error("Expected an ordinary target directory")
            root /= args.run
        report = inventory(root, minimum=0) if args.all_sizes else inventory(root)
        report["scope"] = "rollback" if args.rollback else "run" if args.run else "target"
        report["allocation_method"] = "windows-standard-and-compressed" if os.name == "nt" else "blocks"
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2))
    return int(bool(report["errors"]))


if __name__ == "__main__":
    raise SystemExit(main())
