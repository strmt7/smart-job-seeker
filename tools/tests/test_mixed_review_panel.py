"""Check the frozen multilingual archive and its independent grading contract."""

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(TOOLS), *sys.path]):
    import freeze_mixed_review_panel as panel
    from form_corpus import bind_case, sha


class MixedReviewPanelTests(unittest.TestCase):
    def test_paired_omissions_are_independent_of_entry_and_frame(self):
        target = panel.REPO / "target"
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target) as folder, patch.object(panel, "inventory", return_value={}):
            root = Path(folder)
            cases = panel.stage(root, root)["cases"]
            self.assertEqual(len(cases), 44)
            profile = panel.REPO / "apps/web_app/data/rehearsal-profile.json"
            for case in cases:
                home = root / case["id"]
                archive = home / "source-page/archive"
                manifest = archive / "replay.json"
                binding = bind_case(root / "corpus.private.json", case["id"], manifest, profile)
                self.assertEqual(binding["case"], case)
                fixture = json.loads((home / "fixture.private.json").read_bytes())
                self.assertNotIn("workflow", fixture)
                self.assertNotIn("expected_fields", fixture)
                for name, digest in fixture["config"]["content_files"].items():
                    self.assertEqual(sha(archive / name), digest)
                upload, child = case["expected_fields"]
                self.assertNotEqual(upload["control"]["origin"], child["control"]["origin"])
                self.assertEqual(child["control"]["logical"]["scopes"][0]["kind"], "frame")
                review = (archive / "review.html").read_text(encoding="utf-8")
                terminal = case["workflow"]["terminal"]
                complete = case["id"].endswith("-complete")
                self.assertEqual("sample-resume.pdf" in review, complete)
                self.assertEqual(terminal["kind"], "final_review" if complete else "manual_review")
                if complete:
                    other = root / case["id"].replace("-complete", "-missing") / "source-page/archive"
                    for name in ("index.html", "contact.html"):
                        self.assertEqual(sha(archive / name), sha(other / name))
            greek = (root / "upload-el-complete/source-page/archive/index.html").read_text(encoding="utf-8")
            self.assertIn("Βιογραφικό σημείωμα", greek)
            arabic = (root / "upload-ar-complete/source-page/archive/index.html").read_text(encoding="utf-8")
            self.assertIn('dir="rtl"', arabic)
            with self.assertRaises(FileExistsError):
                panel.stage(root, root, ["el"])
            with self.assertRaises(ValueError):
                panel.stage(root, root, ["unknown"])
