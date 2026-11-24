"""Exercise a fictional saved preparation through the compiled Windows app."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile

from qualify_private_rehearsal import source_snapshot
from qualify_rehearsal import digest, fictional_pdf, run

REPO = Path(__file__).resolve().parent.parent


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


def prepare_runtime(root, package):
    included = json.loads((package / "package-manifest.json").read_text(encoding="utf-8-sig"))
    control = root / "appdata/smart-job-seeker-control"
    control.mkdir(parents=True)
    runtime_id = "1" * 32
    python_root = control / "pdf-runtimes" / runtime_id
    copy_runtime(package, included["python_files"], "dependencies/python", python_root)
    (control / "pdf-runtime.json").write_text(
        json.dumps({"id": runtime_id, "kind": "portable"}), encoding="utf-8"
    )
    browser_root = control / "runtime-tools" / runtime_id
    browser = browser_root / "app/dependencies/chromium"
    inventory = included["chromium_files"]
    copy_runtime(package, inventory, "dependencies/chromium", browser)
    (browser_root / "inventory.json").write_text(
        json.dumps({"tool": "browser", "files": inventory}), encoding="utf-8"
    )
    (control / "tool-browser.json").write_text(json.dumps({"id": runtime_id}), encoding="utf-8")
    return browser / "chrome-headless-shell.exe"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, required=True, help="extracted verified Windows app directory")
    parser.add_argument("--node", type=Path, required=True)
    parser.add_argument("--playwright", type=Path, required=True, help="local playwright-core module")
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("Windows native qualification only")
    package, node, playwright = (value.resolve(strict=True) for value in
                                 (args.package, args.node, args.playwright))
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if not shell or not node.is_file() or not (playwright / "package.json").is_file():
        parser.error("Provide PowerShell, a Node executable, and playwright-core")
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="preparation-ui-", dir=target))
    print(f"Preparation qualification: {root}", flush=True)
    sources = source_snapshot(REPO)
    qualifier = {str(path.relative_to(REPO)): digest(path) for path in (
        Path(__file__), REPO / "apps/web_app/scripts/qualify-preparation-ui.cjs"
    )}
    receipt = {"complete": False, "sources": qualifier, "steps": []}
    try:
        browser = prepare_runtime(root, package)
        (root / "candidate.pdf").write_bytes(fictional_pdf())
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(("WAYPOINT_", "OLLAMA_", "LLAMA_ARG_", "GGML_"))}
        env.update(CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="2", CARGO_TERM_COLOR="never",
                   WAYPOINT_PREPARATION_UI_ROOT=str(root),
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
                             str(root), str(app), str(browser), str(playwright)], runtime_env, 150, 6))
        for name, command, environment, seconds, gib in steps:
            result = run(command, environment, root / f"{name}.private.log", seconds,
                         gib * 2**30, host_reserve_bytes=6 * 2**30)
            receipt["steps"].append({"name": name, **result})
            print(f"{name}: exit {result['exit_code']}, {result['seconds']:.2f}s", flush=True)
            if result["exit_code"]:
                raise RuntimeError(f"{name} failed. See {root / (name + '.private.log')}")
        if sources != source_snapshot(REPO) or any(digest(REPO / path) != sha for path, sha in qualifier.items()):
            raise RuntimeError("Qualification sources changed during execution")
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
