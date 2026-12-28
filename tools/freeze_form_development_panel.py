"""Stage a revision of the fictional schema 6 preparation panel."""

import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile

from form_corpus import PHONE_COMPARISON, sha, validate_corpus
from qualify_rehearsal import fictional_pdf, inventory

REPO = Path(__file__).resolve().parents[1]
FIXTURES = REPO / "tools/tests/fixtures/form_panel"
MAIN = "html:nth-child(1) > body:nth-child(2) > main:nth-child(1)"
FORM = f"{MAIN} > form:nth-child(2)"
REVISIONS = (1, 2, 3, 4, 5, 6, 7)


def json_bytes(value):
    """Encode deterministic frozen JSON metadata.

    Args:
        value: JSON-compatible value.

    Returns:
        Sorted compact UTF-8 bytes.
    """
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode("utf-8")


def digest_bytes(value):
    """Hash exact fixture bytes.

    Args:
        value: Fixture content bytes.

    Returns:
        SHA-256 hex digest.
    """
    return hashlib.sha256(value).hexdigest()


def control(field, label, kind, section, selector, *, required=True, expected=None):
    """Build one authored independent expected control.

    Args:
        field: Stable field identifier.
        label: Expected leaf caption.
        kind: Expected control kind.
        section: Declared section caption.
        selector: Frozen structural selector.
        required: Whether the control is required.
        expected: Independent expected value or None for unknown.

    Returns:
        Expected field descriptor with logical identity.
    """
    structural = {"schema": 1, "selector": selector, "scopes": []}
    return {"id": field, "label": label, "kind": kind, "required": required,
            "answerability": "unknown" if expected is None else "answerable", "expected": expected,
            "control": {"sections": [section], "logical": structural}}


def final_row(field, value):
    """Build one authored final-review row bound to an expected field.

    Args:
        field: Frozen expected field descriptor.
        value: Independent expected final value.

    Returns:
        Final-row field, section/label key and value.
    """
    return {"field": field["id"], "key": {"label": field["label"],
                                         "sections": field["control"]["sections"]}, "value": value}


def stage_replay(captured, case_id, pages, bodies):
    """Write a fresh fictional archive and return its manifest digest, attempt ID and inventory."""
    archive = captured / "archive"
    archive.mkdir(parents=True)
    entry_url = pages["index.html"]
    files, resources = {}, []
    for filename, url in pages.items():
        body = bodies[filename]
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
    return manifest_sha, attempt, files


def stage_model_fixture(source, key, attempt, entry_url, manifest, files, engine, engine_files,
                        filename="model-fixture.private.json"):
    """Bind the headless runner to a fictional archive without giving it the grading key."""
    summary = dict(status="complete", attempt_id=attempt, task_id=attempt, job_id=key,
                   source_url_sha256=digest_bytes(entry_url.encode()),
                   result=dict(archive_written=True, source_kind="fictional_controlled_fixture"))
    config = dict(schema=2, content_root=str(source / "source-page" / "archive"), content_files=files,
                  entry="index.html", seconds=1200, replay_manifest="replay.json",
                  engine_root=str(engine), engine_files=engine_files)
    fixture = dict(source=dict(directory=str(source), attempt_id=attempt, job_id=key, rehearse=True),
                   python=sys.executable, config=config, manifest_sha256=manifest)
    with (source / "source-page-summary.json").open("xb") as stream:
        stream.write(json_bytes(summary))
    with (source / filename).open("xb") as stream:
        stream.write(json_bytes(fixture))


def stage_contact_rehearsals(root, corpus, engine):
    """Create native launch inputs for contact-only cases of the freshly authored panel."""
    engine_files = inventory(engine)
    for case in corpus["cases"]:
        key = case["id"]
        source = root / key
        snapshot = source / "candidate.private.json"
        if sha(snapshot) != case["candidate_snapshot_sha256"]:
            raise ValueError("Changed frozen candidate")
        candidate = json.loads(snapshot.read_bytes())
        if candidate["schema"] != 5 or not candidate["contacts"]:
            continue
        archive = source / "source-page" / "archive"
        manifest = archive / "replay.json"
        if sha(manifest) != case["input_manifest_sha256"]:
            raise ValueError("Changed frozen replay")
        replay = json.loads(manifest.read_bytes())
        files = {item["body_file"]: item["body_sha256"] for item in replay["resources"]}
        files["replay.json"] = case["input_manifest_sha256"]
        attempt = digest_bytes(key.encode("ascii"))[:32]
        stage_model_fixture(source, key, attempt, replay["entry_url"], files["replay.json"],
                            files, engine, engine_files)


