"""Replay the frozen district-heating assessment through the compiled native app."""

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

from grade_fit_panel import read_json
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
    binding, _ = read_json(FIXTURES / "workflow-binding.json", 1024)
    data, data_sha = read_json(FIXTURES / "workflow-input.json", 16384)
    truth, truth_sha = read_json(FIXTURES / "workflow-truth.json", 16384)
    if binding != {"input": data_sha, "truth": truth_sha}:
        raise ValueError("The frozen fit case and independent truth changed")
    return data, truth, binding


def grade(assessment, truth, listing):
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


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, request, file, code, message, headers, new_url):
        return None


@contextmanager
def workspace(folder, config, log, observer):
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith(("WAYPOINT_", "LLAMA_ARG_", "GGML_"))}
    for key, name in {"APPDATA": "appdata", "LOCALAPPDATA": "localappdata",
                      "USERPROFILE": "profile", "TEMP": "temp", "TMP": "temp"}.items():
        location = folder / name
        location.mkdir(exist_ok=True)
        env[key] = str(location)
    env.update(WAYPOINT_WORKSPACE_DIR=str(folder / "workspace"), WAYPOINT_PDF_PYTHON=config["python"])
    with (folder / f"{log}.private.log").open("xb") as stderr, subprocess.Popen(
        [str(folder / "SmartJobseeker.exe"), "--headless"], cwd=folder, env=env,
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr,
        creationflags=subprocess.CREATE_NO_WINDOW,
    ) as child:
        port = None
        try:
            opening, ready = child.stdout.readline(512), child.stdout.readline(512)
            match = re.fullmatch(rb"Smart Jobseeker: http://127\.0\.0\.1:(\d+)/#([a-f0-9]{64})\r?\n", ready)
            if not opening.startswith(b"Smart Jobseeker opening: ") or not match:
                raise RuntimeError("The private fit workspace did not start")
            port, token = (item.decode("ascii") for item in match.groups())
            origin = f"http://127.0.0.1:{port}"
            opener = build_opener(ProxyHandler({}), NoRedirect())
            headers = {"Origin": origin, "X-Workspace-Token": token, "Content-Type": "application/json"}

            def request(route, data):
                if route not in ROUTES:
                    raise ValueError("Outside the fictional fit workflow")
                with opener.open(Request(origin + route, json.dumps(data).encode(), headers), timeout=15) as reply:
                    raw = reply.read(2**20 + 1)
                    if reply.status != 200 or len(raw) > 2**20:
                        raise RuntimeError(f"Unexpected response from {route}")
                    return json.loads(raw)

            yield request
        finally:
            child.stdin.close()
            try:
                exit_code = child.wait(timeout=30)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait(timeout=5)
                raise
            with socket.socket() as probe:
                probe.settimeout(1)
                closed = port is not None and probe.connect_ex(("127.0.0.1", int(port))) != 0
            observer[log] = {"app_exit_code": exit_code, "workspace_listener_closed": closed}
            if exit_code or not closed:
                raise RuntimeError("The fit workspace did not shut down cleanly")


def replay(folder):
    config, _ = read_json(folder / "configuration.private.json", 16384)
    data, truth, binding = frozen_case()
    report = {"complete": False, "fixture": binding, "teardown": {}}
    try:
        with workspace(folder, config, "assessment", report["teardown"]) as request:
            for fact in data["facts"]:
                assert request("/api/facts", {"text": fact})["id"]
            job = {"id": request("/api/jobs/add", data["job"])["id"]}
            assert request("/api/fit/read", job)["status"] == "missing"
            task = request("/api/fit/start", job)
            deadline = time.monotonic() + (2700 if config["gpu_check"] else 30)
            while True:
                terminal = request("/api/fit/status", task)
                if terminal["status"] != "running":
                    break
                if time.monotonic() >= deadline:
                    raise TimeoutError("The fit assessment did not finish within its qualification deadline")
                time.sleep(1)
            (folder / "terminal.private.json").write_text(json.dumps(terminal), encoding="utf8")
            report["status"] = terminal["status"]
            if not config["gpu_check"]:
                assert terminal["status"] == "failed" and terminal.get("assessment") is None
                assert request("/api/fit/read", job)["status"] == "missing"
            else:
                assert terminal["status"] == "complete" and terminal["saved"]
                assert terminal["job_id"] == job["id"] and re.fullmatch("[a-f0-9]{64}", terminal["input_digest"])
                fit = terminal["assessment"]
                native = fit["inference"]
                assert fit["model_identity_verified"] and native["stopped"] and native["engine"] == "llama.cpp"
                assert native["context_tokens"] == terminal["context_length"] == 65_536
                assert native["reasoning_effort"] == "xhigh" and native["verified_completions"] > 0
                assert native["profile_sha256"] == terminal["model_digest"]
                report["grade"] = grade(fit, truth, data["job"]["description"])
            assert request("/api/fit/pending", {})["active"] is False
        with workspace(folder, config, "reopened", report["teardown"]) as request:
            saved = request("/api/fit/read", job)
            if config["gpu_check"]:
                assert saved["status"] == "current"
                for key in ("score", "score_range", "rubric", "scoring_basis"):
                    assert saved["assessment"][key] == fit[key]
                assert report["grade"]["passed"]
            else:
                assert saved["status"] == "missing"
        report["complete"] = True
    finally:
        (folder / "fit.private.json").write_text(json.dumps(report, indent=2), encoding="utf8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, help="Verified extracted Windows package app directory")
    parser.add_argument("--model-directory", type=Path, help="Reviewed local GGUF pair for actual inference")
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
        Path(__file__).resolve(), REPO / "tools/qualify_model_preferences.py", REPO / "tools/grade_fit_panel.py",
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
            2820 if model else 120, budget, host_reserve_bytes=reserve,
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
