"""Verify public Ashby and Greenhouse pay through the compiled app and after restart."""

import argparse
from collections import Counter
import json
from pathlib import Path
import tempfile
from urllib.parse import urlsplit

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_rehearsal import digest

BOARDS = ("ashby", "linear", "posthog")
GREENHOUSE_BOARDS = ("figma", "discord", "hrwallingford")
ROUTES = {"/api/discover/start", "/api/discover/status", "/api/state", "/api/listing-salary-evidence",
          "/api/greenhouse-pay/check", "/api/greenhouse-pay/poll"}


def displayed_listing(job):
    """Build the expected current listing binding for a saved job pay observation.

    Args:
        job: Saved listing record.

    Returns:
        Saved job ID and expected displayed listing fields.
    """
    return {"id": job["id"], "expected_listing": {key: job[key] for key in
            ("title", "employer", "source", "canonical_url", "content_hash")}}


def saved_pay(request):
    """Read saved pay observations and their coverage counts through the compiled workspace.

    Args:
        request: Owned workspace request callable.

    Returns:
        Saved pay observations and counts.
    """
    saved = {}
    counts = {board: Counter(jobs=0, paid=0, multiple_tiers=0, tiers=0, components=0, partial=0) for board in BOARDS}
    for row in request("/api/state", method="GET")["jobs"]:
        job = row["job"]
        # Ashby returns publisher-cased paths such as /Ashby/ and /PostHog/.
        # Keep the canonical URL exact when binding the observation below.
        board = (row.get("source_board") or {}).get("board", "").lower()
        if job["source"] != "ashby" or board not in counts or job["id"] in saved:
            raise ValueError("Unexpected board or repeated saved job in a fresh workspace")
        displayed = displayed_listing(job)
        evidence = request("/api/listing-salary-evidence", displayed)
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


def discover(request, provider, boards):
    """Collect the explicitly selected source-board discovery observations.

    Args:
        request: Owned workspace request callable.
        provider: Selected supported provider.
        boards: Explicit selected board identities.

    Returns:
        Recorded source feed reports.
    """
    targets = [{"source": provider, "board": board} for board in boards]
    task = request("/api/discover/start", {"targets": targets})
    result = wait_for_report(request, "/api/discover/status", task["task_id"], timeout=40 * len(targets))
    feeds = {}
    for history in result["history"]:
        [source] = history["coverage"]["sources"]
        feeds[history["board"]] = {k: source[k] for k in ("state", "results")}
    if result["status"] != "complete" or result.get("cancelled") is not False or set(feeds) != set(boards):
        raise RuntimeError(f"Native {provider} discovery did not complete the requested boards")
    if any(source["state"] != "ok" for source in feeds.values()):
        raise RuntimeError(f"Native {provider} discovery could not verify every requested public board")
    return feeds


def sample_greenhouse(request, receipt):
    """Collect the explicitly admitted selected Greenhouse pay observation and retain its evidence.

    Args:
        request: Owned workspace request callable.
        receipt: Mutable qualification receipt.

    Returns:
        Saved observed pay result.
    """
    jobs = {board: [] for board in GREENHOUSE_BOARDS}
    for row in request("/api/state", method="GET")["jobs"]:
        job = row["job"]
        board = (row.get("source_board") or {}).get("board", "").lower()
        if job["source"] != "greenhouse" or board not in jobs:
            raise ValueError("Unexpected job in the Greenhouse workspace")
        address = urlsplit(job["canonical_url"] or "")
        parts = address.path.strip("/").split("/")
        if len(parts) == 3 and parts[:2] == [board, "jobs"] and parts[-1].isdigit() and address.hostname in (
            "boards.greenhouse.io", "job-boards.greenhouse.io", "job-boards.eu.greenhouse.io",
        ):
            jobs[board].append((int(parts[-1]), job))
    saved = []
    for board, rows in jobs.items():
        if not rows:
            raise ValueError(f"No supported Greenhouse postings were saved from {board}")
        rows.sort(key=lambda entry: (entry[0], entry[1]["id"]))
        # Choose fixed positions before looking at pay.
        selected = sorted({0, len(rows) // 2, len(rows) - 1})
        counts = receipt[board] = {"checked": 0, "paid": 0, "empty": 0, "partial": 0, "labels": []}
        for index in selected:
            display = displayed_listing(rows[index][1])
            before = request("/api/listing-salary-evidence", display)
            if before.get("greenhouse_pay_supported") is not True or before.get("greenhouse_pay") is not None:
                raise ValueError("Greenhouse pay should be supported but unobserved before an explicit check")
            check = request("/api/greenhouse-pay/check", display)
            report = wait_for_report(request, "/api/greenhouse-pay/poll", check["task_id"], timeout=25)
            if report["status"] != "complete":
                raise RuntimeError(f"Greenhouse pay check for {board} failed. {report.get('error', '')}")
            observation = request("/api/listing-salary-evidence", display)["greenhouse_pay"]
            if observation["checked_at"] <= 0:
                raise ValueError("Greenhouse observation time was missing")
            ranges = observation["pay"]["ranges"]
            incomplete = observation["pay"]["incomplete"]
            counts["checked"] += 1
            counts["paid"] += int(bool(ranges))
            counts["empty"] += int(not ranges and not incomplete)
            counts["partial"] += int(incomplete)
            for item in ranges:
                if item["title"]:
                    counts["labels"].append(item["title"])
                for cents in (item["minimum_cents"], item["maximum_cents"]):
                    if cents is not None and not (cents.isascii() and cents.isdigit()):
                        raise ValueError("Greenhouse pay was saved without an exact integer amount")
            saved.append((display, observation))
    if not any(group["paid"] for group in receipt.values()) or not any(group["empty"] for group in receipt.values()):
        raise RuntimeError("The live Greenhouse sample did not include both a published range and an empty response")
    return saved


def qualify(executable, scratch, receipt):
    """Run the explicitly admitted public compensation qualification against the compiled workspace.

    Args:
        executable: Exact compiled app.
        scratch: Private qualification root.
        receipt: Mutable observation receipt.

    Returns:
        None; records the limited selected-source observations.
    """
    env = private_environment(scratch, scratch / "Public board workspace")
    with headless_workspace(executable, scratch, env, "discover", receipt["teardown"], ROUTES) as request:
        receipt["feeds"] = discover(request, "ashby", BOARDS)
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
    env = private_environment(scratch, scratch / "Greenhouse workspace")
    with headless_workspace(executable, scratch, env, "greenhouse-check", receipt["teardown"], ROUTES) as request:
        receipt["greenhouse_feeds"] = discover(request, "greenhouse", GREENHOUSE_BOARDS)
        receipt["greenhouse_details"] = {}
        saved = sample_greenhouse(request, receipt["greenhouse_details"])
    with headless_workspace(executable, scratch, env, "greenhouse-reopen", receipt["teardown"], ROUTES) as request:
        for display, observation in saved:
            if request("/api/listing-salary-evidence", display)["greenhouse_pay"] != observation:
                raise RuntimeError("Greenhouse pay differed after restart")
    receipt["reopened_greenhouse_details"] = len(saved)


def main():
    """Parse the explicitly authorized public compensation qualification.

    Returns:
        Zero for a qualified receipt, one otherwise; requires the existing live-check opt-in.

    Raises:
        SystemExit: Invalid or unapproved CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--check-public-provider", action="store_true", required=True,
                        help="Read only the named public boards and sampled job details")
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
