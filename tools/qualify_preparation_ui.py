"""Exercise a fictional saved preparation through the compiled Windows app."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile

from form_corpus import archived_transition_binds, image_bound, model_evidence
from qualify_model_preferences import CATALOGUE, stage_reviewed_model
from qualify_private_rehearsal import source_snapshot
from qualify_rehearsal import QualificationInterrupted, digest, fictional_pdf, run

REPO = Path(__file__).resolve().parent.parent
ENTRY = "https://example.org/fictional-preparation"
EMAIL = "avery.rowan@fixture.invalid"
REVIEW_ROWS = {"Applicant email address": EMAIL, "Resume": "resume.pdf"}


def copy_runtime(package, inventory, prefix, destination):
    if not inventory or len(inventory) > 4000:
        raise ValueError(f"Invalid bundled inventory for {prefix}")
    total = 0
    for relative, sha in inventory.items():
        path = Path(relative)
        if path.is_absolute() or any(part in ("", ".", "..") for part in relative.split("/")) \
                or "\\" in relative or ":" in relative or not relative.startswith(prefix + "/"):
            raise ValueError(f"Unexpected bundled path for {prefix}")
        original = package / path
        if original.resolve() != original or not original.is_file():
            raise ValueError(f"Bundled file changed in {prefix}")
        total += original.stat().st_size
        if total > 600 * 2**20 or digest(original) != sha:
            raise ValueError(f"Bundled bytes changed or exceed the limit for {prefix}")
        target = destination / relative[len(prefix) + 1:]
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(original, target)


def prepare_runtime(root, package, model_directory):
    included = json.loads((package / "package-manifest.json").read_text(encoding="utf-8-sig"))
    control = root / "appdata/smart-job-seeker-control"
    control.mkdir(parents=True)
    runtime_id = "1" * 32
    python_root = control / "pdf-runtimes" / runtime_id
    copy_runtime(package, included["python_files"], "dependencies/python", python_root)
    (control / "pdf-runtime.json").write_text(
        json.dumps({"id": runtime_id, "kind": "portable"}), encoding="utf-8"
    )
    def install_tool(tool, prefix, files, instance):
        tool_root = control / "runtime-tools" / instance
        destination = tool_root / "app" / prefix
        copy_runtime(package, files, prefix, destination)
        (tool_root / "inventory.json").write_text(
            json.dumps({"tool": tool, "files": files}), encoding="utf-8"
        )
        (control / f"tool-{tool}.json").write_text(json.dumps({"id": instance}), encoding="utf-8")
        return destination

    browser = install_tool("browser", "dependencies/chromium", included["chromium_files"], runtime_id)
    if model_directory:
        install_tool("llama-cpp", "dependencies/llama-cpp", included["llama_cpp_files"], "2" * 32)
        stage_reviewed_model(root, model_directory)
    return browser / "chrome-headless-shell.exe"


def grade_journey(root):
    fixture = json.loads((root / "fixture.private.json").read_bytes())
    terminal = json.loads((root / "terminal.private.json").read_bytes())
    archives = root / "workspace/application-records"
    attempt = terminal["attempt_id"]
    if len(attempt) != 32 or any(char not in "0123456789abcdef" for char in attempt):
        raise ValueError("Invalid terminal attempt identity")
    [record] = archives.glob(f"*-{attempt}")
    screenshots = record / "screenshots"
    preview = terminal["result"]["preview"]
    rehearsal, views = preview["rehearsal"], preview["views"]
    checks = {}
    admission = preview.get("model_admission", {})
    try:
        observed = model_evidence(admission)
    except ValueError:
        observed = {}
    catalogue = json.loads(CATALOGUE.read_bytes())
    checks["owned_qwen"] = (
        observed.get("model_engine") == "llama.cpp"
        and observed["model_digest"] == catalogue["weights"]["sha256"]
        and observed["projector_digest"] == catalogue["projector"]["sha256"]
        and observed["context_length"] == 65_536 and observed["reasoning_effort"] == "xhigh"
        and observed["verified_completions"] > 0
    )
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
    row_values = {row["answer"]["key"]["label"]: row["answer"]["value"] for row in rows}
    comparisons = summary.get("comparisons", [])
    checks["verified_final_review"] = (summary.get("status") == "answers_verified"
        and summary.get("native_revalidated") is True and summary.get("native_incomplete") is False
        and len(rows) == len(comparisons) == len(REVIEW_ROWS) and row_values == REVIEW_ROWS
        and all(row.get("status") == "matched" for row in comparisons)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True, help="extracted verified Windows app directory")
    parser.add_argument("--node", type=Path, required=True)
    parser.add_argument("--playwright", type=Path, required=True, help="local playwright-core module")
    parser.add_argument("--model-directory", type=Path,
                        help="reviewed model cache pair for the complete fictional journey")
    parser.add_argument("--interrupt", action="store_true",
                        help="restart after interrupting the first verified model-driven entry")
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("Windows native qualification only")
    if args.interrupt and not args.model_directory:
        parser.error("--interrupt requires a reviewed --model-directory")
    package, node, playwright = (value.resolve(strict=True) for value in
                                 (args.package, args.node, args.playwright))
    model_directory = args.model_directory.resolve(strict=True) if args.model_directory else None
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if not shell or not node.is_file() or not (playwright / "package.json").is_file():
        parser.error("Provide PowerShell, a Node executable, and playwright-core")
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="preparation-ui-", dir=target))
    print(f"Preparation qualification: {root}", flush=True)
    sources = source_snapshot(REPO)
    qualifier = {str(path.relative_to(REPO)): digest(path) for path in (
        Path(__file__), REPO / "tools/qualify_model_preferences.py",
        REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"
    )}
    scenario = "interrupt" if args.interrupt else "complete" if model_directory else "stop"
    receipt = {"complete": False, "scenario": scenario, "sources": qualifier, "steps": []}
    try:
        browser = prepare_runtime(root, package, model_directory)
        (root / "candidate.pdf").write_bytes(fictional_pdf())
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(("WAYPOINT_", "OLLAMA_", "LLAMA_ARG_", "GGML_"))}
        env.update(CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="2", CARGO_TERM_COLOR="never",
                   WAYPOINT_PREPARATION_UI_ROOT=str(root),
                   WAYPOINT_PREPARATION_UI_CASE=scenario,
                   PSModuleAnalysisCachePath=str(root / "ps-modules"))
        build = [shell, "-NoLogo", "-NoProfile", "-NonInteractive", "-File",
                 str(REPO / "apps/web_app/scripts/build-windows.ps1")]
        app = target / "debug/waypoint_web.exe"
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
        runtime_env["OLLAMA_MODELS"] = str(root / "absent-import-source")
        steps.append(("ui", [str(node), str(REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"),
                             str(root), str(app), str(browser), str(playwright)], runtime_env,
                      1800 if model_directory else 150, 22 if model_directory else 6))
        for name, command, environment, seconds, gib in steps:
            try:
                result = run(command, environment, root / f"{name}.private.log", seconds,
                             gib * 2**30, host_reserve_bytes=6 * 2**30)
            except QualificationInterrupted as error:
                receipt["steps"].append({"name": name, **error.result})
                raise
            receipt["steps"].append({"name": name, **result})
            print(f"{name}: exit {result['exit_code']}, {result['seconds']:.2f}s", flush=True)
            if result["exit_code"]:
                raise RuntimeError(f"{name} failed. See {root / (name + '.private.log')}")
        if sources != source_snapshot(REPO) or any(digest(REPO / path) != sha for path, sha in qualifier.items()):
            raise RuntimeError("Qualification sources changed during execution")
        if scenario == "complete":
            receipt["evaluation"] = grade_journey(root)
            receipt["terminal_sha256"] = digest(root / "terminal.private.json")
            if not receipt["evaluation"]["passed"]:
                raise RuntimeError("The fictional journey did not meet its independent outcome checks")
        receipt.update(
            complete=True,
            source_sha256=hashlib.sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest(),
            app_sha256=digest(app),
            browser_sha256=digest(browser),
            ui_sha256=digest(root / "recovery.private.json"),
        )
    finally:
        (root / "qualification.private.json").write_text(json.dumps(receipt, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
