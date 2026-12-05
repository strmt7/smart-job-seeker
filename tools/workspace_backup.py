"""Make, verify or restore a private copy of a closed Smart Jobseeker workspace."""

import argparse
from contextlib import contextmanager, nullcontext
import hashlib
import json
import ntpath
import os
from pathlib import Path
import shutil
import stat
import tempfile

from audit_artifact_copies import (
    CHUNK_BYTES, MAX_INVENTORY_BYTES, SHA256, artifact, check_current_artifact,
    checked_root, file_identity, open_artifact, ordinary, relative_name,
)
from json_input import decode_json

LOCK = ".workspace.lock"
MANIFEST = "workspace-manifest.json"
DATABASES = ("jobs.sqlite3", "jobs.encrypted.sqlite3")
DEFAULT_MAX_BYTES = 8 * 1024**3
# Workspace copies count archive directories and their payloads separately.
MAX_WORKSPACE_ENTRIES = 65_536


@contextmanager
def closed_workspace(root):
    """Use the same exclusive lock as Workspace::open without initializing a workspace."""
    name = relative_name(LOCK)
    path, _ = artifact(root, name)
    with open_artifact(path) as (lock, identity):
        try:
            if os.name == "nt":
                import msvcrt
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(lock.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as error:
            raise ValueError("Close Smart Jobseeker before copying this workspace") from error
        # Closing the descriptor releases the OS lock on both platforms.
        check_current_artifact(root, name, identity)
        yield
        check_current_artifact(root, name, identity)


def tree(root, max_bytes, *, live):
    """Inventory the ordinary directories and files in a workspace.

    Args:
        root: Existing workspace or backup payload directory.
        max_bytes: Maximum total file size in this scan.
        live: Skip the live workspace's lock file.

    Returns:
        Sorted relative directory paths and a mapping from relative file paths to sizes.
    """
    if max_bytes <= 0:
        raise ValueError("Choose a positive workspace byte budget")
    directories, sizes, seen = [], {}, set()
    pending, total = [root], 0
    while pending:
        parent = checked_root(pending.pop())
        with os.scandir(parent) as entries:
            for entry in entries:
                path = Path(entry.path)
                name = path.relative_to(root).as_posix()
                if live and name == LOCK:
                    continue
                relative_name(name)
                folded = name.casefold()
                if ntpath.isreserved(entry.name) or folded == LOCK or folded in seen:
                    raise ValueError("Workspace names must be distinct and portable to Windows")
                seen.add(folded)
                if len(seen) > MAX_WORKSPACE_ENTRIES:
                    raise ValueError("The workspace exceeds the directory and file count budget")
                info = entry.stat(follow_symlinks=False)
                if getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
                    raise ValueError("The workspace contains a reparse point")
                if stat.S_ISDIR(info.st_mode):
                    directories.append(name)
                    pending.append(path)
                elif stat.S_ISREG(info.st_mode):
                    sizes[name] = info.st_size
                    total += info.st_size
                    if total > max_bytes:
                        raise ValueError("The workspace exceeds the selected byte budget")
                else:
                    raise ValueError("The workspace contains a link or special file")
    if any(db in directories or sizes.get(db) == 0 for db in DATABASES):
        raise ValueError("A workspace database is empty or has the wrong type")
    if not any(sizes.get(db, 0) for db in DATABASES):
        raise ValueError("A workspace database is missing or empty")
    if DATABASES[1] in sizes and not sizes.get("workspace-key.dpapi", 0):
        raise ValueError("The encrypted workspace requires its original key file")
    if any(db + suffix in seen for db in DATABASES for suffix in ("-wal", "-shm", "-journal")):
        raise ValueError("SQLite has outstanding sidecar files. Reopen and close the original workspace cleanly")
    return sorted(directories), sizes


def measure(root, max_bytes, *, live=False, copy_to=None):
    """Hash the inventory and optionally copy it to a new directory.

    Args:
        root: Existing workspace or backup payload directory.
        max_bytes: Maximum total file size in each inventory pass.
        live: Skip the live workspace's lock file.
        copy_to: New destination directory to create, if requested.

    Returns:
        The manifest with SHA-256 digests and the total size of its files.
    """
    directories, sizes = tree(root, max_bytes, live=live)
    if copy_to is not None:
        copy_to.mkdir()
        for name in directories:
            (copy_to / name).mkdir()
    hashes = {}
    for name, size in sorted(sizes.items()):
        relative = relative_name(name)
        source, _ = artifact(root, relative)
        target = (copy_to / name).open("xb") if copy_to is not None else nullcontext()
        with target as output, open_artifact(source) as (stream, identity):
            if identity.st_size != size:
                raise ValueError("A workspace file changed size")
            digest = hashlib.sha256()
            remaining = size
            while remaining:
                chunk = stream.read(min(CHUNK_BYTES, remaining))
                if not chunk:
                    raise ValueError("A workspace file changed during the copy")
                digest.update(chunk)
                if output is not None:
                    output.write(chunk)
                remaining -= len(chunk)
            if output is not None:
                output.flush()
                os.fsync(output.fileno())
            if file_identity(os.fstat(stream.fileno())) != file_identity(identity):
                raise ValueError("A workspace file changed during verification")
            check_current_artifact(root, relative, identity)
            hashes[name] = digest.hexdigest()
    if (directories, sizes) != tree(root, max_bytes, live=live):
        raise ValueError("The workspace inventory changed during verification")
    return {"version": 1, "directories": directories, "files": hashes}, sum(sizes.values())


@contextmanager
def new_output(parent, prefix, source):
    """Create a new owned backup or restore output outside the source.

    Args:
        parent: Existing private destination parent.
        prefix: Fresh output prefix.
        source: Original source directory.

    Returns:
        Context manager yielding the new owned directory; failures remove only the unchanged owned output.

    Raises:
        ValueError: Destination parent is inside the source.
    """
    parent = checked_root(parent)
    if parent.is_relative_to(source):
        raise ValueError("Choose a destination parent outside the source")
    folder = Path(tempfile.mkdtemp(prefix=prefix, dir=parent))
    identity = folder.lstat()
    try:
        yield folder
    except BaseException:
        if os.path.samestat(identity, ordinary(folder, stat.S_ISDIR)):
            shutil.rmtree(folder)
        raise


def read_manifest(backup, expected_sha):
    """Read and bind the bounded saved backup manifest.

    Args:
        backup: Admitted backup directory.
        expected_sha: Optional expected manifest digest.

    Returns:
        Parsed manifest and exact content fingerprint.

    Raises:
        ValueError: Manifest identity, size or version is invalid.
    """
    path, _ = artifact(backup, relative_name(MANIFEST))
    with open_artifact(path) as (stream, identity):
        data = stream.read(MAX_INVENTORY_BYTES + 1)
        if len(data) != identity.st_size or len(data) > MAX_INVENTORY_BYTES:
            raise ValueError("The workspace manifest exceeds its limit or changed")
        check_current_artifact(backup, relative_name(MANIFEST), identity)
    fingerprint = hashlib.sha256(data).hexdigest()
    if expected_sha is not None and (not SHA256.fullmatch(expected_sha) or expected_sha != fingerprint):
        raise ValueError("The backup manifest differs from the supplied SHA-256")
    manifest = decode_json(data)
    if (not isinstance(manifest, dict) or type(manifest.get("version")) is not int
            or manifest["version"] != 1):
        raise ValueError("Unrecognized workspace backup version")
    return manifest, fingerprint


def summary(manifest, fingerprint, size):
    """Summarize verified workspace backup/restore inventory counts.

    Args:
        manifest: Bound saved manifest.
        fingerprint: Exact manifest SHA-256.
        size: Total verified file bytes.

    Returns:
        File, directory, byte and manifest identity counts.
    """
    return {"files": len(manifest["files"]), "directories": len(manifest["directories"]),
            "bytes": size, "manifest_sha256": fingerprint}


def create(workspace, parent, max_bytes):
    """Copy a closed workspace into a new verified backup directory.

    Args:
        workspace: Existing workspace directory to lock and copy.
        parent: Existing private parent directory outside the workspace.
        max_bytes: Maximum total file size in each verification pass.

    Returns:
        The backup path, manifest digest, directory and file counts, and total bytes.
    """
    source = checked_root(workspace)
    with new_output(parent, "smart-jobseeker-backup-", source) as backup, closed_workspace(source):
        payload = backup / "contents"
        manifest, size = measure(source, max_bytes, live=True, copy_to=payload)
        if measure(payload, max_bytes) != (manifest, size) or measure(source, max_bytes, live=True) != (manifest, size):
            raise ValueError("The copied workspace differs from its source")
        data = (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        if len(data) > MAX_INVENTORY_BYTES:
            raise ValueError("The workspace manifest exceeds its byte limit")
        staged = backup / "manifest.partial"
        with staged.open("xb") as file:
            file.write(data)
            file.flush()
            os.fsync(file.fileno())
        staged.rename(backup / MANIFEST)
        return {"backup": str(backup), **summary(manifest, hashlib.sha256(data).hexdigest(), size)}


def verify_or_restore(backup, max_bytes, expected_sha=None, parent=None):
    """Verify a backup and optionally publish a new restored workspace.

    Args:
        backup: Backup directory containing a manifest and its payload.
        max_bytes: Maximum total file size in each verification pass.
        expected_sha: Separately retained manifest digest, if provided.
        parent: Existing private restore parent outside the backup, if requested.

    Returns:
        The verified digest, counts and file size, with a workspace path after restore.
    """
    backup = checked_root(backup)
    manifest, fingerprint = read_manifest(backup, expected_sha)
    payload = checked_root(backup / "contents")
    output = new_output(parent, "smart-jobseeker-restore-", backup) if parent is not None else nullcontext()
    with output as folder:
        staged = folder / "workspace.partial" if folder is not None else None
        actual, size = measure(payload, max_bytes, copy_to=staged)
        if actual != manifest or read_manifest(backup, fingerprint)[0] != manifest:
            raise ValueError("Backup contents differ from the recorded workspace manifest")
        result = summary(actual, fingerprint, size)
        if staged is not None:
            if measure(staged, max_bytes) != (actual, size):
                raise ValueError("The restored workspace differs from the backup")
            restored = folder / "workspace"
            staged.rename(restored)
            result["workspace"] = str(restored)
        return result


def main():
    """Run the explicit local workspace backup or restore operation.

    Returns:
        None; prints the operation result.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("create", "verify", "restore"):
        command = commands.add_parser(name)
        command.add_argument("--workspace" if name == "create" else "--backup", required=True, type=Path)
        if name != "verify":
            command.add_argument("--parent", type=Path, required=True, help="Existing private destination folder")
        if name != "create":
            command.add_argument("--manifest-sha256", help="SHA-256 retained separately when the backup was made")
        command.add_argument("--max-bytes", type=int, default=DEFAULT_MAX_BYTES,
                             help="Maximum total input size per verification pass (default 8 GiB)")
    args = parser.parse_args()
    try:
        if args.command == "create":
            result = create(args.workspace, args.parent, args.max_bytes)
        else:
            result = verify_or_restore(args.backup, args.max_bytes, args.manifest_sha256, getattr(args, "parent", None))
    except (OSError, ValueError, RecursionError) as error:
        parser.exit(1, f"Workspace {args.command} failed. {error}\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
