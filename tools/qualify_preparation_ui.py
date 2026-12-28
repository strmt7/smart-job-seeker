"""Exercise a fictional saved preparation through the compiled Windows app."""
import argparse
from contextlib import contextmanager
from dataclasses import asdict, dataclass
import hashlib
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import sys
import tempfile
from urllib.parse import urlsplit

from form_corpus import (MAX_CANDIDATE_BYTES, SHA, archived_transition_binds, bind_case, case_passed,
                         check_final_transcriptions, evaluate_saved_preview, exact_count, image_bound,
                         model_evidence, read_corpus, validate_corpus)
from json_input import decode_json
from qualify_model_preferences import CATALOGUE, StagedInputs, stage_reviewed_model
from qualify_private_rehearsal import source_snapshot
from muse_profile import EntryController, MuseStudy, installed_directory, qualification_budget
from owned_process import physical_reserve_bytes
from verify_grouped_pixels import grouped_pixels_available
from qualify_rehearsal import (INTERRUPTION_REASONS, AdmissionRefused, QualificationInterrupted, available_physical_bytes,
                               digest, fictional_pdf, inventory, run)

REPO = Path(__file__).resolve().parent.parent
ENTRY = "https://example.org/fictional-preparation"
EMAIL = "avery.rowan@fixture.invalid"
REVIEW_ROWS = {"Applicant email address": EMAIL, "Resume": "resume.pdf"}
PROFILE = REPO / "apps/web_app/data/rehearsal-profile.json"
ORIGINAL_CANDIDATE_NAME = "frozen-original-candidate.private.json"
PARTITIONS = ("development", "held_out")
RECEIPT_NAME = "qualification.private.json"
STRATA_RECEIPT_VERSION = 8
STUDY_RECEIPT_VERSION = 9
PANEL_RUN_NAME = "panel-run.private.json"
PANEL_RECEIPT_BYTES = 32 * 1024**2
PACKAGE_MANIFEST = "package-manifest.json"
STRATA_PATHS = ("SJS_STRATA_INSTALL",)
PREPARATION_MANIFEST = 'preparation-manifest.json'
PREPARATION_MANIFEST_BYTES = 512 * 1024
PREPARATION_MAX_FILES = 2_000
PREPARATION_MAX_BYTES = 384 * 1024**2


def private_file(path, root=None):
    """Resolve an existing ordinary private qualification file under its optional owned root.

    Args:
        path: Selected existing file path.
        root: Optional expected private root.

    Returns:
        Resolved file Path.

    Raises:
        ValueError: File identity or scope is invalid.
    """
    if path.is_symlink() or path.is_junction():
        raise ValueError("Use ordinary qualification files")
    resolved = path.resolve(strict=True)
    if not resolved.is_relative_to(root if root is not None else REPO / "target") or not resolved.is_file():
        raise ValueError("Qualification inputs must be files under the private root")
    return resolved


def private_object(path: Path, root: Path, limit: int = PANEL_RECEIPT_BYTES) -> tuple[Path, dict, str]:
    """Return a bounded private JSON object's path, decoded data and digest."""
    path = private_file(path, root)
    with path.open("rb") as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError("Qualification metadata exceeds its size budget")
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError("Qualification metadata must be an object")
    return path, value, hashlib.sha256(raw).hexdigest()


def stage_candidate_pdfs(root, documents, directory):
    """Stage only the exact bytes in the frozen candidate snapshot."""
    if not documents:
        if directory is not None:
            raise ValueError("The frozen candidate does not select any PDFs")
        return []
    if directory is None:
        raise ValueError("Frozen PDF selections require --candidate-documents")
    source = directory.resolve(strict=True)
    if (not source.is_relative_to(REPO / "target") or not source.is_dir()
            or directory.is_symlink() or directory.is_junction()):
        raise ValueError("Frozen candidate PDFs must be in an ordinary directory under target")
    if len(documents) > 16:
        raise ValueError("The frozen candidate selects more than 16 PDFs")

    staged = root / "frozen-pdfs"
    staged.mkdir()
    result = []
    names = set()
    total = 0
    for index, document in enumerate(documents):
        if (not isinstance(document, dict)
                or not {"selection", "filename", "sha256", "size"} <= document.keys()
                or not isinstance(document["selection"], dict)):
            raise ValueError("Invalid frozen candidate PDF selection")
        if document.get("id") != f"document-{index}":
            raise ValueError("Frozen candidate PDF slot differs from the application document order")
        name, size = document["filename"], document["size"]
        selection = document["selection"]
        if (name not in ("resume.pdf", "cover-letter.pdf", f"supporting-{index}.pdf")
                or name in names or type(size) is not int or not 0 < size <= 10 * 2**20):
            raise ValueError("Invalid frozen candidate PDF identity or size")
        if "visual_review" in document or selection.get("visual_attempt") is not None:
            raise ValueError("Frozen PDF inputs need a new check to link a visual review to the seeded job")
        names.add(name)
        total += size
        if total > 64 * 2**20:
            raise ValueError("Frozen candidate PDFs exceed the total size limit")
        path = private_file(source / name)
        if path != source / name:
            raise ValueError("Redirected frozen candidate PDF")
        with path.open("rb") as file:
            data = file.read(size + 1)
        if (len(data) != size or not data.startswith(b"%PDF-")
                or hashlib.sha256(data).hexdigest() != document["sha256"]):
            raise ValueError("Frozen candidate PDF bytes differ from the selected document")
        with (staged / name).open("xb") as file:
            file.write(data)
        result.append({key: document[key] for key in ("selection", "filename", "sha256", "size")})
    return result


def stage_frozen_case(root, args):
    """Stage and bind the selected independently frozen form case for compiled qualification.

    Args:
        root: Private qualification root.
        args: Parsed selected-case inputs.

    Returns:
        Case binding, corpus and original candidate evidence.
    """
    frozen = private_file(args.fixture)
    if frozen.stat().st_size > 128 * 1024:
        raise ValueError("Frozen case fixture exceeds its size limit")
    fixture = json.loads(frozen.read_bytes())
    source = fixture["source"]
    relocated = getattr(args, "source_directory", None)
    if relocated is None:
        captured = Path(source["directory"]).resolve(strict=True) / "source-page"
    else:
        captured = (relocated / "source-page").absolute()
        if (not captured.is_relative_to(REPO / "target") or not captured.is_dir()
                or captured.resolve(strict=True) != captured):
            raise ValueError("Relocated frozen source must be an ordinary directory under target")
    manifest = private_file(captured / "archive/replay.json")
    if relocated is not None and manifest != captured / "archive/replay.json":
        raise ValueError("Redirected relocated frozen archive")
    corpus = private_file(args.corpus)
    candidate = private_file(args.candidate_snapshot)
    binding = bind_case(corpus, args.case_id, manifest, PROFILE, candidate_snapshot=candidate)
    case = binding["case"]
    entry_url = json.loads(manifest.read_bytes())["entry_url"]
    url = urlsplit(entry_url)
    with candidate.open("rb") as stream:
        candidate_bytes = stream.read(MAX_CANDIDATE_BYTES + 1)
    if (len(candidate_bytes) > MAX_CANDIDATE_BYTES
            or hashlib.sha256(candidate_bytes).hexdigest() != case["candidate_snapshot_sha256"]):
        raise ValueError("Frozen candidate snapshot changed during staging")
    original = json.loads(candidate_bytes)
    contacts = original["contacts"]
    history = fixture.get("checked_history")
    documents = original.get("documents", [])
    with_history = "history" in original
    expected_schema = 3 if with_history else 2 if documents else 5
    if (case["source_kind"] != "fictional"
            or source.get("rehearse") is not True or source.get("public_research")
            or url.scheme != "https" or not (url.hostname or "").endswith(".invalid")
            or case["input_manifest_sha256"] != fixture["manifest_sha256"]
            or fixture.get("include_fictional_contacts")
            or not isinstance(contacts, dict) or not isinstance(documents, list)
            or original["schema"] != expected_schema
            or (with_history and (not isinstance(history, dict) or not isinstance(original["history"], str)))
            or (not with_history and history is not None)
            or not (contacts or with_history or documents) or "facts" in original):
        raise ValueError("Select a frozen fictional case with saved contacts, checked history or selected PDFs")
    if expected_schema == 5:
        profile_bytes = json.dumps(contacts, sort_keys=True, separators=(",", ":"),
                                   ensure_ascii=False).encode()
        profile_sha = hashlib.sha256(profile_bytes).hexdigest()
        if (original.get("source_profile_sha256") != profile_sha
                or case["profile_sha256"] != profile_sha):
            raise ValueError("The frozen contact-only profile differs from the profile the app seeds")

    pdfs = stage_candidate_pdfs(root, documents, getattr(args, "candidate_documents", None))
    inventory_path = private_file(captured / "inventory.json")
    if inventory_path.stat().st_size > 128 * 1024:
        raise ValueError("Saved inventory exceeds its size limit")
    inventory = json.loads(inventory_path.read_bytes())
    entry = fixture["config"]["entry"]
    files = inventory["files"]
    if (inventory["schema"] != 1 or inventory["task_id"] != source["attempt_id"]
            or inventory.get("entry", entry) != entry or len(files) > 516
            or entry not in files or files.get("replay.json") != case["input_manifest_sha256"]):
        raise ValueError("Frozen archive inventory differs from the selected case")
    total = 0
    for name, expected in files.items():
        if (Path(name).is_absolute() or ":" in name or "\\" in name
                or any(part in ("", ".", "..") for part in name.split("/"))):
            raise ValueError("Invalid frozen archive filename")
        original_file = manifest.parent / name
        if private_file(original_file) != original_file:
            raise ValueError("Redirected frozen archive file")
        total += original_file.stat().st_size
        if total > 64 * 2**20:
            raise ValueError("Frozen archive exceeds its size limit")
        copied = root / "frozen-archive" / name
        copied.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(original_file, copied)
        if digest(copied) != expected:
            raise ValueError("Frozen archive file differs from its recorded bytes")
    # Validate the exact copied inventory with the browser worker's parser
    # before starting the compiled app or allocating a model.
    replay = runpy.run_path(str(REPO / "crates/waypoint_browser/src/rehearsal_replay.py"))
    replay["Archive"](root / "frozen-archive", "replay.json", files, entry)
    draft = {"url": entry_url, "entry": entry, "files": files,
             "history": history, "contacts": contacts or None, "documents": pdfs}
    (root / "frozen-source.private.json").write_text(json.dumps(draft), encoding="utf-8")
    with (root / ORIGINAL_CANDIDATE_NAME).open("xb") as stream:
        stream.write(candidate_bytes)
    return binding, corpus, original


