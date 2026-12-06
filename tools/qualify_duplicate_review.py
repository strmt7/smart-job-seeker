"""Qualify saved-job comparison and retained application history on CPU."""

import argparse
import hashlib
import json
from pathlib import Path
import string
import tempfile

from qualify_headless import headless_workspace, private_environment
from qualify_rehearsal import fictional_pdf

ROUTES = {
    "/api/jobs/add", "/api/shortlist", "/api/jobs/visibility", "/api/state",
    "/api/duplicates/review-page", "/api/duplicates/select-pair", "/api/duplicates/decide",
    "/api/documents/upload", "/api/email-draft", "/api/attempts/list", "/api/attempts/email-draft",
}
KINDS = ("duplicate", "variant", "repost", "distinct")


def require(condition, message):
    """Require one expected fictional qualification condition.

    Args:
        condition: Observed boolean condition.
        message: Failure diagnostic.

    Returns:
        None when the condition holds.
    """
    if not condition:
        raise RuntimeError(message)


def shared_pair(pair, counterpart):
    """Return the common pair observation after validating its expected counterpart.

    Args:
        pair: Saved pair response.
        counterpart: Expected second saved job.

    Returns:
        Pair observation excluding its view-specific counterpart.
    """
    if "other" in pair:
        other = pair["other"]
        require(isinstance(other, dict) and other.get("id") == counterpart,
                "The review response showed the wrong counterpart")
    # The same saved decision carries different listing metadata on each side.
    return {key: value for key, value in pair.items() if key != "other"}


def executable_digest(path):
    """Fingerprint the exact compiled executable used by qualification.

    Args:
        path: Existing app executable.

    Returns:
        SHA-256 hex digest.
    """
    with path.open("rb") as binary:
        return hashlib.file_digest(binary, "sha256").hexdigest()


