"""Reopen a cold workspace copy with the compiled app and verify its original unsent packet."""

import argparse
import base64
from contextlib import closing
from dataclasses import dataclass
import gzip
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
from runpy import run_path
import sys
import tempfile
import time

from qualification_email import verify_pdf_draft
from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_rehearsal import digest, fictional_pdf, run
import workspace_backup

REPO = Path(__file__).resolve().parents[1]
ROUTES = {"/api/jobs/add", "/api/shortlist", "/api/jobs/visibility", "/api/documents/upload",
          "/api/documents/download", "/api/email-draft", "/api/attempts/list",
          "/api/attempts/review-summary", "/api/attempts/email-draft", "/api/state", "/api/facts",
          "/api/profile", "/api/jobs/tracker-export"}
STARTUP_STATUS = "/api/workspace/status"
STARTUP_RETRY = "/api/workspace/retry"
INSTALLED_TOOL_ROUTES = {"/api/tool-status", "/api/documents/convert-pdf-start",
                         "/api/documents/convert-pdf-status", "/api/documents/convert-pdf-pending",
                         "/api/documents/preview-start", "/api/documents/preview-status",
                         "/api/documents/extract", "/api/documents/extract-start",
                         "/api/documents/extract-status", "/api/pdf-setup/start", "/api/pdf-setup/status",
                         "/api/documents/edit-template-start", "/api/documents/edit-template-pending",
                         "/api/documents/edit-template-status"}
RECIPIENT = "recovery@fixture.invalid"
FACT = "I maintained a fictional district energy model."
PROFILE = {"search_locations": "Montréal, Canada", "auto_assess_ai": "off"}
DRAFT_BYTES = 15 * 2**20
PDF_BYTES = 10 * 2**20


@dataclass(frozen=True)
class SavedPacket:
    """Original fictional application evidence retained before the restore."""

    job: str
    fact_id: str
    documents: tuple[str, ...]
    pdfs: tuple[bytes, ...]
    draft: bytes
    history: dict
    profile: dict


def require(condition, reason):
    """Reject an invalid observation even with Python optimizations enabled."""
    if not condition:
        raise RuntimeError(reason)


def wait_for_workspace_status(request, expected):
    """Allow the opener to run until it reaches the required terminal state."""
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        state = request(STARTUP_STATUS, method="GET")
        if state.get("status") == expected:
            return state
        if state.get("status") != "opening":
            raise RuntimeError(f"Unexpected workspace startup status: {state.get('status')}")
        time.sleep(0.05)
    raise TimeoutError(f"Workspace did not reach {expected}")


def exercise_encrypted_key_recovery(executable, folder, workspace, packet, teardown):
    """Verify that restoring the key recovers the same draft through Retry."""
    key = workspace / "workspace-key.dpapi"
    saved_key = folder / "offline-key.dpapi"
    database = workspace / "jobs.encrypted.sqlite3"
    encrypted_fingerprint = digest(database)
    key_fingerprint = digest(key)
    key.rename(saved_key)
    routes = {
        STARTUP_STATUS, STARTUP_RETRY, "/api/state", "/api/jobs/add", "/api/attempts/email-draft",
    }
    with headless_workspace(executable, folder, private_environment(folder, workspace),
                            "missing_key", teardown, routes, wait_for_workspace=False) as request:
        missing = wait_for_workspace_status(request, "failed")
        require("database key file is missing" in missing["error"], "Missing key was not reported")
        blocked_read = request("/api/state", method="GET", expected_status=503)
        blocked_write = request("/api/jobs/add", {"title": "Blocked fixture"}, expected_status=503)
        require(blocked_read["code"] == blocked_write["code"] == "workspace_unavailable",
                "The unavailable workspace did not block reads and writes")
        require(not key.exists() and not (workspace / "jobs.sqlite3").exists(),
                "Opening without the key created an unexpected key or plaintext database")
        require(digest(database) == encrypted_fingerprint, "Opening without the key changed the DB")
        saved_key.rename(key)
        require(digest(key) == key_fingerprint, "The restored key differs from the original")
        retry = request(STARTUP_RETRY, {}, expected_status=202)
        require(retry["status"] == "opening", "Retry did not start a fresh workspace open")
        wait_for_workspace_status(request, "ready")
        binding = {"id": packet.job, "attempt_id": packet.history["attempt_id"]}
        restored = request("/api/attempts/email-draft", binding, raw=True, max_bytes=DRAFT_BYTES)
        require(restored == packet.draft, "Retry recovered a different draft")
    return {"missing_key_reported": True, "read_and_write_blocked": True,
            "database_unchanged_while_blocked": True, "draft_reopened_after_retry": True}