def stage_case(root, case_id, family, locale, contacts, fields, terminal, *,
               attachments=(), history=None, conditional=None, additional_pages=None,
               sections=None, terminal_page=None, bodies=None,
               frozen_on="2026-11-30"):
    """Create one fictional development case with immutable local input and independent terminal truth.

    Args:
        root: New private fixture root.
        case_id: Stable case identifier.
        family: Template family identifier.
        locale: Declared fixture locale.
        contacts: Fictional candidate contact values.
        fields: Authored expected fields.
        terminal: Independent terminal expectation.
        attachments: Optional fictional attachment inputs.
        history: Optional checked fictional career records.
        conditional: Optional conditional inventory truth.
        additional_pages: Optional authored additional recorded pages.
        sections: Optional ordered section membership.
        terminal_page: Optional authored terminal page.
        bodies: Optional page bytes for paired variants of one authored layout.
        frozen_on: Recorded frozen date.

    Returns:
        Case descriptor bound to the newly staged archived inputs and candidate snapshot.

    Raises:
        OSError: New fixture files could not be created.
    """
    origin = f"https://{case_id}.fixture.invalid"
    entry_url = origin + "/apply"
    case_dir = root / case_id
    captured = case_dir / "source-page"

    final = terminal["kind"] == "final_review"
    pages = {"index.html": entry_url}
    if additional_pages:
        pages.update({filename: origin + route for filename, route in additional_pages.items()})
    if final:
        pages["review.html"] = origin + "/review"
    if bodies is None:
        bodies = {filename: (FIXTURES / case_id / filename).read_bytes() for filename in pages}
    manifest_sha, attempt, _ = stage_replay(captured, case_id, pages, bodies)
    fixture = {"source": {"directory": case_dir.as_posix(), "attempt_id": attempt, "rehearse": True},
               "config": {"entry": "index.html"}, "manifest_sha256": manifest_sha}
    if history is not None:
        fixture["checked_history"] = history
    (case_dir / "fixture.private.json").write_bytes(json_bytes(fixture))

    profile_sha = digest_bytes(json_bytes(contacts))
    snapshot = {"schema": 3 if history is not None else 2 if attachments else 5,
                "contacts": contacts, "source_profile_sha256": profile_sha}
    if history is not None:
        saved = dict(contacts, career_history=json_bytes(history).decode("utf-8"))
        snapshot["source_profile_sha256"] = digest_bytes(json_bytes(saved))
        # The app serializes the typed checked history with its declared key order.
        checked = dict(history, employment=[record for record in history["employment"] if record["reviewed"]])
        snapshot["history"] = json.dumps(checked, ensure_ascii=False, separators=(",", ":"))
    if attachments:
        documents = case_dir / "pdfs"
        documents.mkdir()
        snapshot["documents"] = []
        for index, (filename, document, role, pdf) in enumerate(attachments):
            (documents / filename).write_bytes(pdf)
            snapshot["documents"].append({
                "id": f"document-{index}", "selection": {"document_id": document, "role": role, "purpose": ""},
                "filename": filename, "size": len(pdf), "sha256": digest_bytes(pdf),
            })
    snapshot_bytes = json_bytes(snapshot)
    (case_dir / "candidate.private.json").write_bytes(snapshot_bytes)

    for field in fields:
        identity = field["control"]
        identity["origin"] = origin
        logical = identity["logical"]
        logical["document_url"] = origin + logical.get("document_url", "/apply")
        for scope in logical["scopes"]:
            scope["document_url"] = origin + scope["document_url"]
    terminal_page = terminal_page or ("review.html" if final else "index.html")
    terminal["document_url_sha256"] = digest_bytes(pages[terminal_page].encode("ascii"))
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


