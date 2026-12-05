"""Grade the frozen fictional fit panel using independently authored criteria."""

import argparse
import hashlib
import json
from pathlib import Path

from json_input import decode_json

FIXTURES = Path(__file__).parent / "tests" / "fixtures" / "fit"
WEIGHTS = {"required": 3, "preferred": 1}
MAX_CRITERIA = 12  # The production assessor's limit, including any ignored preference placeholder.


def read_json(path, limit):
    """Read bounded JSON evidence and retain the exact input digest.

    Args:
        path: Evidence file path.
        limit: Maximum bytes read.

    Returns:
        Parsed JSON and SHA-256 of exact bytes.

    Raises:
        ValueError: Input exceeds its bound or is invalid.
    """
    with path.open("rb") as stream:
        raw = stream.read(limit + 1)
    if len(raw) > limit:
        raise ValueError(f"{path.name} exceeds the qualification input limit")
    return decode_json(raw), hashlib.sha256(raw).hexdigest()


def load_panel():
    """Load and verify the frozen fit panel and independent oracle identities.

    Returns:
        Case-by-ID mapping and bound oracle.

    Raises:
        ValueError: Input or oracle identity does not match.
    """
    cases, fixture_digest = read_json(FIXTURES / "assessment-cases.json", 64 * 1024)
    oracle, _ = read_json(FIXTURES / "assessment-oracle.json", 64 * 1024)
    by_id = {case["id"]: case for case in cases}
    if (fixture_digest != oracle["fixture_sha256"] or len(by_id) != len(cases)
            or by_id.keys() != oracle["cases"].keys()):
        raise ValueError("Fit panel inputs do not match the independent oracle")
    for case_id, items in oracle["cases"].items():
        case = by_id[case_id]
        excerpts = {item["text"] for item in items}
        if not excerpts or len(excerpts) != len(items) or any(
            case["listing"].count(excerpt) != 1 for excerpt in excerpts
        ):
            raise ValueError(f"Invalid oracle requirement spans for {case_id}")
        for item in items:
            index = item["fact_index"]
            if item["status"] == "unknown":
                valid = index is None
            else:
                valid = type(index) is int and 1 <= index <= len(case["facts"])
            if not valid:
                raise ValueError(f"Invalid oracle fact reference for {case_id}")
    return by_id, oracle


def expected_qualification(case, item):
    """Resolve the independent expected qualification for a rubric item.

    Args:
        case: Frozen case and facts.
        item: Independent expected criterion.

    Returns:
        Expected fact text or None when no qualification is declared.
    """
    index = item["fact_index"]
    return None if index is None else case["facts"][index - 1]


