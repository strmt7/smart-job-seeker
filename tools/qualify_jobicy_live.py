"""Check one anonymous Jobicy search and status batch through the compiled app."""

import argparse
from collections import Counter
import json
from pathlib import Path
import tempfile

from qualify_headless import headless_workspace, private_environment, wait_for_report
from qualify_rehearsal import digest

KEYWORD = "data engineer"
ROUTES = {"/api/discover/start", "/api/discover/status", "/api/jobicy-status/start",
          "/api/jobicy-status/poll", "/api/state"}


def saved_listings(request):
    """Read saved listing identities and recorded Jobicy availability from the compiled workspace.

    Args:
        request: Owned workspace request callable.

    Returns:
        Mapping of saved job IDs to listing and observed status.
    """
    return {row["job"]["id"]: (row["job"], row.get("jobicy_status"))
            for row in request("/api/state", method="GET")["jobs"]
            if row["job"]["source"] == "jobicy" and row.get("jobicy_status_supported") is True}


def qualify(executable, scratch, receipt):
    """Collect the explicitly admitted public Jobicy qualification and saved-result observations.

    Args:
        executable: Exact compiled app.
        scratch: Private qualification root.
        receipt: Mutable qualification receipt.

    Returns:
        None; records the limited explicitly selected provider observations.
    """
    env = private_environment(scratch, scratch / "Public listing sample")
    with headless_workspace(executable, scratch, env, "search", receipt["teardown"], ROUTES) as request:
        task = request("/api/discover/start", {"targets": [{"source": "jobicy", "board": KEYWORD}]})
        result = wait_for_report(request, "/api/discover/status", task["task_id"])
        if result["status"] != "complete" or result.get("cancelled") is not False:
            raise RuntimeError("The Jobicy search did not complete")
        [board] = result["history"]
        [source] = board["coverage"]["sources"]
        receipt["feed"] = {key: source[key] for key in ("state", "results")}
        if source["state"] != "ok" or not 1 <= source["results"] <= 50:
            raise RuntimeError(f"The native Jobicy feed reported {source['state']}")
        listings = saved_listings(request)
        if len(listings) != source["results"]:
            raise RuntimeError("The saved listing count differs from the feed report")
        task = request("/api/jobicy-status/start", {"id": next(iter(listings))})
        if task["listings"] != len(listings):
            raise RuntimeError("The status batch did not include all saved listings")
        status = wait_for_report(request, "/api/jobicy-status/poll", task["task_id"])
        receipt["availability"] = {key: status.get(key) for key in ("status", "listings", "updated")}
        if status["status"] != "complete" or status["updated"] != len(listings):
            raise RuntimeError("The native Jobicy status request did not save a complete batch")
        checked = saved_listings(request)
        before = {key: job for key, (job, _) in listings.items()}
        if {key: job for key, (job, _) in checked.items()} != before:
            raise RuntimeError("The availability check changed a saved listing")
        counts = Counter()
        for _, observed in checked.values():
            if (not observed or observed["status"] not in ("open", "closed", "unknown")
                    or type(observed["checked_at"]) is not int or observed["checked_at"] <= 0):
                raise RuntimeError("The saved availability observations are invalid")
            counts[observed["status"]] += 1
        receipt["observations"] = dict(counts)
    with headless_workspace(executable, scratch, env, "reopen", receipt["teardown"], ROUTES) as request:
        if saved_listings(request) != checked:
            raise RuntimeError("The original listings and status observations did not reopen")


def main():
    """Parse the explicitly authorized public Jobicy qualification.

    Returns:
        Zero if the bounded receipt qualifies, one otherwise.

    Raises:
        SystemExit: Invalid or unapproved live-check arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--check-public-provider", action="store_true", required=True,
                        help="Allow one live search and one status request. Leave an hour between runs.")
    executable = parser.parse_args().executable.resolve(strict=True)
    receipt = {"qualified": False, "executable_sha256": digest(executable), "teardown": {}}
    with tempfile.TemporaryDirectory(prefix="waypoint-public-availability-") as folder:
        try:
            qualify(executable, Path(folder), receipt)
            receipt["qualified"] = True
        except (RuntimeError, ValueError, OSError, KeyError) as error:
            receipt["error"] = str(error)
    print(json.dumps(receipt))
    return 0 if receipt["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
