"""Run the five frozen fit cases in an owned Windows llama.cpp session."""

import argparse
import json
import os
from pathlib import Path
import shutil
import tempfile

from grade_fit_panel import FIXTURES, grade_report, load_panel, read_native_panel
from owned_process import available_physical_bytes, physical_reserve_bytes
from qualify_headless import private_environment
from qualify_model_preferences import CATALOGUE
from qualify_preparation_ui import prepare_native_model
from qualify_private_rehearsal import digest, source_snapshot
from qualify_rehearsal import QualificationInterrupted, run, test_denominator

REPO = Path(__file__).resolve().parents[1]
GIB = 2**30


def stage_panel(folder):
    """Stage the exact frozen fit panel and independent oracle in the private qualification directory.

    Args:
        folder: Private qualification root.

    Returns:
        Cases, bound oracle and staged fixture path.
    """
    cases, oracle = load_panel()
    fixture = folder / "assessment-cases.private.json"
    with (FIXTURES / "assessment-cases.json").open("rb") as source, fixture.open("xb") as target:
        shutil.copyfileobj(source, target)
    if digest(fixture) != oracle["fixture_sha256"]:
        raise ValueError("The frozen fit input changed during staging")
    return cases, oracle, fixture


def selected_runtime(inference, catalogue):
    """Check actual runtime identity against the selected reviewed model catalogue.

    Args:
        inference: Retained runtime evidence.
        catalogue: Expected model catalogue.

    Returns:
        True when the required runtime identity fields match.
    """
    expected = {"engine": "llama.cpp", "backend": "Vulkan", "load_mode": "none",
                "weights_sha256": catalogue["weights"]["sha256"], "projector_sha256": catalogue["projector"]["sha256"],
                "reasoning_effort": "xhigh", "context_tokens": 65_536}
    return all(inference.get(key) == value for key, value in expected.items())


def collect_grade(folder, cases, oracle, receipt):
    """Collect the retained native fit report and independently grade its panel evidence.

    Args:
        folder: Private qualification root.
        cases: Frozen case descriptors.
        oracle: Independent expected truth.
        receipt: Mutable qualification receipt.

    Returns:
        Retained native report.
    """
    report, evidence = read_native_panel(folder, cases, oracle["fixture_sha256"])
    receipt["grade"] = grade_report(cases, oracle, report)
    receipt["evidence"] = evidence
    return report


def main():
    """Run the explicitly selected native fit-panel qualification.

    Returns:
        None; records its independent grade and runtime evidence.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, help="Verified extracted Windows package app directory")
    parser.add_argument("--model-directory", type=Path, help="Reviewed managed GGUF pair")
    parser.add_argument("--preflight-only", action="store_true", help="Verify and stage the frozen inputs on CPU")
    args = parser.parse_args()
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    if args.preflight_only:
        if args.package or args.model_directory:
            parser.error("Preflight accepts only the frozen panel")
        with tempfile.TemporaryDirectory(dir=target, prefix="fit-preflight-") as directory:
            cases, oracle, _ = stage_panel(Path(directory))
            print(json.dumps({"planned": len(cases), "fixture_sha256": oracle["fixture_sha256"]}))
        return
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if os.name != "nt" or not shell or not args.package or not args.model_directory:
        parser.error("Native qualification requires Windows, PowerShell, --package and --model-directory")
    package = args.package.resolve(strict=True)
    model = args.model_directory.resolve(strict=True)
    folder = Path(tempfile.mkdtemp(dir=target, prefix="native-fit-panel-"))
    print(f"Fit panel qualification: {folder}", flush=True)
    cases, oracle, fixture = stage_panel(folder)
    dependencies = [Path(__file__), CATALOGUE, FIXTURES / "assessment-oracle.json",
                    *(REPO / "tools" / name for name in ("grade_fit_panel.py", "json_input.py", "qualify_headless.py",
                                                         "qualify_model_preferences.py", "qualify_preparation_ui.py"))]
    sources = source_snapshot(REPO)
    expected_files = {str(path.relative_to(REPO)): digest(path) for path in dependencies}
    receipt = {"complete": False, "planned": len(cases), "fixture_sha256": oracle["fixture_sha256"],
               "sources": sources, "qualifier": expected_files}
    try:
        manifest = package / "package-manifest.json"
        receipt["package_manifest_sha256"] = digest(manifest)
        prepare_native_model(folder, package, json.loads(manifest.read_text(encoding="utf-8-sig")), model)
        env = private_environment(folder, folder / "workspace")
        for key in ("CARGO_BUILD_TARGET", "CARGO_TARGET_DIR", "PYTHONOPTIMIZE"):
            env.pop(key, None)
        env.update(WAYPOINT_NATIVE_FIT_SEMANTIC_FIXTURE=str(fixture),
                   WAYPOINT_NATIVE_FIT_SEMANTIC_SHA256=oracle["fixture_sha256"],
                   CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="1", CARGO_TERM_COLOR="never")
        reserve = physical_reserve_bytes()
        budget = min(22, (available_physical_bytes() - reserve) // GIB) * GIB
        if budget < 20 * GIB:
            raise RuntimeError("The fit panel needs a 20 GiB job and a 6 GiB host reserve")
        log = folder / "native.private.log"
        command = [shell, "-NoProfile", "-NonInteractive", "-File", str(REPO / "apps/web_app/scripts/build-windows.ps1"),
                   "-Test", "-TestFilter", "trace_native_fit_and_evidence_controls", "-Ignored", "-NoCapture"]
        receipt["run"] = run(command, env, log, 7200, budget, host_reserve_bytes=reserve)
        report = collect_grade(folder, cases, oracle, receipt)
        if receipt["run"]["exit_code"] or receipt["evidence"] != "native_report":
            raise RuntimeError("The fit panel stopped before a complete native run")
        receipt["executed"] = test_denominator(log.read_text(encoding="utf-8"), "rust", 1)
        receipt["native_sha256"] = digest(folder / "semantic-results.private.json")
        receipt["selected_runtime"] = selected_runtime(report["inference"], json.loads(CATALOGUE.read_bytes()))
        if (source_snapshot(REPO) != sources or any(digest(REPO / path) != sha for path, sha in expected_files.items())
                or digest(fixture) != oracle["fixture_sha256"] or digest(manifest) != receipt["package_manifest_sha256"]):
            raise RuntimeError("Fit qualification inputs changed during the run")
        if not receipt["selected_runtime"] or not receipt["grade"]["qualified"]:
            raise RuntimeError("The native fit panel did not meet its independent criteria")
        receipt["complete"] = True
    except QualificationInterrupted as error:
        receipt["run"] = error.result
        if (error.result and error.result.get("interruption", {}).get("owned_tree_drained") is True
                and (folder / "semantic-case-01.private.json").is_file()):
            try:
                collect_grade(folder, cases, oracle, receipt)
            except (OSError, ValueError, TypeError, KeyError) as invalid:
                receipt["checkpoint_error"] = str(invalid)
        raise
    finally:
        (folder / "qualification.private.json").write_text(json.dumps(receipt, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