def seed_packet(request, large_packet=False):
    """Create the job, candidate fact and PDFs through the compiled app."""
    if large_packet:
        content = b" " * (2**21 - 1024) + b"\n"
        pdfs = tuple(fictional_pdf(width, content) for width in range(600, 605))
    else:
        pdfs = (fictional_pdf(612), fictional_pdf(595))
    job = request("/api/jobs/add", {
        "title": "Fictional engineer", "employer": "Fictional lab",
        "url": "https://example.invalid/recovery-role", "description": FACT,
    })["id"]
    request("/api/shortlist", {"id": job})
    fact_id = request("/api/facts", {"text": FACT})["id"]
    original_profile = request("/api/profile", method="GET")
    stored = request("/api/profile", {**PROFILE,
        "_expected_profile_revision": original_profile["profile_revision"],
    })
    profile = request("/api/profile", method="GET")
    require(profile["profile_revision"] == stored["profile_revision"]
            and all(profile["profile"][key] == value for key, value in PROFILE.items()),
            "The app did not return the saved profile and revision")
    documents = tuple(request("/api/documents/upload", pdf, headers={
        "Content-Type": "application/octet-stream", "X-Document-Name": f"Fictional-{index}.pdf",
    })["id"] for index, pdf in enumerate(pdfs))
    draft = request("/api/email-draft", {
        "id": job, "recipient": RECIPIENT, "subject": "Fictional application",
        "message": "Unsent local draft.", "documents": documents,
    }, raw=True, max_bytes=DRAFT_BYTES)
    history = request("/api/attempts/list", {"id": job})["attempts"]
    require(len(history) == 1 and history[0]["status"] == "manual_review",
            "The original draft must have one manual review record")
    request("/api/jobs/visibility", {"id": job, "archived": True, "archive_revision": 0})
    return SavedPacket(job, fact_id, documents, pdfs, draft, history[0], profile)


def verify_restored_packet(request, source, recovered, packet):
    """Check the relocated job and download its file-backed application record."""
    state = request("/api/state", method="GET")
    require(request("/api/profile", method="GET") == packet.profile
            == {key: state[key] for key in packet.profile},
            "The relocated workspace returned a different profile or revision")
    matches = [item for item in state["jobs"] if item["job"]["id"] == packet.job]
    require(len(matches) == 1, "The original job did not reopen exactly once")
    row, = matches
    require(row["archived"] and row["archive_revision"] == 1
            and row["job"]["state"] == "shortlisted", "The saved job changed state")
    require(any(item["id"] == packet.fact_id and item["text"] == FACT for item in state["facts"]),
            "The reviewed fact did not reopen")
    pdfs = tuple(request("/api/documents/download", {"id": id_}, raw=True, max_bytes=PDF_BYTES)
                 for id_ in packet.documents)
    require(pdfs == packet.pdfs, "A reopened PDF differs from the selected original")
    reopened, = request("/api/attempts/list", {"id": packet.job})["attempts"]
    relative_attempt = Path(packet.history["folder"]).relative_to(source)
    require(Path(reopened["folder"]) == recovered / relative_attempt,
            "The reopened attempt does not use the relocated workspace")
    require({**reopened, "folder": packet.history["folder"]} == packet.history,
            "The relocated application history differs from the original")
    binding = {"id": packet.job, "attempt_id": packet.history["attempt_id"]}
    verified = request("/api/attempts/review-summary", binding)["email_packet"]
    require(verified["status"] == "verified", "The restored attempt packet did not verify")
    retained = request("/api/attempts/email-draft", binding, raw=True, max_bytes=DRAFT_BYTES)
    require(retained == packet.draft, "The retained draft differs from the original")
    expected = [(f"Fictional-{index}.pdf", hashlib.sha256(pdf).hexdigest())
                for index, pdf in enumerate(packet.pdfs)]
    mime = verify_pdf_draft(retained, RECIPIENT, expected)
    return mime["matched_pdfs"], verified["files"]


