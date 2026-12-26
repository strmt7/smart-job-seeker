#!/usr/bin/env python3
"""Read a scoped work item or verify and rotate the CPU evidence archive."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import stat
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

from json_input import decode_json

RECENT_LIMIT = 12
ACTIVE_PATH = Path("docs/ACTIVE_DEVELOPMENT_PLAN.json")


@dataclass(frozen=True)
class VerificationHistory:
    """Validated active plan and archive, with original bytes for lossless rotation."""

    active_path: Path
    archive_path: Path
    active_bytes: bytes
    archive_bytes: bytes
    plan: dict
    archive: dict

    @property
    def recent(self) -> dict:
        """Return the recent records retained in the active plan."""
        return self.plan["latest_cpu_verification"]

    @property
    def historical(self) -> dict:
        """Return historical records under their original keys."""
        return self.archive["records"]

    def summary(self) -> dict:
        """Return compact counts and the verified archive digest."""
        return {
            "active_records": len(self.recent),
            "archived_records": len(self.historical),
            "total_records": len(self.recent) + len(self.historical),
            "archive_sha256": hashlib.sha256(self.archive_bytes).hexdigest(),
        }

    def record(self, key: str) -> object:
        """Return the exact record for key; raise ValueError if it is absent."""
        if key in self.recent:
            return self.recent[key]
        if key in self.historical:
            return self.historical[key]
        raise ValueError("Verification record not found")

    def task(self, task_id: str | None = None, fields: list[str] | None = None) -> dict:
        """Return one exact work item without its history unless explicitly requested.

        Defaults to the active task and its decision criteria. Reject missing
        or duplicate IDs and unknown requested fields instead of guessing.
        """
        selected = self.plan.get("next_task") if task_id is None else task_id
        tasks = self.plan.get("tasks")
        if not isinstance(selected, str) or not selected or not isinstance(tasks, list):
            raise ValueError("Missing task selection or task list")
        matches = [row for row in tasks if _object(row, "Task").get("id") == selected]
        if len(matches) != 1:
            raise ValueError("Expected exactly one matching task")
        task = matches[0]
        keys = fields or ["title", "status", "priority", "depends_on", "start_requirements",
                          "next_action", "acceptance", "completion_rule"]
        if fields and any(key not in task for key in fields):
            raise ValueError("Unknown task field")
        return {key: task[key] for key in ["id", *keys] if key in task}


def _object(value: object, label: str) -> dict:
    """Return a JSON object or raise ValueError with the field's label."""
    if not isinstance(value, dict):
        raise ValueError(f"{label} must be a JSON object")
    return value


def load(root: Path, *, allow_overflow: bool = False) -> VerificationHistory:
    """Load and validate the plan and its historical archive under root.

    allow_overflow permits rotation of more than RECENT_LIMIT active records.
    Return the verified history; invalid shape, count, hash, path or duplicate
    keys raise ValueError. Filesystem read failures raise OSError.
    """
    root = root.resolve()
    active_path = root / ACTIVE_PATH
    active_bytes = active_path.read_bytes()
    plan = _object(decode_json(active_bytes), "Active plan")
    recent = _object(plan.get("latest_cpu_verification"), "Recent verification")
    pointer = _object(plan.get("cpu_verification_archive"), "Archive pointer")
    relative = pointer.get("path")
    if not isinstance(relative, str):
        raise ValueError("Archive path is missing")
    archive_path = (root / relative).resolve()
    if archive_path.parent != root / "docs" / "g6" or archive_path.suffix != ".json":
        raise ValueError("Archive path must identify a JSON file under docs/g6")
    archive_bytes = archive_path.read_bytes()
    if pointer.get("sha256") != hashlib.sha256(archive_bytes).hexdigest():
        raise ValueError("Archive digest does not match the active plan")
    archive = _object(decode_json(archive_bytes), "Archive")
    if archive.get("schema_version") != 1:
        raise ValueError("Unknown verification archive schema")
    historical = _object(archive.get("records"), "Historical verification")
    if (
        pointer.get("record_count") != len(historical)
        or archive.get("record_count") != len(historical)
    ):
        raise ValueError("Archive record count does not match its records")
    if recent.keys() & historical.keys():
        raise ValueError("Recent and historical verification keys overlap")
    if not allow_overflow and len(recent) > RECENT_LIMIT:
        raise ValueError("Active verification exceeds the recent-record limit; rotate it")
    return VerificationHistory(active_path, archive_path, active_bytes, archive_bytes, plan, archive)


