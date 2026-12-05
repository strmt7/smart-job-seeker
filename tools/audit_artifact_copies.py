"""Dry-run audit of explicit disposable copies against a frozen file inventory."""

from __future__ import annotations

import argparse
from collections import Counter
from collections.abc import Callable, Iterator
from contextlib import contextmanager
import errno
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import time
from typing import BinaryIO, TypedDict, TypeVar

from json_input import decode_json


MAX_INVENTORY_BYTES = 8 * 1024 * 1024
MAX_FILES = 25_000
DEFAULT_READ_BYTES = 1024 * 1024 * 1024
CHUNK_BYTES = 1024 * 1024
SHA256 = re.compile(r"[0-9a-f]{64}\Z")
WINDOWS_TEMPORARY_ACCESS_ERRORS = {5, 32, 33}
T = TypeVar("T")


class ArtifactObservation(TypedDict, total=False):
    """Fields retained for each inspected file and any observed read failure."""

    name: str
    status: str
    bytes: int
    candidate_matches: bool
    retained_matches: bool
    error: str
    os_error: int | None


def relative_name(name: str) -> PurePosixPath:
    """Validate an inventory member name as an ordinary relative path.

    Args:
        name: Inventory member name.

    Returns:
        Admitted PurePosixPath.

    Raises:
        ValueError: Member path fails inventory rules.
    """
    parts = name.split("/")
    if any(part in ("", ".", "..") for part in parts) or any(c in name for c in "\\:\0"):
        raise ValueError("An inventory name must be an ordinary relative path")
    return PurePosixPath(*parts)


def read_inventory(path: Path) -> dict[str, str]:
    """Read and validate the bounded retained artifact digest inventory.

    Args:
        path: Inventory metadata file.

    Returns:
        Mapping of admitted paths to expected digests.

    Raises:
        ValueError: Inventory is invalid or exceeds its bound.
    """
    ordinary(path, stat.S_ISREG)
    with open_or_stat(lambda: path.open("rb")) as file:
        data = file.read(MAX_INVENTORY_BYTES + 1)
    if len(data) > MAX_INVENTORY_BYTES:
        raise ValueError("The inventory exceeds its byte limit")
    receipt = decode_json(data)
    files = receipt.get("files") if isinstance(receipt, dict) else None
    if not isinstance(files, dict) or not 1 <= len(files) <= MAX_FILES:
        raise ValueError("The inventory must contain a bounded file map")
    for name, digest in files.items():
        relative_name(name)
        if not isinstance(digest, str) or not SHA256.fullmatch(digest):
            raise ValueError("An inventory fingerprint is invalid")
    return files


def open_or_stat(operation: Callable[[], T]) -> T:
    # Windows readers can briefly meet an exclusive handle on a new file.
    """Perform a file opening or metadata operation using the existing compatibility handling.

    Args:
        operation: Callable performing the file operation.

    Returns:
        Result of the supplied file operation.

    Raises:
        OSError: File operation failed.
    """
    for delay in (.025, .050, .100):
        try:
            return operation()
        except OSError as error:
            winerror = getattr(error, "winerror", None)
            if winerror not in WINDOWS_TEMPORARY_ACCESS_ERRORS and not (
                os.name == "nt" and winerror is None and error.errno in {errno.EACCES, errno.EPERM}
            ):
                raise
            time.sleep(delay)
    return operation()


def ordinary(path: Path, expected_type: Callable[[int], bool]) -> os.stat_result:
    """Read metadata for the expected ordinary filesystem entry type.

    Args:
        path: Existing filesystem path.
        expected_type: Predicate for the required entry mode.

    Returns:
        Validated stat result.

    Raises:
        ValueError: Entry type or link policy is invalid.
    """
    info = open_or_stat(path.lstat)
    if not expected_type(info.st_mode) or (
        getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    ):
        raise ValueError("The path is linked or has the wrong file type")
    return info


def checked_root(path: Path) -> Path:
    """Resolve the ordinary artifact inventory root.

    Args:
        path: Existing candidate or retained root.

    Returns:
        Validated resolved directory Path.

    Raises:
        ValueError: Root is not an ordinary admitted directory.
    """
    root = path.absolute()
    if ".." in root.parts:
        raise ValueError("Choose a root without parent traversal")
    for parent in reversed(root.parents):
        ordinary(parent, stat.S_ISDIR)
    ordinary(root, stat.S_ISDIR)
    return root


def artifact(root: Path, name: PurePosixPath) -> tuple[Path, os.stat_result]:
    """Resolve one ordinary artifact member within the admitted root.

    Args:
        root: Validated inventory root.
        name: Validated relative member path.

    Returns:
        Member path and matching stat identity.

    Raises:
        ValueError: Member path or type is invalid.
    """
    ordinary(root, stat.S_ISDIR)
    parent = root
    for part in name.parts[:-1]:
        parent = parent / part
        ordinary(parent, stat.S_ISDIR)
    path = parent / name.name
    return path, ordinary(path, stat.S_ISREG)


