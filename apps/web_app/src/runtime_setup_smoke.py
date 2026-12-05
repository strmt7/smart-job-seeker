"""Fictional runtime qualification only. No employer requests or model inference."""
import json
from pathlib import Path
import sys
import zipfile


def prepare(folder):
    """Create the fictional one-document runtime qualification input.

    Args:
        folder: Private qualification output directory.

    Returns:
        Receipt confirming the fictional DOCX was written.

    Raises:
        OSError: The fixture could not be written.
    """
    body = '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>'
    for text in ['Fictional Candidate', 'Systems Engineer', 'Professional profile',
                 'Engineering systems, reliable software and clear documentation.']:
        body += '<w:p><w:r><w:t>' + text + '</w:t></w:r></w:p>'
    body += '<w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:bottom="1440" w:left="1440" w:right="1440"/></w:sectPr></w:body></w:document>'
    with zipfile.ZipFile(folder / 'fictional.docx', 'w', zipfile.ZIP_DEFLATED) as archive:
        archive.writestr('[Content_Types].xml', '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        archive.writestr('_rels/.rels', '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
        archive.writestr('word/document.xml', body)
    return {'fictional_docx': True}


def pdf(folder):
    """Verify selectable fictional text and render its single converted PDF page.

    Args:
        folder: Private qualification directory with fictional.pdf.

    Returns:
        Page count, expected-text presence and rendering receipt.

    Raises:
        ValueError: The expected fictional text or page count is absent.
        OSError: Fixture read or render output failed.
    """
    import pypdf
    import pypdfium2
    path = folder / 'fictional.pdf'
    reader = pypdf.PdfReader(path)
    text = '\n'.join(page.extract_text() or '' for page in reader.pages)
    for expected in ['Fictional Candidate', 'Systems Engineer', 'Professional profile']:
        if expected not in text:
            raise ValueError('Converted PDF lost expected fictional text')
    if len(reader.pages) != 1:
        raise ValueError('Unexpected fictional PDF page count')
    with pypdfium2.PdfDocument(path) as doc:
        page = doc[0]
        bitmap = page.render(scale=1)
        image = bitmap.to_pil()
        image.save(folder / 'fictional.png')
        image.close()
        bitmap.close()
        page.close()
    return {'pages': len(reader.pages), 'expected_text_present': True, 'rendered': True}


if __name__ == '__main__':
    mode, raw_folder = sys.argv[1:]
    folder = Path(raw_folder).resolve(strict=True)
    result = prepare(folder) if mode == 'prepare' else pdf(folder) if mode == 'pdf' else None
    if result is None:
        raise ValueError('Unknown qualification mode')
    print(json.dumps(result))
