"""The frozen panel keeps provenance, uncertainty and incomplete trials visible."""

import copy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import grade_fit_panel as panel


class FitPanelTests(unittest.TestCase):
    def setUp(self):
        self.cases, self.oracle = panel.load_panel()
        self.report = {
            "fixture_sha256": self.oracle["fixture_sha256"],
            "inference": {
                "engine": "llama.cpp", "stopped": True,
                "context_tokens": 65536, "profile_sha256": "a" * 64,
            },
            "cases": [
                {
                    "id": case_id,
                    "outcome": {"status": "complete", "assessment": {
                        **panel.expected_score(items),
                        "scoring_version": self.oracle["scoring_version"],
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
                    "diagnostics": {"records": [
                        {"done_reason": "stop", "thinking_observed": True, "response_truncated": False}
                    ]},
                }
                for case_id, items in self.oracle["cases"].items()
            ],
        }

    def grade(self, report=None):
        return panel.grade_report(self.cases, self.oracle, self.report if report is None else report)

    def test_evidence_preserves_or_changes_fit_as_independently_expected(self):
        grade = self.grade()
        self.assertTrue(grade["qualified"])
        self.assertEqual(grade["planned"], 5)
        self.assertEqual(
            {key: result["score"] for key, result in grade["cases"].items()},
            {"inventory-analyst": 79, "inventory-paraphrase": 79, "inventory-credential-added": 100,
             "accessibility-test-analyst": 57, "regional-scheduling-coordinator": 57},
        )
        self.assertEqual([rule["result"] for rule in grade["comparisons"]], ["passed", "passed"])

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
        self.report["inference"]["stopped"] = False
        self.report["cases"][0]["diagnostics"]["records"][0]["response_truncated"] = True
        grade = self.grade()
        self.assertFalse(grade["qualified"])
        self.assertEqual((grade["planned"], grade["recorded"], grade["passed"]), (5, 4, 3))
        self.assertEqual(grade["cases"]["regional-scheduling-coordinator"]["reason"], "unrecorded")
        self.report["fixture_sha256"] = "b" * 64
        with self.assertRaisesRegex(ValueError, "different inputs"):
            self.grade()
