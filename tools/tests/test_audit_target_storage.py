"""Verify storage accounting using disposable synthetic files."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import audit_target_storage as storage


class StorageTests(unittest.TestCase):
    def test_rollback_requires_the_matching_active_checkout(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            checkout = root / "bulk" / "repo"
            checkout.mkdir(parents=True)
            backup = root / "repo.nvme-transfer"
            backup.mkdir()
            for wrong in (backup, root / "other", Path("repo.nvme-transfer")):
                with self.assertRaises((ValueError, OSError)):
                    storage.rollback_directory(wrong, checkout)
            alias = root / "repo"
            alias.mkdir()
            with self.assertRaises(ValueError):
                storage.rollback_directory(backup, checkout)
            with patch.object(storage, "linked", side_effect=[True]), self.assertRaises(ValueError):
                storage.rollback_directory(backup, checkout)
            with patch.object(storage, "linked", side_effect=[True, False]), patch.object(
                Path, "samefile", return_value=True
            ):
                self.assertEqual(storage.rollback_directory(backup, checkout), backup)
            with patch.object(storage, "linked", side_effect=[True, True]), patch.object(
                Path, "samefile", return_value=True
            ), self.assertRaises(ValueError):
                storage.rollback_directory(backup, checkout)

    @unittest.skipUnless(os.name == "nt", "Windows allocation semantics")
    def test_windows_counts_cluster_allocation_for_ordinary_file(self):
        with tempfile.TemporaryDirectory() as folder:
            sample = Path(folder) / "ordinary"
            sample.write_bytes(os.urandom(65537))
            info = sample.stat()
            size = storage.allocation_reader()(str(sample), info)
            self.assertGreaterEqual(size, info.st_size)
            self.assertEqual(storage.inventory(folder, 0)["large_allocated_bytes"], size)

    def test_usage_never_starts_an_inventory(self):
        with patch.object(storage, "inventory") as scan, patch("sys.stdout"), patch("sys.stderr"):
            for args, code in [(["--help"], 0), (["--unknown"], 2), (["--run"], 2)] + [
                (["--run", name], 2) for name in ("", "..", ".. ", "../x", "a\\b", "C:x")
            ]:
                with self.subTest(args=args), self.assertRaises(SystemExit) as result:
                    storage.main(args)
                self.assertEqual(result.exception.code, code)
            scan.assert_not_called()

    def test_run_scopes_inventory_to_one_output(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            (root / "target").mkdir()
            with patch.object(storage, "__file__", str(root / "tools" / "audit.py")), patch(
                "sys.stdout"
            ), patch.object(storage, "inventory", return_value={"errors": 0}) as scan:
                self.assertEqual(storage.main(["--run", "run-1"]), 0)
                scan.assert_called_once_with(root / "target" / "run-1")
                scan.reset_mock()
                self.assertEqual(storage.main(["--all-sizes"]), 0)
                scan.assert_called_once_with(root / "target", minimum=0)

    def test_links_and_independent_copies(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "small").write_bytes(b"x")
            source = root / "model"
            source.write_bytes(b"identical")
            (root / "copy").write_bytes(source.read_bytes())
            (root / "nested").mkdir()
            os.link(source, root / "nested" / "alias")
            result = storage.inventory(root, 9)
            self.assertEqual(result["errors"], 0)
            self.assertEqual(result["logical_bytes"], 28)
            self.assertEqual(result["small_logical_bytes"], 1)
            self.assertEqual(result["large_link_aliases"], 1)
            allocated = storage.allocation_reader()
            self.assertEqual(result["large_allocated_bytes"], sum(
                allocated(str(path), path.stat()) for path in (source, root / "copy")
            ))

    def test_extension_totals_are_independent_without_recounting_storage(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "library.DLL"
            source.write_bytes(b"abcd")
            os.link(source, root / "alias.dll")
            os.link(source, root / "mixed.gguf")
            (root / "small.dll").write_bytes(b"x")
            with patch.object(storage, "allocation_reader") as reader:
                reader.return_value.return_value = 4096
                report = storage.inventory(root, 4)
                reader.return_value.assert_called_once()
            self.assertEqual(report["large_allocated_bytes"], 4096)
            self.assertEqual(report["large_link_aliases"], 2)
            self.assertEqual(report["by_extension"][".dll"], dict(
                files=3, logical_bytes=9, small_logical_bytes=1,
                large_link_aliases=1, large_allocated_bytes=4096))
            self.assertEqual(report["by_extension"][".gguf"]["large_allocated_bytes"], 4096)

    def test_unseen_links_count_allocation_once_until_every_name_is_seen(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            run = root / "run"
            run.mkdir()
            source = run / "tiny.gguf"
            source.write_bytes(b"one")
            os.link(source, run / "second.gguf")
            os.link(source, root / "outside")
            with patch.object(storage, "allocation_reader") as reader:
                reader.return_value.return_value = 4096
                partial = storage.inventory(run, minimum=0)
                full = storage.inventory(root, minimum=0)
            self.assertEqual(partial["large_unseen_link_bytes"], 4096)
            self.assertEqual(full["large_unseen_link_bytes"], 0)
            self.assertEqual(full["large_allocated_bytes"], 4096)
            self.assertEqual(full["large_link_aliases"], 2)
            self.assertEqual(full["logical_bytes"], 9)

    def test_unavailable_allocation_is_reported(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "busy").write_bytes(b"x")
            with patch.object(storage, "allocation_reader") as reader:
                reader.return_value.side_effect = PermissionError()
                self.assertEqual(storage.inventory(folder, 1)["errors"], 1)
