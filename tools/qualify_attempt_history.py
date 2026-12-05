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
REBUILD_ROUTE = "/api/attempts/rebuild-order"
PAGE_SIZE = 50


def write_record(archive, job, number, started_at, *, event=False):
    """Write one authored fictional attempt record for archive qualification.

    Args:
        archive: Owned fictional archive root.
        job: Fictional saved job identity.
        number: Stable fixture record ordinal.
        started_at: Recorded start timestamp.
        event: Whether an event is included.

    Returns:
        Start timestamp and authored attempt identity.
    """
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
    """Stage fictional linked document review records for the selected archived job.

    Args:
        archive: Owned fictional archive root.
        job: Fictional saved job identity.
        pdf: Fictional PDF material bytes.

    Returns:
        Path to the staged retained PDF material.
    """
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
    """Check the compiled workspace route against the matching fictional saved review and PDF.

    Args:
        request: Owned loopback workspace request callable.
        job: Fictional job identity.
        document: Expected document identity.
        pdf: Expected PDF value.
        material: Retained material path.

    Returns:
        None when the expected review evidence matches.
    """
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


def check_pages(request, job, expected, timings, *, after_first=None, unreadable=0, revision=None):
    """Verify every page for this job and return its pinned order revision."""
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
        if revision is None:
            revision = result.get("history_revision")
            if not isinstance(revision, str) or not re.fullmatch(r"[a-f0-9]{64}", revision):
                raise RuntimeError("The archive scan did not supply a page order")
        elif result.get("history_revision") != revision:
            raise RuntimeError("The saved page order changed during navigation")
        if page == 0 and after_first is not None:
            after_first()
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
    """Collect the bounded fictional application archive and recovery qualification through the compiled workspace.

    Args:
        executable: Exact compiled app.
        folder: Private qualification root.
        receipt: Mutable observation receipt.
        long_role: Whether the larger authored role inventory is included.

    Returns:
        None; records the observed qualification checks.
    """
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


