"""Exercise a cancelled offline rehearsal from the compiled workspace API."""
import json
import os
from pathlib import Path
import secrets
import time

from qualify_headless import headless_workspace, UnexpectedWorkspaceResponse
from qualify_preparation_ui import REPO, archive_record, digest

START = "/api/job-source/preview-start"
STATUS = "/api/job-source/status"
STOP = "/api/job-source/cancel"
PENDING = "/api/job-source/pending"
ANSWERS = "/api/attempts/answers"
READS = {STATUS, PENDING, ANSWERS}


def require(condition, message):
    """Keep qualification checks active even under optimized Python."""
    if not condition:
        raise RuntimeError(message)


def read_status(request, task):
    """Retry only transient contention on the read path."""
    for attempt in range(10):
        try:
            value = request(STATUS, {"task_id": task})
        except UnexpectedWorkspaceResponse as error:
            if error.status != 503 or attempt == 9:
                raise
            time.sleep(.25)
            continue
        require(value["task_id"] == task, "Wrong status task")
        return value


def check_saved(request, fixture, task, record, checkpoint):
    """Bind the saved answer to its inventory, screenshot and workspace history."""
    status = read_status(request, task)
    require(status["status"] == "cancelled" and status["record_saved"] is True
            and not status.get("result") and status["job_id"] == fixture["job_id"]
            and status["source_page"]["attempt_id"] == fixture["copy_id"]
            and status["source_page"]["inventory_sha256"] == fixture["archive_inventory_sha256"],
            "Expected a cancelled report bound to the fixture")
    retained = status["retained_preparation"]
    inventory = record / "stopped-preparation-manifest.json"
    require(retained["status"] == "saved" and retained["name"] == inventory.name
            and retained["sha256"] == digest(inventory), "Invalid stopped inventory")
    manifest = json.loads(inventory.read_bytes())
    entry = "answers/progress-entries-001.json"
    require(manifest["attempt_id"] == task and manifest["run_status"] == "cancelled"
            and manifest["final_review_recorded"] is False
            and manifest["files"][entry]["sha256"] == checkpoint == digest(record / entry),
            "Checkpoint changed or was promoted to final review")
    progress = json.loads((record / entry).read_bytes())
    field, = progress["fields"]
    image = field["image"]
    require(len(image) == 8 and image[:4].isdigit() and image.endswith(".png")
            and digest(record / "screenshots" / image) == field["sha256"],
            "Saved screenshot does not match the answer")
    answers = request(ANSWERS, {"id": fixture["job_id"], "attempt_id": task, "after": 0})
    require(answers["preparation"]["items"] == [{"entry_index": progress["entry_index"],
            "label": field["label"], "matched_at_capture": True}], "Unexpected answer history")
    pending = request(PENDING, {"include_last": False})
    require(pending["active"] is False and not pending.get("cleanup")
            and not any((record / name).exists() for name in ("model-runtime", "capture-scratch")),
            "Cleanup still pending")
    return retained["sha256"]


def exercise(root):
    """Run inside the qualification Job with a fresh seeded fictional workspace."""
    require(root.resolve().parent == (REPO / "target").resolve()
            and root.name.startswith("preparation-ui-")
            and Path(os.environ["WAYPOINT_WORKSPACE_DIR"]) == root / "workspace"
            and os.environ["SJS_STRATA_REHEARSAL"] == "1", "Expected isolated Strata fixture")
    app = REPO / "target/debug/waypoint_web.exe"
    fixture = json.loads((root / "fixture.private.json").read_bytes())
    evidence = {}
    with headless_workspace(app, root, os.environ, "before", evidence, READS | {START, STOP}) as request:
        started = request(START, {"id": fixture["job_id"], "attempt_id": fixture["copy_id"],
            "operation_key": secrets.token_hex(16), "use_saved_contacts": True, "rehearse": True,
            "selected_documents": [{"document_id": fixture["pdf_id"], "role": "cv",
                                    "purpose": "", "visual_attempt": fixture["check_id"]}]})
        task = started["task_id"]
        deadline = time.monotonic() + 1100
        while True:
            status = read_status(request, task)
            if status["status"] != "running":
                (root / "early.private.json").write_text(json.dumps(status), encoding="utf-8")
                raise RuntimeError("Run ended before verified entry")
            require(time.monotonic() < deadline, "No verified entry before deadline")
            if status["phase"] == "rehearsal":
                record = archive_record(root, task)
                entry = record / "answers/progress-entries-001.json"
                if entry.is_file():
                    break
            time.sleep(.3)
        checkpoint = digest(entry)
        progress = json.loads(entry.read_bytes())
        field, = progress["fields"]
        require(progress["scope"] == "partial_entry_checkpoint" and progress["final_review"] is False
                and field["native_verified"] is True and field["status"] == "visually_matched",
                "First edit did not pass both checks")
        owner = json.loads((record / "model-session.json").read_bytes())
        capture = json.loads((record / "capture-owner.json").read_bytes())
        require(owner["engine"] == "Strata" and owner["mode"] == "private"
                and owner["session_state"] == "starting" and owner["parent_pid"] == capture["pid"]
                and capture["task_id"] == task, "Missing active Strata capture binding")
        require(request(STOP, {"task_id": task})["stop_state"] == "requested", "Stop refused")
        deadline = time.monotonic() + 90
        while read_status(request, task)["status"] == "running":
            require(time.monotonic() < deadline, "Stop did not settle")
            time.sleep(.25)
        saved = check_saved(request, fixture, task, record, checkpoint)
    with headless_workspace(app, root, os.environ, "after", evidence, READS) as request:
        require(check_saved(request, fixture, task, record, checkpoint) == saved,
                "Reopened workspace changed the inventory")
    evidence.update(task_id=task, checkpoint_sha256=checkpoint, inventory_sha256=saved,
                    terminal="cancelled", scope="compiled workspace API")
    (root / "recovery.private.json").write_text(json.dumps(evidence), encoding="utf-8")


if __name__ == "__main__":
    exercise(Path(os.environ["WAYPOINT_PREPARATION_UI_ROOT"]))
