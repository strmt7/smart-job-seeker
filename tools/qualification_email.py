"""Independently verify the returned MIME bytes of a fictional unsent application."""

from email import policy
from email.parser import BytesParser
import hashlib


def verify_pdf_draft(mime, recipient, expected):
    """Verify an archived fictional unsent MIME draft against its expected recipient and PDF attachment.

    Args:
        mime: Exact retained MIME bytes.
        recipient: Expected fictional recipient.
        expected: Ordered expected PDF filename and digest pairs.

    Returns:
        Digest, byte count and matching draft evidence receipt.

    Raises:
        ValueError: Archived draft or attachment differs.
    """
    message = BytesParser(policy=policy.default).parsebytes(mime)
    destinations = [address.addr_spec for header in message.get_all("To", []) for address in header.addresses]
    if destinations != [recipient] or message.get_all("Cc") or message.get_all("Bcc"):
        raise ValueError("The saved draft has a different destination")
    actual = []
    for part in message.iter_attachments():
        payload = part.get_payload(decode=True)
        if part.get_content_type() != "application/pdf" or not payload or not payload.startswith(b"%PDF-"):
            raise ValueError("The saved draft has an unexpected attachment")
        actual.append((part.get_filename(), hashlib.sha256(payload).hexdigest()))
    if actual != expected:
        raise ValueError("The saved draft differs from the selected PDF names, order or bytes")
    return {"mime_sha256": hashlib.sha256(mime).hexdigest(), "mime_bytes": len(mime), "matched_pdfs": len(actual)}
