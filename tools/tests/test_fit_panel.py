"""The frozen panel keeps provenance, uncertainty and incomplete trials visible."""

import copy
from contextlib import nullcontext
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import grade_fit_panel as panel
    import qualify_fit_panel as native_panel
    import qualify_fit_workflow as workflow


def recorded_response(text):
    raw = text.encode("utf-8")
    return {
        "response": text,
        "response_bytes": len(raw),
        "response_sha256": hashlib.sha256(raw).hexdigest(),
    }


def recorded_json(value):
    return recorded_response(json.dumps(value, ensure_ascii=False))


def proposal(items):
    return {
        "summary": "Fictional évaluation",
        "criteria": [
            {"excerpt": item["text"], "importance": item["importance"], "source": "listing",
             "status": item["status"], "fact_index": item["fact_index"], "explanation": "Fictional result"}
            for item in items
        ],
    }


def review(items):
    return {"items": [{"id": index, "status": item["status"]}
                      for index, item in enumerate(items, 1) if item["status"] != "unknown"]}


class FitWorkflowTests(unittest.TestCase):
    def test_licence_control_changes_one_criterion_and_leaves_baseline_truth_frozen(self):
        data, baseline, binding = workflow.frozen_case()
        fact, revised, digest = workflow.licence_control(baseline, binding)
        self.assertNotIn(fact, data["facts"])
        self.assertEqual(len(digest), 64)
        self.assertEqual((baseline["score"], revised["score"]), (55, 70))
        self.assertEqual(revised["range"], {"lower": 70, "upper": 70})
        for before, after in zip(baseline["items"], revised["items"], strict=True):
            if before["id"] == "licence":
                self.assertIsNone(before["fact"])
                self.assertEqual(after, {**before, "status": "supported", "fact": fact})
            else:
                self.assertEqual(after, before)
        with self.assertRaisesRegex(ValueError, "original frozen baseline"):
            workflow.licence_control(baseline, {**binding, "input": "different"})

    def test_strata_requires_matching_per_call_receipts_even_with_correct_score(self):
        counts = {"prompt_tokens": 15, "completion_tokens": 25}
        call = {"sequence": 1, "outcome": "returned", "failure": None, "usage": counts,
                "native": {**counts, "context_tokens": 32768, "finish_reason": "stop",
                           "reasoning_observed": True}}
        inference = {"backend": "HIP", "model": "fixture", "context_tokens": 32768,
                     "reasoning_present": True, "verified_completions": 1, "invalid_completions": 0,
                     "prompt_tokens": 15, "decode_timing": {"tokens": 25}}
        terminal = {"model": "fixture", "assessment": {"score": 55, "inference": inference},
                    "progress": {"active_call": None, "omitted_calls": 0,
                                 "calls_started": 1, "recent_calls": [call]}}
        workflow.validate_strata_calls(terminal)
        for mutation in (
            lambda t: t["assessment"]["inference"].update(invalid_completions=1),
            lambda t: t["assessment"]["inference"]["decode_timing"].update(tokens=26),
            lambda t: t["progress"].update(omitted_calls=1),
            lambda t: t["progress"]["recent_calls"][0].update(sequence=2),
            lambda t: t["progress"]["recent_calls"][0]["native"].update(reasoning_observed=False),
            lambda t: t["progress"]["recent_calls"][0]["native"].update(finish_reason="length"),
        ):
            altered = copy.deepcopy(terminal)
            mutation(altered)
            with self.assertRaises(ValueError):
                workflow.validate_strata_calls(altered)

    def test_reopened_workflow_adds_only_the_new_control_fact_before_rescoring(self):
        data, truth, binding = workflow.frozen_case()
        licence, _, _ = workflow.licence_control(truth, binding)
        facts = []
        calls = []
        assessment = dict(score=55, score_range={}, rubric=[], scoring_basis={}, inference={})

        def request(route, body):
            if route == "/api/facts":
                self.assertNotIn(body["text"], facts)
                facts.append(body["text"])
                return {"id": len(facts)}
            if route == "/api/jobs/add":
                return {"id": "job"}
            if route == "/api/fit/pending":
                return {"active": False}
            self.assertEqual(route, "/api/fit/read")
            if not calls:
                return {"status": "missing"}
            if facts != calls[-1]:
                return {"status": "stale"}
            return {"status": "current", "assessment": assessment}

        def collect(*_args, engine):
            self.assertEqual(engine, "Strata")
            calls.append(facts.copy())
            return {"status": "complete", "input_digest": str(len(facts)),
                    "model_digest": "same", "assessment": assessment}

        with tempfile.TemporaryDirectory() as folder, patch.object(
                workflow, "collect_assessment", side_effect=collect), patch.object(
                workflow, "grade", return_value={"passed": True}):
            workflow.replay_case(Path(folder), lambda *_: nullcontext(request), {},
                                 engine="Strata", with_model=True, check_licence=True)
        self.assertEqual(calls, [data["facts"], [*data["facts"], licence]])

    def test_frozen_workflow_requires_per_criterion_evidence_and_unique_coverage(self):
        data, truth, _ = workflow.frozen_case()
        assessment = {
            "score": truth["score"], "score_range": truth["range"],
            "scoring_version": truth["scoring_version"], "scoring_basis": truth["basis"],
            "rubric": [
                {
                    "source": "listing", "excerpt": item["text"],
                    "importance": item["importance"], "status": item["status"],
                    "qualification": item["fact"], "weight": panel.WEIGHTS[item["importance"]],
                }
                for item in truth["items"]
            ],
        }
        listing = data["job"]["description"]
        self.assertTrue(workflow.grade(assessment, truth, listing)["passed"])
        for defect in (
            lambda rubric: rubric[2].pop("qualification"),
            lambda rubric: rubric[1].update(qualification=data["facts"][0]),
            lambda rubric: rubric.append(copy.deepcopy(rubric[0])),
        ):
            invalid = copy.deepcopy(assessment)
            defect(invalid["rubric"])
            grade = workflow.grade(invalid, truth, listing)
            self.assertTrue(grade["numeric"])
            self.assertFalse(grade["passed"])


