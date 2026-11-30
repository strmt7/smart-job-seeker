"""Stage three fictional schema 6 cases for compiled preparation qualification."""

import hashlib
import json
from pathlib import Path
import tempfile

from form_corpus import sha, validate_corpus
from qualify_rehearsal import fictional_pdf

REPO = Path(__file__).resolve().parents[1]
FIXTURES = REPO / "tools/tests/fixtures/form_panel"
MAIN = "html:nth-child(1) > body:nth-child(2) > main:nth-child(1)"
FORM = f"{MAIN} > form:nth-child(2)"


def json_bytes(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def digest_bytes(value):
    return hashlib.sha256(value).hexdigest()


def control(field, label, kind, section, selector, *, required=True, expected=None):
    structural = {"schema": 1, "selector": selector, "scopes": []}
    return {"id": field, "label": label, "kind": kind, "required": required,
            "answerability": "unknown" if expected is None else "answerable", "expected": expected,
            "control": {"sections": [section], "logical": structural}}


def final_row(field, value):
    return {"field": field["id"], "key": {"label": field["label"],
                                         "sections": field["control"]["sections"]}, "value": value}


def stage_case(root, case_id, family, locale, contacts, fields, terminal, *, pdf=None, conditional=None):
    origin = f"https://{case_id}.fixture.invalid"
    entry_url = origin + "/apply"
    case_dir = root / case_id
    captured = case_dir / "source-page"
    archive = captured / "archive"
    archive.mkdir(parents=True)

    final = terminal["kind"] == "final_review"
    pages = {"index.html": entry_url}
    if final:
        pages["review.html"] = origin + "/review"
    files, resources = {}, []
    for filename, url in pages.items():
        body = (FIXTURES / case_id / filename).read_bytes()
        (archive / filename).write_bytes(body)
        files[filename] = digest_bytes(body)
        resources.append({"url": url, "method": "GET", "request_body_sha256": digest_bytes(b""),
                          "status": 200, "headers": [{"name": "Content-Type", "value": "text/html; charset=utf-8"}],
                          "body_file": filename, "body_sha256": files[filename]})
    manifest = archive / "replay.json"
    manifest.write_bytes(json_bytes({"schema": 1, "body_representation": "decoded_http",
                                     "entry_url": entry_url, "resources": resources}))
    manifest_sha = files["replay.json"] = sha(manifest)
    attempt = digest_bytes(case_id.encode("ascii"))[:32]
    (captured / "inventory.json").write_bytes(json_bytes({"schema": 1, "task_id": attempt,
                                                          "entry": "index.html", "files": files}))
    fixture = {"source": {"directory": case_dir.as_posix(), "attempt_id": attempt, "rehearse": True},
               "config": {"entry": "index.html"}, "manifest_sha256": manifest_sha}
    (case_dir / "fixture.private.json").write_bytes(json_bytes(fixture))

    profile_sha = digest_bytes(json_bytes(contacts))
    snapshot = {"schema": 5, "contacts": contacts, "source_profile_sha256": profile_sha}
    if pdf is not None:
        documents = case_dir / "pdfs"
        documents.mkdir()
        (documents / "resume.pdf").write_bytes(pdf)
        snapshot["schema"] = 2
        snapshot["documents"] = [{
            "id": "document-0", "selection": {"document_id": "fictional-packet-cv", "role": "cv", "purpose": ""},
            "filename": "resume.pdf", "size": len(pdf), "sha256": digest_bytes(pdf),
        }]
    snapshot_bytes = json_bytes(snapshot)
    (case_dir / "candidate.private.json").write_bytes(snapshot_bytes)

    for field in fields:
        field["control"]["origin"] = origin
        field["control"]["logical"]["document_url"] = entry_url
    terminal["document_url_sha256"] = digest_bytes(pages["review.html" if final else "index.html"].encode("ascii"))
    journey = {"sections": [[field["id"] for field in fields]], "terminal": terminal}
    if conditional is not None:
        journey["conditional_steps"] = [conditional]
    return {"id": case_id, "family": family, "partition": "development", "source_kind": "fictional",
            "used_for_tuning": False, "coverage_scope": "declared_form", "input_manifest_sha256": manifest_sha,
            "profile_sha256": profile_sha, "candidate_snapshot_sha256": digest_bytes(snapshot_bytes),
            "expected_fields": fields, "workflow": journey, "provenance": {
                "case_revision": 1, "locale": locale, "template_ancestors": [family],
                "source_permission": "first-party-fictional", "fixture_kind": "authored-archive",
                "route_class": "saved-application", "frozen_on": "2026-11-30",
            }}


def stage_panel(root):
    pdf = fictional_pdf()
    applicant_email = "morgan.ellis@fixture.invalid"
    applicant = control("applicant", "Email address", "text", "Applicant contact",
                        f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)",
                        expected={"value": applicant_email})
    reference = control("reference", "Email address", "text", "Reference contact",
                        f"{FORM} > fieldset:nth-child(2) > input:nth-child(3)", required=False)
    cv = control("resume", "Curriculum vitae", "file", "Supporting documents",
                 f"{FORM} > fieldset:nth-child(3) > input:nth-child(3)",
                 expected={"sha256": digest_bytes(pdf)})
    packet = stage_case(root, "packet", "one-page-document-packet", "en", {"email": applicant_email},
                        [applicant, reference, cv], {
                            "kind": "final_review", "reason": "no_editable_fields",
                            "rows": [final_row(applicant, applicant_email), final_row(cv, "resume.pdf")],
                        }, pdf=pdf)

    membership_code = control("membership-code", "Code de dossier d’adhésion", "text", "Adhésion professionnelle",
                              f"{MAIN} > article:nth-child(1) > fieldset:nth-child(3) > input:nth-child(3)")
    membership = stage_case(root, "membership", "professional-membership-handoff", "fr", {"first_name": "Camille"},
                            [membership_code], {
                                "kind": "manual_review", "reason": "required_fields_unverified", "barriers": [],
                            })

    group = f"{FORM} > fieldset:nth-child(1)"
    country = control("country", "Country of residence", "select", "Current mailing address",
                      f"{group} > select:nth-child(3)", expected={"value": "Canada", "option_value": "CA"})
    province = control("province", "Province or territory", "select", "Current mailing address",
                       f"{group} > div:nth-child(4) > select:nth-child(2)",
                       expected={"value": "Ontario", "option_value": "ON"})
    locality = stage_case(root, "locality", "asynchronous-locality-picker", "en-CA",
                          {"country": "Canada", "region": "Ontario"},
                          [country, province], {
                              "kind": "final_review", "reason": "no_editable_fields",
                              "rows": [final_row(country, "Canada"), final_row(province, "Ontario")],
                          }, conditional={"section": 1, "trigger": "country", "before": ["country"],
                                          "after": ["country", "province"]})

    corpus = {"schema": 6, "revision": 1, "corpus_id": "fictional-preparation-development",
              "cases": [packet, membership, locality]}
    validate_corpus(corpus)
    with (root / "corpus.private.json").open("xb") as stream:
        stream.write(json_bytes(corpus))
    return corpus


def main():
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="form-development-panel-", dir=target))
    stage_panel(root)
    print(root)


if __name__ == "__main__":
    main()