def build_cases():
    """Build the authored fictional duplicate-review case collection.

    Returns:
        Independent expected case descriptors.
    """
    roles = [
        ('Occupational Therapist', 'Pediatric Occupational Therapist', 'Belfast'),
        ('Assistant Planner', 'Town Planning Assistant', 'Cork'),
        ('Analyste de données', 'Analyste données et systèmes', 'Montréal'),
        ('Embedded Systems Engineer', 'Firmware Development Engineer', 'Copenhagen'),
        ('Civil Design Engineer', 'Infrastructure Civil Engineer', 'Bristol'),
        ('Backend Engineer', 'Ingenieur für Backend-Dienste', 'Berlin'),
        ('Payroll Specialist', 'Payroll Specialist', 'Wellington'),
        ('Public Health Analyst', 'Applied Public Health Analyst', 'Nantes'),
        ('Energy Performance Engineer', 'Building Energy Consultant', 'Graz'),
        ('Warehouse Lead', 'Warehouse Operations Lead', 'Toronto'),
        ('Logistics Coordinator', 'Operations and Logistics Coordinator', 'Perth'),
        ('RF Design Engineer', 'Radio Frequency Design Engineer', 'Toulouse'),
        ('Senior Research Associate', 'Clinical Study Associate', 'Lyon'),
        ('Program Manager', 'Programme Manager', 'Edinburgh'),
        ('Geospatial Analyst', 'Geographic Information Systems Analyst', 'Athens'),
        ('Data Protection Specialist', 'Records and Privacy Specialist', 'Brussels'),
        ('Nurse II', 'Nurse 2', 'Dundee'),
        ('Ingénieur en électronique', 'Concepteur électronique', 'Québec'),
        ('Business Development Lead', 'Lead Commercial Partnerships', 'Namur'),
        ('Student Support Officer', 'Student Services Officer', 'Cardiff'),
        ('R&D Engineer', 'Research and Development Engineer', 'Galway'),
        ('Mechanical Engineer', 'Mechanical Engineering', 'Leeds'),
        ('Finance Officer', 'Financial Operations Officer', 'Auckland'),
        ('Test Automation Engineer', 'Automated Test Development Engineer', 'Tallinn'),
        ('Physical Design Engineer', 'IC Physical Design Specialist', 'Grenoble'),
        ('Accessibility Lead', 'Digital Inclusive Design Lead', 'Helsinki'),
    ]
    descriptions = [
        (
            'Work with a cross-disciplinary delivery team to document outcomes, prioritise new requests, and '
            'review the monthly progress against the agreed service plan. Prepare practical evidence for each '
            'decision and update the operations lead on agreed actions.'
        ),
        (
            'The role supports evaluation and delivery on a small project team. Duties include reviewing the '
            'service evidence, planning monthly work, documenting decisions, coordinating changes with '
            'partners, and producing clear updates for leaders and programme owners.'
        ),
        (
            'Support regional training sessions and manage the shared workshop inventory. Prepare monthly '
            'forecasts, reconcile purchase orders, test new materials and supervise session delivery alongside '
            'local coordinators at the regional site.'
        ),
        (
            'Maintain technical reference material, verify measurements, review incoming requests, prepare '
            'project estimates and create practical reporting guidance. The group collaborates with partner '
            'teams and meets weekly to discuss release decisions.'
        ),
    ]
    cases = []
    for kind in KINDS:
        for index, (role, alternate, city) in enumerate(roles):
            case_id = f'{kind}-{index + 1:02}'
            suffix = string.ascii_uppercase[index] + string.ascii_uppercase[-1 - index]
            company = f'Fictional{kind.title()}{suffix}'
            code = f'VAC-{kind.upper()}-{index + 200}'
            body = descriptions[index % len(descriptions)]
            left = dict(title=role, employer=company, location=city,
                        description=body, requisition_id=code)
            if kind == 'duplicate':
                right = {**left, 'employer': company + (' LLC' if index % 2 else ' Ltd')}
                if index % 3 == 0:
                    right['title'] = f'{role} – {city}'
            elif kind == 'variant':
                right = dict(title=alternate, employer=company, location=city,
                             requisition_id=f'MIRROR-{index + 200}',
                             description=body if index % 3 else descriptions[1])
                if index % 4 == 2:
                    right['title'] += f' ({city})'
            elif kind == 'repost':
                right = {**left, 'requisition_id': f'NEW-{index + 500}',
                         'description': 'A new hiring round opens an additional vacancy. ' + body}
            else:
                right = {**left, 'description': descriptions[(index + 2) % len(descriptions)],
                         'requisition_id': f'OTHER-{index + 500}'}
                if index % 2:
                    right.update(employer='OtherFictional' + suffix,
                                 location='Fictional remote office', requisition_id=code)
            left['url'] = f'https://example.invalid/fixture/{case_id}/first'
            right['url'] = f'https://example.org/fixture/{case_id}/second'
            cases.append({'id': case_id, 'kind': kind,
                          'same_vacancy': kind in ('duplicate', 'variant'),
                          'listings': [left, right]})
    return cases


def read_review_pairs(send, first):
    """Read every queued counterpart of one saved job through all review pages.

    Args:
        send: Owned loopback request callable.
        first: First saved job ID.

    Returns:
        Dict of counterpart IDs to normalized pair observations.
    """
    after = None
    visited = set()
    total = None
    pairs = {}
    while True:
        page = send("/api/duplicates/review-page", {"id": first, "after": after})
        if total is None:
            total = page["total"]
        require(page["total"] == total, "The review page total changed during collection")
        for pair in page["pairs"]:
            endpoints = {pair["job_a"], pair["job_b"]}
            require(first in endpoints and len(endpoints) == 2, "The review page showed an unrelated pair")
            second, = endpoints - {first}
            require(second not in pairs, "A pair was returned twice")
            pairs[second] = shared_pair(pair, second)
        after = page["next_cursor"]
        require(len(pairs) <= total, "The review page exceeded its advertised total")
        if after is None:
            require(len(pairs) == total, "The review page lost or repeated a pair")
            return pairs
        require(after not in visited, "The review page repeated its cursor")
        require(page["pairs"] and after == next(reversed(pairs)) and len(pairs) < total,
                "The review cursor did not advance through the advertised pairs")
        visited.add(after)


