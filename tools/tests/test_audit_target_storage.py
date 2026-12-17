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

    def test_unavailable_allocation_is_reported(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "busy").write_bytes(b"x")
            with patch.object(storage, "allocation_reader") as reader:
                reader.return_value.side_effect = PermissionError()
                self.assertEqual(storage.inventory(folder, 1)["errors"], 1)