def stage_panel(root, revision=REVISIONS[-1]):
    """Stage the selected authored fictional development panel and validate its frozen corpus.

    Args:
        root: New private fixture directory.
        revision: Supported frozen development panel revision.

    Returns:
        Validated corpus metadata also written to a new private file.

    Raises:
        ValueError: Revision or corpus truth is invalid.
    """
    if revision not in REVISIONS:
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
                        }, attachments=[("resume.pdf", "fictional-packet-cv", "cv", pdf)])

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
    if revision >= 4:
        cases.extend(stage_extended_cases(root))
    if revision >= 6:
        cases.append(stage_address_reset(root))
    if revision >= 7:
        cases.append(stage_region_refresh(root))
    if revision >= 5:
        bind_recorded_labels(cases)
    return write_panel(root, cases, "fictional-preparation-development", revision)


def write_panel(root, cases, corpus_id, revision):
    """Validate the authored truth and publish it once in the new panel directory."""
    corpus = {"schema": 6, "revision": revision, "corpus_id": corpus_id, "cases": cases}
    validate_corpus(corpus)
    with (root / "corpus.private.json").open("xb") as stream:
        stream.write(json_bytes(corpus))
    return corpus


def stage_address_pairs(root):
    """Freeze both field orders in each locale, keeping the previous city unknown.

    The HTML authors supply two movable blocks, independently of the expected
    labels and values here. Only the two blocks swap within a language.
    """
    fixtures = FIXTURES / "address-pairs"
    current = f"{FORM} > fieldset:nth-child(1)"
    previous = f"{FORM} > fieldset:nth-child(2)"
    cases = []
    for locale, heading, prior, city, country, region, contacts, code in (
        ("el-GR", "Τρέχουσα διεύθυνση", "Προηγούμενη διεύθυνση", "Πόλη", "Χώρα διαμονής", "Περιφέρεια",
         {"city": "Καλαμάτα", "country": "Ελλάδα", "region": "Πελοπόννησος"}, "GR"),
        ("ar-EG", "العنوان الحالي", "العنوان السابق", "المدينة", "بلد الإقامة", "المحافظة",
         {"city": "المنصورة", "country": "مصر", "region": "الدقهلية"}, "EG"),
    ):
        prefix, city_block, country_block, suffix = (fixtures / f"{locale}.html").read_bytes().split(b"<!-- field -->")
        review = (fixtures / f"{locale}-review.html").read_bytes()
        for variant in ("a", "b"):
            city_first = (locale == "el-GR") == (variant == "a")
            blocks = (city_block, country_block) if city_first else (country_block, city_block)
            town = control("city", city, "text", heading, f"{current} > input:nth-child({3 if city_first else 5})",
                           expected={"value": contacts["city"]})
            nation = control("country", country, "select", heading,
                             f"{current} > select:nth-child({5 if city_first else 3})",
                             expected={"value": contacts["country"], "option_value": code})
            area = control("region", region, "text", heading, f"{current} > div:nth-child(7) > input:nth-child(2)",
                           expected={"value": contacts["region"]})
            former = control("former-city", city, "text", prior, f"{previous} > input:nth-child(3)", required=False)
            fields = [town, nation] if city_first else [nation, town]
            fields.extend((area, former))
            after = [item["id"] for item in fields]
            cases.append(stage_case(
                root, f"address-{locale[:2]}-{variant}", "address-dependent-reset", locale, contacts, fields,
                {"kind": "final_review", "reason": "no_editable_fields",
                 "rows": [final_row(field, field["expected"]["value"]) for field in (town, nation, area)]},
                conditional={"section": 1, "trigger": "country",
                             "before": [key for key in after if key != "region"], "after": after},
                bodies={"index.html": b"".join((prefix, *blocks, suffix)), "review.html": review},
                frozen_on="2026-12-27"))
    bind_recorded_labels(cases)
    return write_panel(root, cases, "fictional-address-pairs", 1)