def verify_seeded_candidate(original, seeded, job_id):
    """Verify the compiled workspace seed against the exact frozen candidate inputs.

    Args:
        original: Independently frozen candidate data.
        seeded: Observed saved candidate snapshot.
        job_id: Expected saved fictional job.

    Returns:
        None when the observed seed exactly matches.
    """
    expected = dict(original, job_id=job_id)
    # Snapshot omits an empty documents vector when the application serializes it.
    if expected.get("documents") == [] and isinstance(seeded, dict) and "documents" not in seeded:
        del expected["documents"]
    if json.dumps(seeded, sort_keys=True, allow_nan=False) != json.dumps(expected, sort_keys=True, allow_nan=False):
        raise ValueError("The seeded candidate differs from the frozen snapshot")


def bind_seeded_case(root, frozen, corpus, original):
    """Bind the compiled seeded candidate and archive to the matching frozen case truth.

    Args:
        root: Private qualification root.
        frozen: Frozen case selection.
        corpus: Independent corpus metadata.
        original: Original frozen candidate data.

    Returns:
        Rebound case identity and staged input references.
    """
    fixture = json.loads((root / "fixture.private.json").read_bytes())
    candidate = root / "frozen-candidate/screenshots/rehearsal-candidate.json"
    candidate_bytes = candidate.read_bytes()
    seeded = json.loads(candidate_bytes)
    seeded_sha = hashlib.sha256(candidate_bytes).hexdigest()
    verify_seeded_candidate(original, seeded, fixture["job_id"])
    if seeded_sha != fixture["candidate_snapshot_sha256"]:
        raise ValueError("The seeded candidate differs from the frozen snapshot")
    if fixture.get("candidate_profile_sha256") != frozen["case"]["profile_sha256"]:
        raise ValueError("The seeded contact profile differs from the frozen truth")
    truth_bytes = corpus.read_bytes()
    if hashlib.sha256(truth_bytes).hexdigest() != frozen["corpus_sha256"]:
        raise ValueError("Original case truth changed during seeding")
    truth = json.loads(truth_bytes)
    case_id = frozen["case"]["id"]
    case = next((case for case in truth["cases"] if case["id"] == case_id), None)
    if case is None:
        raise ValueError("The original frozen case is missing from the grading copy")
    case["candidate_snapshot_sha256"] = seeded_sha
    rebound = root / "frozen-truth.private.json"
    rebound.write_text(json.dumps(truth), encoding="utf-8")
    archive = archive_record(root, fixture["copy_id"]) / "source-page/archive/replay.json"
    return bind_case(rebound, case_id, archive, PROFILE, candidate_snapshot=candidate), fixture["copy_id"]


def archive_record(root, attempt):
    """Read the exact retained application archive record for the observed attempt.

    Args:
        root: Private qualification root.
        attempt: Observed attempt identity.

    Returns:
        Matching saved record data.
    """
    if len(attempt) != 32 or any(char not in "0123456789abcdef" for char in attempt):
        raise ValueError("Invalid attempt identity")
    [record] = (root / "workspace/application-records").glob(f"*-{attempt}")
    return record


def preparation_file_matches(path, size, expected):
    """Check the exact bounded retained preparation file size and content digest.

    Args:
        path: Existing retained file.
        size: Expected file bytes.
        expected: Expected SHA-256.

    Returns:
        True only for matching retained content.
    """
    remaining = size
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        while remaining:
            block = stream.read(min(remaining, 1024**2))
            if not block:
                return False
            digest.update(block)
            remaining -= len(block)
        return not stream.read(1) and digest.hexdigest() == expected


def verify_compiled_preparation(record, terminal, snapshot, source_attempt):
    """Recheck the retained files before crediting a compiled final review."""
    preview = terminal['result']['preview']
    reference = preview.get('preparation_archive')
    if not isinstance(reference, dict) or reference.get('status') != 'saved':
        raise ValueError('Saved preparation has no verified file inventory')
    size, expected = reference.get('bytes'), reference.get('sha256')
    if (reference.get('name') != PREPARATION_MANIFEST or type(size) is not int
            or not 1 <= size <= PREPARATION_MANIFEST_BYTES
            or not isinstance(expected, str) or not SHA.fullmatch(expected)):
        raise ValueError('Saved preparation has an invalid inventory reference')
    inventory = record / PREPARATION_MANIFEST
    if private_file(inventory, record) != inventory:
        raise ValueError('Saved preparation inventory path changed')
    with inventory.open('rb') as stream:
        raw = stream.read(size + 1)
    if len(raw) != size or hashlib.sha256(raw).hexdigest() != expected:
        raise ValueError('Saved preparation inventory differs from its receipt')
    try:
        manifest = decode_json(raw)
    except (ValueError, RecursionError) as error:
        raise ValueError('Saved preparation inventory could not be decoded') from error
    identity = ('job_id', 'attempt_id', 'request_sha256', 'source_page', 'candidate_snapshot_sha256')
    source = terminal.get('source_page')
    request = terminal.get('request_sha256')
    if (not isinstance(manifest, dict) or not exact_count(manifest.get('schema'), 1)
            or manifest.get('scope') != 'saved_form_preparation'
            or manifest.get('run_status') != terminal['status'] or manifest.get('final_review_recorded') is not True
            or not isinstance(source, dict) or source.get('attempt_id') != source_attempt
            or not isinstance(request, str) or not SHA.fullmatch(request)
            or any(name not in terminal or manifest.get(name) != terminal[name] for name in identity)):
        raise ValueError('Saved preparation inventory belongs to a different run')
    files = manifest.get('files')
    if (not isinstance(files, dict) or len(files) > PREPARATION_MAX_FILES
            or not exact_count(reference.get('files'), len(files))
            or not {'original-job.json', 'original-job.txt'} <= files.keys()):
        raise ValueError('Saved preparation inventory has an incomplete file list')

    required = {'screenshots/rehearsal-candidate.json': terminal['candidate_snapshot_sha256']}
    required.update({f'screenshots/{view["image"]}': view['sha256'] for view in preview['views']})
    documents = snapshot.get('documents', [])
    if not isinstance(documents, list) or len(documents) > 16:
        raise ValueError('Saved preparation has an invalid document selection')
    for index, document in enumerate(documents):
        if not isinstance(document, dict):
            raise ValueError('Saved preparation has an invalid document selection')
        name, digest = document.get('filename'), document.get('sha256')
        if (name not in ('resume.pdf', 'cover-letter.pdf', f'supporting-{index}.pdf')
                or not isinstance(digest, str) or not SHA.fullmatch(digest)):
            raise ValueError('Saved preparation has an invalid document selection')
        required[f'materials/rehearsal-documents/{name}'] = digest
    if not required.keys() <= files.keys():
        raise ValueError('Saved preparation inventory omits a required artifact')

    total = 0
    for name, item in files.items():
        if ('\\' in name or ':' in name or any(part in ('', '.', '..') for part in name.split('/'))
                or not isinstance(item, dict)):
            raise ValueError('Saved preparation inventory contains an invalid file')
        size, expected = item.get('bytes'), item.get('sha256')
        if (type(size) is not int or size < 0 or not isinstance(expected, str) or not SHA.fullmatch(expected)
                or expected != required.get(name, expected)):
            raise ValueError('Saved preparation inventory contains an invalid file reference')
        total += size
        if total > PREPARATION_MAX_BYTES:
            raise ValueError('Saved preparation inventory exceeds its read budget')
        path = record / name
        if private_file(path, record) != path or not preparation_file_matches(path, size, expected):
            raise ValueError('A retained preparation file differs from its inventory')


def preparation_archive_issue(record, terminal, snapshot, source_attempt):
    """Keep the observed screen grade when retained files cannot be verified."""
    try:
        verify_compiled_preparation(record, terminal, snapshot, source_attempt)
    except ValueError as error:
        return str(error)
    except OSError:
        return 'Saved preparation files are missing or unreadable'
    return None


def reviewed_model_matches(observed, *, minimum_completions=1):
    """Check that an actual retained native outcome matches the reviewed qualification runtime.

    Args:
        observed: Retained model and lifecycle evidence.
        minimum_completions: Required minimum verified completions.

    Returns:
        True only when the expected reviewed native evidence matches.
    """
    catalogue = json.loads(CATALOGUE.read_bytes())
    return (observed.get("model_engine") == "llama.cpp"
            and observed.get("model_load_mode") == "none"
            and observed["model_digest"] == catalogue["weights"]["sha256"]
            and observed["projector_digest"] == catalogue["projector"]["sha256"]
            and observed["context_length"] == 65_536 and observed["reasoning_effort"] == "xhigh"
            and observed["verified_completions"] >= minimum_completions)


