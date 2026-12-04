from contextlib import closing
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import workspace_backup as backup


class WorkspaceBackupTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.source = self.root / "Fictional workspace"
        self.source.mkdir()
        (self.source / backup.LOCK).touch()
        with closing(sqlite3.connect(self.source / "jobs.sqlite3")) as connection:
            connection.execute("CREATE TABLE fixture (value TEXT)")
            connection.execute("INSERT INTO fixture VALUES ('Fictional role')")
            connection.commit()
        self.empty = self.source / "application-records" / "Fictif–Δ" / "screenshots"
        self.empty.mkdir(parents=True)
        self.evidence = self.empty.parent / "email-draft.eml"
        self.evidence.write_bytes(b"Subject: Fictional unsent draft\r\n\r\n")
        self.budget = 2**20

    def snapshot(self):
        result = backup.create(self.source, self.root, self.budget)
        return Path(result["backup"]), result["manifest_sha256"]

    def test_closed_workspace_restores_to_independent_new_folders(self):
        folder, fingerprint = self.snapshot()
        self.assertEqual(backup.verify_or_restore(folder, self.budget, fingerprint)["files"], 2)
        for _ in range(2):
            restored = Path(backup.verify_or_restore(folder, self.budget, fingerprint, self.root)["workspace"])
            self.assertTrue((restored / self.empty.relative_to(self.source)).is_dir())
            archived = restored / self.evidence.relative_to(self.source)
            self.assertEqual(archived.read_bytes(), self.evidence.read_bytes())
            self.assertFalse(archived.samefile(self.evidence))
            self.assertFalse((restored / backup.LOCK).exists())
            with closing(sqlite3.connect(restored / "jobs.sqlite3")) as connection:
                self.assertEqual(connection.execute("SELECT value FROM fixture").fetchone(), ("Fictional role",))
        self.assertEqual(len(list(self.root.glob("smart-jobseeker-restore-*"))), 2)

    def test_source_lock_sidecars_key_and_limits_block_incomplete_copies(self):
        with backup.closed_workspace(self.source), self.assertRaisesRegex(ValueError, "Close Smart Jobseeker"):
            self.snapshot()
        for suffix in ("-wal", "-shm", "-journal", "-WAL"):
            sidecar = self.source / ("jobs.sqlite3" + suffix)
            sidecar.touch()
            with self.assertRaisesRegex(ValueError, "sidecar"):
                self.snapshot()
            sidecar.unlink()
        (self.source / "jobs.encrypted.sqlite3").write_bytes(b"fictional encrypted database")
        with self.assertRaisesRegex(ValueError, "original key"):
            self.snapshot()
        (self.source / "workspace-key.dpapi").write_bytes(b"fictional sealed key")
        with self.assertRaisesRegex(ValueError, "byte budget"):
            backup.create(self.source, self.root, 1)
        self.assertFalse(list(self.root.glob("smart-jobseeker-backup-*")))
        folder, _ = self.snapshot()
        self.assertEqual((folder / "contents/workspace-key.dpapi").read_bytes(), b"fictional sealed key")
        with self.assertRaisesRegex(ValueError, "outside the source"):
            backup.create(self.source, self.empty, self.budget)

    def test_workspace_entry_limit_counts_directories_and_files_on_each_copy(self):
        with patch.object(backup, "MAX_WORKSPACE_ENTRIES", 4):
            with self.assertRaisesRegex(ValueError, "directory and file count budget"):
                self.snapshot()
            self.assertFalse(list(self.root.glob("smart-jobseeker-backup-*")))
        with patch.object(backup, "MAX_WORKSPACE_ENTRIES", 5):
            folder, digest = self.snapshot()
            restored = backup.verify_or_restore(folder, self.budget, digest, self.root)
            self.assertEqual((restored["files"], restored["directories"]), (2, 3))
        with patch.object(backup, "MAX_WORKSPACE_ENTRIES", 4):
            with self.assertRaisesRegex(ValueError, "directory and file count budget"):
                backup.verify_or_restore(folder, self.budget, digest, self.root)
        self.assertEqual(len(list(self.root.glob("smart-jobseeker-restore-*"))), 1)

    def test_tampering_missing_artifacts_and_unexpected_files_refuse_restore(self):
        folder, digest = self.snapshot()
        payload = folder / "contents"
        saved = payload / self.evidence.relative_to(self.source)
        original = saved.read_bytes()
        for change in ("wrong manifest", "edited", "missing", "extra", "empty directory"):
            with self.subTest(change=change):
                if change == "edited":
                    saved.write_bytes(b"x" * len(original))
                elif change == "missing":
                    saved.unlink()
                elif change == "extra":
                    (payload / "unexpected.txt").touch()
                elif change == "empty directory":
                    (payload / self.empty.relative_to(self.source)).rmdir()
                with self.assertRaisesRegex(ValueError, "differ"):
                    backup.verify_or_restore(folder, self.budget, "a"*64 if change == "wrong manifest" else digest, self.root)
                self.assertFalse(list(self.root.glob("smart-jobseeker-restore-*")))
                saved.write_bytes(original)
                (payload / "unexpected.txt").unlink(missing_ok=True)
                (payload / self.empty.relative_to(self.source)).mkdir(exist_ok=True)
        self.assertEqual(self.evidence.read_bytes(), original)

    @unittest.skipIf(os.name == "nt", "Creating a Windows symlink may require elevated privileges")
    def test_linked_inputs_are_not_copied(self):
        outside = self.root / "outside.txt"
        outside.write_bytes(b"private external fixture")
        (self.source / "linked").symlink_to(outside)
        with self.assertRaisesRegex(ValueError, "link"):
            self.snapshot()
        self.assertFalse(list(self.root.glob("smart-jobseeker-backup-*")))
