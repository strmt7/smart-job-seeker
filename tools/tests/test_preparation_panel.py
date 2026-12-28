"""Verify sequential collection and independent grading of panel segments."""

import argparse
from copy import deepcopy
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


class ReopenedEntryTests(unittest.TestCase):
    """Recovery requires the original evidence and cannot earn completion credit."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.images = Path(directory.name)
        self.image = self.images / '0001.png'
        self.image.write_bytes(b'original')
        digest = hashlib.sha256(self.image.read_bytes()).hexdigest()
        control = dict(origin='https://form.invalid', sections=['Address'],
                       logical=dict(schema=1, selector='#city', scopes=[], document_url='https://form.invalid/apply'))
        item = dict(kind='text', label='Address — City', control=control)
        view = dict(kind='page', scope_view=1, section=1, fields=[item])
        first = dict(deepcopy(item), status='changed_after_entry', native_verified=False,
                     image=self.image.name, sha256=digest, view=1)
        steps = [dict(view=1, status='conditional_reinspection', next_view=2),
                 dict(view=2, status='stopped', reason='field_changed', changed_entry=1)]
        self.preview = dict(views=[view, deepcopy(view)], rehearsal=dict(halted=True, sections=steps, fields=[first]))
        self.ui = dict(changed_entry_review=dict(entry=1, view=1, stopped_view=2, image_sha256=digest))

    def test_document_reopen_binds_retained_size_scope_and_digest_without_credit(self):
        # A header fixture is sufficient here. The browser independently decodes the rendered PNG.
        self.image.write_bytes(b'\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\5\0\0\0\4 \x08\x02'
                               + bytes(19) + b'\0\0\0\0IEND\xaeB\x60\x82')
        digest = hashlib.sha256(self.image.read_bytes()).hexdigest()
        document = dict(scope='scrolling_root', width=1280, height=1056)
        summary = dict(scope='offline_saved_summary', document_image=document)
        view = dict(kind='page', review_observation=True, final_summary=summary,
                    image=self.image.name, sha256=digest, final_review=False)
        ui = dict(review_document_sha256=digest)

        def verify(last=view, recovery=ui):
            return grader.verify_document_reopen(dict(views=[{}, last]), recovery, self.images)

        self.assertFalse(verify(recovery={}))
        row = dict(expected='manual_review', outcome='not_qualified', review_document_reopened=verify(),
                   critical_entry_or_uncertainty=0)
        counts = grader.counts([row])
        self.assertEqual(counts['review_documents_reopened'], 1)
        self.assertEqual(counts['unqualified_journeys'], 1)
        with self.assertRaises(ValueError):
            verify(recovery=dict(review_document_sha256='0' * 64))
        for change in (dict(kind='frame'), dict(review_observation=False), dict(final_summary=None),
                       dict(final_summary=dict(summary, overview_image={})), dict(image='0002.png')):
            with self.assertRaises(ValueError):
                verify(dict(view, **change))
        for change in (dict(width=1), dict(height=900), dict(width=1280.), dict(scope='viewport')):
            with self.assertRaises(ValueError):
                verify(dict(view, final_summary=dict(summary, document_image=dict(document, **change))))
        self.image.write_bytes(b'replaced')
        with self.assertRaises(ValueError):
            verify()

    def test_reopen_is_separate_from_both_grades(self):
        self.assertFalse(grader.verify_changed_entry_reopen(self.preview, {}, self.images))
        observed = grader.verify_changed_entry_reopen(self.preview, self.ui, self.images)
        self.assertTrue(observed)
        row = dict(expected='manual_review', outcome='not_qualified', changed_entry_reopened=observed,
                   critical_entry_or_uncertainty=2)
        report = grader.counts([row])
        self.assertEqual(report['changed_entries_reopened'], 1)
        self.assertEqual(report['unqualified_journeys'], 1)
        self.assertEqual(report['critical_entry_or_uncertainty'], 2)
        self.assertEqual(report['verified_final_reviews'] + report['verified_manual_reviews'], 0)

    def test_reopen_rejects_misattribution(self):
        for key, value in [('entry', True), ('entry', 2), ('view', 2), ('stopped_view', 1), ('image_sha256', 'a'*64)]:
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                ui = deepcopy(self.ui)
                ui['changed_entry_review'][key] = value
                grader.verify_changed_entry_reopen(self.preview, ui, self.images)
        for mutate in (
            lambda p: p['rehearsal']['fields'][0].update(native_verified=True),
            lambda p: p['rehearsal']['fields'][0].update(status='visually_matched'),
            lambda p: p['rehearsal']['sections'][1].update(changed_entry=0),
            lambda p: p['rehearsal']['sections'][0].update(next_view=3),
            lambda p: p['rehearsal']['sections'].pop(0),
            lambda p: p['views'][0]['fields'][0]['control']['logical'].update(selector='#other'),
            lambda p: p['views'][1].update(final_review=True),
            lambda p: p['views'][1].update(section=2),
            lambda p: p['views'][1].update(scope_view=2),
        ):
            preview = deepcopy(self.preview)
            mutate(preview)
            with self.assertRaises(ValueError):
                grader.verify_changed_entry_reopen(preview, self.ui, self.images)
        self.image.write_bytes(b'replaced')
        with self.assertRaises(ValueError):
            grader.verify_changed_entry_reopen(self.preview, self.ui, self.images)


class PreparationPanelTests(unittest.TestCase):
    """Keep the original attempts and account for missing receipts."""

    def setUp(self):
        self.enterContext(patch.object(preparation, "available_physical_bytes", return_value=32 * 2**30))
        self.enterContext(patch.object(preparation, "physical_reserve_bytes", return_value=6 * 2**30))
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
        self.flags[3].mkdir()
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
        manifest = {"partition": self.args.partition, "corpus_sha256": self.digest, "after_case": None,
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

    def test_interrupted_runtime_copy_releases_only_the_partial_file(self):
        source = self.flags[0] / "runtime" / "browser.dll"
        source.parent.mkdir()
        source.write_bytes(b"fixture")
        dest = self.root / "stage"
        owner = preparation.StagedInputs(self.root)
        original_open = Path.open

        def truncated(path, *args, **kwargs):
            if path == source:
                from io import BytesIO
                return BytesIO(b"fi")
            return original_open(path, *args, **kwargs)

        inputs = (self.flags[0], {"runtime/browser.dll": "0" * 64}, "runtime", dest)
        with patch.object(Path, "open", truncated), self.assertRaisesRegex(ValueError, "changed during staging"):
            preparation.copy_runtime(*inputs, owner)
        target = dest / "browser.dll"
        self.assertEqual(target.read_bytes(), b"fi")
        self.assertEqual(owner.finish()["removed"], 1)
        self.assertFalse(target.exists())
        target.write_bytes(b"existing")
        next_owner = preparation.StagedInputs(self.root)
        with self.assertRaises(FileExistsError):
            preparation.copy_runtime(*inputs, next_owner)
        self.assertEqual(next_owner.finish()["tracked"], 0)
        self.assertEqual(target.read_bytes(), b"existing")
        self.assertEqual(source.read_bytes(), b"fixture")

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

        def case(folder, args, package, node, playwright, model, *, expected_binding, execution, controller):
            self.assertEqual(controller, preparation.EntryController(False, False))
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
        self.assertEqual(second[2], self.flags[3])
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

    def test_cross_volume_pair_lives_through_cases_and_is_released_after_error(self):
        source = SimpleNamespace(stat=lambda: SimpleNamespace(st_dev=-1))
        revision = json.loads(preparation.CATALOGUE.read_bytes())["revision"]
        cache = self.panel / "appdata/smart-job-seeker-control/native-models" / revision

        def fake_stage(output, original, owner):
            self.assertEqual(output, self.panel)
            self.assertIs(original, source)
            cache.mkdir(parents=True)
            for name in ("weights", "projector"):
                artifact = cache / name
                artifact.write_bytes(name.encode())
                owner.track(artifact)

        with patch.object(preparation, "stage_reviewed_model", side_effect=fake_stage) as stage:
            with self.assertRaisesRegex(RuntimeError, "case error"):
                with preparation.panel_model(self.panel, source, 3) as pair:
                    self.assertEqual(pair, cache)
                    self.assertEqual((pair / "weights").read_bytes(), b"weights")
                    raise RuntimeError("case error")
            stage.assert_called_once()
        self.assertEqual(list(cache.iterdir()), [])
        cleanup = json.loads((self.panel / "model-staging.private.json").read_bytes())
        self.assertEqual((cleanup["removed"], cleanup["retained"]), (2, 0))

    def test_strata_panel_never_stages_a_model_copy(self):
        with patch.object(preparation, "stage_reviewed_model") as stage:
            with preparation.panel_model(self.panel, None, 20) as pair:
                self.assertIsNone(pair)
            stage.assert_not_called()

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
        # Restoring the native Windows environment with patch.dict can lose
        # empty Git configuration values inherited by later child processes.
        paths = dict.fromkeys(preparation.STRATA_PATHS, str(self.root))
        self.enterContext(patch.object(preparation.os, "environ", {**preparation.os.environ, **paths}))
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
                  patch.object(preparation, "physical_reserve_bytes", return_value=6 * 2**30),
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

    def test_compiled_strata_requires_one_isolated_preparation_and_a_read_only_restart(self):
        config = self.root / "browser.private.json"
        result = self.root / "isolation.private.json"
        config.write_text(json.dumps({"engine_files": {"chrome-headless-shell.exe": self.digest}}))
        observed = dict(ready=dict(appcontainer=True, capabilities=0, network_isolation=dict(loopback_exempt=False)),
                        closed=dict(cleanup_complete=True), starts=1, stops=0, reopenedReads=3, errors=[])

        def verify(**changes):
            result.write_text(json.dumps({**observed, **changes}))
            receipt = dict(browser_sha256=self.digest, playwright_sha256="b" * 64,
                           isolation_sha256=preparation.digest(config),
                           isolation_result_sha256=preparation.digest(result))
            preparation.verify_strata_workspace(self.root, receipt)
            return receipt

        valid = verify()
        for key in valid:
            with self.subTest(key=key), self.assertRaises(ValueError):
                preparation.verify_strata_workspace(self.root, {**valid, key: "invalid"})
        for change in (dict(starts=2), dict(starts=True), dict(stops=1), dict(reopenedReads=False),
                       dict(reopenedReads=0), dict(errors=["blocked"]), dict(closed=dict(cleanup_complete=False)),
                       dict(ready=dict(observed["ready"], capabilities=1)),
                       dict(ready=dict(observed["ready"], network_isolation=dict(loopback_exempt=True)))):
            with self.subTest(change=change), self.assertRaises(ValueError):
                verify(**change)

    def test_strata_order_requires_native_selection_and_separate_plan_evidence(self):
        grade = {"model_ordered_views": 0}
        rehearsal = {}
        terminal = {"result": {"preview": {"rehearsal": rehearsal}}}
        legacy = {"receipt_version": 5}
        request = {"receipt_version": 6, "model_entry_order_requested": True}
        preparation.verify_entry_controller(legacy, terminal, grade)
        for invalid in ({"receipt_version": 6}, dict(request, model_entry_order_requested=1),
                        dict(legacy, model_entry_order_requested=True), {"receipt_version": 7}):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                preparation.entry_controller(invalid)
        with self.assertRaisesRegex(ValueError, "Native entry ordering"):
            preparation.verify_entry_controller(request, terminal, grade)
        rehearsal["model_entry_order_enabled"] = True
        # A one-field view has no ordering opportunity even when enabled.
        preparation.verify_entry_controller(request, terminal, grade)
        grade["model_ordered_views"] = 1
        preparation.verify_entry_controller(request, terminal, grade)
        for disabled in (legacy, dict(request, model_entry_order_requested=False)):
            for enabled in (False, True, 0):
                rehearsal["model_entry_order_enabled"] = enabled
                with self.subTest(enabled=enabled), self.assertRaises(ValueError):
                    preparation.verify_entry_controller(disabled, terminal, grade)

    def test_compiled_detail_scale_is_bound_separately_from_enlarged_views(self):
        request = dict(receipt_version=7, model_entry_order_requested=False, detail_zoom_requested=True)
        grade = dict(model_ordered_views=0, enlarged_text_details=1)
        rehearsal = dict(model_entry_order_enabled=False, detail_zoom_enabled=True, navigation_plans=[])
        terminal = dict(result=dict(preview=dict(rehearsal=rehearsal)))
        preparation.verify_entry_controller(request, terminal, grade)
        # A page with a large grid can stay at original size.
        preparation.verify_entry_controller(request, terminal, dict(grade, enlarged_text_details=0))
        rehearsal["sections"] = [dict(view=1, status="advanced")]
        plan = dict(status="proposed", view=1, observation={})
        for plans in ([], [plan], [dict(plan, view=2, decision_image={})]):
            rehearsal["navigation_plans"] = plans
            with self.assertRaises(ValueError):
                preparation.verify_entry_controller(request, terminal, grade)
        rehearsal["navigation_plans"] = [dict(plan, decision_image={})]
        preparation.verify_entry_controller(request, terminal, grade)
        for invalid in (dict(request, receipt_version=6), dict(request, detail_zoom_requested=1),
                        dict(receipt_version=7, model_entry_order_requested=False)):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                preparation.entry_controller(invalid)
        for value in (False, 1, None):
            rehearsal["detail_zoom_enabled"] = value
            with self.subTest(value=value), self.assertRaisesRegex(ValueError, "Native detail scale"):
                preparation.verify_entry_controller(request, terminal, grade)
        rehearsal["detail_zoom_enabled"] = False
        with self.assertRaisesRegex(ValueError, "Native detail scale"):
            preparation.verify_entry_controller(dict(request, detail_zoom_requested=False), terminal, grade)
        with (patch.object(sys, "argv", ["qualify", "--strata-detail-zoom"]),
              redirect_stderr(StringIO()) as errors, self.assertRaises(SystemExit)):
            preparation.main()
        self.assertIn("--strata-detail-zoom requires --strata", errors.getvalue())

    def test_grouped_readback_is_independent_of_entry_order_and_detail_zoom(self):
        request = dict(receipt_version=8, model_entry_order_requested=True, detail_zoom_requested=False,
                       grouped_readback_requested=True)
        grade = dict(model_ordered_views=1)
        rehearsal = dict(model_entry_order_enabled=True, detail_zoom_enabled=False,
                         grouped_readback_enabled=True, navigation_plans=[])
        terminal = dict(result=dict(preview=dict(rehearsal=rehearsal)))
        # A run without an eligible field still needs proof of its effective mode.
        for n in (0, 1):
            preparation.verify_entry_controller(request, terminal, dict(grade, matched_text_readbacks=n))
        for invalid in (dict(request, receipt_version=7), dict(request, grouped_readback_requested=1),
                        dict(request, detail_zoom_requested=True),
                        {k: v for k, v in request.items() if k != 'grouped_readback_requested'}):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                preparation.entry_controller(invalid)
        for invalid in (1, False, None):
            rehearsal['grouped_readback_enabled'] = invalid
            with self.assertRaisesRegex(ValueError, 'Native grouped readback'):
                preparation.verify_entry_controller(request, terminal, grade)
        rehearsal['grouped_readback_enabled'] = False
        disabled = dict(request, grouped_readback_requested=False)
        for invalid in (True, 1, -1):
            with self.assertRaisesRegex(ValueError, 'Native grouped readback'):
                preparation.verify_entry_controller(disabled, terminal, dict(grade, matched_text_readbacks=invalid))
        for flags in ([], ['--strata', '--strata-detail-zoom']):
            with (patch.object(sys, 'argv', ['qualify', '--strata-grouped-readback', *flags]),
                  redirect_stderr(StringIO()) as errors, self.assertRaises(SystemExit)):
                preparation.main()
            self.assertIn('--strata-grouped-readback', errors.getvalue())

    def test_grouped_readback_requires_pixel_verification_before_fixture_or_model_setup(self):
        for flags in ([], ['--strata-grouped-readback'], ['--strata-detail-zoom']):
            with (self.subTest(flags=flags), patch.object(sys, 'argv', ['qualify', '--strata', *flags, '--fixture', 'case']),
                  patch.object(preparation, 'grouped_pixels_available', return_value=False),
                  patch.object(preparation, 'installed_directory') as setup,
                  redirect_stderr(StringIO()) as errors, self.assertRaises(SystemExit)):
                preparation.main()
            self.assertIn('Pillow==13.0.0', errors.getvalue())
            setup.assert_not_called()

    def test_ordered_panel_requires_strata_and_rejects_controller_drift(self):
        with (patch.object(sys, "argv", ["qualify", "--model-entry-order"]),
              redirect_stderr(StringIO()) as errors, self.assertRaises(SystemExit)):
            preparation.main()
        self.assertIn("--model-entry-order requires --strata", errors.getvalue())
        self.args.after_receipt = self.previous_receipt()
        prior = json.loads(self.args.after_receipt.read_bytes())
        prior.update(receipt_version=6, model_entry_order_requested=True)
        self.args.after_receipt.write_text(json.dumps(prior), encoding="utf-8")
        self.args.strata = True
        with self.assertRaisesRegex(ValueError, "Cannot change entry ordering"):
            self.run_segment(lambda *_args, **_kwargs: self.fail("unexpected launch"))
        self.assertFalse(list(self.root.glob("preparation-panel-*")))

    def test_resumed_panel_preserves_one_grouped_controller_and_replaces_inherited_flags(self):
        self.args.partition = "development"
        self.cases.pop("frozen-dev")
        for case in self.cases.values():
            case.update(partition="development", used_for_tuning=True)
        self.flags[3] = None
        self.args.strata = self.args.model_entry_order = self.args.strata_grouped_readback = True
        self.args.after_receipt = self.previous_receipt(
            interruption={"reason": "operator_interrupt", "owned_tree_drained": True})
        prior = json.loads(self.args.after_receipt.read_bytes())
        prior.update(receipt_version=8, model_entry_order_requested=True, detail_zoom_requested=False,
                     grouped_readback_requested=True)
        self.args.after_receipt.write_text(json.dumps(prior), encoding="utf-8")
        launched = []

        def launch(*args, controller, **kwargs):
            launched.append(controller)
            self.args.strata_grouped_readback = False
            return True

        self.assertTrue(self.run_segment(launch))
        first, second = launched
        self.assertIs(first, second)
        self.assertEqual(first, preparation.entry_controller(prior))
        env = dict(SJS_STRATA_DETAIL_ZOOM="1", SJS_STRATA_ENTRY_ORDER="0", SJS_STRATA_INSTALL="keep")
        first.apply_environment(env)
        self.assertEqual(env, dict(SJS_STRATA_ENTRY_ORDER="1", SJS_STRATA_GROUPED_READBACK="1",
                                   SJS_STRATA_INSTALL="keep"))
        with self.assertRaisesRegex(ValueError, "Cannot change entry ordering"):
            self.run_segment(lambda *_args, **_kwargs: self.fail("unexpected launch"))

    def test_strata_cannot_resume_a_segment_without_grouped_readback_identity(self):
        self.args.after_receipt = self.previous_receipt()
        prior = json.loads(self.args.after_receipt.read_bytes())
        prior.update(receipt_version=7, model_entry_order_requested=False, detail_zoom_requested=False)
        self.args.after_receipt.write_text(json.dumps(prior), encoding="utf-8")
        self.args.strata = True
        with self.assertRaisesRegex(ValueError, "older Strata segment"):
            self.run_segment(lambda *_args, **_kwargs: self.fail("unexpected launch"))
        self.assertFalse(list(self.root.glob("preparation-panel-*")))

    def test_strata_refuses_unqualified_modes_before_launch(self):
        for args in ([], ["--fixture", "example", "--strata-cancel"], ["--model-directory", "example"],
                     ["--run-panel", "example", "--partition", "held_out"], ["--preflight-only"]):
            with (self.subTest(args=args), patch.object(sys, "argv", ["qualify", "--strata", *args]),
                  patch.object(preparation, "run") as runner, redirect_stderr(StringIO()),
                  self.assertRaises(SystemExit) as failure):
                preparation.main()
            self.assertEqual(failure.exception.code, 2)
            runner.assert_not_called()

    def test_build_refusal_retains_the_exact_unstarted_stage_without_running_ui(self):
        gib = 2**30
        for stage in ('seed', 'build'):
            work = self.root / f'ram-{stage}'
            work.mkdir()
            args = argparse.Namespace(fixture=None, interrupt=False)
            refusal = preparation.AdmissionRefused(11 * gib - 1, 11 * gib)
            completed = [] if stage == 'seed' else [dict(exit_code=0, seconds=1)]
            with (self.subTest(stage=stage),
                  patch.object(preparation, "preparation_source_state", return_value=({}, {})),
                  patch.object(preparation, "prepare_runtime", return_value=(work / "browser", "f" * 64)),
                  patch.object(preparation, "run", side_effect=[*completed, refusal]) as run,
                  redirect_stdout(StringIO()), self.assertRaises(preparation.AdmissionRefused)):
                preparation.run_case(work, args, *self.flags[:3], None)
            self.assertEqual(run.call_count, len(completed) + 1)
            for call in run.call_args_list:
                self.assertEqual(call.args[1]['CARGO_BUILD_JOBS'], '1')
                self.assertEqual(call.args[4], 8 * gib)
                self.assertEqual(call.kwargs['minimum_build_mib'], 5120)
                self.assertEqual(call.kwargs['host_reserve_bytes'], 6 * gib)
            receipt = json.loads((work / preparation.RECEIPT_NAME).read_bytes())
            self.assertEqual(receipt['admission_refusal'], dict(stage=stage, **refusal.details))
            self.assertFalse(receipt['complete'])
            self.assertEqual([s['name'] for s in receipt['steps']], ['seed'] if completed else [])
            self.assertEqual(receipt['staging']['state'], 'removed')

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

    def test_overlapping_build_and_grader_inputs_are_read_once_per_snapshot(self):
        common = str(Path('tools/form_corpus.py'))
        extra = str(Path('tools/verify_grouped_pixels.py'))
        with (patch.object(preparation, 'source_snapshot', side_effect=[{common: 'first'}, {common: 'next'}]),
              patch.object(preparation, 'digest', return_value='separate') as read):
            for version in ('first', 'next'):
                sources, qualifier = preparation.preparation_source_state()
                self.assertEqual(sources[common], version)
                self.assertEqual(qualifier[common], version)
                self.assertEqual(qualifier[extra], 'separate')
            files = [call.args[0] for call in read.call_args_list]
            self.assertNotIn(preparation.REPO / common, files)
            self.assertEqual(files.count(preparation.REPO / extra), 2)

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
        playwright.mkdir()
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