def find_pair(send, first, second):
    """Find one expected counterpart across the saved job's review pages.

    Args:
        send: Owned loopback request callable.
        first: First saved job ID.
        second: Expected counterpart ID.

    Returns:
        The normalized matching pair or None if not queued.
    """
    return read_review_pairs(send, first).get(second)


def collect_review_queue(send, job_ids):
    """Collect the full unordered review workload and check both views agree.

    Args:
        send: Owned loopback request callable.
        job_ids: IDs of every job in the isolated qualification workspace.

    Returns:
        Dict of sorted two-ID tuples to normalized pair observations.
    """
    views = {job: read_review_pairs(send, job) for job in job_ids}
    queue = {}
    for first, pairs in views.items():
        for second, pair in pairs.items():
            require(second in views and views[second].get(first) == pair,
                    "The saved pair disagrees across its two listing views")
            queue[tuple(sorted((first, second)))] = pair
    return queue


def select_pair(send, first, second):
    """Read and normalize the matching duplicate pair from its selected view.

    Args:
        send: Owned loopback request callable.
        first: Original saved job ID.
        second: Expected counterpart ID.

    Returns:
        Shared matching pair observation.
    """
    pair = send("/api/duplicates/select-pair", {"id": first, "other": second})["pair"]
    require({pair["job_a"], pair["job_b"]} == {first, second}, "The selected pair changed jobs")
    return shared_pair(pair, second)


def save_fictional_draft(send, job):
    """Save an explicitly fictional local preparation draft for duplicate-history qualification.

    Args:
        send: Owned loopback request callable.
        job: Fictional saved job identity.

    Returns:
        Archived attempt identity and retained draft.
    """
    send("/api/shortlist", {"id": job})
    doc = send("/api/documents/upload", fictional_pdf(612), headers={
        "Content-Type": "application/octet-stream", "X-Document-Name": "Original.pdf",
    })["id"]
    draft = send("/api/email-draft", {
        "id": job, "recipient": "duplicate-review@fixture.invalid",
        "subject": "Fictional saved packet", "message": "Unsent local draft",
        "documents": [doc],
    }, raw=True)
    [attempt] = send("/api/attempts/list", {"id": job})["attempts"]
    visibility = send("/api/jobs/visibility", {"id": job, "archived": True, "archive_revision": 0})
    require(visibility["archived"], "The original listing could not be archived")
    return attempt["attempt_id"], draft


