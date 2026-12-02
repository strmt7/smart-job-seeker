"""Reopen a cold workspace copy with the compiled app and verify its original unsent packet."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import time

from qualification_email import verify_pdf_draft
from qualify_headless import headless_workspace, private_environment
from qualify_rehearsal import digest, fictional_pdf, run
import workspace_backup

REPO = Path(__file__).resolve().parents[1]
ROUTES = {"/api/jobs/add", "/api/shortlist", "/api/jobs/visibility", "/api/documents/upload",
          "/api/documents/download", "/api/email-draft", "/api/attempts/list",
          "/api/attempts/review-summary", "/api/attempts/email-draft", "/api/state", "/api/facts"}
STARTUP_STATUS = "/api/workspace/status"
STARTUP_RETRY = "/api/workspace/retry"


def wait_for_workspace_status(request, expected):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        state = request(STARTUP_STATUS, method="GET")
        if state.get("status") == expected:
            return state
        if state.get("status") != "opening":
            raise RuntimeError(f"Unexpected workspace startup status: {state.get('status')}")
        time.sleep(0.05)
    raise TimeoutError(f"Workspace did not reach {expected}")


def exercise_encrypted_key_recovery(executable, folder, workspace, draft, teardown):
    key = workspace / "workspace-key.dpapi"
    saved_key = folder / "offline-key.dpapi"
    database = workspace / "jobs.encrypted.sqlite3"
    encrypted_fingerprint = digest(database)
    key_fingerprint = digest(key)
    key.rename(saved_key)
    routes = {STARTUP_STATUS, STARTUP_RETRY, "/api/state", "/api/jobs/add", "/api/attempts/email-draft"}
    with headless_workspace(executable, folder, private_environment(folder, workspace),
                            "missing_key", teardown, routes, wait_for_workspace=False) as request:
        missing = wait_for_workspace_status(request, "failed")
        assert "database key file is missing" in missing["error"]
        blocked_read = request("/api/state", method="GET", expected_status=503)
        blocked_write = request("/api/jobs/add", {"title": "Blocked fictional write"}, expected_status=503)
        assert blocked_read["code"] == blocked_write["code"] == "workspace_unavailable"
        assert not key.exists() and not (workspace / "jobs.sqlite3").exists()
        assert digest(database) == encrypted_fingerprint
        saved_key.rename(key)
        assert digest(key) == key_fingerprint
        assert request(STARTUP_RETRY, {}, expected_status=202)["status"] == "opening"
        wait_for_workspace_status(request, "ready")
        job_id, attempt_id, original_draft = draft
        restored = request("/api/attempts/email-draft", {"id": job_id, "attempt_id": attempt_id}, raw=True)
        assert restored == original_draft
    return {"missing_key_reported": True, "read_and_write_blocked": True,
            "database_unchanged_while_blocked": True, "draft_reopened_after_retry": True}


def exercise(executable, folder):
    teardown = {}
    packets = [fictional_pdf(width) for width in (612, 595)]
    recipient = "recovery@fixture.invalid"
    fact = "I maintained a fictional district energy model."
    source = folder / "Fictional Δ workspace"
    budget = 32 * 2**20
    env = private_environment(folder, source)
    with headless_workspace(executable, folder, env, "original", teardown, ROUTES) as request:
        try:
            workspace_backup.create(source, folder, budget)
        except ValueError as error:
            if "Close Smart Jobseeker" not in str(error):
                raise
        else:
            raise RuntimeError("The backup admitted an active application workspace")
        job = request("/api/jobs/add", {"title": "Fictional engineer", "employer": "Fictional lab",
                                        "url": "https://example.invalid/recovery-role", "description": fact})["id"]
        request("/api/shortlist", {"id": job})
        fact_id = request("/api/facts", {"text": fact})["id"]
        documents = [request("/api/documents/upload", pdf, headers={
            "Content-Type": "application/octet-stream", "X-Document-Name": f"Fictional-{index}.pdf",
        })["id"] for index, pdf in enumerate(packets)]
        draft = request("/api/email-draft", {"id": job, "recipient": recipient, "subject": "Fictional application",
                        "message": "Unsent local draft.", "documents": documents}, raw=True)
        history = request("/api/attempts/list", {"id": job})["attempts"]
        assert len(history) == 1 and history[0]["status"] == "manual_review"
        attempt = history[0]["attempt_id"]
        request("/api/jobs/visibility", {"id": job, "archived": True, "archive_revision": 0})
    capture = workspace_backup.create(source, folder, budget)
    backup = Path(capture["backup"])
    fingerprint = capture["manifest_sha256"]
    source.rename(folder / "original-offline")
    copy = workspace_backup.verify_or_restore(backup, budget, fingerprint, folder)
    recovered = Path(copy["workspace"])
    encrypted = (recovered / "jobs.encrypted.sqlite3").is_file()
    if os.name == "nt" and not (encrypted and (recovered / "workspace-key.dpapi").is_file()):
        raise RuntimeError("The Windows fixture needs the SQLCipher-enabled build and its original DPAPI key")
    with headless_workspace(executable, folder, private_environment(folder, recovered),
                            "relocated", teardown, ROUTES) as request:
        state = request("/api/state", method="GET")
        row = next(item for item in state["jobs"] if item["job"]["id"] == job)
        assert row["archived"] and row["archive_revision"] == 1 and row["job"]["state"] == "shortlisted"
        assert any(item["id"] == fact_id and item["text"] == fact for item in state["facts"])
        assert [request("/api/documents/download", {"id": id_}, raw=True) for id_ in documents] == packets
        reopened, = request("/api/attempts/list", {"id": job})["attempts"]
        relative_attempt = Path(history[0]["folder"]).relative_to(source)
        assert Path(reopened["folder"]) == recovered / relative_attempt
        assert {**reopened, "folder": history[0]["folder"]} == history[0]
        binding = {"id": job, "attempt_id": attempt}
        verified = request("/api/attempts/review-summary", binding)["email_packet"]
        assert verified["status"] == "verified"
        retained = request("/api/attempts/email-draft", binding, raw=True)
        assert retained == draft
        expected = [(f"Fictional-{index}.pdf", hashlib.sha256(pdf).hexdigest()) for index, pdf in enumerate(packets)]
        mime = verify_pdf_draft(retained, recipient, expected)
    key_recovery = None
    if encrypted:
        key_recovery = exercise_encrypted_key_recovery(executable, folder, recovered, (job, attempt, draft), teardown)
    assert workspace_backup.verify_or_restore(backup, budget, fingerprint)["manifest_sha256"] == fingerprint
    return {"binary_sha256": digest(executable), "workspace_files": capture["files"], "bytes": capture["bytes"],
            "database": "SQLCipher and DPAPI" if encrypted else "SQLite", "restored_pdfs": mime["matched_pdfs"],
            "attempt_status": history[0]["status"],
            "verified_packet_files": verified["files"], "manifest_sha256": fingerprint,
            "encrypted_key_recovery": key_recovery, "teardown": teardown}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Workspace qualification requires enabled assertions")
    executable = args.executable.resolve(strict=True)
    target = (REPO / "target").resolve(strict=True)
    if args.worker:
        folder = args.worker.resolve(strict=True)
        if (folder.parent != target or not folder.name.startswith("workspace-recovery-")
                or os.environ.get("SJS_RECOVERY_QUALIFICATION") != "1"):
            parser.error("Use the qualification's process supervisor")
        print(json.dumps(exercise(executable, folder)))
        return
    with tempfile.TemporaryDirectory(prefix="workspace-recovery-", dir=target) as scratch:
        folder = Path(scratch)
        if os.name == "nt":
            log = folder / "worker.private.log"
            result = run([sys.executable, "-B", __file__, "--executable", str(executable), "--worker", str(folder)],
                         {**os.environ, "SJS_RECOVERY_QUALIFICATION": "1"}, log, 120, 1024**3)
            if result["exit_code"] != 0:
                raise RuntimeError(log.read_text(encoding="utf-8", errors="replace")[-3500:])
            print(log.read_text(encoding="utf-8").strip())
        else:
            print(json.dumps(exercise(executable, folder)))


if __name__ == "__main__":
    main()