def tracker_fixture(request, packet):
    """Adds an active Unicode listing and returns the expected export for both jobs.

    Args:
        request: Authenticated requester for the owned fixture workspace.
        packet: The existing archived and shortlisted application packet.

    Returns:
        Two portable records in stable saved job ID order.
    """
    listing = {
        "title": "Fictional contrôle · 東京", "employer": "Fictional lab",
        "location": "Montréal, Canada", "requisition_id": "FIXTURE-42",
    }
    url = "https://example.invalid/recovery-active?lang=fr#role"
    active = request("/api/jobs/add", {**listing, "url": url})["id"]
    records = [
        {**listing, "id": active, "listing_url": url, "source": "user_supplied_url",
         "stage": "discovered", "archived": False},
        {"id": packet.job, "title": "Fictional engineer", "employer": "Fictional lab",
         "location": "", "listing_url": "https://example.invalid/recovery-role",
         "source": "user_supplied_url", "stage": "shortlisted", "archived": True,
         "requisition_id": None},
    ]
    return sorted(records, key=lambda row: row["id"])


def verify_tracker_export(request, expected):
    """Checks the complete portable job export and returns its decoded bytes.

    Args:
        request: Authenticated requester for the owned fixture workspace.
        expected: Portable records in saved job ID order.

    Returns:
        UTF-8 bytes from the verified gzip response.

    Raises:
        RuntimeError: The export differs in schema, order, fields or values.
    """
    wire = request("/api/jobs/tracker-export", method="GET", raw=True, max_bytes=16384)
    data = gzip.decompress(wire)
    require(json.loads(data) == {"schema_version": 1, "jobs": expected},
            "The tracker export differs from the active and archived fixture records")
    return data


def verify_installed_pdf_setup(request, python):
    """Verify that automatic setup returns the package's existing interpreter.

    Args:
        request: Authenticated loopback call for the installed app.
        python: Expected package-local Python executable.

    Returns:
        True when setup and terminal replay both identify the installed path.
    """
    started = request("/api/pdf-setup/start", {"python": "", "repair": False})
    task = started["task_id"]
    result = wait_for_report(request, "/api/pdf-setup/status", task)
    require(result["status"] == "complete", result.get("error") or "Installed PDF setup failed")
    require(Path(result["path"]).resolve(strict=True) == python.resolve(strict=True),
            "PDF setup did not reuse the packaged interpreter")
    require(request("/api/pdf-setup/status", {"task_id": task}) == result, "PDF setup terminal replay changed")
    return True


def verify_converted_document_reads(request, document_id, name):
    """Verify the saved PDF's selectable text, layout and page preview.

    Args:
        request: Authenticated loopback call for the installed app.
        document_id: Exact ID returned by conversion.
        name: Saved PDF filename returned by conversion.

    Returns:
        Receipt for the two extraction modes and the rendered PNG.

    Raises:
        RuntimeError: A read lost document identity, text, page coverage or the image.
    """
    source = {"id": document_id}
    original = request("/api/documents/extract", source)
    require(original["id"] == document_id and original["name"] == name,
            "Text extraction opened a different document")
    modes = ("normal", "layout")
    for mode in modes:
        started = request("/api/documents/extract-start", {**source, "mode": mode})
        require(started["id"] == document_id and started["name"] == name,
                "Background extraction opened a different document")
        status = "/api/documents/extract-status"
        extracted = wait_for_report(request, status, started["task_id"])
        require(extracted["status"] == "complete", extracted.get("error") or "Extraction failed")
        require("Fictional Candidate" in extracted["text"] and "Systems Engineer" in extracted["text"]
                and extracted["coverage"]["pages"] == 1
                and extracted["coverage"]["pages_without_selectable_text"] == [],
                f"The {mode} extraction lost text or page coverage")
        require(request(status, {"task_id": started["task_id"]}) == extracted,
                "Extraction terminal replay changed")
        if mode == "normal":
            require(all(original[key] == extracted[key] for key in ("text", "coverage")),
                    "The two normal extraction endpoints returned different evidence")
    preview = request("/api/documents/preview-start", {**source, "page": 0})
    status = "/api/documents/preview-status"
    result = wait_for_report(request, status, preview["task_id"])
    require(result["status"] == "complete", result.get("error") or "PDF preview failed")
    require(request(status, {"task_id": preview["task_id"]}) == result, "PDF preview terminal replay changed")
    page = result["page"]
    png = base64.b64decode(page["image"], validate=True)
    require(page["page"] == 0 and page["pages"] == 1 and png.startswith(b"\x89PNG\r\n\x1a\n"),
            "The saved PDF preview did not render its first page as PNG")
    return {"extraction_modes": list(modes), "preview_pages": 1, "preview_replayed": True,
            "preview_png_sha256": hashlib.sha256(png).hexdigest()}