def grade_frozen_case(root, binding, terminal, *, strata=False, study=None):
    """Independently grade the selected frozen form case and its retained terminal observation.

    Args:
        root: Private qualification evidence root.
        binding: Exact frozen case binding.
        terminal: Observed terminal result.
        strata: Require a compiled Strata observation.
        study: Separately verified independent intake. Absent for development.

    Returns:
        Independent grade, checks and reviewed runtime identity result.
    """
    preview = terminal["result"]["preview"]
    record = archive_record(root, terminal["attempt_id"])
    evaluation = evaluate_saved_preview(binding, preview, evidence_root=record / "screenshots", compiled_strata=strata,
                                        held_out_profile=study.profile_sha256 if study else None)
    case = binding["case"]
    empty_manual_stop = (evaluation["workflow_completion"] == "verified_declared_manual_review"
                         and not case["expected_fields"]
                         and case["workflow"]["terminal"]["reason"] == "no_editable_fields"
                         and not case["workflow"]["terminal"]["barriers"])
    minimum = 0 if empty_manual_stop else 1
    if strata:
        # evaluate_saved_preview independently binds the private session,
        # asset hashes, profile, image generations and candidate snapshot.
        unused = empty_manual_stop and evaluation.get("model_unused") is True
        if (case["partition"] != ("held_out" if study else "development") or case.get("source_kind") != "fictional"
                or (not unused and evaluation.get("model_engine") != "Strata")
                or evaluation.get("development_only") is not (study is None)):
            raise ValueError("Strata requires a verified fictional observation for this partition")
        reviewed = evaluation["verified_completions"] >= minimum
    else:
        reviewed = reviewed_model_matches(evaluation, minimum_completions=minimum)
    return {"passed": case_passed(evaluation) and reviewed,
            "case": evaluation, "memory": preview["model_admission"].get("memory")}


def qualify_frozen_case(root, binding, terminal, snapshot, source_attempt, *, strata=False, study=None):
    """Collect the selected frozen form case grade from the bound retained observations.

    Args:
        root: Private qualification root.
        binding: Exact frozen case binding.
        terminal: Observed terminal result.
        snapshot: Matching seeded candidate snapshot.
        source_attempt: Matching source archive attempt.
        strata: Grade a fictional Strata case.
        study: Independently verified evaluation inputs when applicable.

    Returns:
        Evaluation and explicit issue if incomplete.
    """
    root = root.resolve(strict=True)
    evaluation = grade_frozen_case(root, binding, terminal, strata=strata, study=study)
    issue = None
    if evaluation["case"]["workflow_completion"] == "verified_declared_final_review":
        issue = preparation_archive_issue(archive_record(root, terminal["attempt_id"]),
                                          terminal, snapshot, source_attempt)
    return evaluation, issue


def grade_model_unavailable(root, terminal):
    """Check the expected manual-review behavior when the selected model is unavailable.

    Args:
        root: Private qualification root.
        terminal: Observed terminal status.

    Returns:
        Independent unavailable-model check results and pass flag.
    """
    preview = terminal["result"]["preview"]
    rehearsal, views = preview["rehearsal"], preview["views"]
    capture = archive_record(root, terminal["attempt_id"]) / "screenshots"
    replay = preview["replay"]
    checks = {
        "model_unavailable": preview["model_admission"]["mode"] == "unavailable",
        "awaiting_review": rehearsal["halted"] is True and rehearsal["fields"] == []
            and rehearsal["visual_gate"]["available"] is False,
        "retained_view": bool(views) and all(image_bound(view, capture) and not view.get("final_review")
                                               for view in views),
        "replay_isolated": replay["external_delivery"] == "not_performed_by_replay"
            and replay["network_isolation"]["loopback_exempt"] is False
            and all(replay[name] == 0 for name in
                    ("cached_non_read_replies", "unmanaged_child_sessions", "unreplayed_transports")),
    }
    return {"passed": all(checks.values()), "scope": "unavailable-model manual review",
            "checks": checks, "recorded_views": len(views)}


def copy_runtime(package, inventory, prefix, destination, owner=None):
    """Copy the selected verified runtime inventory to the new private qualification destination.

    Args:
        package: Selected verified package input.
        inventory: Recorded file inventory.
        prefix: Expected runtime member prefix.
        destination: New private runtime directory.
        owner: Optional tracker for disposable copies created by this run.

    Returns:
        None; copies the admitted verified runtime members.
    """
    if not inventory or len(inventory) > 4000:
        raise ValueError(f"Invalid bundled inventory for {prefix}")
    if package.is_symlink() or package.is_junction() or not package.is_dir():
        raise ValueError("Select an ordinary extracted package directory")
    # Windows can supply an 8.3 spelling for the user's temporary directory.
    # Resolve the selected root before checking each inventory member against it.
    package = package.resolve(strict=True)
    total = 0
    for relative, sha in inventory.items():
        path = Path(relative)
        if path.is_absolute() or any(part in ("", ".", "..") for part in relative.split("/")) \
                or "\\" in relative or ":" in relative or not relative.startswith(prefix + "/"):
            raise ValueError(f"Unexpected bundled path for {prefix}")
        original = package / path
        if original.resolve() != original or not original.is_file():
            raise ValueError(f"Bundled file changed in {prefix}")
        size = original.stat().st_size
        total += size
        if total > 600 * 2**20:
            raise ValueError(f"Bundled bytes exceed the limit for {prefix}")
        target = destination / relative[len(prefix) + 1:]
        target.parent.mkdir(parents=True, exist_ok=True)
        with original.open("rb") as source:
            staged = target.open("xb")
            try:
                with staged:
                    remaining = size
                    while remaining:
                        chunk = source.read(min(remaining, 1024**2))
                        if not chunk:
                            raise ValueError(f"Bundled file changed during staging in {prefix}")
                        staged.write(chunk)
                        remaining -= len(chunk)
                    if source.read(1):
                        raise ValueError(f"Bundled file grew during staging in {prefix}")
            finally:
                # Only a successful exclusive create confers ownership. Even
                # an interrupted write can leave a substantial partial DLL.
                if owner is not None:
                    owner.track(target)
        if digest(target) != sha:
            raise ValueError(f"Staged file differs from its bundled inventory for {prefix}")


def install_tool(control, package, tool, prefix, files, instance, owner=None):
    """Stage one verified local runtime tool for the owned qualification instance.

    Args:
        control: Owned runtime control directory.
        package: Verified package input.
        tool: Tool identity.
        prefix: Expected component member prefix.
        files: Verified file inventory.
        instance: Owned qualification instance.
        owner: Optional tracker for the runtime files.

    Returns:
        Private staged component destination.
    """
    tool_root = control / "runtime-tools" / instance
    destination = tool_root / "app" / prefix
    copy_runtime(package, files, prefix, destination, owner)
    (tool_root / "inventory.json").write_text(json.dumps({"tool": tool, "files": files}), encoding="utf-8")
    (control / f"tool-{tool}.json").write_text(json.dumps({"id": instance}), encoding="utf-8")
    return destination


def prepare_native_model(root, package, included, model_directory, owner=None):
    """Prepare the selected reviewed native model input for the owned qualification.

    Args:
        root: Private qualification root.
        package: Verified package input.
        included: Whether a model is already included.
        model_directory: Optional reviewed local model source.
        owner: Optional tracker for the runtime and model inputs.

    Returns:
        None; prepares only the admitted model configuration.
    """
    control = root / "appdata/smart-job-seeker-control"
    install_tool(control, package, "llama-cpp", "dependencies/llama-cpp", included["llama_cpp_files"], "2" * 32, owner)
    stage_reviewed_model(root, model_directory, owner)


def prepare_runtime(root, package, model_directory, expected_manifest_sha256=None, owner=None):
    """Stage the bundled runtime using a single verified manifest read.

    Args:
        root: Private case directory receiving the staged runtime.
        package: Extracted package providing the manifest and listed files.
        model_directory: Reviewed model cache, or None for manual-review cases.
        expected_manifest_sha256: Package manifest digest fixed by the panel.
        owner: Optional tracker for newly staged input files.

    Returns:
        Staged browser path and digest of the manifest used for staging.

    Raises:
        RuntimeError: The manifest changed after being bound to the panel.
        ValueError: The package metadata or one of its listed files is invalid.
    """
    manifest = (package / PACKAGE_MANIFEST).read_bytes()
    manifest_sha256 = hashlib.sha256(manifest).hexdigest()
    if expected_manifest_sha256 is not None and manifest_sha256 != expected_manifest_sha256:
        raise RuntimeError("Qualification package manifest changed before staging")
    included = json.loads(manifest.decode("utf-8-sig"))
    control = root / "appdata/smart-job-seeker-control"
    control.mkdir(parents=True)
    runtime_id = "1" * 32
    python_root = control / "pdf-runtimes" / runtime_id
    copy_runtime(package, included["python_files"], "dependencies/python", python_root, owner)
    (control / "pdf-runtime.json").write_text(
        json.dumps({"id": runtime_id, "kind": "portable"}), encoding="utf-8"
    )
    browser = install_tool(control, package, "browser", "dependencies/chromium", included["chromium_files"], runtime_id, owner)
    if model_directory:
        prepare_native_model(root, package, included, model_directory, owner)
    return browser / "chrome-headless-shell.exe", manifest_sha256


