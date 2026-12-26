"""Lossless, scoped CPU verification history checks."""

from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import plan_verification as verification


class PlanVerificationTests(unittest.TestCase):
    """Exercise the maintenance commands using only temporary JSON fixtures."""

    def fixture(self, root: Path, count: int = 12) -> tuple[Path, Path, dict, dict]:
        """Write a deterministic plan and archive with Unicode and ordered records."""
        active = root / verification.ACTIVE_PATH
        archive = root / "docs/g6/CPU_VERIFICATION_ARCHIVE_2026-12-05.json"
        archive.parent.mkdir(parents=True)
        recent = {f"new-{index}": {"detail": f"π {index}", "count": index} for index in range(count)}
        old = {"old-1": {"detail": "München"}, "old-2": [1, 2, 3]}
        archived = {"schema_version": 1, "record_count": len(old), "records": old}
        archive.write_text(json.dumps(archived, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        pointer = {
            "path": archive.relative_to(root).as_posix(),
            "record_count": len(old),
            "sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
        }
        plan = {
            "schema_version": 1,
            "latest_cpu_verification": recent,
            "cpu_verification_archive": pointer,
            "next_task": "R02",
            "tasks": [{"id": "R02", "acceptance": ["Preserve exact held-out results"]}],
        }
        active.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        return active, archive, plan, archived

    def test_lookup_returns_only_the_requested_record_and_does_not_modify_files(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, plan, archived = self.fixture(root)
            before = (active.read_bytes(), archive.read_bytes())
            history = verification.load(root)
            self.assertEqual(history.record("new-3"), plan["latest_cpu_verification"]["new-3"])
            self.assertEqual(history.record("old-1"), archived["records"]["old-1"])
            with self.assertRaisesRegex(ValueError, "not found"):
                history.record("missing")
            self.assertEqual(history.summary()["total_records"], 14)
            self.assertEqual(before, (active.read_bytes(), archive.read_bytes()))

    def test_task_selection_is_exact_and_keeps_history_out_of_default_output(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, plan, _ = self.fixture(root)
            before = active.read_bytes(), archive.read_bytes()
            history = verification.load(root)
            tasks = history.plan["tasks"]
            tasks[0]["completed_scopes"] = ["large prior work"]
            tasks.append({"id": "R12", "status": "in_progress", "next_action": "Ζουμ"})
            self.assertEqual(history.task(), plan["tasks"][0])
            self.assertEqual(history.task("R12", ["next_action"]), {"id": "R12", "next_action": "Ζουμ"})
            self.assertEqual(history.task(fields=["completed_scopes"])["completed_scopes"], ["large prior work"])
            with self.assertRaises(ValueError):
                history.task("R1")
            with self.assertRaises(ValueError):
                history.task(fields=["unknown"])
            tasks.append(tasks[0])
            with self.assertRaises(ValueError):
                history.task()
            self.assertEqual(before, (active.read_bytes(), archive.read_bytes()))

    def test_rotation_preserves_every_value_order_and_task_and_is_idempotent(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, plan, archived = self.fixture(root, 15)
            with self.assertRaisesRegex(ValueError, "recent-record limit"):
                verification.load(root)
            result = verification.rotate(root)
            expected = {**plan["latest_cpu_verification"], **archived["records"]}
            actual = {**result.recent, **result.historical}
            self.assertEqual(actual, expected)
            self.assertEqual(list(actual), list(expected))
            self.assertEqual(len(result.recent), 12)
            self.assertEqual(len(result.historical), 5)
            self.assertEqual(result.plan["tasks"], plan["tasks"])
            self.assertEqual(result.plan["next_task"], plan["next_task"])
            after = (active.read_bytes(), archive.read_bytes())
            verification.rotate(root)
            self.assertEqual(after, (active.read_bytes(), archive.read_bytes()))

    def test_archive_hash_and_duplicate_keys_are_checked_before_rotation(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, plan, archived = self.fixture(root, 13)
            archive.write_bytes(archive.read_bytes() + b" ")
            with self.assertRaisesRegex(ValueError, "digest"):
                verification.rotate(root)
            self.assertEqual(json.loads(active.read_text(encoding="utf-8")), plan)
            archived["records"]["new-0"] = "duplicate"
            archived["record_count"] = len(archived["records"])
            archive.write_text(json.dumps(archived), encoding="utf-8")
            plan["cpu_verification_archive"]["sha256"] = hashlib.sha256(archive.read_bytes()).hexdigest()
            plan["cpu_verification_archive"]["record_count"] = archived["record_count"]
            active.write_text(json.dumps(plan, indent=2), encoding="utf-8")
            before = (active.read_bytes(), archive.read_bytes())
            with self.assertRaisesRegex(ValueError, "overlap"):
                verification.rotate(root)
            self.assertEqual(before, (active.read_bytes(), archive.read_bytes()))

    def test_crlf_active_rotation_preserves_newlines_and_writes_canonical_archive(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, plan, archived = self.fixture(root, 13)
            raw = archive.read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            archive.write_bytes(raw)
            plan["cpu_verification_archive"]["sha256"] = hashlib.sha256(raw).hexdigest()
            active.write_bytes(
                (json.dumps(plan, ensure_ascii=False, indent=2) + "\n")
                .replace("\n", "\r\n").encode("utf-8")
            )
            result = verification.rotate(root)
            self.assertEqual({**result.recent, **result.historical},
                             {**plan["latest_cpu_verification"], **archived["records"]})
            self.assertNotIn(b"\n", active.read_bytes().replace(b"\r\n", b""))
            self.assertNotIn(b"\r", archive.read_bytes())
            self.assertEqual(result.summary()["total_records"], 15)

    def test_second_write_failure_restores_archive(self):
        with tempfile.TemporaryDirectory() as location:
            root = Path(location)
            active, archive, _, _ = self.fixture(root, 13)
            before = (active.read_bytes(), archive.read_bytes())
            write = verification._atomic_write

            def fail_active(path: Path, payload: bytes) -> None:
                if path == active.resolve():
                    raise OSError("Fictional write failure")
                write(path, payload)

            with patch.object(verification, "_atomic_write", side_effect=fail_active):
                with self.assertRaisesRegex(OSError, "Fictional write failure"):
                    verification.rotate(root)
            self.assertEqual(before, (active.read_bytes(), archive.read_bytes()))


if __name__ == "__main__":
    unittest.main()
