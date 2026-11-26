"""Frozen document staging preserves exact selected bytes and owned paths."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from qualify_preparation_ui import REPO, bind_seeded_case, stage_candidate_pdfs


class FrozenPreparationPdfs(unittest.TestCase):
    def setUp(self):
        target = REPO / "target"
        target.mkdir(exist_ok=True)
        temp = tempfile.TemporaryDirectory(prefix="compiled-preparation-pdfs-", dir=target)
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "original"
        self.source.mkdir()
        self.run = self.root / "rehearsal"
        self.run.mkdir()

    def document(self, name, document_id, role, purpose="", *, slot=0):
        data = f"%PDF-1.4\n% Fictional {document_id}\n".encode()
        (self.source / name).write_bytes(data)
        return {
            "id": f"document-{slot}",
            "selection": {"document_id": document_id, "role": role, "purpose": purpose},
            "filename": name,
            "size": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        }

    def test_role_and_bytes_remain_bound_in_selected_order(self):
        documents = [
            self.document("resume.pdf", "fixture-cv", "cv"),
            self.document("supporting-1.pdf", "fixture-card", "supporting", "Registration", slot=1),
        ]
        result = stage_candidate_pdfs(self.run, documents, self.source)
        self.assertEqual(result, [{k: v for k, v in row.items() if k != "id"} for row in documents])
        for document in documents:
            name = document["filename"]
            self.assertEqual((self.run / "frozen-pdfs" / name).read_bytes(),
                             (self.source / name).read_bytes())

    def test_same_length_pdf_substitution_is_refused(self):
        selected = self.document("resume.pdf", "fixture-cv", "cv")
        source = self.source / "resume.pdf"
        source.write_bytes(source.read_bytes().replace(b"fixture", b"altered"))
        with self.assertRaisesRegex(ValueError, "bytes differ"):
            stage_candidate_pdfs(self.run, [selected], self.source)
        self.assertFalse((self.run / "frozen-pdfs" / "resume.pdf").exists())

    def test_seeded_profile_mismatch_is_refused_before_rebinding(self):
        seeded = {"schema": 5, "contacts": {"email": "fixture@example.invalid"}}
        original = dict(seeded, documents=[])
        candidate = self.run / "frozen-candidate/screenshots/rehearsal-candidate.json"
        candidate.parent.mkdir(parents=True)
        candidate.write_text(json.dumps(dict(seeded, job_id="fictional-job")), encoding="utf-8")
        fixture = {
            "job_id": "fictional-job",
            "candidate_snapshot_sha256": hashlib.sha256(candidate.read_bytes()).hexdigest(),
        }
        frozen = {"case": {"profile_sha256": "a" * 64}}
        for extras in ({}, {"candidate_profile_sha256": "b" * 64}):
            (self.run / "fixture.private.json").write_text(
                json.dumps(dict(fixture, **extras)), encoding="utf-8"
            )
            with self.assertRaisesRegex(ValueError, "seeded contact profile differs"):
                bind_seeded_case(self.run, frozen, self.root / "unused-truth.json", original)
            self.assertFalse((self.run / "frozen-truth.private.json").exists())
        with self.assertRaisesRegex(ValueError, "seeded candidate differs"):
            required = self.document("resume.pdf", "fixture-cv", "cv")
            bind_seeded_case(self.run, frozen, self.root / "unused-truth.json",
                             dict(original, documents=[required]))

    def test_path_alias_and_review_from_another_job_are_refused(self):
        selected = self.document("resume.pdf", "fixture-cv", "cv")
        cases = (
            (dict(selected, id="fixture-cv"), "PDF slot differs"),
            (dict(selected, filename="../resume.pdf"), "identity or size"),
            (dict(selected, selection=dict(selected["selection"], visual_attempt="a" * 32)),
             "link a visual review to the seeded job"),
        )
        for index, (document, reason) in enumerate(cases):
            with self.subTest(reason=reason):
                folder = self.run / f"refusal-{index}"
                folder.mkdir()
                with self.assertRaisesRegex(ValueError, reason):
                    stage_candidate_pdfs(folder, [document], self.source)


if __name__ == "__main__":
    unittest.main()