def qualify_resumable(executable, folder, receipt, *, restore=False):
    """Verify history progress across restart and after a membership change.

    Args:
        executable: Compiled application under test.
        folder: New private directory for the fictional fixture.
        receipt: Mutable verification record, including listener teardown.
        restore: Resume from a verified closed-workspace copy instead of the original path.
    """
    folder.mkdir()
    workspace = folder / "workspace"
    archive = workspace / "application-records"
    env = private_environment(folder, workspace)
    routes = ROUTES | {REBUILD_ROUTE}
    exits = receipt["teardown"]
    with headless_workspace(executable, folder, env, "rebuild-seed", exits, routes) as request:
        job = request("/api/jobs/add", {"title": "Fictional long history", "employer": "Archive Fixture",
                                        "url": "https://example.invalid/rebuild"})["id"]
        archive.mkdir(exist_ok=True)
        records = [write_record(archive, job, number, 1730000000 + number // 3) for number in range(70)]
        older_order = check_pages(request, job, sorted(records, reverse=True), [])
    records.extend(write_record(archive, job, number, 1730000000 + number // 3, event=number == 16500)
                   for number in range(70, 16501))
    body = {"id": job}
    pinned = {"id": job, "history_revision": older_order}
    with headless_workspace(executable, folder, env, "rebuild-start", exits, routes) as request:
        first = request(REBUILD_ROUTE, {**body, "restart": True})
        if first["status"] != "rebuilding" or not 0 < first["scanned"] < len(records):
            raise RuntimeError("The first bounded rebuild batch did not record progress")
        cached = request("/api/attempts/list", pinned)
        if cached["history_revision"] != older_order or cached["attempts"][0]["attempt_id"] != records[69][1]:
            raise RuntimeError("The previous order was replaced by the incomplete rebuild")
        if request("/api/attempts/list", body)["history_revision"] != older_order:
            raise RuntimeError("Reopening the list failed to recover the previous order")
    if restore:
        from workspace_backup import DEFAULT_MAX_BYTES, create, verify_or_restore

        copies = folder / "copies"
        copies.mkdir()
        started = time.monotonic()
        backup = create(workspace, copies, DEFAULT_MAX_BYTES)
        restored = verify_or_restore(
            Path(backup["backup"]), DEFAULT_MAX_BYTES, backup["manifest_sha256"], copies,
        )
        workspace.rename(folder / "original-workspace-offline")
        workspace = Path(restored["workspace"])
        archive = workspace / "application-records"
        env = private_environment(folder, workspace)
        receipt["staged_history_restore"] = {
            "files": restored["files"], "directories": restored["directories"], "bytes": restored["bytes"],
            "manifest_sha256": restored["manifest_sha256"], "original_path_offline": True,
            "copy_and_restore_ms": round(1000 * (time.monotonic() - started), 2),
        }
    with headless_workspace(executable, folder, env, "rebuild-resume", exits, routes) as request:
        resumed = request(REBUILD_ROUTE, body)
        if (resumed["status"] != "rebuilding" or resumed["membership"] != first["membership"]
                or resumed["scanned"] <= first["scanned"]):
            raise RuntimeError("The app did not use the committed rebuild checkpoint on reopen")
        removed = records.pop(8)
        prefix = hashlib.sha256(job.encode()).hexdigest()[:16]
        deleted = archive / f"{prefix}-{removed[1]}"
        (deleted / "attempt.json").unlink()
        deleted.rmdir()
        records.append(write_record(archive, job, 16501, 1730010000))
        changed = request(REBUILD_ROUTE, body)
        if changed["status"] != "rebuilding" or changed["membership"] == resumed["membership"]:
            raise RuntimeError("A replaced directory entry did not change the derived membership")
        current = changed
        while current["status"] == "rebuilding":
            next_batch = request(REBUILD_ROUTE, body)
            if next_batch["status"] == "rebuilding" and (
                next_batch["membership"] != changed["membership"] or next_batch["scanned"] <= current["scanned"]
            ):
                raise RuntimeError("Stable archive membership did not make forward progress")
            current = next_batch
        if current["status"] != "complete" or current["history_revision"] == older_order:
            raise RuntimeError("The completed stage did not publish its new revision")
        after = current["history_revision"]
        if request(REBUILD_ROUTE, body) != current:
            raise RuntimeError("The completed order receipt could not be collected again")
        stale = request("/api/attempts/list", pinned, expected_status=400)
        if "Refresh application history" not in stale.get("error", ""):
            raise RuntimeError("The older order was accepted after publication")
        review = request("/api/attempts/review-summary", {**body, "attempt_id": f"{16500:032x}"})
        if [entry["kind"] for entry in review["activity"]] != ["fill_incomplete"]:
            raise RuntimeError("The exact original attempt was lost during the rebuild")
    with headless_workspace(executable, folder, env, "rebuild-final", exits, routes) as request:
        timings = []
        check_pages(request, job, sorted(records, reverse=True), timings, revision=after)
    receipt["resumable_history"] = {"records": len(records), "pages": len(timings),
                                    "first_batch": first["scanned"], "resumed_at": resumed["scanned"],
                                    "changed_membership_rebuilt": True, "exact_attempt_reopened": True}


def main():
    """Run the explicitly selected fictional application archive qualification.

    Returns:
        Zero for a qualified receipt, one otherwise.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--long-role", action="store_true", help="Give one job 2,451 records and reopen its final page")
    parser.add_argument("--resumable", action="store_true", help="Also rebuild and verify a role beyond the original scan limit")
    parser.add_argument("--restore-rebuild", action="store_true", help="Resume the large archive rebuild from a verified closed-workspace restore")
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}}
    with tempfile.TemporaryDirectory(prefix="waypoint-history-") as temporary:
        try:
            qualify(executable, Path(temporary), receipt, long_role=args.long_role)
            if args.resumable or args.restore_rebuild:
                qualify_resumable(executable, Path(temporary) / "resumable", receipt, restore=args.restore_rebuild)
            receipt["qualified"] = True
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
