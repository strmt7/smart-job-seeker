"""Verify transfer and retry of a catalogue pair across qualification volumes."""

import errno
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_model_preferences as models
    import qualify_preparation_ui as preparation


class ReviewedModelStagingTests(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory()
        self.addCleanup(private.cleanup)
        # Windows runners can expose TEMP through an 8.3 name or junction.
        # Build every staged path from the same physical root as the owner.
        self.root = Path(private.name).resolve(strict=True)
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

    def test_memory_refusal_before_spawn_releases_only_staged_inputs(self):
        owner = models.StagedInputs(self.root)
        staged = self.root / "staged.dll"
        staged.write_bytes(b"fixture")
        owner.track(staged)
        with patch("qualify_rehearsal.physical_reserve_bytes", return_value=8 * models.GIB), \
                patch("qualify_rehearsal.available_physical_bytes", return_value=0), \
                self.assertRaises(models.AdmissionRefused):
            owner.supervise(models.run, ["unused"], {}, self.root / "unused.log",
                            memory_limit_bytes=models.GIB, host_reserve_bytes=8 * models.GIB)
        self.assertEqual(owner.finish()["removed"], 1)
        self.assertFalse(staged.exists())
        self.assertTrue((self.source / "weights.gguf").exists())

    def test_owner_refuses_noncanonical_and_outside_inputs(self):
        private = self.root / "private"
        private.mkdir()
        owner = models.StagedInputs(private)
        staged = private / "staged.dll"
        staged.write_bytes(b"fixture")
        for path in (private / ".." / private.name / staged.name, self.source / "weights.gguf"):
            with self.subTest(path=path.name), self.assertRaisesRegex(ValueError, "escaped"):
                owner.track(path)
        self.assertEqual(owner.finish()["removed"], 0)
        self.assertTrue(staged.is_file())
        self.assertTrue((self.source / "weights.gguf").is_file())

    def test_links_on_the_same_volume_and_preserves_a_completed_stage(self):
        models.stage_reviewed_model(self.root, self.source)
        self.assertTrue(os.path.samefile(self.source / "weights.gguf", self.cache / "weights.gguf"))
        with self.assertRaises(FileExistsError):
            models.stage_reviewed_model(self.root, self.source)
        self.assertEqual((self.cache / "catalogue.json").read_bytes(), models.CATALOGUE.read_bytes())

    def test_only_staged_inputs_are_released_after_exit(self):
        for across in (False, True):
            with self.subTest(across=across):
                root = self.root / str(across)
                root.mkdir()
                owner = models.StagedInputs(root)
                link = OSError(errno.EXDEV, "different volume") if across else os.link
                with patch.object(models.os, "link", side_effect=link):
                    models.stage_reviewed_model(root, self.source, owner)
                staged = root / self.cache.relative_to(self.root)
                evidence = staged / "retained.log"
                evidence.write_bytes(b"observations")
                owner.supervise(lambda: {"exit_code": 1})
                result = owner.finish()
                self.assertEqual(result["removed"], 2)
                self.assertEqual(result["retained"], 0)
                self.assertEqual(list(staged.glob("*.gguf")), [])
                self.assertEqual(evidence.read_bytes(), b"observations")
                self.assertEqual((self.source / "weights.gguf").read_bytes(), b"fictional weights")

    def test_uncertain_exit_and_replaced_inputs_are_retained(self):
        root = self.root
        owner = models.StagedInputs(root)
        path = root / "temporary.dll"
        path.write_bytes(b"test")
        owner.track(path)
        with self.assertRaises(RuntimeError):
            owner.supervise(Mock(side_effect=RuntimeError("no teardown receipt")))
        self.assertEqual(owner.finish()["state"], "retained_unconfirmed")
        self.assertTrue(path.exists())
        retained = models.StagedInputs(root)
        retained.track(path)
        replacement = root / "other.dll"
        replacement.write_bytes(b"test")
        os.replace(replacement, path)
        self.assertEqual(retained.finish()["retained"], 1)
        self.assertEqual(path.read_bytes(), b"test")
        retained = models.StagedInputs(root)
        retained.track(path)
        path.write_bytes(b"modified during the run")
        self.assertEqual(retained.finish()["retained"], 1)
        self.assertTrue(path.exists())
        with self.assertRaises(ValueError):
            retained.track(root.parent / "outside")

    def test_interruption_requires_confirmed_drain_before_cleanup(self):
        for drained in (True, False):
            root = self.root
            owner = models.StagedInputs(root)
            path = root / f"private-{drained}.dll"
            path.write_bytes(b"staged")
            owner.track(path)
            error = models.QualificationInterrupted("operator_interrupt", "interrupted")
            error.result = {"interruption": {"owned_tree_drained": drained}}
            with self.assertRaises(models.QualificationInterrupted):
                owner.supervise(Mock(side_effect=error))
            self.assertEqual(owner.finish()["removed"], int(drained))
            self.assertEqual(path.exists(), not drained)

    def test_bad_inventory_releases_copied_runtime_without_touching_package(self):
        prefix = "dependencies/llama-cpp"
        name = f"{prefix}/engine.dll"
        binary = self.source / name
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"fixture")
        root = self.root
        owner = models.StagedInputs(root)
        with self.assertRaisesRegex(ValueError, "Staged file differs"):
            preparation.copy_runtime(self.source, {name: "0" * 64}, prefix, root / "private", owner)
        self.assertEqual(owner.finish()["removed"], 1)
        self.assertFalse((root / "private/engine.dll").exists())
        self.assertEqual(binary.read_bytes(), b"fixture")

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
