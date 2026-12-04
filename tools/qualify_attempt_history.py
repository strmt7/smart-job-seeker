"""Reopen legacy application records and verify every history page through the compiled app."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import statistics
import tempfile
import time

from qualify_headless import headless_workspace, private_environment
from qualify_rehearsal import digest, fictional_pdf

ROUTES = {"/api/jobs/add", "/api/attempts/list", "/api/attempts/review-summary",
          "/api/documents/upload", "/api/documents/visual-review-read", "/api/documents/visual-review-candidates"}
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


def add_document_reviews(archive, job, pdf):
    prefix = hashlib.sha256(job.encode()).hexdigest()[:16]
    other_pdf = fictional_pdf(700)
    for number in range(61):
        folder = archive / f"{prefix}-{number:032x}"
        material = folder / "materials" / "resume.pdf"
        material.parent.mkdir()
        content = pdf if number == 0 else other_pdf
        material.write_bytes(content)
        report = {"material": material.name, "document_sha256": hashlib.sha256(content).hexdigest(),
                  "context_sha256": "0" * 64, "status": "complete", "report": {"fixture_page": number + 1}}
        (folder / "document-visual-review.json").write_text(json.dumps(report), encoding="utf-8")
    return archive / f"{prefix}-{0:032x}" / "materials" / "resume.pdf"


def check_document_review(request, job, document, pdf, material):
    attempt = f"{0:032x}"
    selected = {"job_id": job, "document_id": document}
    direct = request("/api/documents/visual-review-read", {"job_id": job, "attempt_id": attempt})
    found = request("/api/documents/visual-review-candidates", selected)
    if (found["truncated"] or found["unreadable"] or [row["attempt_id"] for row in found["reviews"]] != [attempt]
            or found["reviews"][0]["context_current"] or found["reviews"][0]["report"] != direct["report"]
            or direct["report"] != {"fixture_page": 1}):
        raise RuntimeError("The exact older PDF review was missing or had the wrong context")
    material.write_bytes(pdf[:-1] + b"!")
    changed = request("/api/documents/visual-review-candidates", selected)
    if changed["reviews"] or changed["unreadable"] != 1:
        raise RuntimeError("A changed PDF retained its original review")
    material.write_bytes(pdf)
    if request("/api/documents/visual-review-candidates", selected) != found:
        raise RuntimeError("Restoring the original PDF did not recover its review")


def check_pages(request, job, expected, timings, *, after_first=None, unreadable=0):
    """Verify every page for this job and return its pinned order revision."""
    revision = None
    for start in range(0, len(expected), PAGE_SIZE):
        page = start // PAGE_SIZE
        before = time.monotonic()
        body = {"id": job, "page": page}
        if revision is not None:
            body["history_revision"] = revision
        result = request("/api/attempts/list", body)
        timings.append((time.monotonic() - before) * 1000)
        actual = [(row["started_at"], row["attempt_id"]) for row in result["attempts"]]
        if (result["page"] != page or result["scan_truncated"] or result["unreadable"] != unreadable
                or result["has_more"] != (start + PAGE_SIZE < len(expected))
                or actual != expected[start:start + PAGE_SIZE]):
            raise RuntimeError(f"History page {page + 1} disagrees with the saved archive order or coverage")
        if page == 0:
            revision = result.get("history_revision")
            if not isinstance(revision, str) or not re.fullmatch(r"[a-f0-9]{64}", revision):
                raise RuntimeError("The archive scan did not supply a page order")
            if after_first is not None:
                after_first()
        elif result.get("history_revision") != revision:
            raise RuntimeError("The saved page order changed during navigation")
    return revision


def check_degraded_history(executable, folder, env, exits, archive, job, expected, healthy_revision):
    """Verify paging with one unreadable record and return the checked page count."""
    damaged = expected[PAGE_SIZE + 3]
    prefix = hashlib.sha256(job.encode()).hexdigest()[:16]
    metadata = archive / f"{prefix}-{damaged[1]}" / "attempt.json"
    saved = metadata.read_bytes()
    metadata.write_bytes(b"not readable JSON")
    available = [record for record in expected if record != damaged]
    with headless_workspace(executable, folder, env, "degraded-history", exits, ROUTES) as request:
        timings = []
        revision = check_pages(request, job, available, timings, unreadable=1)
    with headless_workspace(executable, folder, env, "repaired-history", exits, ROUTES) as request:
        pinned = {"id": job, "page": 1, "history_revision": revision}
        result = request("/api/attempts/list", pinned)
        rows = [(row["started_at"], row["attempt_id"]) for row in result["attempts"]]
        if (result["unreadable"] != 1 or result["history_revision"] != revision
                or rows != available[PAGE_SIZE:2 * PAGE_SIZE]):
            raise RuntimeError("The order and unreadable count did not survive restart")
        metadata.write_bytes(saved)
        restored = check_pages(request, job, expected, [])
        if restored != healthy_revision or restored == revision:
            raise RuntimeError("Repair did not recover the original healthy order")
        stale = request("/api/attempts/list", pinned, expected_status=400)
        if "Refresh application history" not in stale.get("error", ""):
            raise RuntimeError("The repaired archive accepted the degraded order")
    return len(timings)


def qualify(executable, folder, receipt, *, long_role=False):
    workspace = folder / "workspace"
    env = private_environment(folder, workspace)
    exits = receipt["teardown"]
    pdf = fictional_pdf()
    with headless_workspace(executable, folder, env, "seed", exits, ROUTES) as request:
        jobs = [request("/api/jobs/add", {"title": f"Fictional role {number}", "employer": "Archive Fixture",
                "url": f"https://example.invalid/history/{number}"})["id"] for number in range(3)]
        document = request("/api/documents/upload", pdf, headers={
            "Content-Type": "application/octet-stream", "X-Document-Name": "Resume.pdf"})["id"]
    archive = workspace / "application-records"
    archive.mkdir(exist_ok=True)
    expected = {}
    for job, count in zip(jobs, (800, 800, 2451 if long_role else 800), strict=True):
        records = [write_record(archive, job, number, 1730000000 + number // 3,
                                event=number == count - 1) for number in range(count)]
        expected[job] = sorted(records, reverse=True)
    material = add_document_reviews(archive, jobs[1], pdf)
    timings = []
    original = {"id": jobs[0], "attempt_id": expected[jobs[0]][0][1]}
    revisions = {}
    def add_newest():
        write_record(archive, jobs[0], 800, 1730001000)

    with headless_workspace(executable, folder, env, "history", exits, ROUTES) as request:
        for job in jobs:
            revisions[job] = check_pages(request, job, expected[job], timings,
                                         after_first=add_newest if job == jobs[0] else None)
        review = request("/api/attempts/review-summary", original)
        if [entry["kind"] for entry in review["activity"]] != ["fill_incomplete"]:
            raise RuntimeError("The original saved event did not reopen")
    newest = (1730001000, f"{800:032x}")
    with headless_workspace(executable, folder, env, "reopen", exits, ROUTES) as request:
        pinned = {"id": jobs[0], "page": 0, "history_revision": revisions[jobs[0]]}
        previous = request("/api/attempts/list", pinned)
        if ([(row["started_at"], row["attempt_id"]) for row in previous["attempts"]] != expected[jobs[0]][:50]
                or previous["history_revision"] != revisions[jobs[0]]):
            raise RuntimeError("The original page order did not survive a restart")
        result = request("/api/attempts/list", {"id": jobs[0]})
        rows = [(row["started_at"], row["attempt_id"]) for row in result["attempts"]]
        if (result["scan_truncated"] or result["unreadable"] or rows != [newest, *expected[jobs[0]][:49]]
                or result.get("history_revision") in (None, revisions[jobs[0]])
                or request("/api/attempts/review-summary", original) != review):
            raise RuntimeError("The changed archive did not reopen with the new record and original review")
        stale = request("/api/attempts/list", pinned, expected_status=400)
        if "Refresh application history" not in stale.get("error", ""):
            raise RuntimeError("A superseded page order did not offer to refresh history")
        check_document_review(request, jobs[1], document, pdf, material)
        if long_role:
            page = (len(expected[jobs[2]]) - 1) // PAGE_SIZE
            last = request("/api/attempts/list", {"id": jobs[2], "page": page, "history_revision": revisions[jobs[2]]})
            if (last["has_more"] or last["history_revision"] != revisions[jobs[2]] or
                    [(row["started_at"], row["attempt_id"]) for row in last["attempts"]] != expected[jobs[2]][page * PAGE_SIZE:]):
                raise RuntimeError("The last page of the largest role did not survive a restart")
    degraded_pages = check_degraded_history(
        executable, folder, env, exits, archive, jobs[0],
        [newest, *expected[jobs[0]]], result["history_revision"],
    )
    receipt.update(jobs=len(jobs), original_records=sum(map(len, expected.values())), checked_pages=len(timings),
                   page_median_ms=round(statistics.median(timings), 2), late_record_reopened=True,
                   original_review_reopened=True, stable_during_insert=True, pinned_after_restart=True,
                   superseded_order_refused=True, older_pdf_review_recovered=True,
                   changed_pdf_refused=True, largest_role_records=max(map(len, expected.values())),
                   degraded_pages=degraded_pages, degraded_order_reopened=True, repaired_order_published=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--long-role", action="store_true", help="Give one job 2,451 records and reopen its final page")
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}}
    with tempfile.TemporaryDirectory(prefix="waypoint-history-") as temporary:
        try:
            qualify(executable, Path(temporary), receipt, long_role=args.long_role)
            receipt["qualified"] = True
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