def _replace_field(text: str, key: str, value: dict) -> str:
    """Replace one top-level JSON object without reformatting other plan fields."""
    marker = f'  "{key}": '
    if text.count(marker) != 1:
        raise ValueError("Active plan field has an unexpected layout")
    start = text.index(marker) + len(marker)
    old, length = json.JSONDecoder().raw_decode(text[start:])
    _object(old, key)
    lines = json.dumps(value, ensure_ascii=False, indent=2).splitlines()
    newline = "\r\n" if "\r\n" in text else "\n"
    formatted = newline.join([lines[0], *("  " + line for line in lines[1:])])
    return text[:start] + formatted + text[start + length:]


def _atomic_write(path: Path, payload: bytes) -> None:
    """Replace a local tracked document with complete bytes, preserving its mode."""
    mode = stat.S_IMODE(path.stat().st_mode)
    temp: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, prefix=path.name + ".", delete=False) as file:
            temp = Path(file.name)
            file.write(payload)
            file.flush()
            os.fsync(file.fileno())
        temp.chmod(mode)
        os.replace(temp, path)
    finally:
        if temp is not None and temp.exists():
            temp.unlink()


def rotate(root: Path) -> VerificationHistory:
    """Move excess older active entries into the verified historical archive.

    Preserve insertion order, every record value and all unrelated plan fields.
    Return the verified new history. Validation failures leave both files
    unchanged; a failed second write restores the original archive.
    """
    history = load(root, allow_overflow=True)
    if len(history.recent) <= RECENT_LIMIT:
        return history
    entries = list(history.recent.items())
    recent = dict(entries[:RECENT_LIMIT])
    older = dict(entries[RECENT_LIMIT:])
    records = {**older, **history.historical}
    archive = {**history.archive, "record_count": len(records), "records": records}
    archive_bytes = (json.dumps(archive, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    pointer = {
        **history.plan["cpu_verification_archive"],
        "record_count": len(records),
        "sha256": hashlib.sha256(archive_bytes).hexdigest(),
    }
    text = _replace_field(history.active_bytes.decode("utf-8"), "latest_cpu_verification", recent)
    text = _replace_field(text, "cpu_verification_archive", pointer)
    active_bytes = text.encode("utf-8")

    expected = {**history.recent, **history.historical}
    rebuilt = {**recent, **records}
    if rebuilt != expected or list(rebuilt) != list(expected):
        raise ValueError("Rotation would change verification history")
    new_plan = _object(decode_json(active_bytes), "Rotated plan")
    if new_plan != {
        **history.plan,
        "latest_cpu_verification": recent,
        "cpu_verification_archive": pointer,
    }:
        raise ValueError("Rotation would change unrelated plan fields")
    if (
        history.active_path.read_bytes() != history.active_bytes
        or history.archive_path.read_bytes() != history.archive_bytes
    ):
        raise ValueError("Verification documents changed during rotation")
    _atomic_write(history.archive_path, archive_bytes)
    try:
        _atomic_write(history.active_path, active_bytes)
    except OSError:
        _atomic_write(history.archive_path, history.archive_bytes)
        raise
    return load(root)


def main(argv: list[str] | None = None) -> int:
    """Print the requested work item, record or verified archive summary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("verify", help="check archive hash, count and key coverage")
    task = commands.add_parser("task", help="read the current or specified task and its decision criteria")
    task.add_argument("id", nargs="?", help="exact task ID, defaults to next_task")
    task.add_argument("--field", action="append", help="select an exact task field, repeatable")
    show = commands.add_parser("show", help="read one verification record by exact key")
    show.add_argument("key")
    commands.add_parser("rotate", help="move excess active records to the archive")
    args = parser.parse_args(argv)
    try:
        history = rotate(args.root) if args.command == "rotate" else load(args.root)
        if args.command == "task":
            value = history.task(args.id, args.field)
        elif args.command == "show":
            value = history.record(args.key)
        else:
            value = history.summary()
        print(json.dumps(value, ensure_ascii=False, indent=2))
        return 0
    except (OSError, ValueError, RecursionError) as error:
        print(f"Verification history: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
