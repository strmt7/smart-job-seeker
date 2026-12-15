"""Replay the frozen district-heating assessment through the compiled native app."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import time

from grade_fit_panel import read_json
from qualify_headless import headless_workspace, private_environment
from owned_process import available_physical_bytes
from qualify_model_preferences import prepare
from qualify_private_rehearsal import digest, source_snapshot
from qualify_rehearsal import QualificationInterrupted, run

REPO = Path(__file__).resolve().parents[1]
FIXTURES = REPO / "tools/tests/fixtures/fit"
GIB = 2**30
ROUTES = {
    "/api/facts", "/api/jobs/add", "/api/fit/start", "/api/fit/status",
    "/api/fit/read", "/api/fit/pending",
}


def frozen_case():
    """Read the independent frozen fit workflow case and its identity binding.

    Returns:
        Frozen input, expected truth and exact binding.
    """
    binding, _ = read_json(FIXTURES / "workflow-binding.json", 1024)
    data, data_sha = read_json(FIXTURES / "workflow-input.json", 16384)
    truth, truth_sha = read_json(FIXTURES / "workflow-truth.json", 16384)
    if binding != {"input": data_sha, "truth": truth_sha}:
        raise ValueError("The frozen fit case and independent truth changed")
    return data, truth, binding


def licence_control(truth, binding):
    """Prepare the independently declared qualification-change control.

    Args:
        truth: Frozen expected workflow truth.
        binding: Original input binding.

    Returns:
        Controlled fact, revised input and its digest.
    """
    control, digest_ = read_json(FIXTURES / "workflow-licence-control.json", 2048)
    if binding != {"input": control["baseline_input_sha256"], "truth": control["baseline_truth_sha256"]}:
        raise ValueError("The licence control needs its original frozen baseline")
    items = [dict(item) for item in truth["items"]]
    changed, = [item for item in items if item["id"] == control["changed_criterion"]]
    if changed["status"] != "unknown" or changed["fact"] is not None:
        raise ValueError("The licence control must start from a missing qualification")
    changed.update(status=control["status"], fact=control["fact"])
    revised = {**truth, "items": items, **{key: control[key] for key in ("score", "range", "basis")}}
    return control["fact"], revised, digest_


def grade(assessment, truth, listing):
    """Independently grade the retained assessment for the frozen listing and expected truth.

    Args:
        assessment: Observed fit assessment.
        truth: Independent expected criteria.
        listing: Bound saved listing.

    Returns:
        Criteria observations, numeric check and pass result.
    """
    rubric = assessment["rubric"]
    observed = set()
    criteria = {}
    for item in truth["items"]:
        matches = []
        expected = {
            "importance": item["importance"], "status": item["status"],
            "qualification": item["fact"], "weight": 3 if item["importance"] == "required" else 1,
        }
        for index, row in enumerate(rubric):
            excerpt = row["excerpt"]
            if (row["source"] == "listing" and excerpt in listing
                    and excerpt.strip().strip("- ").rstrip(".") in item["text"]
                    and all(marker in excerpt.casefold() for marker in item["markers"])):
                matches.append(index)
        if len(matches) == 1 and matches[0] not in observed:
            index = matches[0]
            if all(key in rubric[index] and rubric[index][key] == value for key, value in expected.items()):
                observed.add(index)
                criteria[item["id"]] = True
                continue
        criteria[item["id"]] = False
    numeric = (
        assessment["scoring_version"] == truth["scoring_version"]
        and assessment["score"] == truth["score"]
        and assessment["score_range"] == truth["range"]
        and all(assessment["scoring_basis"].get(key) == value for key, value in truth["basis"].items())
    )
    return {
        "criteria": criteria, "observed_criteria": len(rubric), "numeric": numeric,
        "passed": numeric and len(observed) == len(rubric) == len(truth["items"]),
    }


def workspace(folder, config, log, observer):
    """Create the isolated compiled workspace context for the fictional workflow.

    Args:
        folder: Private qualification root.
        config: Selected local runtime configuration.
        log: Private app log.
        observer: Existing process observation owner.

    Returns:
        Context manager for the owned fictional workspace.
    """
    env = private_environment(folder, folder / "workspace")
    env["WAYPOINT_PDF_PYTHON"] = config["python"]
    return headless_workspace(folder / "SmartJobseeker.exe", folder, env, log, observer, ROUTES)


def validate_strata_calls(terminal):
    """Reconcile every observed call with the aggregate for the short frozen case."""
    native = terminal["assessment"]["inference"]
    progress = terminal["progress"]
    calls = progress["recent_calls"]
    if (not calls or progress["active_call"] is not None or progress["omitted_calls"]
            or progress["calls_started"] != len(calls) or native["invalid_completions"] != 0
            or native["verified_completions"] != len(calls) or native["backend"] != "HIP"
            or native["model"] != terminal["model"] or native["reasoning_present"] is not True):
        raise ValueError("Incomplete Strata call evidence for the frozen case")
    prompts = outputs = 0
    for sequence, call in enumerate(calls, 1):
        usage, observed = call["usage"], call["native"]
        if (call["sequence"] != sequence or call["outcome"] != "returned" or call["failure"] is not None
                or not usage or not observed or observed["context_tokens"] != native["context_tokens"]
                or observed["reasoning_observed"] is not True or observed["finish_reason"] != "stop"
                or any(type(usage[key]) is not int or usage[key] <= 0 or usage[key] != observed[key]
                       for key in ("prompt_tokens", "completion_tokens"))):
            raise ValueError("Missing or conflicting Strata generation receipt")
        prompts += usage["prompt_tokens"]
        outputs += usage["completion_tokens"]
    if prompts != native["prompt_tokens"] or outputs != native["decode_timing"]["tokens"]:
        raise ValueError("Strata token totals do not match call evidence")


def collect_assessment(request, job, path, with_model, *, engine="llama.cpp"):
    """Collect the selected retained assessment result and its exact local evidence.

    Args:
        request: Owned workspace request callable.
        job: Fictional saved job identity.
        path: Retained observation output path.
        with_model: Whether native model use is admitted for this qualification.
        engine: Expected runtime for this workflow.

    Returns:
        Terminal assessment observation.
    """
    task = request("/api/fit/start", job)
    deadline = time.monotonic() + (2700 if with_model else 30)
    while True:
        terminal = request("/api/fit/status", task)
        if terminal["status"] != "running":
            break
        if time.monotonic() >= deadline:
            raise TimeoutError("The fit assessment did not finish within its qualification deadline")
        time.sleep(1)
    path.write_text(json.dumps(terminal), encoding="utf8")
    assert request("/api/fit/pending", {})["active"] is False
    if with_model:
        assert terminal["status"] == "complete" and terminal["saved"]
        assert terminal["job_id"] == job["id"] and re.fullmatch("[a-f0-9]{64}", terminal["input_digest"])
        fit = terminal["assessment"]
        native = fit["inference"]
        assert fit["model_identity_verified"] and native["stopped"] and native["engine"] == engine
        assert native["context_tokens"] == terminal["context_length"] == {"llama.cpp": 65_536, "Strata": 32_768}[engine]
        assert native["reasoning_effort"] == "xhigh" and native["verified_completions"] > 0
        assert native["profile_sha256"] == terminal["model_digest"]
        if engine == "Strata":
            validate_strata_calls(terminal)
    return terminal


def replay(folder):
    """Replay the independent frozen fit workflow in its owned qualification environment.

    Args:
        folder: Private qualification root.

    Returns:
        None; retains matching workflow and runtime observations.
    """
    config, _ = read_json(folder / "configuration.private.json", 16384)

    def open_workspace(log, observer):
        return workspace(folder, config, log, observer)

    replay_case(folder, open_workspace, {}, engine="llama.cpp", with_model=config["gpu_check"],
                check_licence=config.get("licence_control", False))


def replay_case(folder, open_workspace, report, *, engine, with_model, check_licence):
    """Run the same frozen inputs, grading, reopen and evidence changes across engines."""
    if not __debug__:
        raise RuntimeError("Qualification requires active assertions")
    data, truth, binding = frozen_case()
    licence_fact, revised_truth, control_digest = licence_control(truth, binding)
    if licence_fact in data["facts"]:
        raise ValueError("The changed licence must be absent from the baseline")
    listing = data["job"]["description"]
    report.update(complete=False, fixture=binding, teardown={})
    try:
        with open_workspace("assessment", report["teardown"]) as request:
            for fact in data["facts"]:
                assert request("/api/facts", {"text": fact})["id"]
            job = {"id": request("/api/jobs/add", data["job"])["id"]}
            assert request("/api/fit/read", job)["status"] == "missing"
            terminal = collect_assessment(request, job, folder / "terminal.private.json", with_model, engine=engine)
            report["status"] = terminal["status"]
            if not with_model:
                assert terminal["status"] == "failed" and terminal.get("assessment") is None
                assert request("/api/fit/read", job)["status"] == "missing"
            else:
                fit = terminal["assessment"]
                report["grade"] = grade(fit, truth, listing)
                report["inference"] = fit["inference"]
        with open_workspace("reopened", report["teardown"]) as request:
            saved = request("/api/fit/read", job)
            if with_model:
                assert saved["status"] == "current"
                for key in ("score", "score_range", "rubric", "scoring_basis"):
                    assert saved["assessment"][key] == fit[key]
                report["reopened_grade"] = grade(saved["assessment"], truth, listing)
                assert report["reopened_grade"] == report["grade"]
                changed = request("/api/facts", {"text": licence_fact})
                assert changed["id"]
                reread = request("/api/fit/read", job)
                assert reread == {"status": "stale"} and request("/api/fit/pending", {})["active"] is False
                report["after_new_licence_fact"] = reread["status"]
                if check_licence:
                    report["licence_control_sha256"] = control_digest
                    revised = collect_assessment(request, job, folder / "licence-terminal.private.json", True, engine=engine)
                    assert revised["input_digest"] != terminal["input_digest"]
                    assert revised["model_digest"] == terminal["model_digest"]
                    updated = request("/api/fit/read", job)
                    assert updated["status"] == "current"
                    report["licence_grade"] = grade(revised["assessment"], revised_truth, listing)
                    report["licence_inference"] = revised["assessment"]["inference"]
                    assert grade(updated["assessment"], revised_truth, listing) == report["licence_grade"]
                    assert report["licence_grade"]["passed"]
                assert report["grade"]["passed"]
            else:
                assert saved["status"] == "missing"
        report["complete"] = True
    finally:
        (folder / "fit.private.json").write_text(json.dumps(report, indent=2), encoding="utf8")


def main():
    """Run the explicitly selected native fit workflow qualification.

    Returns:
        None; preserves observed independent grading evidence.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, help="Verified extracted Windows package app directory")
    parser.add_argument("--model-directory", type=Path, help="Reviewed local GGUF pair for actual inference")
    parser.add_argument("--licence-control", action="store_true", help="Reassess after adding the frozen licence fact")
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("This qualification needs Windows")
    target = (REPO / "target").resolve(strict=True)
    if args.worker:
        folder = args.worker.resolve(strict=True)
        if (os.environ.get("SJS_FIT_QUALIFICATION") != "1" or folder.parent != target
                or not folder.name.startswith("native-fit-workflow-")):
            parser.error("Run this qualification through its process supervisor")
        replay(folder)
        return
    if not args.package:
        parser.error("--package is required")
    if args.licence_control and not args.model_directory:
        parser.error("--licence-control requires --model-directory")
    shell = shutil.which("pwsh") or shutil.which("powershell")
    if not shell:
        parser.error("The Windows build needs PowerShell")
    package = args.package.resolve(strict=True)
    model = args.model_directory.resolve(strict=True) if args.model_directory else None
    folder = Path(tempfile.mkdtemp(prefix="native-fit-workflow-", dir=target))
    print("Fit workflow qualification:", folder, flush=True)
    _, _, binding = frozen_case()
    reserve = 6 * GIB
    sources = source_snapshot(REPO)
    qualifier = {str(path.relative_to(REPO)): digest(path) for path in (
        Path(__file__).resolve(), REPO / "tools/qualify_headless.py",
        REPO / "tools/qualify_model_preferences.py", REPO / "tools/grade_fit_panel.py",
        FIXTURES / "workflow-licence-control.json",
    )}
    report = {"complete": False, "fixture": binding, "sources": sources, "qualifier": qualifier}
    env = {key: value for key, value in os.environ.items()
           if key.upper() not in {"CARGO_TARGET_DIR", "PYTHONOPTIMIZE", "CARGO_BUILD_TARGET"}}
    env.update(CARGO_BUILD_JOBS="2", CARGO_TERM_COLOR="never", SJS_FIT_QUALIFICATION="1",
               PSModuleAnalysisCachePath=str(folder / "ps-modules"))
    stage = "build"
    try:
        report[stage] = run(
            [shell, "-NoProfile", "-NonInteractive", "-File",
             str(REPO / "apps/web_app/scripts/build-windows.ps1"), "-Release"],
            env, folder / "build.private.log", 480, 8 * GIB, host_reserve_bytes=reserve,
        )
        if report[stage]["exit_code"] or source_snapshot(REPO) != sources:
            raise RuntimeError("The source-bound Windows build failed. See the private evidence.")
        config = prepare(folder, package, target / "release", model)
        config["licence_control"] = args.licence_control
        report["compiled_app_sha256"] = config["app_sha256"]
        (folder / "configuration.private.json").write_text(json.dumps(config), encoding="utf8")
        budget = 6 * GIB
        if model:
            budget = min(21, (available_physical_bytes() - reserve) // GIB) * GIB
            if budget < 20 * GIB:
                raise RuntimeError("The native fit qualification needs a 20 GiB job and 6 GiB host reserve")
        stage = "run"
        report[stage] = run(
            [sys.executable, "-B", __file__, "--worker", str(folder)],
            env, folder / "controller.private.log",
            (5520 if args.licence_control else 2820) if model else 120, budget, host_reserve_bytes=reserve,
        )
        result = folder / "fit.private.json"
        if report["run"]["exit_code"] or not result.is_file() or not json.loads(result.read_bytes())["complete"]:
            raise RuntimeError("Fit qualification failed. See the private evidence.")
        if (source_snapshot(REPO) != sources or frozen_case()[2] != binding
                or any(digest(REPO / path) != sha for path, sha in qualifier.items())
                or digest(folder / "SmartJobseeker.exe") != config["app_sha256"]):
            raise RuntimeError("Fit qualification inputs or executable changed")
        report.update(complete=True, result_sha256=digest(result))
    except QualificationInterrupted as error:
        report[stage] = error.result
        raise
    finally:
        (folder / "result.private.json").write_text(json.dumps(report, indent=2), encoding="utf8")


if __name__ == "__main__":
    main()