def qualify(executable, cases, folder):
    """Run the authored duplicate review and recovery cases through the compiled workspace.

    Args:
        executable: Exact compiled app.
        cases: Independent fictional case descriptors.
        folder: Private qualification root.

    Returns:
        Coverage, summary, case observations and incomplete evidence.
    """
    env = private_environment(folder, folder / "Fictional duplicate workspace")
    ids_by_case = {}
    teardown = {}
    authored = {}
    manual = []
    decisions = {}
    draft_job = None
    with headless_workspace(executable, folder, env, "saved", teardown, ROUTES) as send:
        for case in cases:
            pair_ids = []
            for listing in case["listings"]:
                result = send("/api/jobs/add", listing)
                require(not result["existing"], f"{case['id']} unexpectedly reused a saved job")
                job = result["id"]
                if draft_job is None:
                    draft_job = job
                    attempt, draft = save_fictional_draft(send, job)
                pair_ids.append(job)
            ids_by_case[case["id"]] = pair_ids

        state = send("/api/state", method="GET")
        coverage = state["duplicate_coverage"]
        require(coverage["pending"] == coverage["bounded"] == 0, "The duplicate index is incomplete")
        require(coverage["total"] == len(state["jobs"]) == len(cases) * 2,
                "The index and the workspace disagree on the number of saved jobs")

        job_ids = {job for ids in ids_by_case.values() for job in ids}
        require({row["job"]["id"] for row in state["jobs"]} == job_ids, "Saved listing identities changed")
        queue = collect_review_queue(send, sorted(job_ids))
        require(all(pair["status"] == "pending" for pair in queue.values()),
                "A review pair was decided automatically")
        labelled = {tuple(sorted(ids)) for ids in ids_by_case.values()}
        workload = {"unique_pairs": len(queue), "labelled_pairs": len(labelled & queue.keys()),
                    "unlabelled_pairs": len(queue.keys() - labelled)}

        for case in cases:
            key = case["id"]
            first, second = ids_by_case[key]
            pair = queue.get(tuple(sorted((first, second))))
            authored[key] = {
                "case": key, "class": case["kind"], "expected_same": case["same_vacancy"],
                "proposed": pair is not None, "reason": pair["reason"] if pair else None,
            }
            if case["same_vacancy"] and pair is None:
                manual.append(key)

        # Always exercise both decision types in addition to the current misses.
        first_case = cases[0]["id"]
        distinct_case = next(case["id"] for case in cases if case["kind"] == "repost")
        for key in dict.fromkeys([first_case, distinct_case, *manual]):
            first, second = ids_by_case[key]
            same = authored[key]["expected_same"]
            pair = select_pair(send, first, second)
            require(pair["status"] == "pending" and pair == select_pair(send, second, first),
                    f"{key} could not open the same review from both sides")
            result = send("/api/duplicates/decide", {
                "keep_or_first": first, "other": second, "same": same, "revision": pair["revision"],
            })
            require(result["ok"], f"{key} could not save its review")
            decisions[key] = ("same" if same else "different", first if same else None)

    with headless_workspace(executable, folder, env, "reopened", teardown, ROUTES) as send:
        for key, (status, kept) in decisions.items():
            first, second = ids_by_case[key]
            pair = select_pair(send, second, first)
            require(pair["status"] == status and pair["preferred_job"] == kept,
                    f"{key} reopened with a different review decision")
            if status == "different":
                require(find_pair(send, first, second) is None, f"{key} returned to the ordinary queue")
        [keeper] = [row for row in send("/api/state", method="GET")["jobs"] if row["job"]["id"] == draft_job]
        require(keeper["archived"] and keeper["job"]["state"] == "shortlisted",
                "The kept record lost its archive choice or application stage")
        reopened = send("/api/attempts/email-draft", {"id": draft_job, "attempt_id": attempt}, raw=True)
        require(reopened == draft, "The unsent application draft changed after reopening")

    summary = {}
    for kind in KINDS:
        members = [row for row in authored.values() if row["class"] == kind]
        summary[kind] = {"examined": len(members), "proposed": sum(row["proposed"] for row in members)}
    return {
        "coverage": coverage, "summary": summary, "cases": list(authored.values()),
        "review_workload": workload,
        "missed_pairs_reviewed": manual, "decisions_reopened": len(decisions),
        "archived_keeper_reopened": True, "retained_draft_bytes": len(draft),
        "retained_draft_sha256": hashlib.sha256(draft).hexdigest(), "teardown": teardown,
    }


def main():
    """Run the selected fictional duplicate-review qualification.

    Returns:
        None; records explicit observation outcomes.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--executable", type=Path, required=True, help="Compiled Waypoint web executable")
    parser.add_argument("--receipt", type=Path, required=True, help="Path for a new private JSON receipt")
    args = parser.parse_args()
    executable = args.executable.resolve(strict=True)
    if not executable.is_file():
        parser.error("The executable must be a file")
    if args.receipt.exists():
        parser.error("Choose a new receipt path")
    args.receipt.parent.mkdir(parents=True, exist_ok=True)

    cases = build_cases()
    corpus = json.dumps(cases, ensure_ascii=False, sort_keys=True, indent=2).encode()
    binary_sha256 = executable_digest(executable)
    with tempfile.TemporaryDirectory(prefix="waypoint-duplicate-review-") as scratch:
        receipt = qualify(executable, cases, Path(scratch))
    require(executable_digest(executable) == binary_sha256,
            "The executable changed during qualification. Run again with one compiled version")
    receipt.update(schema_version=1, corpus_sha256=hashlib.sha256(corpus).hexdigest(),
                   binary_sha256=binary_sha256)
    with args.receipt.open("x", encoding="utf-8") as output:
        json.dump(receipt, output, ensure_ascii=False, indent=2)
        output.write("\n")
    print(json.dumps({key: receipt[key] for key in (
        "summary", "review_workload", "missed_pairs_reviewed", "decisions_reopened")}))


if __name__ == "__main__":
    main()
