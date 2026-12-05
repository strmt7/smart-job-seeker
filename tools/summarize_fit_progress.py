"""Check captured fit status events and summarize the model calls they establish."""

import argparse
from collections import Counter
import json
from pathlib import Path
import re

MAX_TRACE_BYTES = 4 * 1024 * 1024
LABEL = re.compile(r"[a-z][a-z0-9_]{0,63}\Z")
TERMINAL = {"complete", "failed", "stopped"}


def unsigned(value):
    """Validate a recorded nonnegative integer progress count.

    Args:
        value: Observed progress count.

    Returns:
        Original admitted integer.

    Raises:
        ValueError: Invalid progress count.
    """
    if type(value) is not int or value < 0:
        raise ValueError("Fit trace contains an invalid counter or time")
    return value


def label(value):
    """Validate a recorded bounded progress label.

    Args:
        value: Observed progress label.

    Returns:
        Original admitted text label.

    Raises:
        ValueError: Invalid label.
    """
    if not isinstance(value, str) or LABEL.fullmatch(value) is None:
        raise ValueError("Fit trace contains an invalid stage label")
    return value


def summarize(events):
    """Summarize the retained progress events without reconstructing missing model work.

    Args:
        events: Recorded progress event sequence.

    Returns:
        Last status/phase, elapsed time and retained call/count denominators.
    """
    statuses = Counter()
    failures = Counter()
    native_stops = Counter()
    context_lengths = set()
    reasoning_observed = 0
    per_schema = {}
    elapsed = started = omitted = last_sequence = last_end = recorded = 0
    active = None
    status = phase = None
    for event in events:
        if status in TERMINAL:
            raise ValueError("Fit trace continues after a terminal result")
        status = event["status"]
        if status not in TERMINAL and status != "running":
            raise ValueError("Fit trace contains an invalid task status")
        phase = label(event["phase"])
        observed_elapsed = unsigned(event["elapsed_ms"])
        observed_started = unsigned(event["calls_started"])
        observed_omitted = unsigned(event["omitted_calls"])
        if observed_elapsed < elapsed or observed_started < started or not omitted <= observed_omitted <= observed_started:
            raise ValueError("Fit trace counters moved backwards")
        elapsed, started, omitted = observed_elapsed, observed_started, observed_omitted

        for call in event["new_calls"]:
            sequence = unsigned(call["sequence"])
            start = unsigned(call["started_ms"])
            duration = unsigned(call["elapsed_ms"])
            if not last_sequence < sequence <= started or not last_end <= start <= start + duration <= elapsed:
                raise ValueError("Fit trace contains an invalid completed call")
            schema = label(call["schema"])
            outcome = call["outcome"]
            if outcome == "returned":
                if not isinstance(call["usage"], dict) or call["failure"] is not None:
                    raise ValueError("Returned model call lacks usage evidence")
            elif outcome == "failed":
                failures[label(call["failure"])] += 1
            else:
                raise ValueError("Fit trace contains an invalid call outcome")
            native = call.get("native")
            if native is not None:
                native_stops[label(native["finish_reason"])] += 1
                context_lengths.add(unsigned(native["context_tokens"]))
                reasoning_observed += native["reasoning_observed"] is True
            totals = per_schema.setdefault(schema, {"calls": 0, "elapsed_ms": 0, "longest_ms": 0})
            totals["calls"] += 1
            totals["elapsed_ms"] += duration
            totals["longest_ms"] = max(totals["longest_ms"], duration)
            statuses[outcome] += 1
            last_sequence, last_end = sequence, start + duration
            recorded += 1

        active = event["active_call"]
        if active is not None:
            sequence = unsigned(active["sequence"])
            active_elapsed = unsigned(active["started_ms"]) + unsigned(active["elapsed_ms"])
            if status != "running" or sequence != started or sequence <= last_sequence or active_elapsed != elapsed:
                raise ValueError("Fit trace contains inconsistent active work")
            active = {
                "sequence": sequence, "schema": label(active["schema"]),
                "elapsed_ms": active["elapsed_ms"],
            }
    if status is None:
        raise ValueError("Fit trace is empty")
    return {
        "last_status": status,
        "last_phase": phase,
        "elapsed_ms": elapsed,
        "calls_started": started,
        "calls_observed": recorded,
        "missing_call_records": started - recorded - int(active is not None),
        "omitted_from_latest_snapshot": omitted,
        "active_call": active,
        "outcomes": dict(statuses),
        "failures": dict(failures),
        "native_finish_reasons": dict(native_stops),
        "native_context_lengths": sorted(context_lengths),
        "native_reasoning_observed": reasoning_observed,
        "by_schema": per_schema,
    }


def main():
    """Summarize the selected retained fit-progress evidence.

    Returns:
        Zero for a successful summary.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path, help="Captured progress.private.jsonl")
    args = parser.parse_args()
    try:
        with args.trace.open("rb") as stream:
            raw = stream.read(MAX_TRACE_BYTES + 1)
        if len(raw) > MAX_TRACE_BYTES:
            raise ValueError("Fit trace exceeds its read limit")
        summary = summarize(json.loads(line) for line in raw.splitlines())
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f"Invalid fit progress trace. {error}\n")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