def verify_installed_cpu_tools(request, installation, folder):
    """Verify bundled tools and return the retained PDF ID, bytes and receipt."""
    runtime = request("/api/tool-status", method="GET")
    expected = {
        "libreoffice": "dependencies/libreoffice/program/soffice.com",
        "browser": "dependencies/chromium/chrome-headless-shell.exe",
        "pdf_python": "dependencies/python/python.exe",
    }
    for name, relative in expected.items():
        actual = runtime[name]
        require(actual and Path(actual).resolve(strict=True) == (installation / relative).resolve(strict=True),
                f"The app did not select the installed {name}")
    pdf_setup = verify_installed_pdf_setup(request, installation / expected["pdf_python"])
    smoke = run_path(str(REPO / "apps/web_app/src/runtime_setup_smoke.py"))
    smoke["prepare"](folder)
    original_docx = (folder / "fictional.docx").read_bytes()
    document = request("/api/documents/upload", original_docx, headers={
        "Content-Type": "application/octet-stream", "X-Document-Name": "Fictional package test.docx",
    })["id"]
    task = request("/api/documents/convert-pdf-start", {"id": document})["task_id"]
    pending = request("/api/documents/convert-pdf-pending", {})
    require(pending["active"] and pending["task_id"] == task
            and pending["source_document_id"] == document
            and pending["name"] == "Fictional package test.pdf", "Conversion recovery changed its source")
    status = "/api/documents/convert-pdf-status"
    converted = wait_for_report(request, status, task, timeout=60)
    require(converted["status"] == "complete", converted.get("error") or "Package conversion failed")
    require(request(status, {"task_id": task}) == converted, "Conversion terminal replay changed")
    id_, name = converted["id"], converted["name"]
    require(name == pending["name"], "Conversion saved a different filename")
    pdf = request("/api/documents/download", {"id": id_}, raw=True, max_bytes=PDF_BYTES)
    (folder / "fictional.pdf").write_bytes(pdf)
    document_proof = smoke["pdf"](folder)
    document_proof["pdf_sha256"] = hashlib.sha256(pdf).hexdigest()
    document_proof["conversion_source_bound"] = True
    document_proof.update(verify_converted_document_reads(request, id_, name))
    original_pdf = editable_pdf("Fictional research and qualifications.")
    pdf_template = request("/api/documents/upload", original_pdf, headers={
        "Content-Type": "application/octet-stream", "X-Document-Name": "Fictional PDF template.pdf",
    })["id"]
    template_edits = {
        "docx": verify_template_edit(
            request, document, original_docx, "Fictional Candidate", "Fictional Engineer", with_docx=True,
        ),
        "pdf": verify_template_edit(
            request, pdf_template, original_pdf, "Fictional research", "Fictional search", with_docx=False,
        ),
    }
    receipt = {"document": document_proof, "browser_path_verified": True,
               "bundled_pdf_setup_verified": pdf_setup, "reviewed_template_edits": template_edits}
    return id_, pdf, receipt


def editable_pdf(text):
    """Return a one-page fictional PDF with selectable Helvetica text."""
    from pypdf import PdfWriter
    from pypdf.generic import DecodedStreamObject, DictionaryObject, NameObject

    writer = PdfWriter()
    page = writer.add_blank_page(width=612, height=792)
    font = DictionaryObject({
        NameObject('/Type'): NameObject('/Font'),
        NameObject('/Subtype'): NameObject('/Type1'),
        NameObject('/BaseFont'): NameObject('/Helvetica'),
    })
    page[NameObject('/Resources')] = DictionaryObject({
        NameObject('/Font'): DictionaryObject({NameObject('/F1'): font}),
    })
    stream = DecodedStreamObject()
    escaped = text.replace('\\', '\\\\').replace('(', '\\(').replace(')', '\\)')
    stream.set_data(f'BT /F1 14 Tf 50 700 Td ({escaped}) Tj ET\n'.encode('ascii'))
    page[NameObject('/Contents')] = writer._add_object(stream)
    output = BytesIO()
    writer.write(output)
    return output.getvalue()