def expected_score(items):
    """Calculate the independent weighted rubric score and uncertainty range.

    Args:
        items: Independent expected rubric items.

    Returns:
        Score and lower/upper range.
    """
    weights = dict.fromkeys(("supported", "unknown", "contradicted"), 0)
    for item in items:
        weights[item["status"]] += WEIGHTS[item["importance"]]
    total = sum(weights.values())
    supported = weights["supported"]
    unknown = weights["unknown"]
    return {
        "score": ((2 * supported + unknown) * 100 + total) // (2 * total),
        "score_range": {
            "lower": (supported * 100 + total // 2) // total,
            "upper": ((supported + unknown) * 100 + total // 2) // total,
        },
        "scoring_basis": {
            "total_weight": total,
            **{f"{status}_weight": weight for status, weight in weights.items()},
        },
    }


def grade_assessment(case, items, assessment, scoring_version):
    """Compare an observed fit assessment with independent criterion and score truth.

    Args:
        case: Frozen case.
        items: Expected rubric criteria.
        assessment: Observed assessment.
        scoring_version: Expected score contract version.

    Returns:
        Per-case grade including coverage and exact-score result.
    """
    expected = expected_score(items)
    rows = assessment.get("rubric")
    if not isinstance(rows, list):
        return {"passed": False, "reason": "missing rubric", "checked": 0}
    matched = set()
    checked = 0
    for item in items:
        anchor = item["text"].removesuffix(".")
        candidates = [
            (index, row) for index, row in enumerate(rows)
            if isinstance(row, dict) and row.get("source") == "listing"
            and isinstance(row.get("excerpt"), str)
            and row["excerpt"] in case["listing"] and anchor in row["excerpt"]
        ]
        if len(candidates) != 1:
            continue
        index, row = candidates[0]
        if (index not in matched and row.get("importance") == item["importance"]
                and row.get("weight") == WEIGHTS[item["importance"]]
                and row.get("status") == item["status"]
                and "qualification" in row
                and row["qualification"] == expected_qualification(case, item)):
            matched.add(index)
            checked += 1

    basis = assessment.get("scoring_basis")
    numeric = (
        assessment.get("scoring_version") == scoring_version
        and assessment.get("score") == expected["score"]
        and assessment.get("score_range") == expected["score_range"]
        and isinstance(basis, dict)
        and all(basis.get(key) == value for key, value in expected["scoring_basis"].items())
    )
    return {
        "passed": checked == len(items) == len(rows) and numeric,
        "checked": checked,
        "planned_criteria": len(items),
        "observed_criteria": len(rows),
        "numeric_passed": numeric,
        "score": assessment.get("score"),
        "range": assessment.get("score_range"),
    }


def check_comparison(comparison, grades):
    """Check the independently expected comparison between graded cases.

    Args:
        comparison: Frozen comparison truth.
        grades: Available cases and their results.

    Returns:
        Passed, failed or unverified classification.
    """
    before = grades[comparison["before"]]
    after = grades[comparison["after"]]
    if not before["passed"] or not after["passed"]:
        return "unverified"
    if comparison["expectation"] == "same_score_and_range":
        passed = before["score"] == after["score"] and before["range"] == after["range"]
    elif comparison["expectation"] == "higher_score_and_lower_bound":
        passed = after["score"] > before["score"] and after["range"]["lower"] > before["range"]["lower"]
    else:
        raise ValueError("Unknown fit panel comparison")
    return "passed" if passed else "failed"


def native_call_matches_profile(call, runtime):
    """Check whether a retained model call matches the verified native runtime profile.

    Args:
        call: Recorded inference call.
        runtime: Verified runtime identity.

    Returns:
        True only for a matching completed call.
    """
    request = call.get("request", {})
    decoding = request.get("requested_decoding", {})
    return (
        call.get("engine") == "llama.cpp" and call.get("done") is True
        and call.get("done_reason") == "stop" and call.get("thinking_observed") is True
        and call.get("response_truncated") is False
        and decoding.get("num_ctx") == runtime["context_tokens"]
        and decoding.get("num_predict") == runtime["completion_budget_tokens"]
        and request.get("requested_thinking") == runtime["reasoning_effort"]
    )


def retained_answer(call):
    """Read the exact final answer recorded by the native response observer."""
    text = call.get("response")
    byte_count = call.get("response_bytes")
    if not isinstance(text, str) or type(byte_count) is not int:
        return {}
    try:
        raw = text.encode("utf-8")
        if len(raw) != byte_count or hashlib.sha256(raw).hexdigest() != call.get("response_sha256"):
            return {}
        answer = decode_json(text)
    except (ValueError, RecursionError):
        return {}
    return answer if isinstance(answer, dict) else {}


def pair_digest(requirement, fact):
    """Fingerprint the exact requirement and qualification evidence pair.

    Args:
        requirement: Recorded requirement excerpt.
        fact: Qualification evidence text.

    Returns:
        SHA-256 hex identity.
    """
    pair = json.dumps([requirement, fact], separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(pair.encode()).hexdigest()


def verdicts(call, limit, allowed):
    """Collect admitted verdicts from a bounded retained review call.

    Args:
        call: Recorded model review call.
        limit: Maximum expected review items.
        allowed: Admitted verdict categories.

    Returns:
        Validated verdict mapping or empty mapping when unavailable.
    """
    answers = retained_answer(call).get("items")
    if not isinstance(answers, list) or not 1 <= len(answers) <= limit:
        return {}
    result = {}
    for answer in answers:
        if not isinstance(answer, dict):
            return {}
        index, status = answer.get("id"), answer.get("status")
        if type(index) is not int or not 1 <= index <= limit or index in result or status not in allowed:
            return {}
        result[index] = status
    return result


def last_review(calls, schema, fingerprint):
    """Find the last matching review call for an exact schema and prompt fingerprint.

    Args:
        calls: Recorded inference calls.
        schema: Expected review schema.
        fingerprint: Exact reviewed prompt digest.

    Returns:
        Matching call receipt or empty mapping.
    """
    if not isinstance(fingerprint, str) or len(fingerprint) != 64 or any(c not in "0123456789abcdef" for c in fingerprint):
        return {}
    return next((call for call in reversed(calls) if call.get("schema") == schema
                 and call.get("request", {}).get("prompt_sha256") == fingerprint), {})


def confirms_row(row, binding, primary, followups):
    """Check that a rubric row has matching primary or follow-up review evidence.

    Args:
        row: Observed rubric row.
        binding: Reviewed evidence-pair binding.
        primary: Primary retained verdicts.
        followups: Retained follow-up review calls.

    Returns:
        True only for matching sufficient review evidence.
    """
    index = binding["id"]
    status = row["status"]
    if "tiebreak_prompt_sha256" in binding:
        call = last_review(followups, "fit_qualification_tiebreak", binding["tiebreak_prompt_sha256"])
        if status != "supported" or verdicts(call, MAX_CRITERIA, ("supported", "unknown")).get(index) != status:
            return False
    if primary[index] == status:
        return True
    if status != "supported" or primary[index] != "unknown":
        return False
    call = last_review(followups, "fit_qualification_evidence", binding.get("evidence_prompt_sha256"))
    evidence = retained_answer(call)
    return (evidence.get("status") == "supported" and evidence.get("basis") in ("direct", "equivalent")
            and isinstance(evidence.get("reason"), str) and bool(evidence["reason"].strip())
            and len(evidence["reason"].encode()) <= 400
            and all(isinstance(evidence.get(key), str) and bool(evidence[key].strip()) and evidence[key] in row[field]
                    for key, field in (("requirement_quote", "excerpt"), ("fact_quote", "qualification"))))


def verified_review_items(review, rubric, call, followups, limit):
    """Validate retained qualification review items against the asserted rubric evidence.

    Args:
        review: Review summary and evidence bindings.
        rubric: Observed rubric rows.
        call: Primary retained review call.
        followups: Retained follow-up review calls.
        limit: Maximum admitted review items.

    Returns:
        True when asserted supported or contradicted rows have matching proof.
    """
    proof = review.get("proof")
    if not isinstance(proof, dict) or not last_review([call], "fit_qualification_check", proof.get("prompt_sha256")):
        return False
    primary = verdicts(call, limit, ("supported", "contradicted", "unknown"))
    bindings = proof.get("items")
    if not isinstance(bindings, list) or not len(bindings) == len(primary) == review["checked"]:
        return False
    by_pair = {}
    ids = set()
    for binding in bindings:
        if not isinstance(binding, dict):
            return False
        index, pair = binding.get("id"), binding.get("pair_sha256")
        if (type(index) is not int or index not in primary or index in ids or not isinstance(pair, str)
                or len(pair) != 64 or any(c not in "0123456789abcdef" for c in pair) or pair in by_pair):
            return False
        by_pair[pair] = binding
        ids.add(index)
    if review.get("reconciled", 0) != sum("tiebreak_prompt_sha256" in item for item in bindings):
        return False
    for row in rubric:
        if row.get("status") not in ("supported", "contradicted"):
            continue
        if not isinstance(row.get("qualification"), str) or not isinstance(row.get("excerpt"), str):
            return False
        binding = by_pair.get(pair_digest(row["excerpt"], row["qualification"]))
        if binding is None or not confirms_row(row, binding, primary, followups):
            return False
    return True


def verifies_qualification_review(assessment, items, trace):
    """Check the recorded qualification-review coverage and bound native call evidence.

    Args:
        assessment: Observed assessment and review summary.
        items: Independent expected criteria.
        trace: Retained model call trace.

    Returns:
        True for admitted review evidence; otherwise False.
    """
    review = assessment.get("qualification_check")
    if not isinstance(review, dict) or review.get("status") != "completed":
        return False
    checked = review.get("checked")
    expected = sum(item["status"] != "unknown" for item in items)
    if type(checked) is not int or checked < expected:
        return False

    # A transport stop can still contain no valid final JSON. With retries,
    # verify the final review after the final proposal and retain earlier failures.
    final_review = None
    followups = []
    for index in reversed(range(len(trace))):
        call = trace[index]
        schema = call.get("schema")
        if schema in ("job_fit", "fit_isolated_listing"):
            if final_review is None:
                return False
            criteria = retained_answer(call).get("criteria")
            proposal_limit = 6 if schema == "fit_isolated_listing" else MAX_CRITERIA
            return (
                isinstance(criteria, list) and 0 < len(criteria) <= proposal_limit
                and all(
                    isinstance(item, dict) and isinstance(item.get("excerpt"), str)
                    and bool(item["excerpt"].strip()) and item.get("importance") in ("required", "preferred")
                    for item in criteria
                )
                and isinstance(assessment.get("rubric"), list)
                and verified_review_items(review, assessment["rubric"], final_review, followups, MAX_CRITERIA)
            )
        if schema == "fit_qualification_check" and final_review is None:
            final_review = call
            followups = trace[index + 1:]
    return False


def grade_report(by_id, oracle, report):
    """Grade an actual retained native fit report against the frozen independent oracle.

    Args:
        by_id: Frozen case mapping.
        oracle: Independent bound oracle.
        report: Retained native report or recovered checkpoint inventory.

    Returns:
        Panel grade, denominators, runtime lifecycle and qualified flag.

    Raises:
        ValueError: Report input binding or case membership is invalid.
    """
    if report.get("fixture_sha256") != oracle["fixture_sha256"]:
        raise ValueError("Native report was generated from different inputs")
    rows = report["cases"]
    observed = {row["id"]: row for row in rows}
    if len(observed) != len(rows) or not observed.keys() <= by_id.keys():
        raise ValueError("Native report contains duplicate or unexpected cases")
    runtime = report.get("inference", {})
    runtime_stopped = runtime.get("stopped") is True
    profile_digest = runtime.get("profile_sha256")
    context = runtime.get("context_tokens")
    budget = runtime.get("completion_budget_tokens")
    effort = runtime.get("reasoning_effort")
    native_profile_recorded = (
        runtime.get("engine") == "llama.cpp"
        and type(context) is int and type(budget) is int and 0 < budget <= context
        and isinstance(effort, str) and bool(effort.strip())
        and isinstance(profile_digest, str) and len(profile_digest) == 64
        and all(char in "0123456789abcdef" for char in profile_digest)
    )
    recorded_calls = 0
    assessed = 0
    grades = {}
    for case_id, case in by_id.items():
        row = observed.get(case_id, {})
        outcome = row.get("outcome", {})
        assessment = outcome.get("assessment")
        diagnostics = row.get("diagnostics", {})
        trace = diagnostics.get("records", [])
        recorded_calls += len(trace)
        if outcome.get("status") != "complete" or not isinstance(assessment, dict):
            grades[case_id] = {"passed": False, "reason": outcome.get("status", "unrecorded")}
            continue
        assessed += 1
        items = oracle["cases"][case_id]
        grade = grade_assessment(case, items, assessment, oracle["scoring_version"])
        omitted = diagnostics.get("omitted_records")
        reasoning_verified = (
            native_profile_recorded and diagnostics.get("status") == "retained"
            and type(omitted) is int and omitted == 0 and bool(trace)
            and all(native_call_matches_profile(call, runtime) for call in trace)
        )
        review_verified = reasoning_verified and verifies_qualification_review(assessment, items, trace)
        grade["reasoning_verified"] = reasoning_verified
        grade["qualification_review_verified"] = review_verified
        grade["passed"] &= review_verified
        grades[case_id] = grade
    comparisons = [
        {**rule, "result": check_comparison(rule, grades)} for rule in oracle["comparisons"]
    ]
    completions = runtime.get("verified_completions")
    completion_count_reconciled = type(completions) is int and completions == recorded_calls > 0
    passed = sum(grade["passed"] for grade in grades.values())
    return {
        "planned": len(by_id),
        "recorded": len(observed),
        "assessed": assessed,
        "passed": passed,
        "runtime_stopped": runtime_stopped,
        "native_profile_recorded": native_profile_recorded,
        "recorded_calls": recorded_calls,
        "completion_count_reconciled": completion_count_reconciled,
        "qualified": runtime_stopped and native_profile_recorded and completion_count_reconciled
        and passed == len(by_id)
        and all(rule["result"] == "passed" for rule in comparisons),
        "cases": grades,
        "comparisons": comparisons,
    }


def read_native_panel(path, case_ids, fixture_digest):
    """Recover retained observations if the supervisor stopped before finalization."""
    limit = 16 * 1024**2
    if not path.is_dir():
        return read_json(path, limit)[0], "native_report"
    retained = []
    expected_names = {f"semantic-case-{i:02}.private.json": case_id for i, case_id in enumerate(case_ids, 1)}
    members = []
    for member in path.glob("semantic-case-*.private.json"):
        if member.name not in expected_names or len(members) >= len(expected_names):
            raise ValueError("Unexpected or nonconsecutive native fit checkpoint")
        members.append(member)
    remaining = limit
    for member in sorted(members):
        expected = f"semantic-case-{len(retained) + 1:02}.private.json"
        if member.name != expected or member.is_symlink() or member.is_junction() or not member.is_file():
            raise ValueError("Unexpected or nonconsecutive native fit checkpoint")
        size = member.stat().st_size
        if not 0 < size <= remaining:
            raise ValueError("Retained fit checkpoints exceed the qualification input limit")
        checkpoint, _ = read_json(member, size)
        remaining -= size
        row = checkpoint["case"]
        if (checkpoint.get("fixture_sha256") != fixture_digest or checkpoint.get("runtime_cleanup_pending") is not True
                or row.get("id") != expected_names[member.name]):
            raise ValueError("Retained checkpoint differs from its frozen fit case")
        retained.append(row)
    final = path / "semantic-results.private.json"
    if final.is_symlink() or final.is_junction():
        raise ValueError("Unexpected redirected final native fit report")
    if final.is_file():
        report, _ = read_json(final, limit)
        if retained and report.get("cases") != retained:
            raise ValueError("Final native report and retained fit checkpoints disagree")
        return report, "native_report"
    if not retained:
        raise ValueError("The fit directory has no native observations")
    return {"fixture_sha256": fixture_digest, "cases": retained}, "checkpoints_without_runtime_teardown"


def main():
    """Grade the supplied retained native fit report without launching a model.

    Returns:
        Exit status zero if qualified, one otherwise.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, help="Native report or stopped run directory with per-case checkpoints")
    arguments = parser.parse_args()
    try:
        cases, oracle = load_panel()
        report, evidence = read_native_panel(arguments.report, cases, oracle["fixture_sha256"])
        grade = grade_report(cases, oracle, report)
        grade["evidence"] = evidence
    except (OSError, ValueError, KeyError, IndexError, TypeError, AttributeError, RecursionError) as error:
        parser.exit(2, f"Invalid fit qualification input. {error}\n")
    print(json.dumps(grade, indent=2))
    return 0 if grade["qualified"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
