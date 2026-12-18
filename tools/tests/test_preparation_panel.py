"""Verify sequential collection and independent grading of panel segments."""

import argparse
from contextlib import redirect_stderr, redirect_stdout
import hashlib
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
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
        self.flags[0].mkdir()
        self.package_manifest = self.flags[0] / "package-manifest.json"
        self.package_manifest.write_bytes(b'{"fixture":"original"}')

    def run_segment(self, run_case, source_states=None):
        inputs = (self.panel, self.corpus, self.cases, self.digest)
        with (patch.object(preparation, "REPO", self.repo),
              patch.object(preparation, "frozen_panel_inputs", return_value=inputs),
              patch.object(preparation, "verify_panel_inputs") as preflight,
              patch.object(preparation, "preparation_source_state",
                           return_value=({}, {}), side_effect=source_states),
              patch.object(preparation, "run_case", side_effect=run_case),
              redirect_stdout(StringIO())):
            result = preparation.run_panel(self.args, *self.flags)
            preflight.assert_called_once_with(*inputs)
            return result

    def previous_receipt(self, *, interruption=None):
        segment = self.root / "previous"
        segment.mkdir()
        manifest = {"partition": "held_out", "corpus_sha256": self.digest, "after_case": None,
                    "max_cases": 2, "cases": ["first", "second"]}
        (segment / preparation.PANEL_RUN_NAME).write_text(json.dumps(manifest), encoding="utf-8")
        folder = preparation.panel_case_folder(segment, "first")
        folder.mkdir()
        steps = [{"name": name, "exit_code": 0} for name in ("seed", "build", "ui")]
        if interruption is not None:
            steps[-1]["interruption"] = interruption
        receipt = {"original_case": preparation.compiled_binding(self.cases["first"], self.digest),
                   "source_sha256": hashlib.sha256(b"{}").hexdigest(), "sources": {},
                   "app_sha256": "a" * 64, "browser_sha256": "b" * 64,
                   "complete": interruption is None, "steps": steps}
        preparation.publish_case_receipt(folder, receipt)
        return folder / preparation.RECEIPT_NAME

    def test_receipt_resume_starts_after_its_bound_case_and_keeps_executables(self):
        self.args.after_receipt = self.previous_receipt(
            interruption={"reason": "operator_interrupt", "owned_tree_drained": True})
        self.args.max_cases = 1
        launched = []

        def case(folder, args, *_flags, execution, **_binding):
            launched.append((args.case_id, execution.binaries))
            return True

        self.assertTrue(self.run_segment(case))
        self.assertEqual(launched, [("second", ("a" * 64, "b" * 64))])
        [directory] = self.root.glob("preparation-panel-*")
        manifest = json.loads((directory / preparation.PANEL_RUN_NAME).read_bytes())
        self.assertEqual((manifest["after_case"], manifest["cases"]), ("first", ["second"]))

    def test_receipt_resume_rejects_changed_sources_or_an_unconfirmed_stop(self):
        self.args.after_receipt = self.previous_receipt(
            interruption={"reason": "operator_interrupt", "owned_tree_drained": False})

        def unexpected(*_args, **_kwargs):
            self.fail("An incompatible resume must stop before launching a case")

        with self.assertRaisesRegex(ValueError, "teardown"):
            self.run_segment(unexpected)
        receipt = json.loads(self.args.after_receipt.read_bytes())
        receipt["steps"][-1]["interruption"]["owned_tree_drained"] = True
        receipt["source_sha256"] = "0" * 64
        self.args.after_receipt.write_text(json.dumps(receipt), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "different build inputs"):
            self.run_segment(unexpected)
        self.assertFalse(list(self.root.glob("preparation-panel-*")))

    def test_package_manifest_change_stops_before_allocating_another_case(self):
        launched = []
        self.args.max_cases = 2

        def case(_folder, args, *_flags, **_binding):
            launched.append(args.case_id)
            self.package_manifest.write_bytes(b'{"fixture":"replacement"}')
            return True

        with self.assertRaisesRegex(RuntimeError, "package manifest changed between panel cases"):
            self.run_segment(case)
        self.assertEqual(launched, ["first"])
        [segment] = self.root.glob("preparation-panel-*")
        self.assertFalse(preparation.panel_case_folder(segment, "second").exists())

    def test_receipt_resume_refuses_a_different_package_manifest(self):
        self.args.after_receipt = self.previous_receipt(
            interruption={"reason": "operator_interrupt", "owned_tree_drained": True})
        receipt = json.loads(self.args.after_receipt.read_bytes())
        receipt["package_manifest_sha256"] = hashlib.sha256(self.package_manifest.read_bytes()).hexdigest()
        self.args.after_receipt.write_text(json.dumps(receipt), encoding="utf-8")
        self.package_manifest.write_bytes(b'{"fixture":"replacement"}')

        def unexpected(*_args, **_kwargs):
            self.fail("A changed package must stop before launching a case")

        with self.assertRaisesRegex(ValueError, "different package manifest"):
            self.run_segment(unexpected)
        self.assertFalse(list(self.root.glob("preparation-panel-*")))

    def test_runtime_staging_uses_the_verified_manifest_bytes(self):
        files = {
            "dependencies/python/python.exe": b"fictional-python",
            "dependencies/chromium/chrome-headless-shell.exe": b"fictional-browser",
        }
        for relative, content in files.items():
            file = self.flags[0] / relative
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(content)
        manifest = {
            manifest_key: {path: hashlib.sha256(data).hexdigest() for path, data in files.items()
                           if path.startswith(prefix)}
            for manifest_key, prefix in (("python_files", "dependencies/python/"),
                                         ("chromium_files", "dependencies/chromium/"))
        }
        original = json.dumps(manifest).encode()
        identity = hashlib.sha256(original).hexdigest()
        self.package_manifest.write_bytes(original)
        work = self.root.resolve() / "runtime-original"
        work.mkdir()
        owner = preparation.StagedInputs(work)
        browser, observed = preparation.prepare_runtime(work, self.flags[0], None, identity, owner)
        self.assertEqual(browser.read_bytes(), files["dependencies/chromium/chrome-headless-shell.exe"])
        self.assertEqual(observed, identity)
        self.assertEqual(owner.finish()["removed"], len(files))
        self.assertFalse(browser.exists())
        for relative, content in files.items():
            self.assertEqual((self.flags[0] / relative).read_bytes(), content)

        self.package_manifest.write_bytes(original + b"\n")
        rejected = self.root / "runtime-rejected"
        with self.assertRaisesRegex(RuntimeError, "package manifest changed before staging"):
            preparation.prepare_runtime(rejected, self.flags[0], None, identity)
        self.assertFalse(rejected.exists())

    def test_receipt_resume_rejects_a_case_with_a_later_allocation(self):
        self.args.after_receipt = self.previous_receipt()
        segment = self.args.after_receipt.parent.parent
        preparation.panel_case_folder(segment, "second").mkdir()

        def unexpected(*_args, **_kwargs):
            self.fail("A receipt before the last allocated case must not resume")

        with self.assertRaisesRegex(ValueError, "last allocated"):
            self.run_segment(unexpected)
        self.assertFalse(list(self.root.glob("preparation-panel-*")))

    def test_receipt_resume_checks_the_previous_segment_finished(self):
        self.args.after_receipt = self.previous_receipt()
        self.args.max_cases = 1
        launched = []

        def case(folder, args, *_flags, **_binding):
            launched.append(args.case_id)
            return True

        with self.assertRaisesRegex(ValueError, "earlier panel segment stopped"):
            self.run_segment(case)
        self.assertEqual(launched, [])
        segment = self.args.after_receipt.parent.parent
        manifest_path = segment / preparation.PANEL_RUN_NAME
        manifest = json.loads(manifest_path.read_bytes())
        manifest.update(max_cases=1, cases=["first"])
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        self.assertTrue(self.run_segment(case))
        self.assertEqual(launched, ["second"])

    def test_scored_failure_continues_and_segment_can_resume_after_last_case(self):
        launched = []

        def case(folder, args, package, node, playwright, model, *, expected_binding, execution):
            self.assertTrue(folder.is_dir())
            self.assertEqual(preparation.compiled_binding(self.cases[args.case_id], self.digest), expected_binding)
            launched.append((args.case_id, folder, model, execution))
            return args.case_id != "first"

        self.args.max_cases = 2
        self.assertFalse(self.run_segment(case))
        self.assertEqual([entry[0] for entry in launched], ["first", "second"])
        first = launched[0]
        second = launched[1]
        self.assertEqual(first[2], self.flags[3])
        self.assertTrue(second[2].is_relative_to(first[1]))
        self.assertIs(first[3], second[3])
        self.args.after_case = "second"
        self.assertTrue(self.run_segment(case))
        self.assertEqual(launched[-1][0], "third")
        self.assertNotEqual(first[1].parent, launched[-1][1].parent)
        self.assertIsNot(first[3], launched[-1][3])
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

    def test_source_drift_between_cases_leaves_the_next_case_unallocated(self):
        launched = []

        def case(folder, args, *_flags, **_binding):
            launched.append(args.case_id)
            preparation.publish_case_receipt(folder, {"complete": True})
            return True

        initial = ({"Cargo.toml": "first"}, {"runner.py": "fixed"})
        changed = ({"Cargo.toml": "second"}, {"runner.py": "fixed"})
        with self.assertRaisesRegex(RuntimeError, "sources changed between panel cases"):
            self.run_segment(case, [initial, changed])
        self.assertEqual(launched, ["first"])
        [directory] = self.root.glob("preparation-panel-*")
        self.assertTrue((preparation.panel_case_folder(directory, "first") / preparation.RECEIPT_NAME).is_file())
        self.assertFalse(preparation.panel_case_folder(directory, "second").exists())

    @staticmethod
    def backend_activity():
        idle = {"capture_start": 0, "capture_worker": 0, "capture_cancel": 0,
                "strata_session": 0, "strata_request": 0, "native_session": 0,
                "browser_launch": 0, "mail_http_client": 0, "mail_socket": 0,
                "public_fetch": 0, "loopback_request": 0, "inference_http": 0}
        return [dict(idle, capture_start=1, capture_worker=1, capture_cancel=1), idle]

    def test_backend_observation_requires_positive_control_and_idle_reopen(self):
        before, after = self.backend_activity()
        preparation.verify_backend_activity({"backend_activity": [before, after]})
        for evidence in (None, [], [before], [after, after], [after, before],
                         [dict(before, capture_start=True), after],
                         [before, dict(after, mail_socket=0.0)], [before, dict(after, extra=0)]):
            with self.subTest(evidence=evidence), self.assertRaises(RuntimeError):
                preparation.verify_backend_activity({"backend_activity": evidence})
        for key in after:
            with self.subTest(key=key):
                for invalid in (dict(after, **{key: 1}), {k:v for k,v in after.items() if k != key}):
                    with self.assertRaises(RuntimeError):
                        preparation.verify_backend_activity({"backend_activity": [before, invalid]})

    def test_rendered_stop_requires_isolation_and_exact_operation_counts(self):
        args = argparse.Namespace(fixture=None, interrupt=False, strata_cancel=True)
        for key, value in (("stops", 2), ("starts", 0), ("loopback_exempt", True),
                           ("cleanup_complete", False), ("capabilities", 1), ("errors", ["blocked"]),
                           ("valid", True)):
            work = self.root / key
            work.mkdir()

            def run(command, environment, log, *_args, **_kwargs):
                if log.name == "rendered.private.log":
                    self.assertIn("--strata-stop", command)
                    self.assertEqual(environment["WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY"], "1")
                    self.assertEqual(environment["SJS_STRATA_REHEARSAL"], "1")
                    self.assertEqual(environment["WAYPOINT_OBSERVE_RECOVERY"], "1")
                    result = {"scope": "isolated rendered workspace", "terminal": "cancelled",
                              "backend_activity": self.backend_activity(),
                              "history_verified": True, "workspace_reopened": True}
                    isolation = {"ready": {"appcontainer": True, "capabilities": 0,
                                            "network_isolation": {"loopback_exempt": False}},
                                 "closed": {"cleanup_complete": True}, "starts": 1, "stops": 1, "errors": []}
                    for section in (isolation, isolation["ready"], isolation["ready"]["network_isolation"],
                                    isolation["closed"]):
                        if key in section:
                            section[key] = value
                    (work / "recovery.private.json").write_text(json.dumps(result))
                    (work / "isolation.private.json").write_text(json.dumps(isolation))
                return {"exit_code": 0, "seconds": 1}

            with (self.subTest(key=key), patch.object(preparation, "REPO", self.repo),
                  patch.object(preparation, "preparation_source_state", return_value=({}, {})),
                  patch.object(preparation, "digest", return_value="a" * 64),
                  patch.object(preparation, "inventory", return_value={}),
                  patch.object(preparation, "available_physical_bytes", return_value=32 * 2**30),
                  patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
                  patch.object(preparation, "run", side_effect=run), redirect_stdout(StringIO())):
                if key == "valid":
                    self.assertTrue(preparation.run_case(work, args, *self.flags[:3], None))
                else:
                    with self.assertRaisesRegex(RuntimeError, "Missing isolated workspace"):
                        preparation.run_case(work, args, *self.flags[:3], None)
                receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
                self.assertEqual(receipt["complete"], key == "valid")

    def test_build_source_drift_is_detected_before_starting_ui(self):
        work = self.root / "build-drift"
        work.mkdir()
        args = argparse.Namespace(fixture=None, interrupt=False)
        stages = []

        def run(_command, _environment, log, *_limits, **_reserve):
            stages.append(log.name.split(".")[0])
            return {"exit_code": 0, "seconds": 0.0}

        with (patch.object(preparation, "source_snapshot", side_effect=[{"tracked": "old"}, {"tracked": "new"}]),
              patch.object(preparation, "digest", return_value="a" * 64),
              patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
              patch.object(preparation, "run", side_effect=run),
              redirect_stdout(StringIO())):
            with self.assertRaisesRegex(RuntimeError, "Qualification sources changed"):
                preparation.run_case(work, args, *self.flags[:3], None)

        self.assertEqual(stages, ["seed", "build"])
        receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
        self.assertFalse(receipt["complete"])
        self.assertNotIn("evaluation", receipt)

    def test_panel_executable_drift_is_detected_before_starting_ui(self):
        args = argparse.Namespace(fixture=None, interrupt=False)
        state = ({"tracked": "same"}, {})
        original = ("a" * 64, "b" * 64)
        execution = preparation.PanelExecution(state, original)
        for component, observed in (("app", ("c" * 64, original[1])),
                                    ("browser", (original[0], "c" * 64))):
            with self.subTest(component=component):
                work = self.root / component
                work.mkdir()
                with (patch.object(preparation, "preparation_source_state", return_value=state),
                      patch.object(preparation, "digest", side_effect=observed),
                      patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
                      patch.object(preparation, "run", return_value={"exit_code": 0, "seconds": 0.0}) as run,
                      redirect_stdout(StringIO())):
                    with self.assertRaisesRegex(RuntimeError, "app or browser changed between panel cases"):
                        preparation.run_case(work, args, *self.flags[:3], None, execution=execution)
                self.assertEqual(run.call_count, 2)
                receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
                self.assertEqual([step["name"] for step in receipt["steps"]], ["seed", "build"])
                self.assertFalse(receipt["complete"])
                self.assertEqual(execution.binaries, original)

    def test_panel_executables_bind_on_first_case_and_match_the_next(self):
        state = ({"tracked": "same"}, {})
        execution = preparation.PanelExecution(state)
        expected = ("a" * 64, "b" * 64)
        args = argparse.Namespace(fixture=None, interrupt=False)
        for label in ("first", "next"):
            work = self.root / label
            work.mkdir()
            with (patch.object(preparation, "preparation_source_state", return_value=state),
                  patch.object(preparation, "digest", side_effect=[*expected, *expected, "c" * 64]),
                  patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
                  patch.object(preparation, "run", return_value={"exit_code": 0, "seconds": 0.0}) as run,
                  redirect_stdout(StringIO())):
                self.assertTrue(preparation.run_case(work, args, *self.flags[:3], None, execution=execution))
            self.assertEqual(execution.binaries, expected)
            self.assertEqual(run.call_count, 3)
            receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
            self.assertTrue(receipt["complete"])
            self.assertEqual((receipt["app_sha256"], receipt["browser_sha256"]), expected)

    def test_ui_interruption_receipt_retains_the_bound_executables(self):
        work = self.root / "interrupted-ui"
        work.mkdir()
        args = argparse.Namespace(fixture=None, interrupt=False)
        state = ({"tracked": "same"}, {})
        execution = preparation.PanelExecution(state)
        expected = ("a" * 64, "b" * 64)
        finished = {"exit_code": 0, "seconds": 0.0}
        stop = preparation.QualificationInterrupted("operator_interrupt", "Fictional operator interrupted")
        stop.result = {"exit_code": 1, "seconds": 0.0,
                       "interruption": {"reason": "operator_interrupt", "owned_tree_drained": True}}
        with (patch.object(preparation, "preparation_source_state", return_value=state),
              patch.object(preparation, "digest", side_effect=expected),
              patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
              patch.object(preparation, "run", side_effect=[finished, finished, stop]),
              redirect_stdout(StringIO())):
            with self.assertRaises(preparation.QualificationInterrupted):
                preparation.run_case(work, args, *self.flags[:3], None, execution=execution)
        receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
        self.assertFalse(receipt["complete"])
        self.assertEqual((receipt["app_sha256"], receipt["browser_sha256"]), expected)
        self.assertEqual(receipt["package_manifest_sha256"], "f" * 64)
        self.assertEqual(receipt["steps"][-1]["interruption"], stop.result["interruption"])
        self.assertNotIn("ui_sha256", receipt)

    def test_collector_rejects_reordered_or_misbound_manifest(self):
        def case(folder, args, *_flags, **_binding):
            (folder / preparation.RECEIPT_NAME).write_text("{}", encoding="utf-8")
            return True

        self.args.max_cases = 2
        self.assertTrue(self.run_segment(case))
        [directory] = self.root.glob("preparation-panel-*")
        receipts, unfinished = grader.panel_segment_evidence(directory, self.root, self.cases, "held_out", self.digest)
        self.assertEqual(list(receipts.values()), ["first", "second"])
        self.assertEqual(unfinished, {})
        with self.assertRaisesRegex(ValueError, "different corpus or partition"):
            grader.panel_segment_evidence(directory, self.root, self.cases, "development", self.digest)
        manifest = directory / preparation.PANEL_RUN_NAME
        payload = json.loads(manifest.read_bytes())
        payload["cases"].reverse()
        manifest.write_text(json.dumps(payload), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "case order differs"):
            grader.panel_segment_evidence(directory, self.root, self.cases, "held_out", self.digest)

    def test_interrupted_receipt_publication_is_counted_without_scoring_the_case(self):
        case_dir = None

        def case(folder, args, *_flags, **_binding):
            nonlocal case_dir
            case_dir = folder
            self.assertEqual(args.case_id, "first")
            with patch.object(Path, "replace", side_effect=OSError("Interrupted before publication")):
                preparation.publish_case_receipt(folder, {"complete": False})

        with self.assertRaisesRegex(OSError, "Interrupted before publication"):
            self.run_segment(case)
        self.assertFalse((case_dir / preparation.RECEIPT_NAME).exists())
        self.assertEqual(json.loads((case_dir / "qualification.pending").read_bytes()), {"complete": False})

        self.corpus.touch()
        for item in self.cases.values():
            item.update(family="fictional", workflow={"terminal": {"kind": "final_review"}})
        corpus = {"schema": 6, "corpus_id": "fictional-panel"}
        with (patch.object(grader, "read_corpus", return_value=(corpus, self.digest)),
              patch.object(grader, "validate_corpus", return_value=(self.cases, {}))):
            summary = grader.summarize(self.corpus, [], "held_out", self.root,
                                       compiled=True, receipt_directories=[case_dir.parent])
            with self.assertRaisesRegex(ValueError, "collection evidence for the same case"):
                grader.summarize(self.corpus, [], "held_out", self.root, compiled=True,
                                 receipt_directories=[case_dir.parent, case_dir.parent])
        self.assertEqual(summary["counts"]["cases_with_collection_evidence"], 1)
        self.assertEqual(summary["counts"]["collections_without_receipt"], 1)
        self.assertEqual(summary["counts"]["scored"], 0)
        self.assertEqual(summary["counts"]["missing_receipts"], 3)
        self.assertEqual(summary["counts"]["receipts_received"], 0)
        self.assertEqual(summary["counts"]["final_review_rates"]["all_with_collection_evidence"],
                         {"denominator": 1, "fraction": 0.0})
        rows = {row["case"]: row for row in summary["cases"]}
        self.assertEqual(rows["first"]["outcome"], "collection_without_receipt")
        self.assertEqual(rows["first"]["case_directory"], case_dir.relative_to(self.root).as_posix())
        self.assertEqual(rows["second"]["outcome"], "missing_receipt")

    def test_interrupted_receipts_keep_build_identity_without_scoring(self):
        self.corpus.touch()
        for case in self.cases.values():
            case.update(family="fictional", workflow={"terminal": {"kind": "final_review"}})
        corpus = {"schema": 6, "corpus_id": "fictional-panel"}
        first = self.root / "first-receipt.json"
        second = self.root / "second-receipt.json"
        binary = {"app_sha256": "a" * 64, "browser_sha256": "b" * 64}

        def write_receipt(path, case_id, executables):
            payload = dict(
                executables, complete=False, receipt_version=4, scenario="history",
                source_sha256="c" * 64, sources={"tools/qualify_preparation_ui.py": "d" * 64},
                original_case=preparation.compiled_binding(self.cases[case_id], self.digest),
                steps=[
                    {"name": "seed", "exit_code": 0},
                    {"name": "build", "exit_code": 0},
                    {"name": "ui", "interruption": {"reason": "operator_interrupt", "owned_tree_drained": True}},
                ],
            )
            path.write_text(json.dumps(payload), encoding="utf-8")

        def summarize():
            return grader.summarize(self.corpus, [first, second], "held_out", self.root, compiled=True)

        with (patch.object(grader, "read_corpus", return_value=(corpus, self.digest)),
              patch.object(grader, "validate_corpus", return_value=(self.cases, {}))):
            write_receipt(first, "first", binary)
            for bad in ({"app_sha256": binary["app_sha256"]}, dict(binary, browser_sha256="bad")):
                write_receipt(second, "second", bad)
                with self.assertRaisesRegex(ValueError, "binary or UI identity"):
                    summarize()
            write_receipt(second, "second", dict(binary, app_sha256="e" * 64))
            with self.assertRaisesRegex(ValueError, "different app or browser binaries"):
                summarize()
            package = "4" * 64
            write_receipt(first, "first", dict(binary, package_manifest_sha256=package))
            for different in ("5" * 64, None):
                write_receipt(second, "second", dict(binary, package_manifest_sha256=different))
                with self.assertRaisesRegex(ValueError, "different or invalid package manifest"):
                    summarize()
            write_receipt(second, "second", dict(binary, package_manifest_sha256=package))
            report = summarize()

        self.assertEqual(report["binary_identity"], binary)
        self.assertEqual(report["package_manifest_sha256"], package)
        self.assertEqual(report["counts"]["scored"], 0)
        self.assertEqual(report["counts"]["interruptions"], {"operator_interrupt": 2})
        self.assertEqual([row["binary_identity"] for row in report["cases"] if "receipt" in row],
                         [binary, binary])

    def test_published_receipt_is_complete_and_preserves_original(self):
        original = {"complete": True, "steps": [{"name": "ui", "exit_code": 0}]}
        preparation.publish_case_receipt(self.panel, original)
        self.assertFalse((self.panel / "qualification.pending").exists())
        with self.assertRaises(FileExistsError):
            preparation.publish_case_receipt(self.panel, {"complete": False})
        self.assertEqual(json.loads((self.panel / preparation.RECEIPT_NAME).read_bytes()), original)

    def test_operator_interrupt_returns_the_cli_interrupt_status(self):
        package, node, playwright, model = self.flags
        for folder in (playwright, model):
            folder.mkdir()
        node.touch()
        (playwright / "package.json").touch()
        stop = preparation.QualificationInterrupted("operator_interrupt", "Fictional operator interrupted")
        previous = self.previous_receipt()
        argv = ["qualify_preparation_ui.py", "--run-panel", str(self.panel), "--partition", "held_out",
                "--corpus", str(self.corpus), "--package", str(package), "--node", str(node),
                "--playwright", str(playwright), "--model-directory", str(model),
                "--after-receipt", str(previous)]
        error = StringIO()
        with (patch.object(preparation, "REPO", self.repo),
              patch.object(preparation, "os", SimpleNamespace(name="nt")),
              patch.object(preparation.shutil, "which", return_value="fictional-pwsh"),
              patch.object(preparation, "run_panel", side_effect=stop) as run_panel, patch.object(sys, "argv", argv),
              redirect_stderr(error)):
            with self.assertRaises(SystemExit) as exited:
                preparation.main()
            self.assertEqual(run_panel.call_args.args[0].after_receipt, previous)
        self.assertEqual(exited.exception.code, 130)
        self.assertIn("Check the retained receipt for process teardown", error.getvalue())


if __name__ == "__main__":
    unittest.main()
