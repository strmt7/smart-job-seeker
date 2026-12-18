"""Regression cases for compiled, offline Strata cancellation evidence."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import strata_cancel_case as case


class CancellationEvidence(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.task = "a" * 32
        self.fixture = {"job_id": "job", "copy_id": "source", "archive_inventory_sha256": "b" * 64}
        self.image = self.root / "screenshots/0001.png"
        self.image.parent.mkdir()
        self.image.write_bytes(b"fixture")
        self.answer = self.root / "answers/progress-entries-001.json"
        self.answer.parent.mkdir()
        self.answer.write_text(json.dumps({"entry_index": 1, "fields": [{
            "label": "Email", "image": self.image.name, "sha256": case.digest(self.image)}]}))
        self.checkpoint = case.digest(self.answer)
        self.inventory = self.root / "stopped-preparation-manifest.json"
        self.inventory.write_text(json.dumps({"attempt_id": self.task, "run_status": "cancelled",
            "final_review_recorded": False, "files": {"answers/" + self.answer.name: {
                "sha256": self.checkpoint}}}))
        self.status = {"job_id": "job", "task_id": self.task, "status": "cancelled", "record_saved": True,
            "source_page": {"attempt_id": "source", "inventory_sha256": "b" * 64},
            "retained_preparation": {"name": self.inventory.name, "status": "saved",
                                     "sha256": case.digest(self.inventory)}}
        self.history = {"entry_index": 1, "label": "Email", "matched_at_capture": True}

    def verify(self):
        def read(route, body):
            self.assertIn(route, case.READS)
            return {case.STATUS: self.status, case.ANSWERS: {"preparation": {"items": [self.history]}},
                    case.PENDING: {"active": False}}[route]
        return case.check_saved(read, self.fixture, self.task, self.root, self.checkpoint)

    def test_requires_an_unchanged_checkpoint_image_and_inventory(self):
        self.assertEqual(self.verify(), case.digest(self.inventory))
        for path in (self.image, self.answer, self.inventory):
            with self.subTest(path=path.name):
                original = path.read_bytes()
                path.write_bytes(original + b" ")
                with self.assertRaises(RuntimeError):
                    self.verify()
                path.write_bytes(original)

    def test_rejects_replaced_outcomes_wrong_history_and_leftover_runtime(self):
        for key, value in (("status", "complete"), ("task_id", "other"), ("result", {"complete": True})):
            with self.subTest(key=key):
                previous = self.status.get(key)
                self.status[key] = value
                with self.assertRaises(RuntimeError):
                    self.verify()
                self.status[key] = previous
        self.history["matched_at_capture"] = False
        with self.assertRaises(RuntimeError):
            self.verify()
        self.history["matched_at_capture"] = True
        (self.root / "model-runtime").mkdir()
        with self.assertRaises(RuntimeError):
            self.verify()
