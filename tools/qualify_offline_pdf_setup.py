"""Exercise PDF tool setup with HTTPS blocked for a disposable Windows app copy."""

import argparse
import json
from pathlib import Path
import shutil

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_workspace_backup import digest, require, verify_installed_pdf_setup

START = "/api/pdf-setup/start"
PENDING = "/api/pdf-setup/pending"
STATUS = "/api/pdf-setup/status"
ROUTES = {START, PENDING, STATUS}


def qualify(installed_program, fixture_root):
    """Prove a fresh PDF setup failure and packaged recovery across restart.

    Args:
        installed_program: Verified executable in the disposable standard-user install.
        fixture_root: New directory whose SmartJobseeker.exe HTTPS is blocked by
            the enclosing Windows qualification driver.

    Returns:
        A receipt identifying the program bytes, the failed setup cleanup,
        the verified packaged interpreter and both listener closures.

    Raises:
        RuntimeError: The app fails to demonstrate an expected setup outcome.
        OSError: A required program or Python file cannot be copied or read.
    """
    fixture_root.mkdir()
    executable = fixture_root / "SmartJobseeker.exe"
    shutil.copy2(installed_program, executable)
    for dll in installed_program.parent.glob("*.dll"):
        shutil.copy2(dll, fixture_root / dll.name)
    packaged = installed_program.parent / "dependencies" / "python"
    restored = fixture_root / "dependencies" / "python"
    python_hash = digest(packaged / "python.exe")
    program_hash = digest(executable)
    require(program_hash == digest(installed_program), "The offline copy differs from the installed program")

    env = private_environment(fixture_root, fixture_root / "workspace")
    control = Path(env["APPDATA"]) / "smart-job-seeker-control"
    pointer = control / "pdf-runtime.json"
    runtimes = control / "pdf-runtimes"
    teardown = {}
    with headless_workspace(executable, fixture_root, env, "download_blocked", teardown, ROUTES) as request:
        task = request(START, {"python": "", "repair": False})["task_id"]
        require(request(PENDING, {})["task_id"] == task, "The blocked setup task cannot be recovered")
        result = wait_for_report(request, STATUS, task, timeout=80)
        error = result.get("error", "")
        require(result["status"] == "failed" and "Could not download python:" in error
                and "Retry setup when connectivity is restored." in error,
                "The blocked download did not give an actionable setup failure")
        require(request(STATUS, {"task_id": task}) == result, "Failed setup terminal replay changed")
        require(not pointer.exists() and runtimes.is_dir() and not any(runtimes.iterdir()),
                "Failed setup left an activation pointer or staged runtime")

    shutil.copytree(packaged, restored)
    python = restored / "python.exe"
    require(digest(python) == python_hash, "The restored interpreter differs from the package")
    with headless_workspace(executable, fixture_root, env, "after_restart", teardown, ROUTES) as request:
        verify_installed_pdf_setup(request, python)
        require(not pointer.exists() and not any(runtimes.iterdir()),
                "Using packaged tools published an unexpected managed copy")
    return {
        "executable_sha256": program_hash,
        "packaged_python_sha256": python_hash,
        "retryable_failure": True,
        "clean_failed_setup": True,
        "restarted_before_retry": True,
        "reused_packaged_python": True,
        "teardown": teardown,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--installed-program", required=True, type=Path)
    parser.add_argument("--fixture-root", required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(qualify(args.installed_program.resolve(strict=True), args.fixture_root.resolve())))