def grade_journey(root):
    """Independently grade the retained fictional compiled application journey evidence.

    Args:
        root: Owned qualification evidence root.

    Returns:
        Journey checks, entered-field count and pass result.
    """
    fixture = json.loads((root / "fixture.private.json").read_bytes())
    terminal = json.loads((root / "terminal.private.json").read_bytes())
    record = archive_record(root, terminal["attempt_id"])
    screenshots = record / "screenshots"
    preview = terminal["result"]["preview"]
    rehearsal, views = preview["rehearsal"], preview["views"]
    checks = {}
    admission = preview.get("model_admission", {})
    try:
        observed = model_evidence(admission)
    except ValueError:
        observed = {}
    checks["owned_qwen"] = reviewed_model_matches(observed)
    inputs = preview.get("verified_candidate_inputs", {})
    documents = inputs.get("documents", [])
    checks["candidate_binding"] = (inputs.get("contacts_selected") is True and len(documents) == 1
        and inputs.get("snapshot_sha256") == terminal["candidate_snapshot_sha256"]
        and documents[0].get("sha256") == fixture["pdf_sha256"]
        and documents[0].get("selection", {}).get("visual_attempt") == fixture["check_id"]
        and isinstance(documents[0].get("visual_review"), dict))

    expected_views = [hashlib.sha256((ENTRY + suffix).encode()).hexdigest()
                      for suffix in ("", "-attachments", "-review")]
    checks["archived_views"] = ([view.get("document_url_sha256") for view in views] == expected_views
                                and all(image_bound(view, screenshots) for view in views))
    steps = rehearsal["sections"]
    checks["recorded_navigation"] = len(steps) == 2 and len(views) == 3 and all(
        archived_transition_binds(step.get("document_transition"), source, target)
        for step, source, target in zip(steps, views, views[1:])
    )
    fields = rehearsal["fields"]
    entries = [field for field in fields if field["status"] != "before_entry_review_required"]
    by_label = {field.get("label"): field for field in entries}
    checks["verified_email_and_pdf"] = (
        len(entries) == 2 and by_label.keys() == REVIEW_ROWS.keys()
        and all(field.get("native_verified") is True and field["status"] == "visually_matched"
                and image_bound(field, screenshots) for field in entries)
        and by_label["Applicant email address"].get("native_value") == EMAIL
        and by_label["Resume"].get("attachment", {}).get("sha256") == fixture["pdf_sha256"]
    )
    final = [view for view in views if view.get("final_review") is True]
    summary = final[0].get("final_summary", {}) if len(final) == 1 else {}
    rows = summary.get("native_rows", [])
    comparisons = summary.get("comparisons", [])
    try:
        check_final_transcriptions(summary, screenshots)
        row_values = {row["answer"]["key"]["label"]: row["answer"]["value"] for row in rows}
        checks["final_transcriptions"] = True
    except ValueError:
        checks["final_transcriptions"] = False
    checks["verified_final_review"] = (checks["final_transcriptions"]
        and summary.get("status") == "answers_verified"
        and summary.get("native_revalidated") is True and summary.get("native_incomplete") is False
        and isinstance(comparisons, list)
        and len(rows) == len(comparisons) == len(REVIEW_ROWS) and row_values == REVIEW_ROWS
        and all(isinstance(row, dict) and row.get("status") == "matched" for row in comparisons)
        and all(sum(check.get("key") == row["answer"]["key"] for check in comparisons) == 1
                for row in rows)
        and any(row.get("key", {}).get("label") == "Resume"
                and row.get("attachment", {}).get("status") == "retained"
                and row["attachment"].get("sha256") == fixture["pdf_sha256"] for row in comparisons))
    replay = preview["replay"]
    checks["replay_isolation"] = (preview["truncated"] is False and preview["uninspected_frames"] == 0
        and replay["external_delivery"] == "not_performed_by_replay"
        and replay["network_isolation"].get("loopback_exempt") is False
        and replay["isolation_recheck"].get("manifest_sha256") == fixture["manifest_sha256"]
        and all(replay[name] == 0 for name in
                ("blocked", "cached_non_read_replies", "unmanaged_child_sessions", "unreplayed_transports")))
    return {"passed": all(checks.values()), "checks": checks, "fields_entered": len(entries),
            "final_reviews": len(final), "recorded_views": len(views), "model": observed,
            "memory": admission.get("memory")}


def preflight_case(args):
    """Validate selected frozen case inputs without starting native inference.

    Args:
        args: Parsed selected-case inputs.

    Returns:
        Frozen input verification receipt and partition identity.
    """
    with tempfile.TemporaryDirectory(prefix="preparation-inputs-", dir=REPO / "target") as folder:
        binding, _, _ = stage_frozen_case(Path(folder), args)
    case = binding["case"]
    return {"status": "frozen_inputs_verified", "case": case["id"], "partition": case["partition"],
            "corpus_sha256": binding["corpus_sha256"], "archive_sha256": case["input_manifest_sha256"],
            "candidate_sha256": case["candidate_snapshot_sha256"]}


def frozen_panel_inputs(root, corpus_path):
    """Resolve the private restored fixture tree and validate its corpus."""
    root = root.absolute()
    if not root.is_relative_to(REPO / "target") or root.resolve(strict=True) != root or not root.is_dir():
        raise ValueError("Choose an ordinary evaluation directory under target")
    corpus_path = private_file(corpus_path)
    corpus, expected_digest = read_corpus(corpus_path)
    cases, _ = validate_corpus(corpus)
    return root, corpus_path, cases, expected_digest


def panel_case_arguments(root, corpus, case_id):
    """Locate the original fixture, archive, candidate and optional PDFs."""
    folder = root / case_id
    documents = folder / "pdfs"
    return dict(corpus=corpus, case_id=case_id, fixture=folder / "fixture.private.json",
                candidate_snapshot=folder / "candidate.private.json", source_directory=folder,
                candidate_documents=documents if documents.is_dir() else None)


def preflight_panel(root, corpus_path):
    """Verify every archived case without starting the app or the model."""
    return verify_panel_inputs(*frozen_panel_inputs(root, corpus_path))


def verify_panel_inputs(root, corpus_path, cases, expected_digest):
    """Stage cases in sorted order and hash their individual bindings."""
    bindings = []
    counts = {}
    for case_id in sorted(cases):
        args = argparse.Namespace(**panel_case_arguments(root, corpus_path, case_id))
        try:
            binding = preflight_case(args)
        except (OSError, ValueError, KeyError) as error:
            raise ValueError(f"Frozen case {case_id} failed verification: {error}") from error
        if binding["corpus_sha256"] != expected_digest:
            raise ValueError("The frozen corpus changed during verification")
        bindings.append(binding)
        partition = binding["partition"]
        counts[partition] = counts.get(partition, 0) + 1
    if read_corpus(corpus_path)[1] != expected_digest:
        raise ValueError("The frozen corpus changed during verification")
    canonical = json.dumps(bindings, sort_keys=True, separators=(",", ":")).encode()
    return {"status": "frozen_panel_inputs_verified", "corpus_sha256": expected_digest,
            "partitions": counts, "verified_cases": len(bindings), "bindings_sha256": hashlib.sha256(canonical).hexdigest()}


def panel_case_folder(output, case_id):
    """Return the case directory shared by the runner and receipt collector."""
    return output / f"case-{case_id}-run"


def publish_case_receipt(root, receipt):
    """Write the case receipt in its private directory and publish it when complete."""
    destination = root / RECEIPT_NAME
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(destination)
    pending = root / "qualification.pending"
    with pending.open("x", encoding="utf-8") as file:
        json.dump(receipt, file, indent=2)
        file.flush()
        os.fsync(file.fileno())
    pending.replace(destination)


def compiled_binding(case, corpus_digest):
    """Select the frozen fields needed to identify an original or seeded case."""
    return dict(corpus_sha256=corpus_digest, **{name: case[name] for name in (
        "id", "partition", "used_for_tuning", "input_manifest_sha256",
        "profile_sha256", "candidate_snapshot_sha256",
    )})


def selected_panel_cases(cases, partition, after_case, max_cases):
    """Select an ordered segment within one frozen partition."""
    selected = sorted(case_id for case_id, case in cases.items() if case["partition"] == partition)
    if after_case is not None:
        if after_case not in selected:
            raise ValueError("--after-case must identify a case in the selected partition")
        selected = selected[selected.index(after_case) + 1:]
    if not selected:
        raise ValueError("No remaining cases in the selected partition")
    if max_cases is not None and (type(max_cases) is not int or not 1 <= max_cases <= 256):
        raise ValueError("--max-cases must be between 1 and 256")
    return selected[:max_cases]


@dataclass(frozen=True)
class PanelSegment:
    """Keep ordered case selection and predecessor tied to the same manifest bytes."""

    directory: Path
    sha256: str
    cases: list[str]
    after_case: str | None
    previous_receipt_sha256: str | None


