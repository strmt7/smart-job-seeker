"""Stage a revision of the fictional schema 6 preparation panel."""

import argparse
import hashlib
import json
from pathlib import Path
import tempfile

from form_corpus import PHONE_COMPARISON, sha, validate_corpus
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


def stage_case(root, case_id, family, locale, contacts, fields, terminal, *,
               pdf=None, conditional=None, additional_pages=None, sections=None,
               frozen_on="2026-11-30"):
    origin = f"https://{case_id}.fixture.invalid"
    entry_url = origin + "/apply"
    case_dir = root / case_id
    captured = case_dir / "source-page"
    archive = captured / "archive"
    archive.mkdir(parents=True)

    final = terminal["kind"] == "final_review"
    pages = {"index.html": entry_url}
    if additional_pages:
        pages.update({filename: origin + route for filename, route in additional_pages.items()})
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
        identity = field["control"]
        identity["origin"] = origin
        logical = identity["logical"]
        logical["document_url"] = origin + logical.get("document_url", "/apply")
        for scope in logical["scopes"]:
            scope["document_url"] = origin + scope["document_url"]
    terminal["document_url_sha256"] = digest_bytes(pages["review.html" if final else "index.html"].encode("ascii"))
    journey = {"sections": sections if sections is not None else [[field["id"] for field in fields]],
               "terminal": terminal}
    if conditional is not None:
        journey["conditional_steps"] = [conditional]
    return {"id": case_id, "family": family, "partition": "development", "source_kind": "fictional",
            "used_for_tuning": False, "coverage_scope": "declared_form", "input_manifest_sha256": manifest_sha,
            "profile_sha256": profile_sha, "candidate_snapshot_sha256": digest_bytes(snapshot_bytes),
            "expected_fields": fields, "workflow": journey, "provenance": {
                "case_revision": 1, "locale": locale, "template_ancestors": [family],
                "source_permission": "first-party-fictional", "fixture_kind": "authored-archive",
                "route_class": "saved-application", "frozen_on": frozen_on,
            }}


def stage_panel(root, revision=3):
    if revision not in (1, 2, 3):
        raise ValueError("Unknown fictional development panel revision")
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

    cases = [packet, membership, locality]
    if revision >= 2:
        cases.extend(stage_additional_cases(root))
    if revision >= 3:
        cases.extend(stage_typed_cases(root))
    corpus = {"schema": 6, "revision": revision, "corpus_id": "fictional-preparation-development",
              "cases": cases}
    validate_corpus(corpus)
    with (root / "corpus.private.json").open("xb") as stream:
        stream.write(json_bytes(corpus))
    return corpus


def stage_additional_cases(root):
    fieldset = f"{MAIN} > form:nth-child(1) > fieldset:nth-child(1)"
    framed_email = control("email", "E-Mail-Adresse", "text", "Bewerberkontakt",
                           f"{fieldset} > input:nth-child(3)",
                           expected={"value": "alina.fischer@fixture.invalid"})
    framed_email["control"]["logical"]["scopes"] = [
        {"kind": "frame", "owner_selector": f"{MAIN} > iframe:nth-child(2)", "document_url": "/contact"}
    ]
    framed = stage_case(root, "framed-contact", "same-origin-framed-contact", "de",
                        {"email": "alina.fischer@fixture.invalid"}, [framed_email], {
                            "kind": "final_review", "reason": "no_editable_fields",
                            "rows": [final_row(framed_email, "alina.fischer@fixture.invalid")],
                        }, additional_pages={"contact.html": "/contact"})

    step_field = f"{MAIN} > article:nth-child(1) > form:nth-child(2) > fieldset:nth-child(1) > input:nth-child(3)"
    first_name = control("first-name", "First name", "text", "Applicant name", step_field,
                         expected={"value": "Riley"})
    staged_email = control("email", "Email address", "text", "Applicant contact", step_field,
                           expected={"value": "riley.avery@fixture.invalid"})
    staged_email["control"]["logical"]["document_url"] = "/contact"
    staged = stage_case(root, "staged-contact", "separate-editable-documents", "en",
                        {"first_name": "Riley", "email": "riley.avery@fixture.invalid"},
                        [first_name, staged_email], {
                            "kind": "final_review", "reason": "no_editable_fields",
                            "rows": [final_row(first_name, "Riley"),
                                     final_row(staged_email, "riley.avery@fixture.invalid")],
                        }, additional_pages={"contact.html": "/contact"},
                        sections=[["first-name"], ["email"]])

    notification = control("email", "Email address", "text", "Notifications",
                           f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)",
                           expected={"value": "avery.quinn@fixture.invalid"})
    consent = control("consent", "I consent to retaining my application for future vacancies",
                      "unsupported", "Data retention",
                      f"{FORM} > fieldset:nth-child(2) > input:nth-child(3)")
    retention = stage_case(root, "retention-consent", "required-consent-handoff", "en",
                           {"email": "avery.quinn@fixture.invalid"}, [notification, consent], {
                               "kind": "manual_review", "reason": "required_fields_unverified",
                               "barriers": [],
                           })
    return [framed, staged, retention]


def stage_typed_cases(root):
    first_group = f"{FORM} > fieldset:nth-child(1)"
    second_group = f"{FORM} > fieldset:nth-child(2)"
    phone = "+12025550117"
    telephone = control("telephone", "Telephone number", "text", "Applicant telephone",
                        f"{first_group} > input:nth-child(3)",
                        expected={"value": phone, "comparison": PHONE_COMPARISON})
    formatted = stage_case(root, "formatted-telephone", "formatted-native-telephone", "en-US",
                           {"phone": phone}, [telephone], {
                               "kind": "final_review", "reason": "no_editable_fields",
                               "rows": [final_row(telephone, "+1 (202) 555-0117")],
                           }, frozen_on="2026-12-01")

    email = "casey.nguyen@fixture.invalid"
    applicant = control("applicant", "Email address", "text", "Applicant contact",
                        f"{first_group} > input:nth-child(3)", expected={"value": email})
    confirmation = control("confirmation", "Email address", "text", "Confirm applicant email",
                           f"{second_group} > input:nth-child(3)", expected={"value": email})
    confirmed = stage_case(root, "confirmed-email", "paired-contact-confirmation", "en-NZ",
                           {"email": email}, [applicant, confirmation], {
                               "kind": "final_review", "reason": "no_editable_fields",
                               "rows": [final_row(applicant, email), final_row(confirmation, email)],
                           }, frozen_on="2026-12-01")

    month = control("start-month", "Earliest start month", "month", "Availability for this role",
                    f"{first_group} > input:nth-child(3)")
    hours = control("weekly-hours", "Hours available each week", "number", "Availability for this role",
                    f"{first_group} > input:nth-child(5)")
    email = "avery.taylor@fixture.invalid"
    contact = control("email", "Email address", "text", "Applicant contact",
                      f"{second_group} > input:nth-child(3)", expected={"value": email})
    availability = stage_case(root, "unconfirmed-availability", "unattested-month-and-number", "en-GB",
                              {"email": email}, [month, hours, contact], {
                                  "kind": "manual_review", "reason": "required_fields_unverified",
                                  "barriers": [],
                              }, frozen_on="2026-12-01")
    return [formatted, confirmed, availability]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", type=int, choices=(1, 2, 3), default=3)
    args = parser.parse_args()
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="form-development-panel-", dir=target))
    stage_panel(root, args.revision)
    print(root)


if __name__ == "__main__":
    main()
