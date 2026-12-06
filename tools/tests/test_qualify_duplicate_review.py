"""Qualification counts every queued pair and preserves uncertainty in public labels."""

from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    from qualify_duplicate_review import collect_review_queue, read_review_pairs
    from qualify_public_duplicate_review import measure_queue, validate_corpus


def pair(first, second, other):
    """Return one fictional pair as seen from its specified counterpart view."""
    return {"job_a": first, "job_b": second, "other": {"id": other},
            "status": "pending", "reason": "Review the evidence"}


class CompleteQueueTests(unittest.TestCase):
    def test_paginated_queue_counts_unlabelled_pairs_once(self):
        pages = {
            ("a", None): {"pairs": [pair("a", "b", "b")], "total": 2, "next_cursor": "b"},
            ("a", "b"): {"pairs": [pair("a", "c", "c")], "total": 2, "next_cursor": None},
            ("b", None): {"pairs": [pair("a", "b", "a")], "total": 1, "next_cursor": None},
            ("c", None): {"pairs": [pair("a", "c", "a")], "total": 1, "next_cursor": None},
        }

        def send(route, body):
            self.assertEqual(route, "/api/duplicates/review-page")
            return pages[body["id"], body["after"]]

        queue = collect_review_queue(send, ["a", "b", "c"])
        self.assertEqual(set(queue), {("a", "b"), ("a", "c")})
        labels = {("a", "b"): {"left": "a", "right": "b", "label": "unresolved", "basis": "No route proof"}}
        report = measure_queue(queue, dict(zip("abc", "abc")), labels)
        self.assertEqual(report["review_workload"], {"unique_pairs": 2, "labelled_pairs": 1, "unlabelled_pairs": 1})
        self.assertEqual(report["summary"]["unresolved"], {"examined": 1, "proposed": 1})
        self.assertEqual(report["summary"]["likely_same_advertisement"]["examined"], 0)
        self.assertEqual(report["unlabelled_proposals"], [{"left": "a", "right": "c", "reason": "Review the evidence"}])
        pages["c", None] = {"pairs": [], "total": 0, "next_cursor": None}
        with self.assertRaisesRegex(RuntimeError, "disagrees"):
            collect_review_queue(send, ["a", "b", "c"])

    def test_duplicate_or_unrelated_pair_and_changed_total_are_rejected(self):
        first = {"pairs": [pair("a", "b", "b")], "total": 2, "next_cursor": "b"}
        for second, message in (
            ({"pairs": [pair("a", "b", "b")], "total": 2, "next_cursor": None}, "twice"),
            ({"pairs": [pair("b", "c", "c")], "total": 2, "next_cursor": None}, "unrelated"),
            ({"pairs": [], "total": 1, "next_cursor": None}, "total changed"),
            ({"pairs": [], "total": 2, "next_cursor": "new"}, "did not advance"),
        ):
            with self.subTest(message=message):
                def send(_route, body):
                    return first if body["after"] is None else second
                with self.assertRaisesRegex(RuntimeError, message):
                    read_review_pairs(send, "a")


class PublicCorpusTests(unittest.TestCase):
    def setUp(self):
        self.corpus = {"schema_version": 1, "listings": {
            "a": {"title": "First", "employer": "Fixture", "url": "https://example.invalid/a"},
            "b": {"title": "Second", "employer": "Fixture", "url": "https://example.invalid/b"},
        }, "pairs": [{"left": "b", "right": "a", "label": "separate_advertisements", "basis": "Different role"}]}

    def test_frozen_labels_are_unordered_and_must_be_independent(self):
        _, labels = validate_corpus(self.corpus)
        self.assertEqual(list(labels), [("a", "b")])
        self.corpus["pairs"].append({"left": "a", "right": "b", "label": "unresolved", "basis": "Unclear"})
        with self.assertRaisesRegex(RuntimeError, "more than one label"):
            validate_corpus(self.corpus)

    def test_reused_url_and_missing_basis_are_rejected(self):
        self.corpus["pairs"][0]["basis"] = ""
        with self.assertRaisesRegex(RuntimeError, "evidence basis"):
            validate_corpus(self.corpus)
        self.corpus["listings"]["b"]["url"] = self.corpus["listings"]["a"]["url"]
        with self.assertRaisesRegex(RuntimeError, "same listing URL"):
            validate_corpus(self.corpus)

    def test_schema_version_requires_an_integer(self):
        self.corpus["schema_version"] = True
        with self.assertRaisesRegex(RuntimeError, "Invalid corpus schema"):
            validate_corpus(self.corpus)

    def test_observed_destination_is_bound_and_counted_separately(self):
        row = self.corpus["pairs"][0]
        row.update(label="same_observed_destination", basis="The source linked this exact posting path",
                   destination_evidence={"source": "a", "target": "b",
                                         "observed_url": "https://example.invalid/b?source=fixture",
                                         "capture_sha256": "a" * 64,
                                         "query_basis": "Independent provider tracking documentation"})
        self.corpus["captures"] = {"a": {"sha256": "a" * 64}}
        _, labels = validate_corpus(self.corpus)
        queue = {("a", "b"): pair("a", "b", "b")}
        report = measure_queue(queue, {"a": "a", "b": "b"}, labels)
        self.assertEqual(report["summary"]["same_observed_destination"], {"examined": 1, "proposed": 1})
        self.assertEqual(report["summary"]["likely_same_advertisement"], {"examined": 0, "proposed": 0})
        self.assertEqual(report["cases"][0]["destination_evidence"], row["destination_evidence"])

    def test_observed_destination_rejects_unbound_or_different_paths(self):
        row = self.corpus["pairs"][0]
        row["label"] = "same_observed_destination"
        with self.assertRaisesRegex(RuntimeError, "pair label fields"):
            validate_corpus(self.corpus)
        self.corpus["captures"] = {"a": {"sha256": "a" * 64}}
        evidence = {"source": "a", "target": "b", "observed_url": "https://example.invalid/b",
                    "capture_sha256": "a" * 64}
        row["destination_evidence"] = evidence
        validate_corpus(self.corpus)
        for field, value, message in (
            ("target", "a", "pair endpoints"),
            ("observed_url", "https://example.invalid/other", "target posting path"),
            ("observed_url", "https://example.invalid:444/b", "target posting path"),
            ("observed_url", "https://example.invalid/b#another-role", "target posting path"),
            ("observed_url", "https://example.invalid/b?role=other", "Different destination queries"),
            ("capture_sha256", "b" * 64, "source capture"),
        ):
            with self.subTest(field=field, value=value):
                row["destination_evidence"] = {**evidence, field: value}
                with self.assertRaisesRegex(RuntimeError, message):
                    validate_corpus(self.corpus)


if __name__ == "__main__":
    unittest.main()