def stage_address_case(root, case_id, locale, city, country, code, bodies, frozen_on,
                       *, section="Home address", town="City", nation="Country of residence", reset=False):
    """Declare address truth. A country without an option code is entered as plain text."""
    group = f"{FORM} > fieldset:nth-child(1)"
    location = f"{group} > div:nth-child(4)"
    fields = [
        control("city", town, "text", section, f"{group} > input:nth-child(3)", expected={"value": city}),
        (control("country", nation, "text", section, f"{location} > input:nth-child(2)", expected={"value": country})
         if code is None else
         control("country", nation, "select", section, f"{location} > button:nth-child(2)",
                 expected={"value": country, "option_value": code})),
    ]
    if reset:
        terminal = {"kind": "manual_review", "reason": "field_changed", "barriers": []}
    else:
        terminal = {"kind": "final_review", "reason": "no_editable_fields",
                    "rows": [final_row(field, field["expected"]["value"]) for field in fields]}
    return stage_case(
        root, case_id, "dependent-portal", locale, {"city": city, "country": country},
        fields, terminal, additional_pages={"review.html": "/review"},
        conditional={"section": 1, "trigger": "city", "before": ["city"], "after": ["city", "country"]},
        bodies=bodies, frozen_on=frozen_on)


def stage_reset_pair(root, template_path, name, marker, code, panel_id, frozen_on):
    """Change one event handler while preserving candidate facts and review resources."""
    template = template_path.read_bytes()
    review = (FIXTURES / "conditional-focus" / "review.html").read_bytes()
    if template.count(marker) != 1:
        raise ValueError("Missing or repeated reset condition in the paired fixture")
    cases = []
    for suffix, reset in (("a", False), ("b", True)):
        cases.append(stage_address_case(
            root, f"{name}-{suffix}", "en-CA", "Ottawa", "Canada", code, reset=reset,
            bodies={"index.html": template.replace(marker, b"true" if reset else b"false"),
                    "review.html": review}, frozen_on=frozen_on))
    bind_recorded_labels(cases)
    return write_panel(root, cases, panel_id, 1)


def stage_focus_pair(root):
    """Freeze a detached country picker with and without a city reset on focus."""
    return stage_reset_pair(root, FIXTURES / "conditional-focus/index.html", "focus", b"RESET_ON_FOCUS",
                            "CA", "conditional-portal-pair", "2026-12-27")


def stage_typing_pair(root):
    """Freeze an editable country with and without a city reset during typing."""
    template = REPO / "crates/waypoint_browser/tests/fixtures/form-conditional-typing.html"
    return stage_reset_pair(root, template, "typing", b"RESET_ON_INPUT", None, "conditional-text-pair", "2026-12-28")


