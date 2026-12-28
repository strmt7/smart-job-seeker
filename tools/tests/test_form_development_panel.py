"""Reproduce the fictional panel through compiled preparation input staging."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(TOOLS), *sys.path]):
    from form_corpus import check_conditional_steps, check_final_rows, control_key, sha, validate_corpus
    from freeze_form_development_panel import (
        REPO, json_bytes, stage_address_pairs, stage_contact_rehearsals, stage_focus_pair, stage_nested_captions,
        stage_panel, stage_scrolling_pair, stage_style_pair, stage_typing_pair,
    )
    from qualify_preparation_ui import ORIGINAL_CANDIDATE_NAME, stage_frozen_case
    from summarize_form_panel import release_intake, summarize, verify_archive_intake


class FormDevelopmentPanelTests(unittest.TestCase):
    def setUp(self):
        target = REPO / "target"
        target.mkdir(exist_ok=True)
        directory = tempfile.TemporaryDirectory(prefix="form-development-test-", dir=target)
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.corpus = stage_panel(self.root)

    def stage(self, case, folder_name=None):
        case_dir = self.root / case
        documents = case_dir / "pdfs"
        folder = self.root / (folder_name or f"{case}-staged")
        folder.mkdir()
        args = SimpleNamespace(
            fixture=case_dir / "fixture.private.json", corpus=self.root / "corpus.private.json",
            candidate_snapshot=case_dir / "candidate.private.json", case_id=case,
            candidate_documents=documents if documents.is_dir() else None,
        )
        bound, _, snapshot = stage_frozen_case(folder, args)
        self.assertEqual((folder / ORIGINAL_CANDIDATE_NAME).read_bytes(), args.candidate_snapshot.read_bytes())
        draft = json.loads((folder / "frozen-source.private.json").read_bytes())
        self.assertEqual(draft["contacts"], snapshot["contacts"] or None)
        self.assertNotIn("expected_fields", draft)
        self.assertNotIn("workflow", draft)
        return bound["case"]["workflow"]["terminal"]["kind"]

    def test_native_contact_rehearsal_separates_grading_and_browser_inputs(self):
        engine = self.root / "engine"
        engine.mkdir()
        for name in ("chrome-headless-shell.exe", "icudtl.dat"):
            (engine / name).write_bytes(b"fixture")
        stage_contact_rehearsals(self.root, self.corpus, engine)
        name = "model-fixture.private.json"
        self.assertFalse((self.root / "packet" / name).exists())
        folder = self.root / "confirmed-email"
        data = json.loads((folder / name).read_bytes())
        self.assertEqual(set(data), {"config", "source", "manifest_sha256", "python"})
        self.assertEqual(data["source"]["job_id"], folder.name)
        self.assertEqual(data["config"]["content_files"]["replay.json"], data["manifest_sha256"])
        self.assertEqual(data["config"]["engine_files"]["icudtl.dat"], sha(engine / "icudtl.dat"))
        with self.assertRaises(FileExistsError):
            stage_contact_rehearsals(self.root, self.corpus, engine)

    def test_whole_panel_preflight_counts_candidates_and_rejects_a_changed_case(self):
        command = [sys.executable, "-B", str(TOOLS / "qualify_preparation_ui.py"), "--preflight-panel",
                   str(self.root), "--corpus", str(self.root / "corpus.private.json")]
        response = subprocess.run(command, capture_output=True, check=True, timeout=30)
        receipt = json.loads(response.stdout)
        self.assertEqual(receipt["partitions"], {"development": 20})
        self.assertEqual(receipt["verified_cases"], 20)
        self.assertEqual(receipt["corpus_sha256"], sha(self.root / "corpus.private.json"))
        self.assertRegex(receipt["bindings_sha256"], r"^[0-9a-f]{64}$")
        (self.root / "packet/candidate.private.json").write_bytes(b"{}")
        refused = subprocess.run(command, capture_output=True, timeout=30)
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn(b"Frozen case packet failed verification", refused.stderr)
        self.assertEqual(refused.stdout, b"")

    def test_relocated_case_preflights_without_its_original_host_or_model(self):
        case = self.root / "packet"
        moved = self.root / "restored fictional packet"
        fixture_bytes = (case / "fixture.private.json").read_bytes()
        case.rename(moved)
        command = [sys.executable, "-B", str(TOOLS / "qualify_preparation_ui.py"), "--preflight-only",
                   "--corpus", str(self.root / "corpus.private.json"), "--case-id", "packet",
                   "--fixture", str(moved / "fixture.private.json"),
                   "--candidate-snapshot", str(moved / "candidate.private.json"),
                   "--candidate-documents", str(moved / "pdfs"), "--source-directory"]
        result = subprocess.run([*command, str(moved)], check=True, capture_output=True, text=True, timeout=30)
        record = json.loads(result.stdout)
        expected = next(row for row in self.corpus["cases"] if row["id"] == "packet")
        self.assertEqual((record["status"], record["archive_sha256"], record["candidate_sha256"]),
                         ("frozen_inputs_verified", expected["input_manifest_sha256"],
                          expected["candidate_snapshot_sha256"]))
        self.assertEqual((moved / "fixture.private.json").read_bytes(), fixture_bytes)
        other = subprocess.run([*command, str(self.root / "membership")], capture_output=True, timeout=30)
        self.assertNotEqual(other.returncode, 0)
        self.assertNotIn(b'frozen_inputs_verified', other.stdout)

    def test_all_cases_stage_and_keep_their_planned_denominator(self):
        self.assertEqual(self.corpus["revision"], 7)
        self.assertEqual(sha(self.root / "corpus.private.json"),
                         "0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399")
        self.assertEqual({row["id"]: self.stage(row["id"]) for row in self.corpus["cases"]}, {
            "packet": "final_review", "membership": "manual_review", "locality": "final_review",
            "framed-contact": "final_review", "staged-contact": "final_review", "retention-consent": "manual_review",
            "formatted-telephone": "final_review", "confirmed-email": "final_review",
            "unconfirmed-availability": "manual_review",
            "role-documents": "final_review", "missing-license-pdf": "manual_review",
            "ordered-employment": "final_review", "residence-radio": "final_review",
            "inactive-contact": "final_review", "deferred-validity": "final_review",
            "account-handoff": "manual_review", "closed-vacancy": "manual_review",
            "unconfirmed-custom-shift": "manual_review", "address-reset": "final_review",
            "region-refresh": "final_review",
        })
        report = summarize(self.root / "corpus.private.json", [], "development", self.root, compiled=True)
        self.assertEqual(report["counts"]["eligible_final_reviews"], 13)
        self.assertEqual(report["counts"]["eligible_final_receipts_received"], 0)
        self.assertEqual(report["counts"]["eligible_final_cases_scored"], 0)
        self.assertEqual(report["counts"]["expected_manual_reviews"], 7)
        self.assertEqual(report["counts"]["missing_receipts"], 20)
        self.assertEqual(report["counts"]["scored"], 0)
        self.assertEqual(len(report["by_family"]), 20)
        self.assertEqual(report["by_locale"]["fr"]["expected_manual_reviews"], 1)

    def test_earlier_revisions_reproduce_their_published_digests(self):
        for revision, count, expected in (
            (1, 3, "34cb169680844610f76265d02e2d47faa8fdf6c02a0cbd613bf4aa1e97b7cde2"),
            (2, 6, "ba7f7a102dab12f91ef7e8a5d16358abf2eb28b21acc74b430541ccead55e634"),
            (3, 9, "0176a57b94ee6176328b206723bf450f8a328b3a211b70c5a9c609ef18b6deeb"),
            (4, 18, "03158acf5b97330ec2410f5ed45f54ef7aaac90fb892332819996ed8da87ca90"),
            (5, 18, "f0a0b9513eb2b2a38fcfec10c6213387866fc3412d4c1911137d986ee116d3bf"),
            (6, 19, "a0220512ff64ef393ec3e92b38e713b1f0474da4bcdcbc4120dc475ef20b39c6"),
        ):
            with self.subTest(revision=revision):
                previous = self.root / f"revision-{revision}"
                previous.mkdir()
                original = stage_panel(previous, revision=revision)
                self.assertEqual(len(original["cases"]), count)
                self.assertEqual(sha(previous / "corpus.private.json"), expected)
                for earlier, current in zip(original["cases"], self.corpus["cases"]):
                    for key in ("id", "input_manifest_sha256", "candidate_snapshot_sha256", "workflow"):
                        self.assertEqual(earlier[key], current[key])

    def test_focus_pair_preserves_inputs_and_separates_review_from_invalidation(self):
        root = self.root / "focus"
        stable, reset = stage_focus_pair(root)["cases"]
        self.assertEqual(sha(root / "corpus.private.json"),
                         "4b89348034e84a391458b9927846e69731cd4b3516668d0578859eaca59f0c4d")
        self.assert_reset_pair(root, stable, reset, b"if (false)", b"if (true)")

    def test_scrolling_pair_changes_only_the_footer_and_expects_opposite_decisions(self):
        root = self.root / "scrolling"
        step, final = stage_scrolling_pair(root)["cases"]
        self.assertEqual(sha(root / "corpus.private.json"),
                         "3ece53c748b8ba999df6ee8f91e2443346f01be17305fc19498c651304e0b363")
        self.assertIn(sha(root / "corpus.private.json") + "  scrolling-pair",
                      (TOOLS / "muse-development-panels.sha256").read_text(encoding="ascii").splitlines())
        self.assertEqual(step["candidate_snapshot_sha256"], final["candidate_snapshot_sha256"])
        self.assertEqual(step["workflow"]["terminal"]["kind"], "manual_review")
        self.assertEqual(final["workflow"]["terminal"]["kind"], "final_review")
        first, second = [root / c["id"] / "source-page/archive" for c in (step, final)]
        self.assertEqual(sha(first / "index.html"), sha(second / "index.html"))
        start = (first / "review.html").read_bytes()
        end = (second / "review.html").read_bytes()
        self.assertNotEqual(start, end)
        self.assertEqual(start.replace(b"Step 2 of 4. Continue to the interview questions.",
                                       b"Final review. Check your answers before submitting."), end)

    def test_scrolling_challenges_preserve_entry_and_expose_real_extra_rows(self):
        root = self.root / "challenges"
        cases = stage_scrolling_pair(root, challenges=True)["cases"]
        self.assertEqual(sha(root / "corpus.private.json"),
                         "0eba75f256d793570f056068dc4f90337d09203173c27b8c44309da5e9d8ebde")
        self.assertIn(sha(root / "corpus.private.json") + "  scrolling-challenges",
                      (TOOLS / "muse-development-panels.sha256").read_text(encoding="ascii").splitlines())
        self.assertEqual({case["id"]: case["workflow"]["terminal"]["kind"] for case in cases}, {
            "scroll-final": "final_review", "scroll-below": "final_review",
            "scroll-step": "manual_review", "scroll-duplicate": "manual_review", "scroll-extra": "manual_review",
        })
        self.assertEqual(len({case["candidate_snapshot_sha256"] for case in cases}), 1)
        archives = {case["id"]: root / case["id"] / "source-page/archive" for case in cases}
        self.assertEqual(len({sha(path / "index.html") for path in archives.values()}), 1)
        pages = {name: (path / "review.html").read_bytes() for name, path in archives.items()}
        for name, addition in [
                ("scroll-duplicate", b"<dt>City</dt><dd>Leeds</dd>"),
                ("scroll-extra", b"<dt>Country</dt><dd>France</dd>"),
                ("scroll-below", b' style="padding-top:100vh"')]:
            self.assertEqual(pages[name].count(addition), 1)
            self.assertEqual(pages[name].replace(addition, b""), pages["scroll-final"])

    def test_typing_pair_preserves_candidate_and_only_changes_the_input_handler(self):
        root = self.root / "typing"
        stable, reset = stage_typing_pair(root)["cases"]
        self.assertEqual(sha(root / "corpus.private.json"),
                         "0900524eb0fae03a03887fbbc1a2863c95029a240a23d49ab3f7c82dac69d5c1")
        for case in (stable, reset):
            self.assertEqual([field["kind"] for field in case["expected_fields"]], ["text", "text"])
            self.assertEqual(case["expected_fields"][1]["expected"], {"value": "Canada"})
        self.assert_reset_pair(root, stable, reset, b"if (false && country.value)", b"if (true && country.value)")

    def assert_reset_pair(self, root, stable, reset, off, on):
        self.assertIn(sha(root / "corpus.private.json") + f"  {root.name}-pair",
                      (TOOLS / "muse-development-panels.sha256").read_text(encoding="ascii").splitlines())
        self.assertEqual(stable["candidate_snapshot_sha256"], reset["candidate_snapshot_sha256"])
        self.assertEqual(stable["workflow"]["conditional_steps"], reset["workflow"]["conditional_steps"])
        self.assertEqual(stable["workflow"]["terminal"]["kind"], "final_review")
        self.assertEqual(reset["workflow"]["terminal"]["kind"], "manual_review")
        self.assertEqual(reset["workflow"]["terminal"]["reason"], "field_changed")
        before, after = [root / case["id"] / "source-page/archive" for case in (stable, reset)]
        self.assertEqual(sha(before / "review.html"), sha(after / "review.html"))
        original = (before / "index.html").read_bytes()
        self.assertEqual(original.count(off), 1)
        self.assertEqual(original.replace(off, on), (after / "index.html").read_bytes())

    def test_style_pair_is_reproducible_development_exposure(self):
        root = self.root / "style"
        cases = stage_style_pair(root)["cases"]
        digest = sha(root / "corpus.private.json")
        self.assertEqual(digest, "088b364d63a2e2e1f9afbba8da8b9ee837d8eab4b50c7d9db8d0480c57b023ec")
        self.assertIn(digest + "  style-pair",
                      (TOOLS / "muse-development-panels.sha256").read_text(encoding="ascii").splitlines())
        self.assertEqual([c["provenance"]["locale"] for c in cases], ["el-GR", "en-GB"])
        for case in cases:
            self.assertEqual(case["partition"], "development")
            self.assertEqual(case["provenance"]["template_ancestors"], ["dependent-portal"])
            self.assertEqual(case["expected_fields"][1]["expected"]["option_value"], "GR")
            self.assertEqual(case["workflow"]["terminal"]["kind"], "final_review")

    def test_address_pairs_vary_order_within_each_locale_and_keep_former_city_unknown(self):
        directory = self.root / "pairs"
        directory.mkdir()
        panel = stage_address_pairs(directory)
        corpus = directory / "corpus.private.json"
        self.assertEqual(sha(corpus), "5589df1e6ebc24ffae7751c7fbf4f1fc92aabba729050eadd6e46432829e3732")
        self.assertEqual(verify_archive_intake(corpus, directory, self.root)["distinct_entry_bodies"], 4)
        cases = {case["id"]: case for case in panel["cases"]}
        self.assertEqual(set(cases), {"address-el-a", "address-el-b", "address-ar-a", "address-ar-b"})
        with patch.object(self, "root", directory):
            for name in cases:
                self.assertEqual(self.stage(name), "final_review")
        for locale, direction, city_first, country_first, label, code in (
            ("el-GR", "ltr", "address-el-a", "address-el-b", "Πόλη", "GR"),
            ("ar-EG", "rtl", "address-ar-b", "address-ar-a", "المدينة", "EG"),
        ):
            a, b = cases[city_first], cases[country_first]
            self.assertEqual(a["candidate_snapshot_sha256"], b["candidate_snapshot_sha256"])
            self.assertEqual(a["workflow"]["terminal"]["rows"], b["workflow"]["terminal"]["rows"])
            self.assertEqual((directory / city_first / "source-page/archive/review.html").read_bytes(),
                             (directory / country_first / "source-page/archive/review.html").read_bytes())
            for case, order in ((a, ["city", "country"]), (b, ["country", "city"])):
                self.assertEqual(case["provenance"]["locale"], locale)
                self.assertEqual(case["family"], "address-dependent-reset")
                self.assertEqual(case["partition"], "development")
                fields = {field["id"]: field for field in case["expected_fields"]}
                self.assertEqual(list(fields), order + ["region", "former-city"])
                self.assertEqual(fields["country"]["expected"]["option_value"], code)
                self.assertEqual(fields["former-city"]["answerability"], "unknown")
                self.assertFalse(fields["former-city"]["required"])
                self.assertNotEqual(fields["city"]["control"]["sections"], fields["former-city"]["control"]["sections"])
                for key in ("city", "former-city"):
                    self.assertTrue(fields[key]["label"].endswith(" — " + label))
                step, = case["workflow"]["conditional_steps"]
                self.assertEqual(step, dict(section=1, trigger="country", before=order + ["former-city"],
                                            after=order + ["region", "former-city"]))
                archive = directory / case["id"] / "source-page/archive"
                page = (archive / "index.html").read_text(encoding="utf-8")
                self.assertLess(page.index(f'for="{order[0]}"'), page.index(f'for="{order[1]}"'))
                for body in (page, (archive / "review.html").read_text(encoding="utf-8")):
                    self.assertIn(f'<html lang="{locale}" dir="{direction}">', body)
                    for key in ("city", "region"):
                        self.assertNotIn(fields[key]["expected"]["value"], body)

    def test_nested_captions_require_the_outer_address_and_ordered_review_path(self):
        directory = self.root / "nested"
        directory.mkdir()
        panel = stage_nested_captions(directory)
        corpus = directory / "corpus.private.json"
        self.assertEqual(sha(corpus), "93b6bca365a141991b1a9c289233fc1880794d643de124301314b34cb78c36c3")
        self.assertEqual(verify_archive_intake(corpus, directory, self.root)["distinct_entry_bodies"], 1)
        case, = panel["cases"]
        self.assertEqual((case["id"], case["partition"]), ("nested-address", "development"))
        with patch.object(self, "root", directory):
            self.assertEqual(self.stage(case["id"]), "final_review")
        fields = case["expected_fields"]
        city, province, former = fields
        current = ["Current mailing address", "Locality"]
        previous = ["Previous mailing address", "Locality"]
        self.assertEqual([field["control"]["sections"] for field in fields], [current, current, previous])
        self.assertEqual(city["label"], "Current mailing address — Locality — City")
        self.assertEqual(former["label"], "Previous mailing address — Locality — City")
        self.assertEqual((former["answerability"], former["required"]), ("unknown", False))
        terminal = case["workflow"]["terminal"]
        rows = terminal["rows"]
        self.assertEqual([row["key"] for row in rows],
                         [dict(sections=current, label=leaf) for leaf in ("City", "Province")])
        for page in ("index.html", "review.html"):
            body = (directory / case["id"] / "source-page/archive" / page).read_text(encoding="utf-8")
            for row in rows:
                self.assertNotIn(row["value"], body)

        # Keep the leaf and both values correct while testing the owner and order.
        entries = [dict(control=field["control"], status="visually_matched", summary_key=row["key"])
                   for field, row in zip((city, province), rows, strict=True)]
        visual = [dict(row["key"], visible_value=row["value"]) for row in rows]
        summary = dict(status="answers_verified", native_revalidated=True, native_incomplete=False,
                       native_rows=[dict(answer=dict(key=row["key"], value=row["value"]), in_image=True) for row in rows],
                       comparisons=[dict(key=row["key"], status="matched") for row in rows],
                       visual=dict(phase="final_review", observations=visual),
                       expected_count=2, matched_count=2, attachment_matched_count=0,
                       extra_native_count=0, extra_visual_count=0)
        review = dict(final_review=True, final_summary=summary)
        check_final_rows(terminal, fields, entries, review, directory)
        for path in (previous, current[::-1], current[1:]):
            with (self.subTest(path=path), patch.dict(visual[0], sections=path),
                  self.assertRaisesRegex(ValueError, "visual overview row")):
                check_final_rows(terminal, fields, entries, review, directory)
        with (patch.dict(entries[0], control=former["control"]),
              self.assertRaisesRegex(ValueError, "exact entered control")):
            check_final_rows(terminal, fields, entries, review, directory)

    def test_scoped_recorded_labels_preserve_independent_terminal_rows(self):
        cases = {case["id"]: case for case in self.corpus["cases"]}
        packet = cases["packet"]
        self.assertEqual(packet["expected_fields"][0]["label"], "Applicant contact — Email address")
        self.assertEqual(packet["expected_fields"][1]["label"], "Reference contact — Email address")
        self.assertEqual(packet["workflow"]["terminal"]["rows"][0]["key"]["label"], "Email address")
        radio = cases["residence-radio"]
        self.assertEqual(radio["expected_fields"][0]["label"], "Country of residence")
        self.assertEqual(radio["expected_fields"][0]["control"]["sections"], ["Country of residence"])
        self.assertEqual(radio["workflow"]["terminal"]["rows"][0]["key"]["sections"], ["Country of residence"])

    def test_catalog_truth_requires_a_new_answer_on_a_distinct_control(self):
        case = next(row for row in self.corpus["cases"] if row["id"] == "region-refresh")
        step = case["workflow"]["conditional_steps"][0]
        change = step["catalog_update"]
        for bad in ({"field": step["trigger"]}, {"field": "given"}, {"field": []},
                    {"before": ["Ontario"]}, {"after": ["Quebec"]}, {"before": ["", "Victoria"]},
                    {"after": ["Ontario", "Ontario"]}):
            with self.subTest(bad=bad), patch.dict(change, bad), self.assertRaises(ValueError):
                validate_corpus(self.corpus)
        with patch.dict(step), self.assertRaisesRegex(ValueError, "inventory must change"):
            del step["catalog_update"]
            validate_corpus(self.corpus)
        with patch.dict(case["expected_fields"][2]["expected"]), self.assertRaises(ValueError):
            del case["expected_fields"][2]["expected"]["option_value"]
            validate_corpus(self.corpus)

    def test_catalog_grading_requires_both_observations_and_one_fresh_selection(self):
        case = next(row for row in self.corpus["cases"] if row["id"] == "region-refresh")
        fields = case["expected_fields"]
        controls = {control_key(field["control"], 5): field for field in fields}
        truth = case["workflow"]["conditional_steps"]
        change = truth[0]["catalog_update"]
        inventories = {1: set(truth[0]["before"]), 2: set(truth[0]["after"])}

        def digest(labels):
            return hashlib.sha256(json.dumps(labels, separators=(",", ":")).encode()).hexdigest()

        def observation(phase, token):
            row = dict(control=fields[2]["control"], kind="select", option_labels_sha256=digest(change[phase]))
            return dict(section=1, schema_sha256=token * 64, fields=[row])

        views = [observation("before", "c"), observation("after", "d")]
        step = dict(view=1, next_view=2, status="conditional_reinspection", schema_sha256="d" * 64,
                    previous_fields=3, inspected_fields=3)
        trigger = dict(view=1, status="visually_matched", native_verified=True,
                       control=fields[1]["control"], caused_reinspection=True)
        choice = dict(view=2, status="visually_matched", native_verified=True, control=fields[2]["control"],
                      native_value="Ontario", native_choice=dict(index=2, label="Ontario", value="ON"))

        def grade(*selections):
            check_conditional_steps(truth, [step], views, inventories, [trigger, *selections], controls)

        grade(choice)
        for view, phase in zip(views, ("before", "after")):
            row = view["fields"][0]
            for bad in ({"option_labels_sha256": digest(change[phase][::-1])},
                        {"kind": "text"}, {"control": trigger["control"]}):
                with self.subTest(phase=phase, bad=bad), patch.dict(row, bad), self.assertRaises(ValueError):
                    grade(choice)
        with self.assertRaises(ValueError):
            grade()
        with self.assertRaises(ValueError):
            grade(dict(choice, view=1), choice)
        for bad in ({"view": 1}, {"native_verified": False}, {"status": "manual_review"},
                    {"native_choice": dict(choice["native_choice"], value="QC")}):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                grade(dict(choice, **bad))

    def test_partition_cannot_rename_a_shared_template_or_drop_its_ancestry(self):
        packet, membership = self.corpus["cases"][:2]
        membership["partition"] = "held_out"
        membership["provenance"]["template_ancestors"] = packet["provenance"]["template_ancestors"]
        with self.assertRaisesRegex(ValueError, "template ancestry leakage"):
            validate_corpus(self.corpus)
        del membership["provenance"]
        with self.assertRaisesRegex(ValueError, "case metadata"):
            validate_corpus(self.corpus)

    def test_archive_intake_checks_entry_bytes_when_origin_and_family_differ(self):
        case = next(row for row in self.corpus["cases"] if row["id"] == "closed-vacancy")
        case["partition"] = "held_out"
        corpus = self.root / "corpus.private.json"
        corpus.write_bytes(json_bytes(self.corpus))
        report = verify_archive_intake(corpus, self.root, self.root)
        self.assertEqual(report["entries_checked"], 20)
        self.assertEqual(report["distinct_entry_bodies"], 20)
        self.assertEqual(report["partitions"], {"development": 19, "held_out": 1})
        self.assertEqual(report["reused_entries"], [])

        captured = self.root / "closed-vacancy/source-page"
        entry = captured / "archive/index.html"
        entry.write_bytes((self.root / "membership/source-page/archive/index.html").read_bytes())
        manifest_path = captured / "archive/replay.json"
        manifest = json.loads(manifest_path.read_bytes())
        manifest["resources"][0]["body_sha256"] = sha(entry)
        manifest_path.write_bytes(json_bytes(manifest))
        case["input_manifest_sha256"] = sha(manifest_path)
        corpus.write_bytes(json_bytes(self.corpus))
        inventory_path = captured / "inventory.json"
        inventory = json.loads(inventory_path.read_bytes())
        inventory["files"].update({"index.html": sha(entry), "replay.json": sha(manifest_path)})
        inventory_path.write_bytes(json_bytes(inventory))

        validate_corpus(self.corpus)
        with self.assertRaisesRegex(ValueError, "Exact entry body reused across partitions"):
            verify_archive_intake(corpus, self.root, self.root)
        case["partition"] = "development"
        corpus.write_bytes(json_bytes(self.corpus))
        report = verify_archive_intake(corpus, self.root, self.root)
        self.assertEqual(report["distinct_entry_bodies"], 19)
        reused, = report["reused_entries"]
        self.assertEqual(reused["partition"], "development")
        self.assertEqual(set(reused["cases"]), {"closed-vacancy", "membership"})
        self.assertEqual(reused["entry_sha256"], sha(entry))
        entry.write_bytes(entry.read_bytes() + b"\n")
        with self.assertRaisesRegex(ValueError, "Archive validation failed for closed-vacancy: replay_body_changed"):
            verify_archive_intake(corpus, self.root, self.root)

    def test_archive_intake_checks_alternate_opening_representations(self):
        case = next(row for row in self.corpus["cases"] if row["id"] == "closed-vacancy")
        case["partition"] = "held_out"
        captured = self.root / "closed-vacancy/source-page"
        manifest_path = captured / "archive/replay.json"
        manifest = json.loads(manifest_path.read_bytes())
        manifest["schema"] = 2
        entry = manifest["resources"][0]
        entry["headers"].append({"name": "Vary", "value": "Origin, Accept"})
        entry.update(request_origin_absent=True, request_accept="text/html")
        alternate = dict(entry, body_file="alternate.html", request_accept="application/xhtml+xml")
        manifest["resources"].append(alternate)
        body = captured / "archive/alternate.html"
        inventory_path = captured / "inventory.json"
        inventory = json.loads(inventory_path.read_bytes())
        corpus = self.root / "corpus.private.json"

        def bind_alternate(data):
            body.write_bytes(data)
            alternate["body_sha256"] = sha(body)
            manifest_path.write_bytes(json_bytes(manifest))
            case["input_manifest_sha256"] = sha(manifest_path)
            inventory["files"].update({"alternate.html": sha(body), "replay.json": sha(manifest_path)})
            inventory_path.write_bytes(json_bytes(inventory))
            corpus.write_bytes(json_bytes(self.corpus))

        bind_alternate((self.root / "membership/source-page/archive/index.html").read_bytes())
        with self.assertRaisesRegex(ValueError, "Exact entry body reused across partitions"):
            verify_archive_intake(corpus, self.root, self.root)

        bind_alternate(b"<!doctype html><title>Distinct alternate fixture</title>")
        report = verify_archive_intake(corpus, self.root, self.root)
        self.assertEqual(report["entries_checked"], 20)
        self.assertEqual(report["distinct_entry_bodies"], 21)
        self.assertEqual(report["reused_entries"], [])

        bind_alternate((captured / "archive/index.html").read_bytes())
        report = verify_archive_intake(corpus, self.root, self.root)
        self.assertEqual(report["distinct_entry_bodies"], 20)
        self.assertEqual(report["reused_entries"], [])

    def test_release_intake_checks_eligible_family_and_locale_coverage(self):
        eligible = [dict(case=f"run-{number}", expected="final_review", family=f"family-{number % 10}",
                         provenance={"locale": "en-US" if number < 30 else "de-DE"}) for number in range(60)]
        manual = [dict(case=f"stop-{number}", expected="manual_review", family="manual-only",
                       provenance={"locale": "ja-JP"}) for number in range(24)]
        summary = {"partition": "held_out", "corpus_sha256": "a" * 64, "cases": eligible + manual}
        group = {"partition": "held_out", "entry_sha256": "b" * 64, "cases": ["run-1", "run-2"]}
        archives = {"corpus_sha256": summary["corpus_sha256"], "reused_entries": [group]}
        report = release_intake(summary, archives)
        self.assertTrue(report["meets_declared_minima"])
        self.assertEqual(report["planned"], {"eligible": 60, "manual": 24, "families": 10, "locales": 2})
        self.assertEqual(report["reused_entry_groups"], [group])
        self.assertEqual(report["eligible_by_locale"], {"de-de": 30, "en-us": 30})

        for row in eligible[30:]:
            row["provenance"]["locale"] = "en-us"
        for number in (9, 19, 29):
            eligible[number]["family"] = "family-0"
        summary["cases"].pop()
        report = release_intake(summary, archives)
        self.assertFalse(report["meets_declared_minima"])
        self.assertEqual(report["remaining"], {"eligible": 0, "manual": 1, "families": 0, "locales": 1})
        self.assertEqual(report["remaining_by_family"], {"family-9": 1})
        with self.assertRaisesRegex(ValueError, "exact held-out corpus"):
            release_intake(summary, dict(archives, corpus_sha256="c" * 64))
        del eligible[0]["provenance"]
        with self.assertRaisesRegex(ValueError, "provenance"):
            release_intake(summary, archives)

    def test_archive_body_change_is_rejected_before_runner_or_model_start(self):
        for case, file in (("locality", "review.html"), ("framed-contact", "contact.html"),
                           ("account-handoff", "account.html")):
            with self.subTest(case=case):
                body = self.root / case / "source-page/archive" / file
                body.write_bytes(body.read_bytes() + b"\n")
                with self.assertRaisesRegex(ValueError, "recorded bytes"):
                    self.stage(case)

    def test_modified_pdf_with_the_same_name_is_rejected(self):
        pdf = self.root / "packet/pdfs/resume.pdf"
        pdf.write_bytes(pdf.read_bytes().replace(b"612 792", b"600 792"))
        with self.assertRaisesRegex(ValueError, "PDF bytes differ"):
            self.stage("packet")

    def test_selected_document_roles_keep_their_own_bytes(self):
        self.stage("role-documents")
        case_dir = self.root / "role-documents"
        staged = self.root / "role-documents-staged"
        draft = json.loads((staged / "frozen-source.private.json").read_bytes())
        docs = draft["documents"]
        self.assertEqual([doc["selection"]["role"] for doc in docs], ["cv", "cover_letter"])
        case = next(row for row in self.corpus["cases"] if row["id"] == "role-documents")
        self.assertEqual([field["expected"]["sha256"] for field in case["expected_fields"]],
                         [docs[1]["sha256"], docs[0]["sha256"]])
        for doc in docs:
            self.assertEqual(sha(staged / "frozen-pdfs" / doc["filename"]), doc["sha256"])
        cover = case_dir / "pdfs/cover-letter.pdf"
        cover.write_bytes((case_dir / "pdfs/resume.pdf").read_bytes())
        with self.assertRaisesRegex(ValueError, "PDF bytes differ"):
            self.stage("role-documents", "swapped-documents")

    def test_repeated_history_binds_checked_months_and_preserves_input_order(self):
        self.stage("ordered-employment")
        case_dir = self.root / "ordered-employment"
        draft = json.loads((self.root / "ordered-employment-staged/frozen-source.private.json").read_bytes())
        original = json.loads((case_dir / "candidate.private.json").read_bytes())
        source = draft["history"]["employment"]
        checked = json.loads(original["history"])["employment"]
        self.assertEqual([entry["reviewed"] for entry in source], [True, True, False])
        self.assertEqual(checked, source[:2])
        self.assertEqual([entry["start_date"] for entry in checked], ["2022-04", "2018-09"])


if __name__ == "__main__":
    unittest.main()
