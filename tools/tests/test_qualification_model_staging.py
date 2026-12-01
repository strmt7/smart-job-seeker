"""Verify transfer and retry of a catalogue pair across qualification volumes."""

import errno
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_model_preferences as models
    import qualify_preparation_ui as preparation


class ReviewedModelStagingTests(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        self.root = Path(private.name)
        self.source = self.root / "source"
        self.source.mkdir()
        catalogue = {"revision": "fixture"}
        for kind in ("weights", "projector"):
            raw = f"fictional {kind}".encode()
            name = f"{kind}.gguf"
            (self.source / name).write_bytes(raw)
            catalogue[kind] = {"name": name, "size": len(raw), "sha256": hashlib.sha256(raw).hexdigest()}
        tracked = self.root / "catalogue.json"
        tracked.write_text(json.dumps(catalogue), encoding="utf-8")
        (self.source / tracked.name).write_bytes(tracked.read_bytes())
        self.enterContext(patch.object(models, "CATALOGUE", tracked))
        self.cache = self.root / "appdata/smart-job-seeker-control/native-models/fixture"

    def test_links_on_the_same_volume_and_preserves_a_completed_stage(self):
        models.stage_reviewed_model(self.root, self.source)
        self.assertTrue(os.path.samefile(self.source / "weights.gguf", self.cache / "weights.gguf"))
        with self.assertRaises(FileExistsError):
            models.stage_reviewed_model(self.root, self.source)
        self.assertEqual((self.cache / "catalogue.json").read_bytes(), models.CATALOGUE.read_bytes())

    def test_verifies_copied_bytes_and_retries_after_a_partial_stage(self):
        with patch.object(models.os, "link", side_effect=OSError(errno.EXDEV, "different volume")):
            projector = self.source / "projector.gguf"
            original = projector.read_bytes()
            projector.write_bytes(original[::-1])
            with self.assertRaisesRegex(ValueError, "copied model"):
                models.stage_reviewed_model(self.root, self.source)
            self.assertFalse(self.cache.exists())
            projector.write_bytes(original)
            models.stage_reviewed_model(self.root, self.source)
        for artifact in self.source.iterdir():
            copied = self.cache / artifact.name
            self.assertEqual(copied.read_bytes(), artifact.read_bytes())
            self.assertFalse(os.path.samefile(copied, artifact))

    def test_preserves_link_errors_and_refuses_a_copy_that_will_not_fit(self):
        with patch.object(models.os, "link", side_effect=PermissionError(errno.EACCES, "denied")):
            with self.assertRaises(PermissionError):
                models.stage_reviewed_model(self.root, self.source)
        with (patch.object(models.os, "link", side_effect=OSError(errno.EXDEV, "different volume")),
              patch.object(models.shutil, "disk_usage") as usage):
            usage.return_value.free = 0
            with self.assertRaisesRegex(ValueError, "disk space"):
                models.stage_reviewed_model(self.root, self.source)
        self.assertFalse(self.cache.exists())

    def test_native_runtime_selection_requires_the_actual_staged_inventory(self):
        prefix = "dependencies/llama-cpp"
        name = f"{prefix}/llama-server.exe"
        binary = self.source / name
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"Fictional runtime file")
        control = self.root / "private-control"
        pointer = control / "tool-llama-cpp.json"
        with self.assertRaisesRegex(ValueError, "Staged file differs"):
            preparation.install_tool(control, self.source, "llama-cpp", prefix, {name: "0" * 64}, "failed")
        self.assertFalse(pointer.exists())
        inventory = {name: models.digest(binary)}
        same_package = self.source / ".." / self.source.name
        selected = preparation.install_tool(control, same_package, "llama-cpp", prefix, inventory, "good")
        self.assertEqual(models.digest(selected / binary.name), inventory[name])
        self.assertEqual(json.loads(pointer.read_bytes()), {"id": "good"})


if __name__ == "__main__":
    unittest.main()
