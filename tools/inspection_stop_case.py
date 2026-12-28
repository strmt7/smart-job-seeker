"""Stop one saved preview during field inspection and reopen its exact record."""
import json
import os
from pathlib import Path
import secrets
import time

from qualify_headless import headless_workspace
from qualify_preparation_ui import REPO, archive_record, digest
from strata_cancel_case import PENDING, START, STATUS, STOP, read_status, require


def begin(request, fixture):
    """Request a read-only preview. Never request candidate data or inference."""
    started = request(START, {"id": fixture["job_id"], "attempt_id": fixture["copy_id"],
                              "operation_key": secrets.token_hex(16)})
    return started["task_id"]


def wait(request, fixture, task, *, inspecting=False):
    """Wait for the requested stage, rejecting a different task or early exit."""
    deadline = time.monotonic() + 90
    while time.monotonic() < deadline:
        status = read_status(request, task)
        require(status["job_id"] == fixture["job_id"], "Preview belongs to another job")
        if status["status"] != "running":
            require(not inspecting, "Preview ended before the field inspection was observed")
            return status
        if inspecting and status["phase"] == "checking_fields":
            require(status["preview"] is True and not status.get("preparation"),
                    "Expected a preview without preparation inputs")
            return status
        time.sleep(.025 if inspecting else .15)
    raise RuntimeError("Timed out waiting for the saved preview")


def verify_binding(status, fixture, task):
    """Keep the original copy, stopped attempt and any later attempt distinct."""
    require(status["record_saved"] is True and status["kind"] == "recorded_preview"
            and status["job_id"] == fixture["job_id"]
            and status["task_id"] == status["attempt_id"] == task != fixture["copy_id"]
            and status["source_page"]["attempt_id"] == fixture["copy_id"]
            and status["source_page"]["inventory_sha256"] == fixture["archive_inventory_sha256"],
            "The preview was lost or rebound")


def verify_stopped(status, fixture, task):
    """A cancelled preview must not publish a result."""
    verify_binding(status, fixture, task)
    require(status["status"] == "cancelled" and "result" not in status,
            "The stopped preview was treated as complete")


def verify_view(view, record):
    """Verify the sample against the fictional page and the image against its receipt."""
    fields = view["fields"]
    require(view["field_count"] == 130 and view["wall_count"] == 0
            and 0 < len(fields) <= 130 and view["omitted_fields"] == 130 - len(fields)
            and all(item["label"] == f"Office {i + 1}"
                    and item["control"]["selector"] == f"#office-{i}"
                    for i, item in enumerate(fields)), "Unexpected field inventory")
    require(view["image"] == "0001.png"
            and digest(record / "screenshots" / view["image"]) == view["sha256"],
            "The recovered view does not match its saved screenshot")


def exercise(root):
    """Use only the seeded private Windows workspace and its owned loopback API."""
    require(root.resolve() == root and root.parent == REPO / "target"
            and root.name.startswith("preparation-ui-")
            and os.environ["WAYPOINT_PREPARATION_UI_CASE"] == "inspection-stop"
            and Path(os.environ["WAYPOINT_WORKSPACE_DIR"]) == root / "workspace",
            "Expected an isolated inspection fixture")
    app = REPO / "target/debug/waypoint_web.exe"
    fixture = json.loads((root / "fixture.private.json").read_bytes())
    source = archive_record(root, fixture["copy_id"]) / "source-page/archive/index.html"
    original = digest(REPO / "apps/web_app/tests/fixtures/preparation/field-inspection.html")
    require(digest(source) == original, "Unexpected saved form")
    evidence = {}
    routes = {START, STATUS, PENDING}
    with headless_workspace(app, root, os.environ, "before", evidence, routes | {STOP}) as request:
        task = begin(request, fixture)
        wait(request, fixture, task, inspecting=True)
        started = time.monotonic()
        stop = request(STOP, {"task_id": task})
        require(stop["stop_state"] == "requested" and stop["phase"] == "checking_fields",
                "The inspection phase ended before Stop reached the supervisor")
        verify_stopped(wait(request, fixture, task), fixture, task)
        elapsed = time.monotonic() - started
        summary = archive_record(root, task) / "source-page-summary.json"
        verify_stopped(json.loads(summary.read_bytes()), fixture, task)
        stopped_digest = digest(summary)
        require(request(PENDING, {"include_last": False})["active"] is False,
                "The stopped preview still has pending work")
    with headless_workspace(app, root, os.environ, "after", evidence, routes) as request:
        verify_stopped(read_status(request, task), fixture, task)
        require(digest(summary) == stopped_digest, "Reopening changed the stopped record")
        fresh = begin(request, fixture)
        require(fresh not in (task, fixture["copy_id"]), "Preview reused an existing attempt")
        result = wait(request, fixture, fresh)
        verify_binding(result, fixture, fresh)
        require(result["status"] == "complete", "Could not open the saved copy after cancellation")
        preview = result["result"]["preview"]
        view, = preview["views"]
        verify_view(view, archive_record(root, fresh))
        require(preview["source_attempt"] == fixture["copy_id"]
                and preview["manifest_sha256"] == fixture["manifest_sha256"]
                and preview["replay"]["external_delivery"] == "not_performed_by_replay"
                and preview["replay"]["network_isolation"]["loopback_exempt"] is False
                and preview["replay"]["blocked"] == 0 and "rehearsal" not in preview,
                "The fresh preview did not recover the complete fictional page")
        verify_stopped(read_status(request, task), fixture, task)
        require(digest(summary) == stopped_digest, "The fresh preview changed the stopped record")
        require(digest(source) == original and request(PENDING, {"include_last": False})["active"] is False,
                "The saved copy changed or work remains")
    evidence.update(task_id=task, fresh_task_id=fresh, source_sha256=original, stop_seconds=elapsed,
                    stopped_sha256=stopped_digest, screenshot_sha256=view["sha256"],
                    listed_fields=len(view["fields"]), omitted_fields=view["omitted_fields"],
                    phase=stop["phase"], terminal="cancelled", recovered_fields=view["field_count"])
    (root / "recovery.private.json").write_text(json.dumps(evidence), encoding="utf-8")


if __name__ == "__main__":
    exercise(Path(os.environ["WAYPOINT_PREPARATION_UI_ROOT"]))
