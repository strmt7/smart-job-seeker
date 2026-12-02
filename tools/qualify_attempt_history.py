"""Reopen legacy application records and verify every history page through the compiled app."""

import argparse
import hashlib
import json
from pathlib import Path
import statistics
import tempfile
import time

from qualify_headless import headless_workspace, private_environment
from qualify_rehearsal import digest

ROUTES = {"/api/jobs/add", "/api/attempts/list", "/api/attempts/review-summary"}
PAGE_SIZE = 50


def write_record(archive, job, number, started_at, *, event=False):
    attempt = f"{number:032x}"
    prefix = hashlib.sha256(job.encode()).hexdigest()[:16]
    folder = archive / f"{prefix}-{attempt}"
    folder.mkdir()
    metadata = {"job_id": job, "attempt_id": attempt, "started_at": started_at, "status": "manual_review"}
    (folder / "attempt.json").write_text(json.dumps(metadata), encoding="utf-8")
    if event:
        (folder / "events.jsonl").write_text('{"type":"fill_incomplete","time":1730000001}\n', encoding="utf-8")
    return started_at, attempt


def check_pages(request, job, expected, timings):
    for start in range(0, len(expected), PAGE_SIZE):
        page = start // PAGE_SIZE
        before = time.monotonic()
        result = request("/api/attempts/list", {"id": job, "page": page})
        timings.append((time.monotonic() - before) * 1000)
        actual = [(row["started_at"], row["attempt_id"]) for row in result["attempts"]]
        if (result["page"] != page or result["scan_truncated"] or result["unreadable"]
                or result["has_more"] != (start + PAGE_SIZE < len(expected))
                or actual != expected[start:start + PAGE_SIZE]):
            raise RuntimeError(f"History page {page + 1} disagrees with the saved archive order or coverage")


def qualify(executable, folder, receipt):
    workspace = folder / "workspace"
    env = private_environment(folder, workspace)
    exits = receipt["teardown"]
    with headless_workspace(executable, folder, env, "seed", exits, ROUTES) as request:
        jobs = [request("/api/jobs/add", {"title": f"Fictional role {number}", "employer": "Archive Fixture",
                "url": f"https://example.invalid/history/{number}"})["id"] for number in range(3)]
    archive = workspace / "application-records"
    archive.mkdir(exist_ok=True)
    expected = {}
    for job in jobs:
        records = [write_record(archive, job, number, 1730000000 + number // 3,
                                event=number == 799) for number in range(800)]
        expected[job] = sorted(records, reverse=True)
    timings = []
    original = {"id": jobs[0], "attempt_id": expected[jobs[0]][0][1]}
    with headless_workspace(executable, folder, env, "history", exits, ROUTES) as request:
        for job in jobs:
            check_pages(request, job, expected[job], timings)
        review = request("/api/attempts/review-summary", original)
        if [entry["kind"] for entry in review["activity"]] != ["fill_incomplete"]:
            raise RuntimeError("The original saved event did not reopen")
    newest = write_record(archive, jobs[0], 800, 1730001000)
    with headless_workspace(executable, folder, env, "reopen", exits, ROUTES) as request:
        result = request("/api/attempts/list", {"id": jobs[0]})
        rows = [(row["started_at"], row["attempt_id"]) for row in result["attempts"]]
        if (result["scan_truncated"] or result["unreadable"] or rows != [newest, *expected[jobs[0]][:49]]
                or request("/api/attempts/review-summary", original) != review):
            raise RuntimeError("The changed archive did not reopen with the new record and original review")
    receipt.update(jobs=len(jobs), original_records=sum(map(len, expected.values())), checked_pages=len(timings),
                   page_median_ms=round(statistics.median(timings), 2), late_record_reopened=True,
                   original_review_reopened=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    executable = parser.parse_args().executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}}
    with tempfile.TemporaryDirectory(prefix="waypoint-history-") as temporary:
        try:
            qualify(executable, Path(temporary), receipt)
            receipt["qualified"] = True
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