def panel_segment_selection(directory, root, cases, partition, corpus_digest, *, study=None):
    """Read the private segment once and verify its ordered case selection."""
    if directory.is_symlink() or directory.is_junction():
        raise ValueError("Use an ordinary panel receipt directory")
    directory = directory.resolve(strict=True)
    if not directory.is_relative_to(root) or not directory.is_dir():
        raise ValueError("Keep panel receipts under the private root")
    _, manifest, manifest_sha = private_object(directory / PANEL_RUN_NAME, root, 64 * 1024)
    required = {"partition", "corpus_sha256", "after_case", "max_cases", "cases"}
    if study is not None:
        required.update(("study", "segment_id", "previous_receipt_sha256"))
        prior = manifest.get("previous_receipt_sha256")
        if (partition != "held_out" or manifest.get("study") != study.stamp()
                or not isinstance(manifest.get("segment_id"), str) or not SHA.fullmatch(manifest["segment_id"])
                or (manifest.get("after_case") is None) != (prior is None)
                or prior is not None and (not isinstance(prior, str) or not SHA.fullmatch(prior))):
            raise ValueError("Independent evaluation segment identity changed")
    if (manifest.keys() != required
            or manifest["partition"] != partition or manifest["corpus_sha256"] != corpus_digest):
        raise ValueError("Panel directory belongs to a different corpus or partition")
    planned = selected_panel_cases(cases, partition, manifest["after_case"], manifest["max_cases"])
    if manifest["cases"] != planned:
        raise ValueError("Panel directory case order differs from frozen selection")
    return PanelSegment(directory, manifest_sha, planned, manifest["after_case"], manifest.get("previous_receipt_sha256"))


def preparation_source_state() -> tuple[dict[str, str], dict[str, str]]:
    """Return the build inputs and qualification tools used by a preparation case."""
    sources = source_snapshot(REPO)
    qualifier = {}
    for path in (
        Path(__file__), REPO / "tools/qualify_model_preferences.py",
        REPO / "tools/strata_cancel_case.py", REPO / "tools/qualify_headless.py",
        REPO / "tools/inspection_stop_case.py",
        REPO / "apps/web_app/tests/fixtures/preparation/field-inspection.html",
        REPO / "apps/web_app/scripts/isolated-playwright.cjs",
        REPO / "apps/web_app/scripts/isolated-preparation.cjs",
        REPO / "tools/form_corpus.py", REPO / "tools/verify_grouped_pixels.py",
        REPO / "tools/muse_profile.py", REPO / "tools/muse-rehearsal.sha256",
        REPO / "tools/evaluate_muse_panel.py", REPO / "tools/compare_form_intakes.py",
        REPO / "tools/summarize_form_panel.py", REPO / "tools/muse-development-panels.sha256",
        REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"
    ):
        # A file in both manifests must have one identity within this snapshot.
        key = str(path.relative_to(REPO))
        qualifier[key] = sources[key] if key in sources else digest(path)
    return sources, qualifier


def preparation_source_digest(sources: dict[str, str]) -> str:
    """Return the digest written into qualification case receipts."""
    return hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest()


@dataclass
class PanelExecution:
    """Bind the segment to one source state, package and executable pair."""

    source_state: tuple[dict[str, str], dict[str, str]]
    binaries: tuple[str, str] | None = None
    package_manifest_sha256: str | None = None
    study: MuseStudy | None = None
    previous_receipt_sha256: str | None = None
    segment_sha256: str | None = None


def entry_controller(receipt):
    """Return the requested controller, preserving pre-experiment compiled receipts."""
    version = receipt.get("receipt_version", 1)
    if type(version) is not int or not 1 <= version <= STUDY_RECEIPT_VERSION:
        raise ValueError("Unsupported compiled receipt version")

    def flag(name, minimum):
        if version < minimum:
            if name in receipt:
                raise ValueError("Unexpected controller request on a legacy receipt")
            return False
        requested = receipt.get(name)
        if type(requested) is not bool:
            raise ValueError("Missing or invalid compiled controller request")
        return requested

    return EntryController(flag("model_entry_order_requested", 6), flag("detail_zoom_requested", 7),
                           flag("grouped_readback_requested", 8))


def verify_study_receipt(receipt, study, segment_sha256):
    """Keep independent and development evidence separate, including unscored attempts."""
    if study is None:
        if ("study" in receipt or "segment_sha256" in receipt
                or receipt.get("receipt_version") == STUDY_RECEIPT_VERSION):
            raise ValueError("Recheck independent inputs before reading an evaluation receipt")
        return
    if (receipt.get("receipt_version") != STUDY_RECEIPT_VERSION or receipt.get("study") != study.stamp()
            or not segment_sha256 or receipt.get("segment_sha256") != segment_sha256
            or entry_controller(receipt) != EntryController(False, False)):
        raise ValueError("Independent evaluation receipt, segment or settings disagree")


def verify_entry_controller(receipt, terminal, grade):
    """Check native controller selection independently of how often it could act."""
    requested = entry_controller(receipt)
    rehearsal = terminal["result"]["preview"]["rehearsal"]
    enabled = rehearsal.get("model_entry_order_enabled", False if receipt["receipt_version"] == 5 else None)
    ordered = grade["model_ordered_views"]
    if (enabled is not requested.model_entry_order or type(ordered) is not int or ordered < 0
            or (ordered and not enabled)):
        raise ValueError("Native entry ordering disagrees with compiled controller")
    default = False if receipt["receipt_version"] < 7 else None
    zoom = rehearsal.get("detail_zoom_enabled", default)
    enlarged = grade.get("enlarged_text_details", 0)
    if (zoom is not requested.detail_zoom or type(enlarged) is not int or enlarged < 0
            or (enlarged and not zoom)):
        raise ValueError("Native detail scale disagrees with compiled controller")
    grouped = rehearsal.get("grouped_readback_enabled", False if receipt["receipt_version"] < 8 else None)
    reads = grade.get("matched_text_readbacks", 0)
    if (grouped is not requested.grouped_readback or type(reads) is not int or reads < 0
            or (reads and not grouped)):
        raise ValueError("Native grouped readback disagrees with compiled controller")
    if receipt["receipt_version"] >= 7:
        plans = rehearsal.get("navigation_plans")
        if not isinstance(plans, list) or any(
                not isinstance(plan, dict) or (("observation" in plan or plan.get("status") == "proposed")
                    and ("observation" not in plan or not isinstance(plan.get("decision_image"), dict)))
                for plan in plans):
            raise ValueError("Missing compiled navigation image evidence")
        advanced = {s["view"] for s in rehearsal.get("sections", []) if s.get("status") == "advanced"}
        proposed = {p["view"] for p in plans if p.get("status") == "proposed"}
        if not advanced.issubset(proposed):
            raise ValueError("Missing visual decision for a section change")


def resume_after_receipt(path, cases, partition, corpus_digest, source_state, package_manifest_sha256, *,
                         strata=False, model_entry_order=False, detail_zoom=False, grouped_readback=False, study=None):
    """Bind the next segment to the last allocated case's finalized receipt.

    Args:
        path: Previous qualification receipt under the private target directory.
        cases: Cases from the independently frozen corpus.
        partition: Partition selected for the continuation.
        corpus_digest: Digest of the frozen corpus.
        source_state: Current build inputs and qualification tools.
        package_manifest_sha256: Digest of the selected runtime package manifest.
        strata: Continue a compiled Strata segment.
        model_entry_order: Preserve the requested controller across segments.
        detail_zoom: Preserve the requested text-detail scale across segments.
        grouped_readback: Keep the same post-entry pixel layout across segments.
        study: Recomputed intake and runtime binding for an independent continuation.

    Returns:
        The previous case ID and bound execution identity for the continuation.

    Raises:
        ValueError: The receipt, segment, build identity or teardown is unsuitable.
    """
    root = (REPO / "target").resolve(strict=True)
    if path.name != RECEIPT_NAME:
        raise ValueError("Resume requires a finalized qualification receipt")
    path, receipt, receipt_sha = private_object(path, root)
    if entry_controller(receipt) != EntryController(model_entry_order, detail_zoom, grouped_readback):
        raise ValueError("Cannot change entry ordering, scale or readback during panel continuation")
    if (receipt.get("receipt_version", 1) >= 5) != strata:
        raise ValueError("Cannot change inference engine during panel continuation")
    if strata and receipt["receipt_version"] != (STUDY_RECEIPT_VERSION if study else STRATA_RECEIPT_VERSION):
        raise ValueError("Regrade the older Strata segment separately before starting a new panel")
    original = receipt.get("original_case")
    case_id = original.get("id") if isinstance(original, dict) else None
    segment = panel_segment_selection(path.parent.parent, root, cases, partition, corpus_digest, study=study)
    directory, planned = segment.directory, segment.cases
    verify_study_receipt(receipt, study, segment.sha256)
    if (case_id not in planned or path.parent != panel_case_folder(directory, case_id)
            or json.dumps(original, sort_keys=True) != json.dumps(compiled_binding(cases[case_id], corpus_digest),
                                                                  sort_keys=True)):
        raise ValueError("Resume receipt does not match its frozen case directory")
    folders = [panel_case_folder(directory, item) for item in planned]
    allocated = [folder for folder in folders if folder.exists() or folder.is_symlink() or folder.is_junction()]
    if allocated != folders[:planned.index(case_id) + 1]:
        raise ValueError("Resume requires the receipt for the last allocated case in order")
    steps = receipt.get("steps")
    if (not isinstance(steps, list) or not steps or len(steps) > 3
            or any(not isinstance(step, dict) for step in steps)
            or [step.get("name") for step in steps] != ["seed", "build", "ui"][:len(steps)]
            or any("interruption" in step or not exact_count(step.get("exit_code"), 0)
                   for step in steps[:-1])):
        raise ValueError("Resume receipt lacks a recorded worker teardown")
    last = steps[-1]
    interruption = last.get("interruption")
    if "interruption" in last:
        reason = interruption.get("reason") if isinstance(interruption, dict) else None
        if (not isinstance(reason, str) or reason not in INTERRUPTION_REASONS
                or interruption.get("owned_tree_drained") is not True):
            raise ValueError("Resume receipt lacks a confirmed worker teardown")
    else:
        if last["name"] != "ui" or type(last.get("exit_code")) is not int:
            raise ValueError("Resume receipt lacks a recorded UI stage and worker teardown")
        if last["exit_code"] == 0 and case_id != planned[-1]:
            raise ValueError("Resume requires evidence that the earlier panel segment stopped")
    if (receipt.get("source_sha256") != preparation_source_digest(source_state[0])
            or receipt.get("sources") != source_state[1]):
        raise ValueError("Resume receipt used different build inputs or qualification tools")
    if ((study or "package_manifest_sha256" in receipt)
            and receipt.get("package_manifest_sha256") != package_manifest_sha256):
        raise ValueError("Resume receipt used a different package manifest")
    binaries = (receipt.get("app_sha256"), receipt.get("browser_sha256"))
    if any(not isinstance(value, str) or not SHA.fullmatch(value) for value in binaries):
        raise ValueError("Resume receipt lacks app or browser identity")
    return case_id, PanelExecution(source_state, binaries, package_manifest_sha256, study, receipt_sha)