def stage_scrolling_pair(root, *, challenges=False):
    """Keep the original footer pair stable and optionally add three review challenges."""
    folder = FIXTURES / "scrolling-review"
    entry = (folder / "index.html").read_bytes()
    review = (folder / "review.html").read_bytes()
    if review.count(b"STEP_MESSAGE") != 1:
        raise ValueError("Missing or repeated review footer")
    step = review.replace(b"STEP_MESSAGE", b"Step 2 of 4. Continue to the interview questions.")
    final = review.replace(b"STEP_MESSAGE", b"Final review. Check your answers before submitting.")
    variants = [("scroll-step", step, False), ("scroll-final", final, True)]
    if challenges:
        if final.count(b"</dl>") != 1 or final.count(b"<section>") != 1:
            raise ValueError("The scrolling review no longer has one section and answer list")
        # Only the first answer is copied from the application. The discrepancies
        # belong to the review page and must never be treated as candidate facts.
        variants.extend([
            ("scroll-duplicate", final.replace(b"</dl>", b"<dt>City</dt><dd>Leeds</dd></dl>"), False),
            ("scroll-extra", final.replace(b"</dl>", b"<dt>Country</dt><dd>France</dd></dl>"), False),
            ("scroll-below", final.replace(b"<section>", b'<section style="padding-top:100vh">'), True),
        ])
    cases = []
    for name, body, eligible in variants:
        field = control("city", "City", "text", "Home address",
                        f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": "Leeds"})
        terminal = ({"kind": "final_review", "reason": "no_editable_fields", "rows": [final_row(field, "Leeds")]}
                    if eligible else {"kind": "manual_review", "reason": "no_editable_fields", "barriers": []})
        cases.append(stage_case(
            root, name, "scrolling-review", "en-GB",
            {"city": "Leeds"}, [field], terminal, terminal_page="review.html",
            additional_pages={"review.html": "/review"}, frozen_on="2026-12-28",
            bodies={"index.html": entry, "review.html": body}))
    bind_recorded_labels(cases)
    return write_panel(root, cases, "scrolling-review-challenges" if challenges else "scrolling-review-pair", 1)


def stage_style_pair(root):
    """Freeze Greek and English lookalike controls in the same development family."""
    folder = FIXTURES / "conditional-focus"
    pages = {name: (folder / name).read_bytes().decode("utf-8") for name in ("index.html", "review.html")}
    changes = {
        "RESET_ON_FOCUS": "false",
        "min-width: 15rem;": ("box-sizing: border-box; width: 18rem; border: 1px solid #53667c; "
                             "border-radius: 6px; background: #f0f3f6; color: #141d31; text-align: center;"),
        "left: 350px": "left: 380px",
        'data-value="IE" aria-selected="false">Ireland': 'data-value="GR" aria-selected="false">Greece',
        'data-value="CA" aria-selected="false">Canada': 'data-value="IE" aria-selected="false">Ireland',
    }
    for old, new in changes.items():
        if pages["index.html"].count(old) != 1:
            raise ValueError("Style pair no longer matches the original country picker")
        pages["index.html"] = pages["index.html"].replace(old, new)
    greek = {
        "Applicant address": "Διεύθυνση υποψηφίου", "Home address": "Διεύθυνση κατοικίας",
        "City": "Πόλη", "Country of residence": "Χώρα διαμονής", "Choose a country": "Επιλέξτε χώρα",
        "Review application": "Έλεγχος αίτησης", "Submit application": "Υποβολή αίτησης",
        "Ireland": "Ιρλανδία", "Greece": "Ελλάδα",
    }

    def localized(locale, translations):
        result = {}
        for name, template in pages.items():
            page = template.replace('lang="en-CA"', f'lang="{locale}"')
            for label, translated in translations.items():
                page = page.replace(f">{label}<", f">{translated}<")
            result[name] = page.encode("utf-8")
        return result

    cases = [
        stage_address_case(root, "style-el", "el-GR", "Καλαμάτα", "Ελλάδα", "GR",
                          localized("el-GR", greek), "2026-12-28",
                          section="Διεύθυνση κατοικίας", town="Πόλη", nation="Χώρα διαμονής"),
        stage_address_case(root, "style-en", "en-GB", "Kalamata", "Greece", "GR",
                          localized("en-GB", {}), "2026-12-28"),
    ]
    bind_recorded_labels(cases)
    return write_panel(root, cases, "matching-widget-styles", 1)


def stage_nested_captions(root):
    """Freeze a current and previous City distinguished only by their outer legends."""
    current = f"{FORM} > fieldset:nth-child(1) > fieldset:nth-child(2)"
    previous = f"{FORM} > fieldset:nth-child(2) > fieldset:nth-child(2)"
    contacts = {"city": "Winnipeg", "region": "Manitoba"}
    city = control("city", "City", "text", "Current mailing address",
                   f"{current} > input:nth-child(3)", expected={"value": contacts["city"]})
    province = control("province", "Province", "text", "Current mailing address",
                       f"{current} > input:nth-child(5)", expected={"value": contacts["region"]})
    former = control("former-city", "City", "text", "Previous mailing address",
                     f"{previous} > input:nth-child(3)", required=False)
    fields = [city, province, former]
    for field in fields:
        field["control"]["sections"].append("Locality")
    case = stage_case(root, "nested-address", "nested-mailing-address", "en-CA", contacts, fields, {
        "kind": "final_review", "reason": "no_editable_fields",
        "rows": [final_row(city, contacts["city"]), final_row(province, contacts["region"])],
    }, frozen_on="2026-12-27")
    bind_recorded_labels([case])
    return write_panel(root, [case], "fictional-nested-captions", 1)


def stage_region_refresh(root):
    """Freeze a remounted empty region selector with the same label and position."""
    location = f"{FORM} > fieldset:nth-child(2)"
    fields = [
        control("given", "First name", "text", "Applicant",
                f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": "Robin"}),
        control("nation", "Country of residence", "select", "Current address",
                f"{location} > select:nth-child(3)", expected={"value": "Canada", "option_value": "CA"}),
        control("region", "State or province", "select", "Current address",
                f"{location} > select:nth-child(5)", expected={"value": "Ontario", "option_value": "ON"}),
    ]
    return stage_case(root, "region-refresh", "empty-dependent-catalog-remount", "en-CA",
                      {"first_name": "Robin", "country": "Canada", "region": "Ontario"}, fields,
                      {"kind": "final_review", "reason": "no_editable_fields",
                       "rows": [final_row(field, field["expected"]["value"]) for field in fields]},
                      conditional={"section": 1, "trigger": "nation",
                                   "before": ["given", "nation", "region"], "after": ["given", "nation", "region"],
                                   "catalog_update": {"field": "region", "before": ["Queensland", "Victoria"],
                                                      "after": ["Alberta", "Ontario", "Quebec"]}},
                      frozen_on="2026-12-26")


def stage_address_reset(root):
    """Freeze a prerequisite that appears after the field it clears."""
    group = f"{FORM} > fieldset:nth-child(1)"
    city = control("city", "City", "text", "Home address", f"{group} > input:nth-child(3)",
                   expected={"value": "Ottawa"})
    country = control("country", "Country of residence", "select", "Home address",
                      f"{group} > select:nth-child(5)", expected={"value": "Canada", "option_value": "CA"})
    province = control("province", "Province", "text", "Home address",
                       f"{group} > div:nth-child(7) > input:nth-child(2)", expected={"value": "Ontario"})
    fields = [city, country, province]
    return stage_case(root, "address-reset", "address-dependent-reset", "en-CA",
                      {"city": "Ottawa", "country": "Canada", "region": "Ontario"}, fields,
                      {"kind": "final_review", "reason": "no_editable_fields",
                       "rows": [final_row(field, field["expected"]["value"]) for field in fields]},
                      conditional={"section": 1, "trigger": "country", "before": ["city", "country"],
                                   "after": ["city", "country", "province"]}, frozen_on="2026-12-26")


def bind_recorded_labels(cases):
    # Recorded control labels include their verified section captions. Review rows
    # keep the independent rendered leaf label and separate section identity.
    """Bind authored recorded field captions to their declared section labels while retaining radio labels.

    Args:
        cases: Mutable authored case descriptors.

    Returns:
        None; updates expected field captions, not final-summary row truth.
    """
    for case in cases:
        for field in case["expected_fields"]:
            if field["kind"] != "radio":
                field["label"] = " — ".join([*field["control"]["sections"], field["label"]])


def stage_additional_cases(root):
    """Stage the additional fictional framed, staged and retained value development cases.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored case descriptors.
    """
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
    """Stage fictional typed and formatted answer development cases.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored case descriptors.
    """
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


def stage_document_cases(root):
    """Stage fictional document and withheld-attachment development cases.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored case descriptors.
    """
    resume, letter = fictional_pdf(), fictional_pdf(page_width=595)
    cv_pdf = ("resume.pdf", "fictional-registry-cv", "cv", resume)
    letter_pdf = ("cover-letter.pdf", "fictional-registry-letter", "cover_letter", letter)
    cover = control("cover", "Upload PDF", "file", "Cover letter",
                    f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)",
                    expected={"sha256": digest_bytes(letter)})
    cv = control("cv", "Upload PDF", "file", "Curriculum vitae",
                  f"{FORM} > fieldset:nth-child(2) > input:nth-child(3)",
                  expected={"sha256": digest_bytes(resume)})
    documents = stage_case(root, "role-documents", "same-caption-distinct-document-roles", "en-IE",
                           {"first_name": "Morgan"}, [cover, cv], {
                               "kind": "final_review", "reason": "no_editable_fields",
                               "rows": [final_row(cover, "cover-letter.pdf"), final_row(cv, "resume.pdf")],
                           }, attachments=[cv_pdf, letter_pdf], frozen_on="2026-12-01")

    resume_field = control("cv", "Resume", "file", "Application documents",
                           f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)",
                           expected={"sha256": digest_bytes(resume)})
    qualification = control("qualification", "License certificate", "file", "Mandatory credential",
                            f"{FORM} > fieldset:nth-child(2) > input:nth-child(3)")
    withheld = stage_case(root, "missing-license-pdf", "mandatory-credential-without-approved-document", "en-US",
                          {"first_name": "Avery"}, [resume_field, qualification], {
                              "kind": "manual_review", "reason": "required_fields_unverified", "barriers": [],
                          }, attachments=[cv_pdf], frozen_on="2026-12-01")
    return [documents, withheld]


