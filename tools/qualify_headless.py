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
        """Retain a scoped unexpected workspace response diagnostic.

        Args:
            status: Observed HTTP status.
            method: Requested method.
            route: Requested route.
            code: Optional server diagnostic code.

        Returns:
            None; initializes the exception and retained status/code.
        """
        detail = f" ({code})" if code else ""
        super().__init__(f"Unexpected HTTP {status}{detail} or response size for {method} {route}")
        self.status = status
        self.code = code


def private_environment(folder, workspace):
    """Direct a fictional application to its own profile, storage and scratch.

    Args:
        folder: Existing parent for the disposable profile and temp directories.
        workspace: Workspace path to give the child, creating it on startup.

    Returns:
        A child environment with private directories and no inherited app overrides.
    """
    env = {key: value for key, value in os.environ.items()
           if not key.upper().startswith(("WAYPOINT_", "LLAMA_ARG_", "GGML_", "SJS_STRATA_"))}
    for key, name in {"APPDATA": "appdata", "LOCALAPPDATA": "localappdata",
                      "USERPROFILE": "profile", "TEMP": "temp", "TMP": "temp"}.items():
        location = folder / name
        location.mkdir(exist_ok=True)
        env[key] = str(location)
    env["WAYPOINT_WORKSPACE_DIR"] = str(workspace)
    return env


def wait_for_report(request, route, task, *, timeout=40):
    """Find the terminal response for an owned task.

    Args:
        request: Authenticated workspace request function.
        route: Status route for this task owner.
        task: Exact task ID given to that status route.
        timeout: Polling budget in seconds, excluding an in-progress request.

    Returns:
        The first response whose status is no longer running.

    Raises:
        RuntimeError: No terminal response arrived within the polling budget.
    """
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        report = request(route, {"task_id": task})
        if report["status"] != "running":
            return report
        time.sleep(.25)
    raise RuntimeError(f"No final report from {route}")


def ready_address(child, output, *, wait_for_workspace):
    """Consume one announcement without reading past the line boundary.

    Args:
        child: The process that owns the loopback listener.
        output: Binary stream reading the child's private startup log.
        wait_for_workspace: Read the second stage when true, the opening
            listener otherwise. The caller compares both identities.

    Returns:
        An integer loopback port and the workspace token from the announcement.

    Raises:
        RuntimeError: The process exits or fails to announce the requested stage.
    """
    # Encrypted schema creation on a busy mechanical disk can outlast the
    # listener deadline. The caller's outer Job deadline always applies.
    deadline = time.monotonic() + (120 if wait_for_workspace else 30)
    received = bytearray()
    prefix = b"Smart Jobseeker: " if wait_for_workspace else b"Smart Jobseeker opening: "
    announced = re.compile(prefix + rb"http://127\.0\.0\.1:([1-9]\d{0,4})/#([a-f0-9]{64})\r?\n")
    while len(received) < 65536 and time.monotonic() < deadline:
        received.extend(output.readline(65536 - len(received)))
        if received.endswith(b"\n"):
            match = announced.fullmatch(received)
            if not match or int(match[1]) > 65535:
                raise RuntimeError("Invalid private workspace announcement")
            return int(match[1]), match[2].decode("ascii")
        if child.poll() is not None:
            break
        time.sleep(.025)
    stage = "workspace readiness" if wait_for_workspace else "its loopback listener"
    raise RuntimeError(f"The private workspace failed to announce {stage}")


@contextmanager
def headless_workspace(executable, folder, env, log, observer, routes, *,
                       wait_for_workspace=True):
    """Run the local app and record its process and listener teardown.

    Args:
        executable: Path of the compiled application to launch.
        folder: Existing directory for private process files.
        env: Child environment, usually produced by `private_environment`.
        log: Unique stderr basename and key for the teardown receipt.
        observer: Dictionary that receives the child exit code and listener state.
        routes: Exact routes the caller may request from this owned loopback app.
        wait_for_workspace: Wait for full workspace readiness before yielding.

    Yields:
        An authenticated request function for the started application.

    Raises:
        RuntimeError: The app does not open or fails to shut down normally.
        subprocess.TimeoutExpired: A program that misses its graceful exit deadline.
    """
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
                    port, token = ready_address(child, output, wait_for_workspace=False)
                    if wait_for_workspace and ready_address(child, output, wait_for_workspace=True) != (port, token):
                        raise RuntimeError("The private workspace changed listener identity during startup")
                origin = f"http://127.0.0.1:{port}"

                def request(route, data=None, *, method="POST", raw=False, headers=None,
                            expected_status=200, max_bytes=2**20):
                    """Send an authenticated request to an allowed loopback route.

                    Args:
                        route: Exact path from the qualifier's allowed route set.
                        data: JSON input, raw bytes or no request body.
                        method: HTTP request method.
                        raw: Return bytes when true and decoded JSON otherwise.
                        headers: Additional request headers.
                        expected_status: HTTP status the fixture expects.
                        max_bytes: Maximum number of response bytes to accept.

                    Returns:
                        The complete response bytes or decoded JSON.

                    Raises:
                        ValueError: The path is not allowed or JSON is invalid.
                        UnexpectedWorkspaceResponse: The status or size differs.
                    """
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
                timeout_error = None
                try:
                    child.wait(timeout=30)
                except subprocess.TimeoutExpired as error:
                    timeout_error = error
                    child.kill()
                    child.wait(timeout=5)
                finally:
                    with socket.socket() as probe:
                        probe.settimeout(1)
                        closed = port is not None and probe.connect_ex(("127.0.0.1", port)) != 0
                    result = {"app_exit_code": child.returncode, "workspace_listener_closed": closed}
                    if timeout_error is not None:
                        result["forced_stop"] = True
                    observer[log] = result
                if timeout_error is not None:
                    raise timeout_error
                if port is not None and (child.returncode or not closed):
                    raise RuntimeError("The app process or its listener did not close")