def file_identity(info: os.stat_result) -> tuple[int, ...]:
    """Return the stable metadata tuple used for before/after copy checks.

    Args:
        info: File stat result.

    Returns:
        Device, inode, size and nanosecond timestamp tuple.
    """
    return (info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


@contextmanager
def open_artifact(path: Path) -> Iterator[tuple[BinaryIO, os.stat_result]]:
    """Open an admitted artifact for read-only identity-bound inspection.

    Args:
        path: Validated existing artifact path.

    Returns:
        Context manager yielding an owned binary stream and its initial stat identity.

    Raises:
        OSError: File open failed.
    """
    flags = getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0)

    def open_file(name, access):
        return open_or_stat(lambda: os.open(name, access | flags))

    with open(path, "rb", opener=open_file) as file:
        info = os.fstat(file.fileno())
        if (not stat.S_ISREG(info.st_mode) or not info.st_ino
                or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise OSError("The artifact has no ordinary open-file identity")
        yield file, info


def digest_file(file: BinaryIO, before: os.stat_result) -> str:
    """Hash the artifact stream and require its metadata identity to remain unchanged.

    Args:
        file: Owned binary stream.
        before: Metadata identity before reading.

    Returns:
        SHA-256 of exact bytes read.

    Raises:
        OSError: Size or identity changed during read.
    """
    digest = hashlib.sha256()
    remaining = before.st_size
    while remaining:
        chunk = file.read(min(remaining, CHUNK_BYTES))
        if not chunk:
            raise OSError("Artifact changed during reading")
        digest.update(chunk)
        remaining -= len(chunk)
    if file_identity(os.fstat(file.fileno())) != file_identity(before):
        raise OSError("Artifact changed during reading")
    return digest.hexdigest()


def check_current_artifact(root: Path, name: PurePosixPath, before: os.stat_result) -> None:
    """Recheck the currently resolved artifact path against its initial metadata.

    Args:
        root: Admitted root.
        name: Validated relative member.
        before: Initial file identity.

    Returns:
        None when the current identity still matches.

    Raises:
        OSError: Artifact identity changed.
    """
    path, _ = artifact(root, name)
    # Windows pathname and handle metadata can describe different file IDs
    # or timestamps. Compare identities obtained the same way.
    with open_artifact(path) as (_, current):
        if file_identity(current) != file_identity(before):
            raise OSError("Artifact changed after reading")


def audit_copies(candidate: Path, retained: Path, inventory: dict[str, str],
                 protected: set[str], max_bytes: int) -> dict:
    """Compare candidate and retained artifact copies within the declared read budget without deleting files.

    Args:
        candidate: Candidate inventory root.
        retained: Retained reference root.
        inventory: Expected member digest inventory.
        protected: Members excluded from ordinary copy qualification.
        max_bytes: Maximum cumulative read budget.

    Returns:
        Per-member observation report with counts and read-budget evidence.

    Raises:
        ValueError: Root, inventory or budget is invalid.
    """
    candidate, retained = checked_root(candidate), checked_root(retained)
    if (candidate.is_relative_to(retained) or retained.is_relative_to(candidate)
            or candidate.samefile(retained)):
        raise ValueError("Choose distinct roots without nesting")
    if max_bytes <= 0 or not protected <= inventory.keys():
        raise ValueError("Choose a positive read budget and known protected paths")
    reserved = 0
    counts: Counter[str] = Counter()
    rows: list[ArtifactObservation] = []
    for name, expected in sorted(inventory.items()):
        relative = relative_name(name)
        row: ArtifactObservation = {"name": name}
        if name in protected:
            row["status"] = "protected"
        else:
            try:
                source, source_info = artifact(candidate, relative)
                copy, copy_info = artifact(retained, relative)
                to_read = source_info.st_size + copy_info.st_size
                if source_info.st_size != copy_info.st_size:
                    row["status"] = "different_size"
                elif to_read > max_bytes - reserved:
                    row["status"] = "read_budget_exceeded"
                else:
                    with (
                        open_artifact(source) as (source_file, source_opened),
                        open_artifact(copy) as (copy_file, copy_opened),
                    ):
                        if os.path.samestat(source_opened, copy_opened):
                            row["status"] = "same_file"
                        elif (source_opened.st_size != source_info.st_size
                              or copy_opened.st_size != copy_info.st_size):
                            raise OSError("Artifact size changed before opening")
                        else:
                            reserved += to_read
                            source_ok = digest_file(source_file, source_opened) == expected
                            copy_ok = digest_file(copy_file, copy_opened) == expected
                            check_current_artifact(candidate, relative, source_opened)
                            check_current_artifact(retained, relative, copy_opened)
                            row.update(
                                bytes=source_opened.st_size,
                                candidate_matches=source_ok,
                                retained_matches=copy_ok,
                                status="verified_copy" if source_ok and copy_ok else "fingerprint_changed",
                            )
            except OSError as error:
                row["status"] = "unavailable"
                row["error"] = error.strerror or str(error)
                windows_error = getattr(error, "winerror", None)
                row["os_error"] = windows_error if isinstance(windows_error, int) else error.errno
            except ValueError as error:
                row["status"] = "unavailable"
                row["error"] = str(error)
        counts[row["status"]] += 1
        rows.append(row)
    return {
        "files": len(rows),
        "counts": dict(counts),
        "read_budget_bytes": max_bytes,
        "reserved_read_bytes": reserved,
        "artifacts": rows,
    }


def main() -> int:
    """Audit the supplied artifact copies and report the bounded comparison outcome.

    Returns:
        Exit status zero for verified/protected members only, nonzero for other outcomes.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inventory", type=Path, required=True, help="Frozen receipt with a SHA-256 file map")
    parser.add_argument("--candidate-root", type=Path, required=True)
    parser.add_argument("--retained-root", type=Path, required=True)
    parser.add_argument("--keep", action="append", default=[], metavar="RELATIVE_PATH")
    parser.add_argument("--max-read-bytes", type=int, default=DEFAULT_READ_BYTES)
    args = parser.parse_args()
    try:
        inventory = read_inventory(args.inventory)
        report = audit_copies(args.candidate_root, args.retained_root, inventory, set(args.keep), args.max_read_bytes)
    except (OSError, ValueError, RecursionError) as error:
        parser.exit(2, f"Artifact audit could not run. {error}\n")
    print(json.dumps(report, indent=2))
    return int(bool(report["counts"].keys() - {"verified_copy", "protected"}))


if __name__ == "__main__":
    raise SystemExit(main())