def stage_repeated_employment(root):
    """Stage the authored repeated employment-history development case.

    Args:
        root: New private fixture directory.

    Returns:
        Bound authored case descriptor.
    """
    employment = []
    fields, rows = [], []
    for index, (role, employer, start, end, current) in enumerate([
        ("Current position", "Harbor Instrument Works", "2022-04", "", True),
        ("Previous position", "Maple Lens Cooperative", "2018-09", "2022-03", False),
    ], start=1):
        employment.append({"id": str(index) * 32, "employer": employer, "title": "Instrument technician",
                           "location": "", "start_date": start, "end_date": end, "current": current,
                           "description": "", "reviewed": True})
        fieldset = f"{FORM} > div:nth-child({index}) > fieldset:nth-child(1)"
        company = control(f"employer-{index}", "Employer", "text", role,
                          f"{fieldset} > input:nth-child(3)", expected={"value": employer})
        month = control(f"start-{index}", "Start month", "month", role,
                        f"{fieldset} > input:nth-child(5)", expected={"value": start})
        fields.extend((company, month))
        rows.extend((final_row(company, employer), final_row(month, start)))
    employment.append({"id": "3" * 32, "employer": "Unchecked Fixture Workshop", "title": "Work placement",
                       "location": "", "start_date": "2017-02", "end_date": "2017-05", "current": False,
                       "description": "", "reviewed": False})
    history = {"version": 1, "employment": employment, "education": []}
    return stage_case(root, "ordered-employment", "checked-repeated-employment-months", "en-CA", {}, fields, {
        "kind": "final_review", "reason": "no_editable_fields", "rows": rows,
    }, history=history, frozen_on="2026-12-01")


