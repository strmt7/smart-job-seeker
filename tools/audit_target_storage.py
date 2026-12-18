"""Read-only inventory of build and qualification outputs. Never follows links."""

import argparse
import ctypes
import json
import os
from pathlib import Path
import shutil
import stat


def allocation_reader():
    """Return allocated bytes for an ordinary file, including NTFS compression."""
    if os.name != "nt":
        return lambda path, info: info.st_blocks * 512
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    query = kernel.GetCompressedFileSizeW
    query.argtypes = [ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_uint32)]
    query.restype = ctypes.c_uint32

    def allocated(path, info):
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


def main(argv=None):
    """Audit the project target tree or one immediate output directory."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", help="Inspect only this directory name under target")
    parser.add_argument("--all-sizes", action="store_true",
                        help="Measure allocation and hard links even below 1 MiB (slower)")
    args = parser.parse_args(argv)
    root = Path(__file__).resolve().parents[1] / "target"
    try:
        if args.run is not None:
            if (not args.run or args.run.rstrip(". ") != args.run
                    or any(c in args.run for c in "/\\:") or Path(args.run).name != args.run):
                parser.error("--run requires a single directory name")
            if linked(root.lstat()):
                parser.error("Expected an ordinary target directory")
            root /= args.run
        report = inventory(root, minimum=0) if args.all_sizes else inventory(root)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(report, indent=2))
    return int(bool(report["errors"]))


if __name__ == "__main__":
    raise SystemExit(main())
