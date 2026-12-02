"""Verify sequential collection and independent grading of panel segments."""

import argparse
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import qualify_preparation_ui as preparation
import summarize_form_panel as grader


class PreparationPanelTests(unittest.TestCase):
    """Keep the original attempts and account for missing receipts."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.repo = Path(temporary.name).resolve()
        self.root = self.repo / "target"
        self.root.mkdir()
        self.panel = self.root / "inputs"
        self.panel.mkdir()
        self.corpus = self.panel / "intake-corpus.private.json"
        self.digest = "a" * 64
        self.cases = {}
        for case_id, partition in [("third", "held_out"), ("frozen-dev", "development"),
                                   ("second", "held_out"), ("first", "held_out")]:
            self.cases[case_id] = {
                "id": case_id, "partition": partition, "used_for_tuning": partition == "development",
                "input_manifest_sha256": "b" * 64, "profile_sha256": "c" * 64,
                "candidate_snapshot_sha256": "d" * 64,
            }
        self.args = argparse.Namespace(run_panel=self.panel, corpus=self.corpus, partition="held_out",
                                       after_case=None, max_cases=None)
        self.flags = [self.root / name for name in ("package", "node", "playwright", "model")]

    def run_segment(self, run_case):
        inputs = (self.panel, self.corpus, self.cases, self.digest)
        with (patch.object(preparation, "REPO", self.repo),
              patch.object(preparation, "frozen_panel_inputs", return_value=inputs),
              patch.object(preparation, "verify_panel_inputs") as preflight,
              patch.object(preparation, "run_case", side_effect=run_case),
              redirect_stdout(StringIO())):
            result = preparation.run_panel(self.args, *self.flags)
            preflight.assert_called_once_with(*inputs)
            return result

    def test_scored_failure_continues_and_segment_can_resume_after_last_case(self):
        launched = []

        def case(folder, args, package, node, playwright, model, *, expected_binding):
            self.assertTrue(folder.is_dir())
            self.assertEqual(preparation.compiled_binding(self.cases[args.case_id], self.digest), expected_binding)
            launched.append((args.case_id, folder, model))
            return args.case_id != "first"

        self.args.max_cases = 2
        self.assertFalse(self.run_segment(case))
        self.assertEqual([entry[0] for entry in launched], ["first", "second"])
        first = launched[0]
        second = launched[1]
        self.assertEqual(first[2], self.flags[3])
        self.assertTrue(second[2].is_relative_to(first[1]))
        self.args.after_case = "second"
        self.assertTrue(self.run_segment(case))
        self.assertEqual(launched[-1][0], "third")
        self.assertNotEqual(first[1].parent, launched[-1][1].parent)
        self.assertEqual(len(list(self.root.glob("preparation-panel-*/panel-run.private.json"))), 2)

    def test_harness_failure_leaves_attempt_and_stops_before_next_case(self):
        def case(folder, args, *_flags, **_binding):
            self.assertEqual(args.case_id, "first")
            (folder / preparation.RECEIPT_NAME).write_text("{}", encoding="utf-8")
            raise RuntimeError("Owned UI did not terminate")

        with self.assertRaisesRegex(RuntimeError, "did not terminate"):
            self.run_segment(case)
        [directory] = self.root.glob("preparation-panel-*")
        self.assertTrue((preparation.panel_case_folder(directory, "first") / preparation.RECEIPT_NAME).is_file())
        self.assertFalse(preparation.panel_case_folder(directory, "second").exists())

    def test_collector_rejects_reordered_or_misbound_manifest(self):
        def case(folder, args, *_flags, **_binding):
            (folder / preparation.RECEIPT_NAME).write_text("{}", encoding="utf-8")
            return True

        self.args.max_cases = 2
        self.assertTrue(self.run_segment(case))
        [directory] = self.root.glob("preparation-panel-*")
        receipts = grader.panel_receipt_paths(directory, self.root, self.cases, "held_out", self.digest)
        self.assertEqual(list(receipts.values()), ["first", "second"])
        with self.assertRaisesRegex(ValueError, "different corpus or partition"):
            grader.panel_receipt_paths(directory, self.root, self.cases, "development", self.digest)
        manifest = directory / preparation.PANEL_RUN_NAME
        payload = json.loads(manifest.read_bytes())
        payload["cases"].reverse()
        manifest.write_text(json.dumps(payload), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "case order differs"):
            grader.panel_receipt_paths(directory, self.root, self.cases, "held_out", self.digest)


if __name__ == "__main__":
    unittest.main()
