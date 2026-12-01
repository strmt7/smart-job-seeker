from email.message import EmailMessage
import hashlib
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    from qualification_email import verify_pdf_draft


class QualificationEmailTests(unittest.TestCase):
    def test_exact_filenames_order_payload_and_destination(self):
        message = EmailMessage()
        message["To"] = "case@fixture.invalid"
        message.set_content("Fictional unsent draft.")
        files = [("Résumé.pdf", b"%PDF-1.4 fictional A"), ("Lettre.pdf", b"%PDF-1.4 fictional B")]
        for name, data in files:
            message.add_attachment(data, maintype="application", subtype="pdf", filename=name)
        expected = [(name, hashlib.sha256(data).hexdigest()) for name, data in files]
        recipient = "case@fixture.invalid"
        self.assertEqual(verify_pdf_draft(message.as_bytes(), recipient, expected)["matched_pdfs"], 2)
        for selection in (expected[::-1], expected[:1], [(files[0][0], expected[1][1]), expected[1]]):
            with self.assertRaisesRegex(ValueError, "differ"):
                verify_pdf_draft(message.as_bytes(), recipient, selection)
        message["Cc"] = "other@fixture.invalid"
        with self.assertRaisesRegex(ValueError, "destination"):
            verify_pdf_draft(message.as_bytes(), recipient, expected)
