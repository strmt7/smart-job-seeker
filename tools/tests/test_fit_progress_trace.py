"""The timing summary distinguishes an incomplete observation from model failure."""

from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import summarize_fit_progress as trace


def snapshot(status, elapsed, active=None, calls=()):
    return {"status": status, "phase": "checking_grouped_requirements", "elapsed_ms": elapsed,
            "calls_started": 1, "omitted_calls": 0, "active_call": active, "new_calls": calls}


class FitProgressTraceTests(unittest.TestCase):
    def test_open_call_stays_pending_until_the_runtime_returns(self):
        active = snapshot("running", 250, active={
            "sequence": 1, "schema": "fit_grouped_support_check", "started_ms": 100, "elapsed_ms": 150,
        })
        result = trace.summarize([active])
        self.assertEqual(result["calls_observed"], 0)
        self.assertIsNotNone(result["active_call"])
        failed = snapshot("complete", 301, calls=[{
            "sequence": 1, "schema": "fit_grouped_support_check", "started_ms": 100,
            "elapsed_ms": 200, "outcome": "failed", "failure": "invalid_output",
            "usage": None, "native": {"finish_reason": "length", "context_tokens": 65536,
                                      "reasoning_observed": True},
        }])
        result = trace.summarize([active, failed])
        self.assertEqual(result["calls_observed"], 1)
        self.assertEqual(result["failures"], {"invalid_output": 1})
        self.assertEqual(result["native_finish_reasons"], {"length": 1})
        self.assertEqual(result["native_reasoning_observed"], 1)

    def test_impossible_chronology_cannot_be_summarized(self):
        with self.assertRaisesRegex(ValueError, "terminal"):
            trace.summarize([snapshot("stopped", 300), snapshot("running", 301)])
        with self.assertRaisesRegex(ValueError, "backwards"):
            trace.summarize([snapshot("running", 300), snapshot("running", 299)])
        with self.assertRaisesRegex(ValueError, "inconsistent active"):
            trace.summarize([snapshot("complete", 200, active={
                "sequence": 1, "schema": "fit_grouped_support_check", "started_ms": 100, "elapsed_ms": 100,
            })])