@contextmanager
def panel_model(output, model_directory, case_count):
    """Keep the original source or one verified cross-volume pair for the segment.

    Individual case staging is disposable. Never use a finished case as the
    source for another. Strata reads its selected files in place.
    """
    if (model_directory is None or case_count < 2
            or model_directory.stat().st_dev == output.stat().st_dev):
        yield model_directory
        return
    owner = StagedInputs(output)
    stage_reviewed_model(output, model_directory, owner)
    try:
        revision = json.loads(CATALOGUE.read_bytes())["revision"]
        yield output / "appdata/smart-job-seeker-control/native-models" / revision
    finally:
        cleanup = owner.finish()
        with (output / "model-staging.private.json").open("x", encoding="utf-8") as file:
            json.dump(cleanup, file)
        if cleanup["retained"] and sys.exc_info()[0] is None:
            raise RuntimeError("Segment model inputs retained. Inspect model-staging.private.json.")


def run_panel(args, package, node, playwright, model_directory, *, study=None):
    """Run a bounded case selection and retain each independent attempt.

    Args:
        args: Frozen corpus, partition, optional segment bounds and resume receipt.
        package: Extracted verified Windows runtime package.
        node: Node executable for the UI stage.
        playwright: Local Playwright module.
        model_directory: Reviewed model cache for the first case.
        study: Verified offline Muse study, supplied only by the independent launcher.

    Returns:
        Whether every attempted case met its independently graded outcome.

    Raises:
        RuntimeError: A stage failed or the segment's source or executable
            identity changed.
    """
    root, corpus, cases, corpus_digest = frozen_panel_inputs(args.run_panel, args.corpus)
    strata = getattr(args, "strata", False)
    controller = EntryController.from_args(args)
    if study is not None:
        if (not strata or args.partition != "held_out" or model_directory is not None
                or args.after_case is not None or controller != EntryController(False, False)):
            raise ValueError("Independent evaluation requires default Muse settings and ordered segments")
        study.verify_inputs(cases, corpus_digest)
    package_manifest = package / PACKAGE_MANIFEST
    package_manifest_sha256 = digest(package_manifest)
    after_case = args.after_case
    execution = None
    if getattr(args, "after_receipt", None) is not None:
        after_case, execution = resume_after_receipt(args.after_receipt, cases, args.partition,
                                                      corpus_digest, preparation_source_state(),
                                                      package_manifest_sha256, strata=strata, study=study,
                                                      **asdict(controller))
    selected = selected_panel_cases(cases, args.partition, after_case, args.max_cases)
    manifest = {"partition": args.partition, "corpus_sha256": corpus_digest,
                "after_case": after_case, "max_cases": args.max_cases, "cases": selected}
    if study is None:
        verify_panel_inputs(root, corpus, cases, corpus_digest)
    else:
        # compare_intakes already staged the full panel. run_case rebinds each actual input.
        if execution is None:
            execution = PanelExecution(preparation_source_state(), package_manifest_sha256=package_manifest_sha256,
                                       study=study)
        manifest.update(study=study.stamp(), segment_id=secrets.token_hex(32),
                        previous_receipt_sha256=execution.previous_receipt_sha256)
    output = Path(tempfile.mkdtemp(prefix="preparation-panel-", dir=REPO / "target"))
    with (output / PANEL_RUN_NAME).open("x", encoding="utf-8") as file:
        json.dump(manifest, file)
    if study is not None:
        execution.segment_sha256 = digest(output / PANEL_RUN_NAME)
    print(f"Preparation panel qualification: {output}", flush=True)
    unqualified = 0
    with panel_model(output, model_directory, len(selected)) as source:
        for index, case_id in enumerate(selected, 1):
            if digest(package_manifest) != package_manifest_sha256:
                raise RuntimeError("Qualification package manifest changed between panel cases")
            source_state = preparation_source_state()
            if execution is None:
                execution = PanelExecution(source_state, package_manifest_sha256=package_manifest_sha256)
            elif execution.source_state != source_state:
                raise RuntimeError("Qualification sources changed between panel cases")
            case_args = argparse.Namespace(interrupt=False, strata=strata,
                                           **panel_case_arguments(root, corpus, case_id))
            case_folder = panel_case_folder(output, case_id)
            case_folder.mkdir()
            progress = f"{index}/{len(selected)}"
            print(progress if study else f"{progress} {case_id}: {case_folder}", flush=True)
            passed = run_case(case_folder, case_args, package, node, playwright, source,
                              expected_binding=compiled_binding(cases[case_id], corpus_digest),
                              execution=execution, controller=controller)
            unqualified += not passed
    print(json.dumps({"attempted": len(selected), "unqualified": unqualified}), flush=True)
    return unqualified == 0


def native_paths(args):
    """Resolve the installed package and browser tooling for either native launcher."""
    if os.name != "nt":
        raise ValueError("Windows native qualification only")
    api_only = getattr(args, "strata_cancel", False) or getattr(args, "inspection_stop", False)
    if not args.package or (not api_only and not all((args.node, args.playwright))):
        raise ValueError("Native qualification requires --package, --node and --playwright")
    package, node, playwright = (value.resolve(strict=True) if value else None for value in
                                 (args.package, args.node, args.playwright))
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if not shell or (node and (not node.is_file() or not (playwright / "package.json").is_file())):
        raise ValueError("Provide PowerShell, a Node executable, and playwright-core")
    return package, node, playwright


