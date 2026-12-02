"""Discover public Ashby boards and verify their saved compensation after restart."""

import argparse
from collections import Counter
import json
from pathlib import Path
import tempfile

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_rehearsal import digest

BOARDS = ("ashby", "linear", "posthog")
ROUTES = {"/api/discover/start", "/api/discover/status", "/api/state", "/api/listing-salary-evidence"}


def saved_pay(request):
    saved = {}
    counts = {board: Counter(jobs=0, paid=0, multiple_tiers=0, tiers=0, components=0, partial=0) for board in BOARDS}
    for row in request("/api/state", method="GET")["jobs"]:
        job = row["job"]
        # Ashby returns publisher-cased paths such as /Ashby/ and /PostHog/.
        # Keep the canonical URL exact when binding the observation below.
        board = (row.get("source_board") or {}).get("board", "").lower()
        if job["source"] != "ashby" or board not in counts or job["id"] in saved:
            raise ValueError("Unexpected board or repeated saved job in a fresh workspace")
        displayed = {k: job[k] for k in ("title", "employer", "source", "canonical_url", "content_hash")}
        evidence = request("/api/listing-salary-evidence", {"id": job["id"], "expected_listing": displayed})
        pay = evidence.get("board_compensation")
        saved[job["id"]] = (displayed, pay)
        total = counts[board]
        total["jobs"] += 1
        if pay is None:
            continue
        if pay["source"] != "ashby" or pay["listing_url"] != job["canonical_url"] or not pay["observed_at"]:
            raise ValueError("Published pay has a different listing or missing observation time")
        details = pay["compensation"]
        tiers = details["tiers"]
        total["partial"] += int(details["incomplete"])
        total["paid"] += int(bool(tiers or details["summary_components"] or details["summary"] or details["salary_summary"]))
        total["multiple_tiers"] += int(len(tiers) > 1)
        total["tiers"] += len(tiers)
        total["components"] += sum(len(tier["components"]) for tier in tiers)
    return saved, counts


def qualify(executable, scratch, receipt):
    env = private_environment(scratch, scratch / "Public board workspace")
    with headless_workspace(executable, scratch, env, "discover", receipt["teardown"], ROUTES) as request:
        targets = [{"source": "ashby", "board": board} for board in BOARDS]
        task = request("/api/discover/start", {"targets": targets})
        result = wait_for_report(request, "/api/discover/status", task["task_id"], timeout=40 * len(targets))
        receipt["feeds"] = {}
        for history in result["history"]:
            [source] = history["coverage"]["sources"]
            receipt["feeds"][history["board"]] = {k: source[k] for k in ("state", "results")}
        if result["status"] != "complete" or result.get("cancelled") is not False or set(receipt["feeds"]) != set(BOARDS):
            raise RuntimeError("The native discovery did not complete all three requested boards")
        if any(source["state"] != "ok" for source in receipt["feeds"].values()):
            raise RuntimeError("Native discovery could not verify every requested public board")
        initial, counts = saved_pay(request)
        receipt["observed"] = counts
        if any(counts[b]["jobs"] != receipt["feeds"][b]["results"] for b in BOARDS):
            raise RuntimeError("The number of saved jobs differs from the native source report")
        if not any(count["multiple_tiers"] for count in counts.values()):
            raise RuntimeError("This public sample contained no multi-tier job to qualify")
    with headless_workspace(executable, scratch, env, "reopen", receipt["teardown"], ROUTES) as request:
        if saved_pay(request) != (initial, counts):
            raise RuntimeError("The saved listing or its published pay differed after restart")
    receipt["reopened_jobs"] = len(initial)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--check-public-provider", action="store_true", required=True,
                        help="Read only the three named public job boards")
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}}
    with tempfile.TemporaryDirectory(prefix="waypoint-public-board-pay-") as folder:
        try:
            qualify(executable, Path(folder), receipt)
            receipt["qualified"] = True
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