def verify_template_edit(request, document_id, original, before, after, *, with_docx):
    """Verify a reviewed replacement and return the output and replay receipt.

    Args:
        request: Authenticated loopback call for the installed app.
        document_id: Saved fictional template ID.
        original: Original bytes to verify after editing.
        before: Selectable text to replace.
        after: Expected replacement in the edited files.
        with_docx: Whether the edit should save a DOCX alongside its PDF.

    Returns:
        Output digests and evidence of exact task replay and original preservation.

    Raises:
        RuntimeError: The edit, recovery, output text or original bytes differ.
    """
    pending = "/api/documents/edit-template-pending"
    status = "/api/documents/edit-template-status"
    body = {"id": document_id, "reviewed": True, "edits": [{"before": before, "after": after}]}
    task = request("/api/documents/edit-template-start", body)["task_id"]
    require(request(pending, {})["task_id"] == task, "Reviewed edit recovery changed task")
    result = wait_for_report(request, status, task, timeout=60)
    require(result["status"] == "complete", result.get("error") or "Reviewed edit failed")
    require(request(status, {"task_id": task}) == result, "Reviewed edit terminal replay changed")
    require(request(pending, {})["task_id"] is None, "The collected edit still owns the worker")
    require(bool(result["docx_id"]) == with_docx, "The reviewed edit returned unexpected formats")
    digests = {}
    for kind in ("docx", "pdf") if with_docx else ("pdf",):
        source = {"id": result[f"{kind}_id"]}
        data = request("/api/documents/download", source, raw=True, max_bytes=PDF_BYTES)
        extracted = request("/api/documents/extract", source)
        require(extracted["id"] == source["id"] and after in extracted["text"] and before not in extracted["text"],
                f"The edited {kind.upper()} lost the reviewed replacement")
        digests[kind] = hashlib.sha256(data).hexdigest()
    saved = request("/api/documents/download", {"id": document_id}, raw=True, max_bytes=PDF_BYTES)
    require(saved == original, "The reviewed edit changed the original template")
    return {"outputs": digests, "original_unchanged": True, "terminal_replayed": True}


def plaintext_schema(workspace):
    """Returns the schema version of a closed plaintext SQLite workspace."""
    import sqlite3

    database = (workspace / "jobs.sqlite3").as_uri()
    with closing(sqlite3.connect(f"{database}?mode=ro", uri=True)) as connection:
        value, = connection.execute("SELECT value FROM meta WHERE key='schema_version'").fetchone()
    return int(value)


def exercise(executable, folder, large_packet=False, with_installed_cpu_tools=False,
             previous_executable=None):
    """Qualify cold backup, relocation and startup recovery in one workspace.

    Args:
        executable: Compiled app opening the restored workspace.
        folder: Private disposable directory for the fixture and its backup.
        large_packet: Uses five PDFs close to the attachment limit.
        with_installed_cpu_tools: Checks bundled conversion and browser choices.
        previous_executable: Optional compiled app that creates the original workspace.

    Returns:
        Receipt with both executable fingerprints and verified restored artifacts.

    Raises:
        RuntimeError: Backup, reopen, exact result comparison or recovery fails.
    """
    teardown = {}
    source = folder / "Fictional Δ workspace"
    budget = (64 if large_packet else 32) * 2**20
    env = private_environment(folder, source)
    original_executable = previous_executable or executable
    check_tools_before = with_installed_cpu_tools and previous_executable is None
    check_tools_after = with_installed_cpu_tools and previous_executable is not None
    original_routes = ROUTES | INSTALLED_TOOL_ROUTES if check_tools_before else ROUTES
    restored_routes = ROUTES | INSTALLED_TOOL_ROUTES if check_tools_after else ROUTES
    installed_tools = None
    with headless_workspace(original_executable, folder, env, "original", teardown,
                            original_routes) as request:
        try:
            workspace_backup.create(source, folder, budget)
        except ValueError as error:
            if "Close Smart Jobseeker" not in str(error):
                raise
        else:
            raise RuntimeError("The backup admitted an active application workspace")
        if check_tools_before:
            converted_id, converted_pdf, installed_tools = verify_installed_cpu_tools(
                request, executable.parent, folder,
            )
        packet = seed_packet(request, large_packet)
        expected_tracker = tracker_fixture(request, packet)
        original_tracker = verify_tracker_export(request, expected_tracker)
    capture = workspace_backup.create(source, folder, budget)
    backup = Path(capture["backup"])
    fingerprint = capture["manifest_sha256"]
    offline_source = folder / "original-offline"
    source.rename(offline_source)
    copy = workspace_backup.verify_or_restore(backup, budget, fingerprint, folder)
    recovered = Path(copy["workspace"])
    encrypted = (recovered / "jobs.encrypted.sqlite3").is_file()
    if os.name == "nt" and not (encrypted and (recovered / "workspace-key.dpapi").is_file()):
        raise RuntimeError("The Windows fixture needs the encrypted build and DPAPI key")
    with headless_workspace(executable, folder, private_environment(folder, recovered),
                            "relocated", teardown, restored_routes) as request:
        restored_pdfs, packet_files = verify_restored_packet(request, source, recovered, packet)
        restored_tracker = verify_tracker_export(request, expected_tracker)
        require(restored_tracker == original_tracker, "The restored tracker bytes differ from the original")
        if check_tools_before:
            reopened = request("/api/documents/download", {"id": converted_id},
                               raw=True, max_bytes=PDF_BYTES)
            require(reopened == converted_pdf, "The converted PDF changed after workspace restore")
            installed_tools["document"]["unchanged_after_restore"] = True
        if check_tools_after:
            _, _, installed_tools = verify_installed_cpu_tools(request, executable.parent, folder)
    key_recovery = None
    if encrypted:
        key_recovery = exercise_encrypted_key_recovery(
            executable, folder, recovered, packet, teardown,
        )
    final = workspace_backup.verify_or_restore(backup, budget, fingerprint)
    require(final["manifest_sha256"] == fingerprint, "The verified backup fingerprint changed")
    schemas = None
    if previous_executable and not encrypted:
        schemas = {"original": plaintext_schema(offline_source), "restored": plaintext_schema(recovered)}
    return {
        "binary_sha256": digest(executable), "original_binary_sha256": digest(original_executable),
        "workspace_files": capture["files"],
        "bytes": capture["bytes"], "database": "SQLCipher and DPAPI" if encrypted else "SQLite",
        "plaintext_schema": schemas,
        "restored_pdfs": restored_pdfs, "attempt_status": packet.history["status"],
        "pdf_bytes": sum(map(len, packet.pdfs)), "draft_bytes": len(packet.draft),
        "verified_packet_files": packet_files, "manifest_sha256": fingerprint,
        "profile_reopened": True,
        "tracker_export": {"jobs": len(expected_tracker), "archived": 1,
                           "decoded_sha256": hashlib.sha256(restored_tracker).hexdigest(),
                           "unchanged_after_restore": True},
        "installed_cpu_tools": installed_tools,
        "encrypted_key_recovery": key_recovery, "teardown": teardown,
    }