def main():
    """Run the explicitly selected compiled preparation or frozen-case qualification.

    Returns:
        None; retains evidence for the declared selected scope.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, help="extracted verified Windows app directory")
    parser.add_argument("--inspection-stop", action="store_true",
                        help="stop a saved 130-field preview, restart and verify recovery without inference")
    parser.add_argument("--node", type=Path)
    parser.add_argument("--playwright", type=Path, help="local playwright-core module")
    parser.add_argument("--model-directory", type=Path,
                        help="reviewed model cache pair for the complete fictional journey")
    parser.add_argument("--strata", action="store_true",
                        help="use shared Strata files for isolated fictional development cases")
    parser.add_argument("--model-entry-order", action="store_true",
                        help="let Strata order supported answers in a fictional development rehearsal")
    images = parser.add_mutually_exclusive_group()
    images.add_argument("--strata-detail-zoom", action="store_true",
                        help="double eligible text detail images for Strata development comparisons")
    images.add_argument("--strata-grouped-readback", action="store_true",
                        help="separate the grouping, label and text box from one post-entry capture")
    parser.add_argument("--strata-cancel", action="store_true",
                        help="cancel a verified Strata edit via API or use --node and --playwright for the isolated UI")
    parser.add_argument("--interrupt", action="store_true",
                        help="restart after interrupting the first verified model-driven entry")
    parser.add_argument("--fixture", type=Path, help="private frozen fictional preparation case")
    parser.add_argument("--corpus", type=Path, help="independent frozen truth for --fixture")
    parser.add_argument("--case-id", help="case to select from --corpus")
    parser.add_argument("--candidate-snapshot", type=Path,
                        help="original frozen candidate for --fixture")
    parser.add_argument("--candidate-documents", type=Path,
                        help="private directory of PDFs bound by the frozen candidate snapshot")
    parser.add_argument("--source-directory", type=Path,
                        help="relocated frozen case directory containing source-page, under target")
    parser.add_argument("--preflight-only", action="store_true",
                        help="stage and verify frozen inputs on CPU, then remove the staging copy")
    parser.add_argument("--preflight-panel", type=Path,
                        help="verify every frozen case under this restored root and print one CPU receipt")
    parser.add_argument("--run-panel", type=Path, help="run a frozen partition sequentially from this restored root")
    parser.add_argument("--partition", choices=PARTITIONS, help="partition for --run-panel")
    resume = parser.add_mutually_exclusive_group()
    resume.add_argument("--after-case", help="start a new panel segment after this case ID in sorted order")
    resume.add_argument("--after-receipt", type=Path,
                        help="resume after the latest case while verifying its build and worker teardown")
    parser.add_argument("--max-cases", type=int, help="limit the number of cases in this panel segment")
    args = parser.parse_args()
    if (args.partition or args.after_case is not None or args.after_receipt is not None
            or args.max_cases is not None) and args.run_panel is None:
        parser.error("--partition, --after-case, --after-receipt and --max-cases require --run-panel")
    if args.model_entry_order and not args.strata:
        parser.error("--model-entry-order requires --strata")
    if args.strata_detail_zoom and not args.strata:
        parser.error("--strata-detail-zoom requires --strata")
    if args.strata_grouped_readback and not args.strata:
        parser.error("--strata-grouped-readback requires --strata")
    if args.inspection_stop and (not args.package or any(
            value for key, value in vars(args).items() if key not in {"inspection_stop", "package"})):
        parser.error("--inspection-stop takes only --package")
    if args.strata_cancel:
        if any((args.fixture, args.corpus, args.case_id, args.source_directory,
                args.candidate_snapshot, args.candidate_documents, args.preflight_only,
                args.preflight_panel, args.run_panel, args.model_directory, args.interrupt)):
            parser.error("--strata-cancel requires its own fictional case")
        if bool(args.node) != bool(args.playwright):
            parser.error("Provide both --node and --playwright for rendered cancellation")
    if args.strata and (args.strata_cancel or args.model_directory or args.interrupt or args.preflight_only
                        or args.preflight_panel or not (args.fixture or args.run_panel)
                        or args.run_panel and args.partition != "development"):
        parser.error("--strata requires a frozen development case or development panel without another model")
    if args.strata and not grouped_pixels_available():
        parser.error("Strata review checks need Pillow==13.0.0 in the qualification interpreter")
    if args.strata_cancel or args.strata:
        try:
            installed_directory()
        except ValueError as error:
            parser.error(str(error))
    if args.preflight_panel is not None:
        if not args.corpus or any((args.fixture, args.case_id, args.source_directory, args.candidate_snapshot,
                                  args.candidate_documents, args.preflight_only, args.run_panel, args.package, args.node,
                                  args.playwright, args.model_directory, args.interrupt)):
            parser.error("--preflight-panel takes only the restored root and --corpus")
        print(json.dumps(preflight_panel(args.preflight_panel, args.corpus)))
        return
    if args.run_panel is not None and (not all((args.partition, args.corpus, args.model_directory or args.strata))
                                      or any((args.fixture, args.case_id, args.source_directory,
                                              args.candidate_snapshot, args.candidate_documents,
                                              args.preflight_only, args.interrupt))):
        parser.error("--run-panel requires a partition, corpus and model without a single-case selection")
    if args.interrupt and not args.model_directory:
        parser.error("--interrupt requires a reviewed --model-directory")
    frozen_inputs = (args.fixture, args.corpus, args.case_id, args.candidate_snapshot)
    if args.run_panel is None and any(frozen_inputs) and (not all(frozen_inputs) or args.interrupt):
        parser.error("A frozen case requires --fixture, --corpus, --case-id and --candidate-snapshot")
    if (args.candidate_documents or args.source_directory) and not all(frozen_inputs):
        parser.error("--candidate-documents and --source-directory require a frozen case")
    if args.preflight_only:
        if not all(frozen_inputs) or any((args.package, args.node, args.playwright, args.model_directory, args.interrupt)):
            parser.error("--preflight-only requires frozen inputs alone")
        print(json.dumps(preflight_case(args)))
        return
    try:
        package, node, playwright = native_paths(args)
    except ValueError as error:
        parser.error(str(error))
    model_directory = args.model_directory.resolve(strict=True) if args.model_directory else None
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    try:
        if args.run_panel is not None:
            if not run_panel(args, package, node, playwright, model_directory):
                parser.exit(1, "The panel contains unqualified outcomes. Regrade the retained receipts.\n")
            return
        root = Path(tempfile.mkdtemp(prefix="preparation-ui-", dir=target))
        print(f"Preparation qualification: {root}", flush=True)
        if not run_case(root, args, package, node, playwright, model_directory):
            raise RuntimeError("The fictional journey did not meet its independent outcome checks")
    except AdmissionRefused as refusal:
        parser.exit(1, f"{refusal}. No child started for the refused stage. Check the retained receipt.\n")
    except QualificationInterrupted as stop:
        if stop.details['reason'] != 'operator_interrupt':
            raise
        parser.exit(130, "Qualification interrupted. Check the retained receipt for process teardown.\n")


def verify_backend_activity(case):
    """Check exact parent-process totals for the run and its read-only restart."""
    idle = dict.fromkeys((
        "capture_start", "capture_cancel", "capture_worker", "browser_launch",
        "native_session", "strata_session", "strata_request", "mail_http_client",
        "mail_socket", "public_fetch", "loopback_request", "inference_http",
    ), 0)
    expected = [dict(idle, capture_start=1, capture_cancel=1, capture_worker=1), idle]
    observed = case.get("backend_activity")
    if observed != expected or any(type(value) is not int for row in observed for value in row.values()):
        raise RuntimeError("Missing or unexpected workspace backend activity")


def verify_strata_workspace(root, receipt):
    """Require one contained preparation, read-only restart and successful teardown."""
    _, config, config_hash = private_object(root / "browser.private.json", root)
    _, isolated, result_hash = private_object(root / "isolation.private.json", root)
    ready = isolated["ready"]
    if (config_hash != receipt["isolation_sha256"] or result_hash != receipt["isolation_result_sha256"]
            or config["engine_files"]["chrome-headless-shell.exe"] != receipt["browser_sha256"]
            or not SHA.fullmatch(receipt["playwright_sha256"])
            or ready["appcontainer"] is not True or not exact_count(ready["capabilities"], 0)
            or ready["network_isolation"]["loopback_exempt"] is not False
            or isolated["closed"]["cleanup_complete"] is not True or isolated["errors"] != []
            or not exact_count(isolated["starts"], 1) or not exact_count(isolated["stops"], 0)
            or type(isolated["reopenedReads"]) is not int or isolated["reopenedReads"] < 1):
        raise ValueError("Missing isolated Strata preparation or restart evidence")


def run_case(root, args, package, node, playwright, model_directory, *, expected_binding=None, execution=None,
             controller: EntryController | None = None):
    """Stage and grade one compiled attempt inside its private directory.

    Args:
        root: Private directory for the isolated workspace and receipt.
        args: Fixture selection and optional interruption mode.
        package: Extracted verified Windows runtime package.
        node: Node executable for the UI stage.
        playwright: Local Playwright module.
        model_directory: Reviewed model cache, or None for manual-review fixtures.
        expected_binding: Original frozen case binding from panel preflight.
        execution: Source state, package manifest and executable pair to preserve.
        controller: Frozen panel settings. Standalone cases use their own arguments.

    Returns:
        Whether the attempt met its independently graded outcome.

    Raises:
        RuntimeError: A stage failed or its source or executable identity changed.
    """
    shell = shutil.which("pwsh") or shutil.which("powershell")
    sources, qualifier = preparation_source_state() if execution is None else execution.source_state
    cancel = getattr(args, "strata_cancel", False)
    inspection_stop = getattr(args, "inspection_stop", False)
    strata = getattr(args, "strata", False)
    study = execution.study if execution else None
    if controller is None:
        controller = EntryController.from_args(args)
    if study is not None and (not strata or controller != EntryController(False, False)
                              or not expected_binding or expected_binding["corpus_sha256"] != study.corpus_sha256
                              or execution.segment_sha256 != digest(root.parent / PANEL_RUN_NAME)):
        raise ValueError("Independent Muse attempt lost its segment or default settings")
    if (controller.model_entry_order or controller.detail_zoom or controller.grouped_readback) and not strata:
        raise ValueError("Entry and readback trials require Strata")
    if strata and (cancel or not args.fixture or model_directory or not node or not playwright):
        raise ValueError("Strata requires an isolated rendered fictional case")
    rendered = (cancel or strata) and node is not None
    with_model = bool(model_directory) or strata
    if inspection_stop:
        if cancel or strata or args.fixture or model_directory or node or playwright or args.interrupt:
            raise ValueError("Field inspection stop requires its own fictional preview")
        scenario = "inspection-stop"
    elif cancel:
        scenario = "strata-cancel-ui" if rendered else "strata-cancel"
    elif args.fixture:
        scenario = "history" if with_model else "history-review"
    else:
        scenario = "interrupt" if args.interrupt else "complete" if model_directory else "stop"
    receipt = {"receipt_version": STRATA_RECEIPT_VERSION if strata else 4 if args.fixture else 2,
               "complete": False, "scenario": scenario,
               "sources": qualifier, "steps": [],
               "source_sha256": preparation_source_digest(sources)}
    if strata:
        if study is not None:
            receipt.update(receipt_version=STUDY_RECEIPT_VERSION, study=study.stamp(),
                           segment_sha256=execution.segment_sha256)
        receipt["model_entry_order_requested"] = controller.model_entry_order
        receipt["detail_zoom_requested"] = controller.detail_zoom
        receipt["grouped_readback_requested"] = controller.grouped_readback
        entry_controller(receipt)
    if expected_binding is not None:
        receipt["original_case"] = expected_binding
    owner = StagedInputs(root)
    try:
        if args.fixture:
            frozen, corpus, original = stage_frozen_case(root, args)
            if strata and (frozen["case"]["partition"] != ("held_out" if study else "development")
                           or frozen["case"]["source_kind"] != "fictional"):
                raise ValueError("Strata compiled qualification requires fictional cases in the selected partition")
            if original.get("documents") or (original.get("contacts") and "history" in original):
                scenario = "mixed" if with_model else "mixed-review"
                receipt["scenario"] = scenario
            elif original["schema"] == 5:
                scenario = "contacts" if with_model else "contacts-review"
                receipt["scenario"] = scenario
            original_binding = compiled_binding(frozen["case"], frozen["corpus_sha256"])
            if expected_binding is not None and original_binding != expected_binding:
                raise ValueError("The frozen case binding changed after panel preflight")
            receipt["original_case"] = original_binding
        else:
            (root / "candidate.pdf").write_bytes(fictional_pdf())
        expected_package = execution.package_manifest_sha256 if execution is not None else None
        browser, receipt["package_manifest_sha256"] = prepare_runtime(root, package, model_directory, expected_package, owner)
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(("WAYPOINT_", "LLAMA_ARG_", "GGML_", "SJS_STRATA_"))}
        env.update(CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="1", CARGO_TERM_COLOR="never",
                   WAYPOINT_PREPARATION_UI_ROOT=str(root),
                   WAYPOINT_PREPARATION_UI_CASE="interrupt" if cancel else scenario,
                   PSModuleAnalysisCachePath=str(root / "ps-modules"))
        build = [shell, "-NoLogo", "-NoProfile", "-NonInteractive", "-File",
                 str(REPO / "apps/web_app/scripts/build-windows.ps1")]
        app = REPO / "target/debug/waypoint_web.exe"
        steps = [
            ("seed", [*build, "-Test", "-TestFilter", "seed_preparation_ui_workspace", "-Ignored"], env, 480, 8),
            ("build", build, env, 480, 8),
        ]
        runtime_env = dict(env)
        # Windows resolves the native AppContainer directory from the real
        # profile. Redirect the app's storage and keep that OS mapping intact.
        for key in ("APPDATA", "LOCALAPPDATA", "TEMP", "TMP"):
            directory = root / key.lower()
            directory.mkdir(exist_ok=True)
            runtime_env[key] = str(directory)
        runtime_env["WAYPOINT_WORKSPACE_DIR"] = str(root / "workspace")
        ui_seconds = 3930 if args.fixture and model_directory else 1800 if model_directory else 150
        if inspection_stop:
            runtime_env["WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY"] = "1"
            steps.append(("api", [sys.executable, "-B", str(REPO / "tools/inspection_stop_case.py")],
                          runtime_env, 300, 6))
        elif cancel or strata:
            runtime_env['SJS_STRATA_INSTALL'] = installed_directory()
            runtime_env.update(SJS_STRATA_REHEARSAL="1", WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY="1")
            if rendered:
                if cancel:
                    runtime_env["WAYPOINT_OBSERVE_RECOVERY"] = "1"
                else:
                    controller.apply_environment(runtime_env)
                content = root / "ui-content"
                content.mkdir()
                entry = content / "index.html"
                entry.write_text("<!doctype html><title>Offline preparation</title>", encoding="utf-8")
                config = dict(schema=1, engine_root=str(browser.parent), engine_files=inventory(browser.parent),
                              content_root=str(content), content_files={entry.name: digest(entry)},
                              entry=entry.name, seconds=1250 if cancel else 3600)
                configuration = root / "browser.private.json"
                configuration.write_text(json.dumps(config), encoding="utf-8")
                receipt["isolation_sha256"] = digest(configuration)
                receipt["playwright_sha256"] = digest(playwright / "package.json")
                mode = "--strata-stop" if cancel else "--strata-prepare"
                steps.append(("rendered" if cancel else "ui",
                              [str(node), str(REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"),
                               str(root), str(app), str(browser), str(playwright), mode, sys.executable],
                              runtime_env, 1300 if cancel else 3930, 16 if cancel else 20))
            else:
                steps.append(("api", [sys.executable, "-B", str(REPO / "tools/strata_cancel_case.py")],
                              runtime_env, 1300, 16))
        else:
            steps.append(("ui", [str(node), str(REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"),
                                 str(root), str(app), str(browser), str(playwright)], runtime_env,
                          ui_seconds, 22 if model_directory else 6))
        for name, command, environment, seconds, gib in steps:
            reserve = physical_reserve_bytes()
            memory_limit = gib * 2**30
            if not inspection_stop and (name in {"api", "rendered"} or (name == "ui" and strata)):
                # Keep the outer app + browser Job within current headroom. The
                # nested worker independently checks Windows physical RAM.
                available = available_physical_bytes()
                memory_limit = qualification_budget(available - 512 * 2**20, reserve, client_gib=4)
                environment["WAYPOINT_REHEARSAL_JOB_BYTES"] = str(memory_limit)
            if name == "ui" and args.fixture and model_directory:
                # The reviewed model needs a 17 GiB native Job. The shorter
                # contact flows can use a smaller enclosing Job with room for
                # the app and its separate UI browser.
                minimum_gib = 18 if scenario == "contacts" else 20
                available_gib = (available_physical_bytes() - reserve) // 2**30
                memory_limit = min(gib, available_gib) * 2**30
                if memory_limit < minimum_gib * 2**30:
                    raise RuntimeError(f"The frozen-case run needs a {minimum_gib} GiB job and 10% host reserve")
            try:
                # The test build peaked at 4.08 GiB. Keep inference and UI budgets independent.
                build_floor = 5 * 1024 if name in {"seed", "build"} else None
                result = owner.supervise(run, command, environment, root / f"{name}.private.log", seconds,
                                         memory_limit, host_reserve_bytes=reserve, minimum_build_mib=build_floor)
            except AdmissionRefused as error:
                receipt["admission_refusal"] = dict(stage=name, **error.details)
                raise
            except QualificationInterrupted as error:
                receipt["steps"].append({"name": name, **error.result})
                raise
            receipt["steps"].append({"name": name, **result})
            print(f"{name}: exit {result['exit_code']}, {result['seconds']:.2f}s", flush=True)
            if result["exit_code"]:
                raise RuntimeError(f"{name} failed. See {root / (name + '.private.log')}")
            if name == "build":
                if preparation_source_state() != (sources, qualifier):
                    raise RuntimeError("Qualification sources changed before running the UI")
                app_sha, browser_sha = digest(app), digest(browser)
                if execution is not None:
                    binaries = (app_sha, browser_sha)
                    if execution.binaries is not None and execution.binaries != binaries:
                        raise RuntimeError("Qualification app or browser changed between panel cases")
                    execution.binaries = binaries
                receipt.update(app_sha256=app_sha, browser_sha256=browser_sha)
            if name == "seed" and args.fixture:
                rebound, source_attempt = bind_seeded_case(root, frozen, corpus, original)
                receipt["seeded_case"] = compiled_binding(rebound["case"], rebound["corpus_sha256"])
        if preparation_source_state() != (sources, qualifier):
            raise RuntimeError("Qualification sources changed during execution")
        if digest(app) != app_sha or digest(browser) != browser_sha:
            raise RuntimeError("Qualification app or browser changed during execution")
        receipt["ui_sha256"] = digest(root / "recovery.private.json")
        if strata:
            receipt["isolation_result_sha256"] = digest(root / "isolation.private.json")
            verify_strata_workspace(root, receipt)
            if receipt["playwright_sha256"] != digest(playwright / "package.json"):
                raise RuntimeError("Playwright changed while preparing the frozen case")
        if inspection_stop:
            case = json.loads((root / "recovery.private.json").read_bytes())
            expected = {"app_exit_code": 0, "workspace_listener_closed": True}
            if (case["phase"] != "checking_fields" or case["terminal"] != "cancelled"
                    or case["recovered_fields"] != 130 or case["task_id"] == case["fresh_task_id"]
                    or case["before"] != expected or case["after"] != expected):
                raise RuntimeError("Missing compiled preview stop and recovery evidence")
        elif cancel:
            case = json.loads((root / "recovery.private.json").read_bytes())
            if rendered:
                isolation = json.loads((root / "isolation.private.json").read_bytes())
                if (case["scope"] != "isolated rendered workspace" or not case["history_verified"]
                        or not case["workspace_reopened"] or case["terminal"] != "cancelled"
                        or isolation["ready"]["capabilities"] != 0 or not isolation["ready"]["appcontainer"]
                        or isolation["ready"]["network_isolation"]["loopback_exempt"]
                        or not isolation["closed"]["cleanup_complete"] or isolation["errors"]
                        or isolation["starts"] != 1 or isolation["stops"] != 1
                        or receipt["isolation_sha256"] != digest(configuration)
                        or receipt["playwright_sha256"] != digest(playwright / "package.json")):
                    raise RuntimeError("Missing isolated workspace recovery evidence")
                verify_backend_activity(case)
                receipt["isolation_result_sha256"] = digest(root / "isolation.private.json")
            elif case["terminal"] != "cancelled" or case["scope"] != "compiled workspace API":
                raise RuntimeError("Missing compiled cancellation evidence")
        elif scenario not in {"stop", "interrupt"}:
            terminal = root / "terminal.private.json"
            receipt["terminal_sha256"] = digest(terminal)
            if scenario == "complete":
                receipt["evaluation"] = grade_journey(root)
            else:
                retained = json.loads(terminal.read_bytes())
                if with_model:
                    evaluation, issue = qualify_frozen_case(root, rebound, retained, original, source_attempt,
                                                           strata=strata, study=study)
                    if strata:
                        verify_entry_controller(receipt, retained, evaluation["case"])
                    receipt.update(evaluation=evaluation, preparation_archive_issue=issue)
                else:
                    receipt["evaluation"] = grade_model_unavailable(root, retained)
            if not receipt["evaluation"]["passed"] or receipt.get("preparation_archive_issue") is not None:
                return False
        receipt["complete"] = True
        return True
    finally:
        receipt["staging"] = owner.finish()
        cleanup_failed = receipt["complete"] and receipt["staging"]["retained"]
        if cleanup_failed:
            receipt["complete"] = False
        publish_case_receipt(root, receipt)
        if cleanup_failed:
            raise RuntimeError("Private inputs retained. Inspect the preparation receipt.")


if __name__ == "__main__":
    main()
