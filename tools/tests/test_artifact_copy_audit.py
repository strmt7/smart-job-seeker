"""Read-only retention audits require two independent, frozen file identities."""

import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    from audit_artifact_copies import audit_copies, digest_file, open_or_stat, read_inventory


def sha(content):
    return hashlib.sha256(content).hexdigest()


class ArtifactCopyAuditTests(unittest.TestCase):
    def setUp(self):
        owned = tempfile.TemporaryDirectory()
        self.addCleanup(owned.cleanup)
        self.root = Path(owned.name).resolve()
        self.candidate, self.retained = self.root / "candidate", self.root / "retained"
        self.candidate.mkdir()
        self.retained.mkdir()

    def pair(self, name, candidate, retained):
        for root, content in ((self.candidate, candidate), (self.retained, retained)):
            path = root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)

    def audit(self, files, protected=(), budget=128):
        return audit_copies(self.candidate, self.retained, files, set(protected), budget)

    def test_exact_independent_copy_preserves_protected_inputs(self):
        self.pair("capture/source.html", b"recorded", b"recorded")
        self.pair("report.json", b"original", b"retained")
        files = {"capture/source.html": sha(b"recorded"), "report.json": sha(b"original")}
        result = self.audit(files, {"report.json"})
        self.assertEqual(result["counts"], {"verified_copy": 1, "protected": 1}, result["artifacts"])
        self.assertEqual(result["reserved_read_bytes"], 16)
        self.assertEqual((self.candidate / "report.json").read_bytes(), b"original")
        self.assertEqual((self.retained / "report.json").read_bytes(), b"retained")
        self.assertEqual(sorted(p.name for p in self.root.iterdir()), ["candidate", "retained"])

    def test_same_length_mutations_and_rebased_or_missing_inputs_are_visible(self):
        self.pair("a", b"old!", b"new!")
        self.pair("b", b"longer", b"short")
        self.pair("c", b"replaced", b"replaced")
        result = self.audit({"a": sha(b"old!"), "b": sha(b"short"),
                             "c": sha(b"original"), "missing": sha(b"lost")})
        [retained_changed, size_changed, both_changed, missing] = result["artifacts"]
        self.assertEqual(retained_changed["status"], "fingerprint_changed", retained_changed)
        self.assertTrue(retained_changed["candidate_matches"])
        self.assertFalse(retained_changed["retained_matches"])
        self.assertEqual(size_changed["status"], "different_size")
        self.assertEqual(both_changed["status"], "fingerprint_changed", both_changed)
        self.assertFalse(both_changed["candidate_matches"])
        self.assertFalse(both_changed["retained_matches"])
        self.assertEqual(missing["status"], "unavailable")

    def test_hardlink_cannot_be_counted_as_an_independent_copy(self):
        original = self.candidate / "shared"
        original.write_bytes(b"shared")
        os.link(original, self.retained / "shared")
        result = self.audit({"shared": sha(b"shared")})
        self.assertEqual(result["counts"], {"same_file": 1})
        self.assertEqual(result["reserved_read_bytes"], 0)

    def test_reads_file_id_from_the_open_handle_when_path_metadata_disagrees(self):
        self.pair("capture", b"fixture", b"fixture")
        real_lstat = Path.lstat

        def pathname_metadata(path):
            info = real_lstat(path)
            if path == self.candidate / "capture":
                return SimpleNamespace(
                    st_mode=info.st_mode, st_dev=info.st_dev, st_ino=0,
                    st_size=info.st_size, st_mtime_ns=info.st_mtime_ns,
                    st_ctime_ns=info.st_ctime_ns + 100,
                )
            return info

        with patch.object(Path, "lstat", pathname_metadata):
            result = self.audit({"capture": sha(b"fixture")})
        self.assertEqual(result["counts"], {"verified_copy": 1}, result["artifacts"])

    @unittest.skipUnless(os.name == "posix", "Fixture replaces a pathname while its handle is open")
    def test_equal_bytes_at_a_replaced_path_do_not_keep_the_verified_file_identity(self):
        self.pair("capture", b"fixture", b"fixture")
        replacement = self.root / "replacement"
        replacement.write_bytes(b"fixture")

        def replaced_after_read(file, before):
            digest = digest_file(file, before)
            if replacement.exists():
                replacement.replace(self.candidate / "capture")
            return digest

        with patch("audit_artifact_copies.digest_file", replaced_after_read):
            result = self.audit({"capture": sha(b"fixture")})
        row, = result["artifacts"]
        self.assertEqual(row["status"], "unavailable")
        self.assertEqual(row["error"], "Artifact changed after reading")

    def test_symlinked_directory_and_final_file_stay_unavailable(self):
        self.pair("entry", b"known", b"known")
        self.pair("nested/saved", b"known", b"known")
        (self.candidate / "entry").unlink()
        try:
            (self.candidate / "entry").symlink_to(self.retained / "entry")
            (self.candidate / "redirected").symlink_to(self.retained / "nested", target_is_directory=True)
        except OSError as error:
            self.skipTest(f"Symlinks unavailable in this runner: {error.winerror if os.name == 'nt' else error.errno}")
        (self.retained / "redirected").mkdir()
        (self.retained / "redirected/saved").write_bytes(b"known")
        result = self.audit({"entry": sha(b"known"), "redirected/saved": sha(b"known")})
        self.assertEqual(result["counts"], {"unavailable": 2})
        self.assertEqual(result["reserved_read_bytes"], 0)

    def test_budget_counts_both_copies_and_never_opens_an_oversized_pair(self):
        self.pair("large", b"12345", b"12345")
        self.pair("small", b"1", b"1")
        result = self.audit({"large": sha(b"12345"), "small": sha(b"1")}, budget=6)
        self.assertEqual(result["counts"], {"read_budget_exceeded": 1, "verified_copy": 1}, result["artifacts"])
        self.assertEqual(result["reserved_read_bytes"], 2)

    def test_short_windows_sharing_failures_are_retried_before_reads(self):
        sharing = OSError("temporary fixture share lock")
        sharing.winerror = 32
        calls = []

        def eventually_available():
            calls.append(None)
            if len(calls) < 3:
                raise sharing
            return "available"

        def unexpected_failure():
            raise PermissionError("fixture access")

        with patch("audit_artifact_copies.time.sleep") as pause:
            self.assertEqual(open_or_stat(eventually_available), "available")
            self.assertEqual(pause.call_count, 2)
            with self.assertRaises(PermissionError):
                open_or_stat(unexpected_failure)
            self.assertEqual(pause.call_count, 2)

    def test_manifest_paths_and_root_aliases_are_checked(self):
        path = self.root / "receipt.private.json"
        for name in ("../secret", "/secret", "nested//secret", "nested/./secret",
                     "C:settings", "nested\\secret"):
            with self.subTest(name=name):
                path.write_bytes(json.dumps({"files": {name: sha(b"known")}}).encode())
                with self.assertRaisesRegex(ValueError, "relative path"):
                    read_inventory(path)
        path.write_text('{"files":{"one":"other","one":"same"}}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            read_inventory(path)
        for other in (self.candidate, self.candidate / "nested"):
            other.mkdir(exist_ok=True)
            with self.assertRaisesRegex(ValueError, "distinct roots"):
                audit_copies(self.candidate, other, {"x": sha(b"known")}, set(), 8)