def main():
    """Run qualification and contain the entire worker tree on Windows."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--previous-executable", type=Path,
                        help="Create the original workspace with an earlier compiled app")
    parser.add_argument("--large-packet", action="store_true", help="Use five PDFs near the total attachment limit")
    parser.add_argument("--with-installed-cpu-tools", action="store_true",
                        help="Also exercise the installed Windows browser and LibreOffice")
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.with_installed_cpu_tools and os.name != "nt":
        parser.error("The installed CPU tools qualification requires Windows")
    executable = args.executable.resolve(strict=True)
    previous = args.previous_executable.resolve(strict=True) if args.previous_executable else None
    target = (REPO / "target").resolve(strict=True)
    if args.worker:
        folder = args.worker.resolve(strict=True)
        if (folder.parent != target or not folder.name.startswith("workspace-recovery-")
                or os.environ.get("SJS_RECOVERY_QUALIFICATION") != "1"):
            parser.error("Use the qualification's process supervisor")
        receipt = exercise(executable, folder, large_packet=args.large_packet,
                           with_installed_cpu_tools=args.with_installed_cpu_tools,
                           previous_executable=previous)
        print(json.dumps(receipt))
        return
    with tempfile.TemporaryDirectory(prefix="workspace-recovery-", dir=target) as scratch:
        folder = Path(scratch)
        if os.name == "nt":
            log = folder / "worker.private.log"
            command = [sys.executable, "-B", __file__, "--executable", str(executable),
                       "--worker", str(folder)]
            if args.large_packet:
                command.append("--large-packet")
            if args.with_installed_cpu_tools:
                command.append("--with-installed-cpu-tools")
            if previous:
                command.extend(("--previous-executable", str(previous)))
            result = run(command, {**os.environ, "SJS_RECOVERY_QUALIFICATION": "1"},
                         log, 120, 1024**3)
            if result["exit_code"] != 0:
                raise RuntimeError(log.read_text(encoding="utf-8", errors="replace")[-3500:])
            print(log.read_text(encoding="utf-8").strip())
        else:
            print(json.dumps(exercise(executable, folder, args.large_packet, previous_executable=previous)))


if __name__ == "__main__":
    main()
