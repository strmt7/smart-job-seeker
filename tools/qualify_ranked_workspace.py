"""Exercise durable ranked pages through a compiled CPU-only workspace."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

from qualify_headless import UnexpectedWorkspaceResponse, headless_workspace, private_environment
from qualify_rehearsal import digest


ROOT = Path(__file__).resolve().parents[1]
RANK = "/api/jobs/ranked-page"
PROFILE = "/api/profile"
SELECTED = "/api/jobs/selected"
VISIBILITY = "/api/jobs/visibility"
TRACKER = "/api/jobs/tracker-export"
STORAGE = "/api/storage/status"
ROUTES = {RANK, PROFILE, SELECTED, VISIBILITY, TRACKER, STORAGE, "/api/facts"}
SEED_TEST = "workspace_read::ranked_pages::tests::seed_large_ranked_workspace"
ROWS = 120_000
PAGE_SIZE = 50


def seed(workspace):
    """Seed the authored large fictional ranked-workspace inventory.

    Args:
        workspace: Owned fictional workspace root.

    Returns:
        None; creates the authored inventory.
    """
    workspace.mkdir()
    subprocess.run(
        ["cargo", "test", "--locked", "-p", "waypoint_web", SEED_TEST, "--", "--exact", "--ignored"],
        cwd=ROOT, env={**os.environ, "SMART_JOBSEEKER_RANK_FIXTURE": str(workspace)},
        check=True, stdout=subprocess.DEVNULL, timeout=180,
    )
    if not (workspace / "jobs.sqlite3").is_file():
        raise RuntimeError("The fictional ranking fixture was not created")


def read_current(request, route, *args, **kwargs):
    """Read the specified compiled workspace route through the existing scoped request owner.

    Args:
        request: Owned workspace request callable.
        route: Requested local route.
        args: Additional request arguments.
        kwargs: Additional request keyword arguments.

    Returns:
        Current route response.
    """
    pauses = (.1, .2, .4, .5)
    for pause in (*pauses, None):
        try:
            return request(route, *args, **kwargs)
        except UnexpectedWorkspaceResponse as error:
            if error.status != 503 or pause is None:
                raise
            time.sleep(pause)


def page(request, metrics, label, **body):
    """Read and account for one bounded ranked workspace page.

    Args:
        request: Owned workspace request callable.
        metrics: Mutable observation metrics.
        label: Current qualification step label.
        body: Scoped page query fields.

    Returns:
        Observed page response.
    """
    start = time.perf_counter()
    wire = read_current(request, RANK, body, raw=True, max_bytes=128 * 1024)
    elapsed = (time.perf_counter() - start) * 1000
    decoded = gzip.decompress(wire)
    data = json.loads(decoded)
    if data["status"] == "current" and len(data["jobs"]) > PAGE_SIZE:
        raise RuntimeError("The ranked response exceeded one page")
    metrics[label] = {"ms": round(elapsed, 2), "wire_bytes": len(wire), "decoded_bytes": len(decoded)}
    return data


def profile(request, **changes):
    """Apply the explicitly authored fictional profile changes through the compiled workspace.

    Args:
        request: Owned workspace request callable.
        changes: Authored fictional profile fields.

    Returns:
        None; verifies the scoped update.
    """
    for pause in (.1, .2, .4, .5, None):
        saved = read_current(request, PROFILE, method="GET")
        body = {**saved["profile"], **changes, "_expected_profile_revision": saved["profile_revision"]}
        try:
            request(PROFILE, body)
            return
        except UnexpectedWorkspaceResponse as error:
            if pause is None or error.code != "workspace_busy":
                raise
            time.sleep(pause)


def check_order(data, employer, start):
    """Check the expected independent order of the returned ranked page.

    Args:
        data: Observed page.
        employer: Expected fictional employer.
        start: Expected starting ordinal.

    Returns:
        None if the observed order matches.
    """
    expected = [f"fixture-{employer + n * 400:06}" for n in range(start, start + PAGE_SIZE)]
    if [job["id"] for job in data["jobs"]] != expected or any(job["excluded"] for job in data["jobs"]):
        raise RuntimeError("The strict page lost the expected employer and listing tie order")


def tracker_export(request, archived_job):
    """Read and check the retained tracker export against its expected archived job.

    Args:
        request: Owned workspace request callable.
        archived_job: Expected archived saved job identity.

    Returns:
        Observed export counts, timing and bounded transfer metrics.
    """
    start = time.perf_counter()
    wire = read_current(request, TRACKER, method="GET", raw=True, max_bytes=32 * 2**20)
    elapsed = (time.perf_counter() - start) * 1000
    decoded = gzip.decompress(wire)
    data = json.loads(decoded)
    jobs = data["jobs"]
    if data["schema_version"] != 1 or len(jobs) != ROWS:
        raise RuntimeError("The job tracker export did not include the full fixture")
    fields = {"id", "title", "employer", "location", "listing_url", "source", "stage", "archived", "requisition_id"}
    archived = 0
    for index, row in enumerate(jobs):
        job = f"fixture-{index:06}"
        should_archive = index % 5 == 0 or job == archived_job
        stage = "shortlisted" if index % 11 == 0 else "discovered"
        if set(row) != fields or row["id"] != job or row["archived"] is not should_archive or row["stage"] != stage:
            raise RuntimeError("The job tracker export changed a saved ID, stage or archive flag")
        archived += row["archived"]
    return {"jobs": len(jobs), "archived": archived, "ms": round(elapsed, 2),
            "wire_bytes": len(wire), "decoded_bytes": len(decoded)}


def qualify(executable, folder, receipt):
    """Run the authored large fictional encrypted ranked-workspace qualification.

    Args:
        executable: Exact compiled app.
        folder: Private qualification root.
        receipt: Mutable observation receipt.

    Returns:
        None; records the verified scoped page and export observations.
    """
    workspace = folder / "workspace"
    seed(workspace)
    env = private_environment(folder, workspace)
    measurements = receipt["pages"]
    with headless_workspace(executable, folder, env, "first", receipt["teardown"], ROUTES) as request:
        profile(request, first_name="Avery", auto_assess_ai="off", search_remote_only="on",
                search_locations="Berlin, Germany")
        for claim in ("Python", "Calibration evidence", "Production reporting", "Technical drawings"):
            request("/api/facts", {"text": claim})

        with ThreadPoolExecutor(max_workers=1) as loading:
            initial = loading.submit(page, request, measurements, "cold", visibility="all")
            time.sleep(.10)
            pending_before = not initial.done()
            storage = read_current(request, STORAGE, {})
            independent_control = pending_before and not initial.done()
            if storage.get("process_override") is not True:
                raise RuntimeError("The ranking worker did not use the isolated workspace")
            first = initial.result()
        receipt["independent_control_completed_during_cold_read"] = independent_control
        if os.name == "nt" and not independent_control:
            raise RuntimeError("The storage control did not complete during the independent ranked read")
        if first["total"] != ROWS:
            raise RuntimeError("The complete ranked count changed")
        check_order(first, 1, 0)
        next_request = {"visibility": "all", "cursor": first["next"]}
        second = page(request, measurements, "second", **next_request)
        check_order(second, 1, 50)

        profile(request, first_name="Renamed fictional applicant")
        if page(request, measurements, "unrelated_profile_edit", **next_request) != second:
            raise RuntimeError("An unrelated personal detail expired a valid ranked cursor")
        active = page(request, measurements, "active", visibility="active")
        if active["total"] != 96_000:
            raise RuntimeError("The active count did not exclude archived jobs")
        fit = page(request, measurements, "automatic_fit_candidates", automatic_fit_only=True)
        # Remote eligibility for Berlin is unknown for these remote rows, so
        # they stay in scope. Even IDs are explicitly on site and are excluded.
        expected_candidates = sum(n % 2 == 1 and n % 5 != 0 for n in range(ROWS))
        if (fit["total"] != expected_candidates or fit["jobs"] != active["jobs"]
                or fit["first"]["publication"] != active["first"]["publication"]):
            raise RuntimeError("Automatic assessment candidates changed the active strict order")
        if page(request, measurements, "fit_cursor_in_active_view", cursor=fit["next"])["status"] != "changed":
            raise RuntimeError("An automatic assessment cursor was accepted by the ordinary active view")
        receipt["automatic_fit_candidate_count"] = fit["total"]
        archive = page(request, measurements, "archive", visibility="archived")
        if archive["total"] != 24_000 or not all(job["archived"] for job in archive["jobs"]):
            raise RuntimeError("The archived count or matching roles changed")

        job = first["jobs"][0]["id"]
        if request(VISIBILITY, {"id": job, "archived": True, "archive_revision": 0})["archived"] is not True:
            raise RuntimeError("The test role could not be archived")
        if page(request, measurements, "stale_filtered_cursor", **next_request)["status"] != "changed":
            raise RuntimeError("Archiving a job did not expire an old view")
        if page(request, measurements, "stale_fit_cursor", automatic_fit_only=True,
                cursor=fit["next"])["status"] != "changed":
            raise RuntimeError("Archiving a job did not expire an automatic assessment cursor")
        if read_current(request, SELECTED, {"id": job})["row"]["job"]["id"] != job:
            raise RuntimeError("The selected job did not remain available by ID")
        current = page(request, measurements, "refreshed_view", visibility="all")
        if current["first"]["publication"] != first["first"]["publication"] or not current["jobs"][0]["archived"]:
            raise RuntimeError("Archiving a role failed to reuse the current ranked order")

        profile(request, search_remote_only="")
        old_inputs = {"visibility": "all", "cursor": current["next"]}
        if page(request, measurements, "stale_order_cursor", **old_inputs)["status"] != "changed":
            raise RuntimeError("A ranking input change kept an old cursor current")
        rebuilt = page(request, measurements, "rebuilt_order", visibility="all")
        if rebuilt["first"]["publication"] == current["first"]["publication"]:
            raise RuntimeError("A changed campaign reused the previous publication")

    database = workspace / ("jobs.encrypted.sqlite3" if os.name == "nt" else "jobs.sqlite3")
    with database.open("rb") as file:
        encrypted = file.read(16) != b"SQLite format 3\x00"
    if os.name == "nt" and not encrypted:
        raise RuntimeError("The native ranking fixture did not use the encrypted database")
    with headless_workspace(executable, folder, env, "reopen", receipt["teardown"], ROUTES) as request:
        if page(request, measurements, "reopened", visibility="all") != rebuilt:
            raise RuntimeError("A fresh process failed to reuse the saved rank publication")
        receipt["tracker_export"] = tracker_export(request, job)
    receipt.update(qualified=True, jobs=ROWS, encrypted_workspace=encrypted,
                   archived_role_retained=True, stale_views_and_order_refused=True,
                   rank_publication_reopened=True, database_bytes=database.stat().st_size)


def main():
    """Run the selected fictional ranked workspace qualification.

    Returns:
        Zero for a qualified receipt, one otherwise.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}, "pages": {}}
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target, prefix="ranked-qualification-") as temporary:
        try:
            qualify(executable, Path(temporary), receipt)
        except (RuntimeError, ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
