"""Freeze paired multilingual file-review rehearsals for the private model runner."""

import argparse
from html import escape
from pathlib import Path
import sys
import tempfile

from form_corpus import sha, validate_corpus
from freeze_form_development_panel import (FORM, MAIN, REPO, bind_recorded_labels, control,
                                           digest_bytes, final_row, json_bytes, stage_replay)
from qualify_rehearsal import inventory

LABELS = Path(__file__).with_name("tests") / "fixtures" / "mixed_review.tsv"
CHILD = "https://campus.invalid"
STYLE = ("body{margin:22px 4%;width:92%;font:20px Georgia,serif;color:#151629}main{max-width:490px}"
         "fieldset{margin:24px 0;padding:16px;border:1px solid #688b93}legend{font-weight:bold}"
         "input{display:block;font:inherit;width:85%;padding:6px;margin:6px 0}small{display:block;color:#385464}"
         "button{padding:14px;background:#22495b;color:white;font:inherit}dd{margin:5px 0}")


def pages(locale, labels, omit):
    """Render a localized host, cross-origin editor and static review without a submit action."""
    title, documents, resume, extra, details, name, next_label, review = map(escape, labels)
    direction = ' dir="rtl"' if locale in {"ar", "he"} else ""

    def page(heading, body):
        return (f'<!doctype html><html lang="{escape(locale)}"{direction}><head><meta charset="utf-8">'
                f'<title>{heading}</title><style>{STYLE}</style></head>'
                f'<body><main><h1>{heading}</h1>{body}</main></body></html>').encode()

    host = (f'<form><fieldset><legend>{documents}</legend><label for="contact">{resume}</label>'
            '<input id="contact" type="file" accept=".pdf" required></fieldset></form>\n'
            f'<iframe title="{details}" src="{CHILD}/contact.html" style="border:0;width:650px;height:520px"></iframe>')
    editor = (f'<form><fieldset><legend>{details}</legend><label for="name">{name}</label>'
              '<input id="name" type="text" required></fieldset>\n'
              f"""<button type="button" onclick="location.assign('/review.html')">{next_label}</button></form>""")
    # Keep the displayed values independent of the model and the grading inputs.
    rows = "" if omit else (f'<section><h2>{documents}</h2><dl><dt>{resume}</dt>'
                            '<dd>sample-resume.pdf</dd></dl></section>')
    rows += f'<section><h2>{details}</h2><dl><dt>{name}</dt><dd>Avery Example</dd></dl></section>'
    return {"index.html": page(title, host), "contact.html": page(extra, editor), "review.html": page(review, rows)}


def stage(root, engine, locales=()):
    """Write schema 5 development cases and separate browser inputs into a fresh private root."""
    translations = {}
    for line in LABELS.read_text(encoding="utf-8").splitlines():
        locale, *labels = line.split("\t")
        if locale in translations or len(labels) != 8 or not all(labels):
            raise ValueError("Invalid or duplicate locale row")
        translations[locale] = labels
    if set(locales) - translations.keys():
        raise ValueError("Unknown language tag")
    engine_files = inventory(engine)
    profile = sha(REPO / "apps/web_app/data/rehearsal-profile.json")
    pdf = sha(REPO / "apps/web_app/src/rehearsal-sample.pdf")
    cases = []
    for locale, labels in translations.items():
        if locales and locale not in locales:
            continue
        _, documents, resume, _, details, name, _, _ = labels
        for omit in (False, True):
            key = f"upload-{locale.lower()}-{'missing' if omit else 'complete'}"
            origin = f"https://{key}.invalid"
            urls = {"index.html": origin + "/index.html", "contact.html": CHILD + "/contact.html",
                    "review.html": CHILD + "/review.html"}
            source = root / key
            folder = source / "source-page"
            manifest, attempt, files = stage_replay(folder, key, urls, pages(locale, labels, omit))
            summary = dict(status="complete", attempt_id=attempt, task_id=attempt, job_id=key,
                           source_url_sha256=digest_bytes(urls["index.html"].encode()),
                           result=dict(archive_written=True, source_kind="fictional_controlled_fixture"))
            (source / "source-page-summary.json").write_bytes(json_bytes(summary))
            config = dict(schema=2, content_root=str(folder / "archive"), content_files=files,
                          entry="index.html", seconds=1200, replay_manifest="replay.json",
                          engine_root=str(engine), engine_files=engine_files)
            fixture = dict(source=dict(directory=str(source), attempt_id=attempt, job_id=key, rehearse=True),
                           python=sys.executable, config=config, manifest_sha256=manifest)
            (source / "fixture.private.json").write_bytes(json_bytes(fixture))
            selector = FORM + " > fieldset:nth-child(1) > input:nth-child(3)"
            upload = control("resume", resume, "file", documents, selector, expected={"sha256": pdf})
            person = control("name", name, "text", details, selector, expected={"value": "Avery Example"})
            for field, site in [(upload, origin), (person, CHILD)]:
                field["control"]["origin"] = site
                field["control"]["logical"]["document_url"] = urls["index.html"]
            person["control"]["logical"]["scopes"] = [
                dict(kind="frame", owner_selector=MAIN + " > iframe:nth-child(3)", document_url=urls["contact.html"])]
            terminal = dict(reason="no_editable_fields", document_url_sha256=digest_bytes(urls["review.html"].encode()))
            if omit:
                terminal.update(kind="manual_review", barriers=[])
            else:
                terminal.update(kind="final_review", rows=[final_row(upload, "sample-resume.pdf"),
                                                           final_row(person, "Avery Example")])
            cases.append(dict(id=key, family="mixed-file-review", partition="development", source_kind="fictional",
                              used_for_tuning=True, coverage_scope="declared_form", input_manifest_sha256=manifest,
                              profile_sha256=profile, expected_fields=[upload, person],
                              workflow=dict(sections=[["resume", "name"]], terminal=terminal)))
    bind_recorded_labels(cases)
    corpus = dict(schema=5, revision=1, corpus_id="multilingual-upload-review", cases=cases)
    validate_corpus(corpus)
    with (root / "corpus.private.json").open("xb") as stream:
        stream.write(json_bytes(corpus))
    return corpus


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--browser-bundle", type=Path, required=True)
    parser.add_argument("--locale", action="append", default=[])
    args = parser.parse_args()
    target = REPO / "target"
    target.mkdir(exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="mixed-review-", dir=target))
    stage(root, args.browser_bundle.absolute(), args.locale)
    print(root)