class FitPanelTests(unittest.TestCase):
    def test_controller_stages_input_without_truth_and_checks_the_actual_selected_model(self):
        with tempfile.TemporaryDirectory() as folder:
            cases, oracle, fixture = native_panel.stage_panel(Path(folder))
            self.assertEqual(list(Path(folder).iterdir()), [fixture])
            self.assertEqual(set(cases), set(oracle["cases"]))
            self.assertEqual(fixture.read_bytes(), (panel.FIXTURES / "assessment-cases.json").read_bytes())
        catalogue = {"weights": {"sha256": "a" * 64}, "projector": {"sha256": "b" * 64}}
        runtime = {"engine": "llama.cpp", "backend": "Vulkan", "load_mode": "none", "reasoning_effort": "xhigh",
                   "context_tokens": 65536, "weights_sha256": "a" * 64, "projector_sha256": "b" * 64}
        self.assertTrue(native_panel.selected_runtime(runtime, catalogue))
        for key in runtime:
            self.assertFalse(native_panel.selected_runtime({**runtime, key: None}, catalogue))

    def test_stopped_checkpoints_keep_observed_grades_without_runtime_credit(self):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            for index, row in enumerate(self.report["cases"][:2], 1):
                member = folder / f"semantic-case-{index:02}.private.json"
                member.write_text(json.dumps({"case": row, "fixture_sha256": self.oracle["fixture_sha256"],
                                              "runtime_cleanup_pending": True}), encoding="utf-8")
            partial, evidence = panel.read_native_panel(folder, self.cases, self.oracle["fixture_sha256"])
            grade = self.grade(partial)
            self.assertEqual(evidence, "checkpoints_without_runtime_teardown")
            self.assertEqual((grade["planned"], grade["recorded"], grade["assessed"], grade["passed"]), (5, 2, 2, 0))
            self.assertFalse(grade["qualified"] or grade["runtime_stopped"])
            self.assertTrue(grade["cases"]["inventory-analyst"]["numeric_passed"])
            final = folder / "semantic-results.private.json"
            final.write_text(json.dumps(self.report), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "disagree"):
                panel.read_native_panel(folder, self.cases, self.oracle["fixture_sha256"])
            final.write_text(json.dumps({**self.report, "cases": self.report["cases"][:2]}), encoding="utf-8")
            self.assertEqual(panel.read_native_panel(folder, self.cases, self.oracle["fixture_sha256"])[1],
                             "native_report")
            final.unlink()
            with self.assertRaisesRegex(ValueError, "frozen fit case"):
                panel.read_native_panel(folder, self.cases, "wrong fixture")
            (folder / "semantic-case-01.private.json").unlink()
            with self.assertRaisesRegex(ValueError, "nonconsecutive"):
                panel.read_native_panel(folder, self.cases, self.oracle["fixture_sha256"])

    def setUp(self):
        self.cases, self.oracle = panel.load_panel()
        native_call = {
            "engine": "llama.cpp", "done": True, "done_reason": "stop",
            "thinking_observed": True, "response_truncated": False,
            "request": {
                "requested_thinking": "xhigh",
                "requested_decoding": {"num_ctx": 65536, "num_predict": 8192},
            },
        }
        self.report = {
            "fixture_sha256": self.oracle["fixture_sha256"],
            "inference": {
                "engine": "llama.cpp", "stopped": True,
                "context_tokens": 65536, "completion_budget_tokens": 8192,
                "reasoning_effort": "xhigh", "profile_sha256": "a" * 64,
                "verified_completions": 2 * len(self.cases),
            },
            "cases": [
                {
                    "id": case_id,
                    "outcome": {"status": "complete", "assessment": {
                        **panel.expected_score(items),
                        "scoring_version": self.oracle["scoring_version"],
                        "qualification_check": {
                            "status": "completed",
                            "checked": sum(item["status"] != "unknown" for item in items),
                        },
                        "rubric": [
                            {
                                "source": "listing", "excerpt": item["text"],
                                "importance": item["importance"], "status": item["status"],
                                "weight": panel.WEIGHTS[item["importance"]],
                                "qualification": panel.expected_qualification(self.cases[case_id], item),
                            }
                            for item in items
                        ],
                    }},
                    "diagnostics": {
                        "status": "retained", "omitted_records": 0,
                        "records": [
                            {**copy.deepcopy(native_call), "schema": "job_fit", **recorded_json(proposal(items))},
                            {**copy.deepcopy(native_call), "schema": "fit_qualification_check",
                             **recorded_json(review(items))},
                        ],
                    },
                }
                for case_id, items in self.oracle["cases"].items()
            ],
        }

        for row in self.report["cases"]:
            assessed = row["outcome"]["assessment"]
            rows = assessed["rubric"]
            proof = {"prompt_sha256": hashlib.sha256(row["id"].encode()).hexdigest(), "items": [
                {"id": index, "pair_sha256": panel.pair_digest(item["excerpt"], item["qualification"])}
                for index, item in enumerate(rows, 1) if item["status"] != "unknown"
            ]}
            assessed["qualification_check"]["proof"] = proof
            row["diagnostics"]["records"][1]["request"]["prompt_sha256"] = proof["prompt_sha256"]

    def grade(self, report=None):
        return panel.grade_report(self.cases, self.oracle, self.report if report is None else report)

    def test_evidence_preserves_or_changes_fit_as_independently_expected(self):
        grade = self.grade()
        self.assertTrue(grade["qualified"])
        self.assertEqual((grade["planned"], grade["recorded"], grade["assessed"]), (5, 5, 5))
        self.assertEqual(
            {key: result["score"] for key, result in grade["cases"].items()},
            {"inventory-analyst": 79, "inventory-paraphrase": 79, "inventory-credential-added": 100,
             "accessibility-test-analyst": 57, "regional-scheduling-coordinator": 57},
        )
        self.assertEqual([rule["result"] for rule in grade["comparisons"]], ["passed", "passed"])

    def test_correct_scores_need_a_completed_independent_review_after_assessment(self):
        for name, defect in (
            ("omitted", lambda records, check: records.pop()),
            ("out of order", lambda records, check: records.reverse()),
            ("unrelated call", lambda records, check: records[1].update(schema="fit_fact_selection")),
            ("newer assessment", lambda records, check: records.append(copy.deepcopy(records[0]))),
            ("unavailable", lambda records, check: check.update(status="unavailable")),
            ("partial coverage", lambda records, check: check.update(checked=1)),
        ):
            with self.subTest(name=name):
                report = copy.deepcopy(self.report)
                case = report["cases"][0]
                check = case["outcome"]["assessment"]["qualification_check"]
                defect(case["diagnostics"]["records"], check)
                report["inference"]["verified_completions"] = sum(
                    len(row["diagnostics"]["records"]) for row in report["cases"]
                )
                grade = self.grade(report)
                result = grade["cases"]["inventory-analyst"]
                self.assertTrue(grade["completion_count_reconciled"])
                self.assertTrue(result["numeric_passed"])
                self.assertTrue(result["reasoning_verified"])
                self.assertFalse(grade["qualified"])
                self.assertFalse(result["qualification_review_verified"])

    def test_listing_only_recovery_can_still_have_a_verified_review(self):
        trace = self.report["cases"][0]["diagnostics"]["records"]
        trace[0]["schema"] = "fit_isolated_listing"
        trace[0].update(recorded_json({"criteria": [
            {"excerpt": item["text"], "importance": item["importance"]}
            for item in self.oracle["cases"]["inventory-analyst"]
        ]}))
        trace.insert(0, {**copy.deepcopy(trace[0]), "schema": "fit_fact_selection"})
        self.report["inference"]["verified_completions"] += 1
        grade = self.grade()
        self.assertTrue(grade["qualified"])
        self.assertTrue(grade["cases"]["inventory-analyst"]["qualification_review_verified"])

    def test_scored_assessment_needs_intact_final_native_answers(self):
        for name, response in (
            ("missing review", {"response": None, "response_bytes": None, "response_sha256": None}),
            ("changed review", {"response": '{"items":[]}'}),
            ("wrong byte count", {"response_bytes": 1}),
            ("wrong fingerprint", {"response_sha256": "b" * 64}),
            ("malformed review", recorded_response("{unfinished")),
            ("incomplete review", recorded_json({"items": [{"id": 1, "status": "supported"}]})),
            ("repeated ID", recorded_json({"items": [{"id": 1, "status": "supported"}] * 2})),
            ("unavailable ID", recorded_json({"items": [{"id": 999, "status": "supported"},
                                                         {"id": 3, "status": "supported"}]})),
            ("ID beyond this proposal", recorded_json({"items": [{"id": 4, "status": "supported"},
                                                                  {"id": 3, "status": "supported"}]})),
            ("boolean ID", recorded_json({"items": [{"id": True, "status": "supported"},
                                                     {"id": 3, "status": "supported"}]})),
            ("invalid status", recorded_json({"items": [{"id": 1, "status": "guessed"},
                                                         {"id": 3, "status": "supported"}]})),
            ("duplicate fields", recorded_response(
                '{"items":[],"items":[{"id":1,"status":"supported"},{"id":3,"status":"supported"}]}'
            )),
        ):
            with self.subTest(name=name):
                report = copy.deepcopy(self.report)
                report["cases"][0]["diagnostics"]["records"][1].update(response)
                grade = self.grade(report)
                self.assertEqual(grade["assessed"], 5)
                self.assertTrue(grade["completion_count_reconciled"])
                self.assertTrue(grade["cases"]["inventory-analyst"]["numeric_passed"])
                self.assertFalse(grade["cases"]["inventory-analyst"]["qualification_review_verified"])
                self.assertFalse(grade["qualified"])

        proposal_text = self.report["cases"][0]["diagnostics"]["records"][0]["response"]
        for response in (
            recorded_json({"summary": "Fictional évaluation", "criteria": []}),
            {"response_bytes": len(proposal_text)},
        ):
            with self.subTest(response=response):
                report = copy.deepcopy(self.report)
                report["cases"][0]["diagnostics"]["records"][0].update(response)
                self.assertFalse(self.grade(report)["qualified"])

    def test_verdicts_must_match_the_actual_requirement_fact_and_request(self):
        for defect in ("opposite verdict", "swapped pairs", "other prompt", "missing proof"):
            with self.subTest(defect=defect):
                report = copy.deepcopy(self.report)
                case = report["cases"][0]
                review = case["outcome"]["assessment"]["qualification_check"]
                call = case["diagnostics"]["records"][1]
                if defect == "opposite verdict":
                    items = json.loads(call["response"])["items"]
                    items[0]["status"] = "unknown"
                    call.update(recorded_json({"items":items}))
                elif defect == "swapped pairs":
                    review["proof"]["items"][0]["pair_sha256"] = "a" * 64
                elif defect == "other prompt":
                    call["request"]["prompt_sha256"] = "b" * 64
                else:
                    del review["proof"]
                result = self.grade(report)
                self.assertTrue(result["cases"][case["id"]]["numeric_passed"])
                self.assertFalse(result["qualified"])

    def test_reconciled_support_needs_the_bound_secondary_native_response(self):
        for kind in ("evidence", "tiebreak"):
            with self.subTest(kind=kind):
                report = copy.deepcopy(self.report)
                case = report["cases"][0]
                rubric = case["outcome"]["assessment"]["rubric"][0]
                review = case["outcome"]["assessment"]["qualification_check"]
                binding = review["proof"]["items"][0]
                calls = case["diagnostics"]["records"]
                primary = calls[1]
                extra = copy.deepcopy(primary)
                extra["request"]["prompt_sha256"] = "c" * 64
                if kind == "evidence":
                    binding["evidence_prompt_sha256"] = "c" * 64
                    judgments = json.loads(primary["response"])
                    judgments["items"][0]["status"] = "unknown"
                    primary.update(recorded_json(judgments))
                    extra["schema"] = "fit_qualification_evidence"
                    extra.update(recorded_json({"status": "supported", "basis": "equivalent", "reason": "Fictional review",
                                                "requirement_quote": rubric["excerpt"], "fact_quote": rubric["qualification"]}))
                else:
                    review["reconciled"] = 1
                    binding["tiebreak_prompt_sha256"] = "c" * 64
                    extra["schema"] = "fit_qualification_tiebreak"
                    extra.update(recorded_json({"items": [{"id": binding["id"], "status": "supported"}]}))
                calls.append(extra)
                report["inference"]["verified_completions"] += 1
                self.assertTrue(self.grade(report)["qualified"])
                extra["request"]["prompt_sha256"] = "d" * 64
                self.assertFalse(self.grade(report)["qualified"])
                extra["request"]["prompt_sha256"] = "c" * 64
                answer = json.loads(extra["response"])
                if kind == "evidence":
                    answer["fact_quote"] = "Unrelated fictional fact."
                else:
                    answer["items"][0]["id"] = 99
                extra.update(recorded_json(answer))
                self.assertFalse(self.grade(report)["qualified"])

    def test_completed_review_after_a_malformed_retry_can_still_qualify(self):
        trace = self.report["cases"][0]["diagnostics"]["records"]
        earlier_review = copy.deepcopy(trace[1])
        earlier_review.update(recorded_response("{unusable"))
        trace.insert(1, earlier_review)
        self.report["inference"]["verified_completions"] += 1
        self.assertTrue(self.grade()["qualified"])

        trace.append(trace.pop(1))
        grade = self.grade()
        self.assertEqual(grade["assessed"], 5)
        self.assertFalse(grade["cases"]["inventory-analyst"]["qualification_review_verified"])
        self.assertFalse(grade["qualified"])

    def test_fit_receipt_reader_does_not_replace_duplicate_evidence(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "fit.private.json"
            path.write_bytes(b'{"inference":{"stopped":false,"stopped":true}}')
            with self.assertRaisesRegex(ValueError, "duplicate properties"):
                panel.read_json(path, 1024)

    def test_scope_errors_and_unsupported_credentials_fail_even_with_the_correct_score(self):
        for defect in (
            lambda rubric: rubric[0].update(excerpt="Reconcile warehouse stock discrepancies"),
            lambda rubric: rubric[1].update(status="supported", qualification=self.cases["inventory-analyst"]["facts"][2]),
            lambda rubric: rubric.append(copy.deepcopy(rubric[0])),
        ):
            report = copy.deepcopy(self.report)
            defect(report["cases"][0]["outcome"]["assessment"]["rubric"])
            grade = self.grade(report)
            self.assertFalse(grade["qualified"])
            self.assertFalse(grade["cases"]["inventory-analyst"]["passed"])
            self.assertEqual(grade["comparisons"][0]["result"], "unverified")

    def test_missing_results_and_unverified_runtime_cannot_qualify(self):
        self.report["cases"].pop()
        self.report["cases"][1]["outcome"] = {"status": "failed"}
        self.report["inference"]["stopped"] = False
        self.report["cases"][0]["diagnostics"]["records"][0]["response_truncated"] = True
        grade = self.grade()
        self.assertFalse(grade["qualified"])
        self.assertEqual(
            (grade["planned"], grade["recorded"], grade["assessed"], grade["passed"]), (5, 4, 3, 2),
        )
        self.assertEqual(grade["cases"]["regional-scheduling-coordinator"]["reason"], "unrecorded")
        self.report["fixture_sha256"] = "b" * 64
        with self.assertRaisesRegex(ValueError, "different inputs"):
            self.grade()

    def test_loss_and_profile_mismatches_cannot_qualify_correct_scores(self):
        for defect in (
            lambda trace: trace.update(omitted_records=1),
            lambda trace: trace.pop("omitted_records"),
            lambda trace: trace["records"][0]["request"].update(requested_thinking="high"),
            lambda trace: trace["records"][0]["request"]["requested_decoding"].update(num_ctx=32768),
            lambda trace: trace["records"][0]["request"]["requested_decoding"].update(num_predict=4096),
        ):
            report = copy.deepcopy(self.report)
            defect(report["cases"][0]["diagnostics"])
            grade = self.grade(report)
            result = grade["cases"]["inventory-analyst"]
            self.assertTrue(result["numeric_passed"])
            self.assertFalse(result["reasoning_verified"])
            self.assertFalse(grade["qualified"])

    def test_runtime_completion_total_must_reconcile_with_case_records(self):
        self.report["inference"]["verified_completions"] += 1
        grade = self.grade()
        self.assertEqual(grade["passed"], 5)
        self.assertFalse(grade["completion_count_reconciled"])
        self.assertFalse(grade["qualified"])
