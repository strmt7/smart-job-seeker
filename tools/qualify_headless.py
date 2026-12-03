"""Loopback-only transport and lifecycle for fictional compiled-app qualifications."""

from contextlib import contextmanager
import http.client
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import tempfile
import time


class UnexpectedWorkspaceResponse(RuntimeError):
    def __init__(self, status, method, route, code):
        detail = f" ({code})" if code else ""
        super().__init__(f"Unexpected HTTP {status}{detail} or response size for {method} {route}")
        self.status = status
        self.code = code


def private_environment(folder, workspace):
    """Direct a fictional application to its own profile, storage and scratch."""
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith(("WAYPOINT_", "LLAMA_ARG_", "GGML_"))}
    for key, name in {"APPDATA": "appdata", "LOCALAPPDATA": "localappdata",
                      "USERPROFILE": "profile", "TEMP": "temp", "TMP": "temp"}.items():
        location = folder / name
        location.mkdir(exist_ok=True)
        env[key] = str(location)
    env["WAYPOINT_WORKSPACE_DIR"] = str(workspace)
    return env


def wait_for_report(request, route, task, *, timeout=40):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        report = request(route, {"task_id": task})
        if report["status"] != "running":
            return report
        time.sleep(.25)
    raise RuntimeError(f"No final report from {route}")


def ready_address(child, output, *, wait_for_workspace=True):
    """Read the child's loopback address at the requested startup stage."""
    deadline = time.monotonic() + 30
    received = bytearray()
    prefix = b"Smart Jobseeker: " if wait_for_workspace else b"Smart Jobseeker opening: "
    announced = re.compile(rb"(?m)^" + prefix + rb"http://127\.0\.0\.1:(\d+)/#([a-f0-9]{64})\r?\n")
    while len(received) < 65536 and time.monotonic() < deadline:
        received.extend(output.read(65536 - len(received)))
        match = announced.search(received)
        if match and received.startswith(b"Smart Jobseeker opening: "):
            return int(match[1]), match[2].decode("ascii")
        if child.poll() is not None:
            break
        time.sleep(.025)
    raise RuntimeError("The private workspace failed to announce its loopback listener")


@contextmanager
def headless_workspace(executable, folder, env, log, observer, routes, *,
                       wait_for_workspace=True):
    """Run the local app and observe its listener through startup and teardown."""
    with tempfile.TemporaryDirectory(dir=folder) as scratch:
        startup = Path(scratch) / "startup.private.log"
        with (
            startup.open("xb") as stdout,
            (folder / f"{log}.private.log").open("xb") as stderr,
            subprocess.Popen(
                [str(executable), "--headless"], cwd=folder, env=env,
                stdin=subprocess.PIPE, stdout=stdout, stderr=stderr,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            ) as child,
        ):
            port = None
            try:
                with startup.open("rb") as output:
                    port, token = ready_address(child, output,
                                                wait_for_workspace=wait_for_workspace)
                origin = f"http://127.0.0.1:{port}"

                def request(route, data=None, *, method="POST", raw=False, headers=None,
                            expected_status=200, max_bytes=2**20):
                    """Send one allowed request to the owned loopback listener."""
                    if route not in routes:
                        raise ValueError("Request outside this fictional qualification")
                    payload = data
                    if data is not None and not isinstance(data, bytes):
                        payload = json.dumps(data).encode()
                    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
                    try:
                        connection.request(method, route, payload, {
                            "Content-Type": "application/json", **(headers or {}),
                            "Origin": origin, "X-Workspace-Token": token,
                        })
                        response = connection.getresponse()
                        body = response.read(max_bytes + 1)
                        if response.status != expected_status or len(body) > max_bytes:
                            code = None
                            if response.status >= 400 and len(body) <= max_bytes:
                                try:
                                    error = json.loads(body)
                                    if isinstance(error, dict) and isinstance(error.get("code"), str):
                                        code = error["code"]
                                except (UnicodeDecodeError, json.JSONDecodeError):
                                    pass
                            raise UnexpectedWorkspaceResponse(response.status, method, route, code)
                        return body if raw else json.loads(body)
                    finally:
                        connection.close()

                yield request
            finally:
                child.stdin.close()
                try:
                    code = child.wait(timeout=30)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait(timeout=5)
                    raise
                with socket.socket() as probe:
                    probe.settimeout(1)
                    closed = port is not None and probe.connect_ex(("127.0.0.1", port)) != 0
                observer[log] = {"app_exit_code": code, "workspace_listener_closed": closed}
                if port is not None and (code or not closed):
                    raise RuntimeError("The app process or its listener did not close")
