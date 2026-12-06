"""Measure an independently labelled public-advertisement cohort without employer requests."""

import argparse
import hashlib
import json
from pathlib import Path
import tempfile

from qualify_duplicate_review import collect_review_queue, executable_digest, require
from qualify_headless import headless_workspace, private_environment


ROUTES = {"/api/jobs/add", "/api/state", "/api/duplicates/review-page"}
LABELS = ("likely_same_advertisement", "separate_advertisements", "unresolved")
LISTING_FIELDS = {"url", "title", "employer", "location", "description", "requisition_id"}


def validate_corpus(corpus):
    """Validate the private, frozen advertisement and pair-label input.

    Args:
        corpus: Decoded schema-1 input with listing aliases and pair labels.

    Returns:
        The listings and unordered labels indexed by sorted alias pairs.

    Raises:
        RuntimeError: Incomplete, contradictory or malformed cohort.
    """
    require(isinstance(corpus, dict) and type(corpus.get("schema_version")) is int and
            corpus["schema_version"] == 1, "Invalid corpus schema")
    listings = corpus.get("listings")
    require(isinstance(listings, dict) and len(listings) >= 2, "At least two listings are required")
    urls = set()
    for alias, listing in listings.items():
        require(isinstance(alias, str) and bool(alias.strip()), "Invalid listing alias")
        require(isinstance(listing, dict) and set(listing) <= LISTING_FIELDS,
                "Unexpected listing fields")
        require(all(isinstance(value, str) for value in listing.values()), "Invalid listing text")
        require(all(listing.get(key, "").strip() for key in ("url", "title", "employer")),
                "Missing listing identity")
        require(listing["url"] not in urls, "The cohort uses the same listing URL twice")
        urls.add(listing["url"])
    labels = {}
    rows = corpus.get("pairs")
    require(isinstance(rows, list) and bool(rows), "No independent pair labels")
    for row in rows:
        require(isinstance(row, dict) and set(row) == {"left", "right", "label", "basis"},
                "Invalid pair label fields")
        left, right = row["left"], row["right"]
        require(isinstance(left, str) and isinstance(right, str) and
                left != right and left in listings and right in listings, "Invalid pair endpoints")
        require(row["label"] in LABELS and isinstance(row["basis"], str) and row["basis"].strip(),
                "Pair needs a supported label and independent evidence basis")
        key = tuple(sorted((left, right)))
        require(key not in labels, "A pair has more than one label")
        labels[key] = row
    return listings, labels


def measure_queue(queue, aliases, labels):
    """Summarize observed proposals without treating uncertain identity as truth.

    Args:
        queue: Symmetric review observations keyed by saved job ID pairs.
        aliases: Mapping of saved job IDs to frozen listing aliases.
        labels: Independent pair labels keyed by sorted alias pairs.

    Returns:
        Per-label counts, labelled outcomes and any unlabelled proposals.
    """
    observed = {tuple(sorted(aliases[job] for job in pair)): record for pair, record in queue.items()}
    require(all(pair["status"] == "pending" for pair in observed.values()),
            "A pair was decided automatically")
    summary = {label: {"examined": 0, "proposed": 0} for label in LABELS}
    cases = []
    for key, row in labels.items():
        proposed = key in observed
        counts = summary[row["label"]]
        counts["examined"] += 1
        counts["proposed"] += proposed
        cases.append({**row, "proposed": proposed,
                      "reason": observed[key]["reason"] if proposed else None})
    unlabelled = [{"left": left, "right": right, "reason": observed[left, right]["reason"]}
                  for left, right in sorted(observed.keys() - labels.keys())]
    return {"summary": summary, "cases": cases, "unlabelled_proposals": unlabelled, "review_workload": {
        "unique_pairs": len(observed), "labelled_pairs": len(observed.keys() & labels.keys()),
        "unlabelled_pairs": len(observed.keys() - labels.keys()),
    }}


def qualify(executable, listings, labels, folder):
    """Read the full local review queue before and after overlapping imports and reopen.

    Args:
        executable: Exact compiled workspace executable.
        listings: Validated public listing fields keyed by independent aliases.
        labels: Validated independent pair labels.
        folder: Private, disposable qualification root.

    Returns:
        Exact queue measurements, index coverage and teardown observations.
    """
    env = private_environment(folder, folder / "Public advertisement study")
    teardown = {}
    aliases = {}
    with headless_workspace(executable, folder, env, "saved", teardown, ROUTES) as send:
        for alias, listing in listings.items():
            result = send("/api/jobs/add", listing)
            require(not result["existing"] and result["id"] not in aliases, "Distinct listings shared an identity")
            aliases[result["id"]] = alias
        state = send("/api/state", method="GET")
        coverage = state["duplicate_coverage"]
        require(coverage["pending"] == coverage["bounded"] == 0 and
                coverage["total"] == len(state["jobs"]) == len(listings), "Incomplete duplicate index")
        queue = collect_review_queue(send, aliases)
        report = measure_queue(queue, aliases, labels)
        for job, alias in reversed(list(aliases.items())):
            result = send("/api/jobs/add", listings[alias])
            require(result["existing"] and result["id"] == job, "Overlapping intake changed the listing identity")
        require(queue == collect_review_queue(send, aliases), "Overlapping intake changed the review queue")

    with headless_workspace(executable, folder, env, "reopened", teardown, ROUTES) as send:
        state = send("/api/state", method="GET")
        require({row["job"]["id"] for row in state["jobs"]} == aliases.keys(), "Saved listing identities changed")
        require(state["duplicate_coverage"] == coverage, "Duplicate index coverage changed")
        require(queue == collect_review_queue(send, aliases), "The review queue changed after reopening")
    return {**report, "coverage": coverage, "overlapping_intake_retained": len(aliases),
            "reopened": True, "teardown": teardown}


def main():
    """Run the loopback-only qualification from a private frozen corpus.

    Returns:
        None; records a new private JSON receipt.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True)
    parser.add_argument("--corpus", type=Path, required=True, help="Private schema-1 labelled study")
    parser.add_argument("--receipt", type=Path, required=True, help="New private JSON receipt")
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    if not executable.is_file() or args.receipt.exists():
        parser.error("Use an existing executable and a new receipt path")
    raw = args.corpus.read_bytes()
    listings, labels = validate_corpus(json.loads(raw))
    binary_sha256 = executable_digest(executable)
    with tempfile.TemporaryDirectory(prefix="waypoint-public-duplicate-review-") as scratch:
        receipt = qualify(executable, listings, labels, Path(scratch))
    require(executable_digest(executable) == binary_sha256 and args.corpus.read_bytes() == raw,
            "The executable or frozen corpus changed during qualification")
    receipt.update(schema_version=1, corpus_sha256=hashlib.sha256(raw).hexdigest(), binary_sha256=binary_sha256)
    args.receipt.parent.mkdir(parents=True, exist_ok=True)
    with args.receipt.open("x", encoding="utf-8") as output:
        json.dump(receipt, output, ensure_ascii=False, indent=2)
        output.write("\n")
    print(json.dumps({key: receipt[key] for key in ("summary", "review_workload", "reopened")}))


if __name__ == "__main__":
    main()