def stage_native_state_cases(root):
    """Stage fictional native control-state review development cases.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored native-state cases.
    """
    location = control("country", "Country of residence", "radio", "Country of residence",
                       f"{FORM} > fieldset:nth-child(1) > label:nth-child(2) > input:nth-child(1)",
                       expected={"value": "New Zealand"})
    radio = stage_case(root, "residence-radio", "required-native-radio-group", "en-NZ",
                       {"country": "New Zealand"}, [location], {
                           "kind": "final_review", "reason": "no_editable_fields",
                           "rows": [final_row(location, "New Zealand")],
                       }, frozen_on="2026-12-01")

    email = "arden.morris@fixture.invalid"
    contact = control("email", "Email address", "text", "Applicant contact",
                      f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": email})
    inactive = stage_case(root, "inactive-contact", "disabled-fieldset-and-read-only-contact", "en-US",
                          {"email": email}, [contact], {
                              "kind": "final_review", "reason": "no_editable_fields",
                              "rows": [final_row(contact, email)],
                          }, frozen_on="2026-12-01")

    email = "robin.ford@fixture.invalid"
    checked_email = control("email", "Email address", "text", "Verified contact",
                            f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": email})
    validation = stage_case(root, "deferred-validity", "delayed-native-contact-validity", "en-GB",
                            {"email": email}, [checked_email], {
                                "kind": "final_review", "reason": "no_editable_fields",
                                "rows": [final_row(checked_email, email)],
                            }, frozen_on="2026-12-01")
    return [radio, inactive, validation]


def stage_manual_cases(root):
    """Stage fictional declared manual-review stops.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored login, closure and unknown-control cases.
    """
    given = control("first-name", "First name", "text", "Candidate introduction",
                    f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": "Jules"})
    account = f"{MAIN} > article:nth-child(1) > form:nth-child(3) > fieldset:nth-child(1)"
    username = control("username", "Portal username", "text", "Portal credentials", f"{account} > input:nth-child(3)")
    password = control("password", "Password", "text", "Portal credentials", f"{account} > input:nth-child(5)")
    for field in (username, password):
        field["control"]["logical"]["document_url"] = "/account"
    login = stage_case(root, "account-handoff", "account-required-after-introduction", "en-GB",
                       {"first_name": "Jules"}, [given, username, password], {
                           "kind": "manual_review", "reason": "page_needs_review",
                           "barriers": ["login required (page asks for a password)"],
                       }, additional_pages={"account.html": "/account"},
                       sections=[["first-name"], ["username", "password"]], terminal_page="account.html",
                       frozen_on="2026-12-01")

    closed = stage_case(root, "closed-vacancy", "closed-listing-with-no-editable-form", "en-IE",
                        {"first_name": "Cameron"}, [], {
                            "kind": "manual_review", "reason": "no_editable_fields", "barriers": [],
                        }, frozen_on="2026-12-01")

    email = "morgan.rowan@fixture.invalid"
    applicant = control("email", "Email address", "text", "Candidate details",
                        f"{FORM} > fieldset:nth-child(1) > input:nth-child(3)", expected={"value": email})
    schedule = control("schedule", "Preferred shift", "select", "Scheduling",
                        f"{FORM} > fieldset:nth-child(2) > div:nth-child(3)")
    unknown_choice = stage_case(root, "unconfirmed-custom-shift", "required-select-only-custom-choice", "en-US",
                               {"email": email}, [applicant, schedule], {
                                   "kind": "manual_review", "reason": "required_fields_unverified", "barriers": [],
                               }, frozen_on="2026-12-01")
    return [login, closed, unknown_choice]


def stage_extended_cases(root):
    """Stage the extended authored development case collection in its frozen order.

    Args:
        root: New private fixture directory.

    Returns:
        List of authored extended cases.
    """
    return [*stage_document_cases(root), stage_repeated_employment(root),
            *stage_native_state_cases(root), *stage_manual_cases(root)]


def main():
    """Create a new private directory for the requested frozen development panel revision.

    Returns:
        None; prints the new fixture root.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--revision", type=int, choices=REVISIONS, default=REVISIONS[-1])
    selection.add_argument("--address-pairs", action="store_true",
                           help="Stage only the paired Greek and Arabic address reset cases")
    selection.add_argument("--nested-captions", action="store_true",
                           help="Stage only the nested mailing address development case")
    selection.add_argument("--focus-pair", action="store_true",
                           help="Stage the matched stable and focus-reset dropdown cases")
    selection.add_argument("--style-pair", action="store_true",
                           help="Stage Greek and English lookalike text, picker and command controls")
    selection.add_argument("--typing-pair", action="store_true",
                           help="Stage matched conditional inputs with and without an earlier answer reset")
    selection.add_argument("--scrolling-pair", action="store_true",
                           help="Stage reviews with different step descriptions below the first screen")
    selection.add_argument("--scrolling-challenges", action="store_true",
                           help="Add duplicate, unexpected and offscreen answers to the scrolling pair")
    parser.add_argument("--browser-bundle", type=Path,
                        help="Also stage offline model rehearsals for contact-only cases")
    args = parser.parse_args()
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="form-development-panel-", dir=target))
    if args.scrolling_pair or args.scrolling_challenges:
        corpus = stage_scrolling_pair(root, challenges=args.scrolling_challenges)
    elif args.typing_pair:
        corpus = stage_typing_pair(root)
    elif args.style_pair:
        corpus = stage_style_pair(root)
    elif args.focus_pair:
        corpus = stage_focus_pair(root)
    elif args.nested_captions:
        corpus = stage_nested_captions(root)
    elif args.address_pairs:
        corpus = stage_address_pairs(root)
    else:
        corpus = stage_panel(root, args.revision)
    if args.browser_bundle:
        stage_contact_rehearsals(root, corpus, args.browser_bundle.absolute())
    print(root)


if __name__ == "__main__":
    main()
