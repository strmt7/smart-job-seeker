"""Exercise extraction modes and rendered coverage with fictional PDFs."""
import base64
import io
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image
from pypdf import PdfWriter
from pypdf.generic import (
    ArrayObject, BooleanObject, DecodedStreamObject, DictionaryObject, NameObject,
    NumberObject, RectangleObject, TextStringObject,
)

writer = PdfWriter()
page = writer.add_blank_page(width=600, height=400)
font = DictionaryObject({NameObject('/Type'): NameObject('/Font'),
                         NameObject('/Subtype'): NameObject('/Type1'),
                         NameObject('/BaseFont'): NameObject('/Helvetica')})
image = DecodedStreamObject()
image.set_data(b'\xff\xff\xff')
image.update({NameObject('/Type'): NameObject('/XObject'),
              NameObject('/Subtype'): NameObject('/Image'),
              NameObject('/Width'): NumberObject(1),
              NameObject('/Height'): NumberObject(1),
              NameObject('/ColorSpace'): NameObject('/DeviceRGB'),
              NameObject('/BitsPerComponent'): NumberObject(8)})
page[NameObject('/Resources')] = DictionaryObject({
    NameObject('/Font'): DictionaryObject({NameObject('/F1'): writer._add_object(font)}),
    NameObject('/XObject'): DictionaryObject({NameObject('/Im1'): writer._add_object(image)}),
})
stream = DecodedStreamObject()
stream.set_data(b'BT /F1 12 Tf 30 350 Td (Fictional skills) Tj '
                b'300 0 Td (Sample experience) Tj ET q 1 0 0 1 20 20 cm /Im1 Do Q')
page[NameObject('/Contents')] = writer._add_object(stream)
writer.add_blank_page(width=600, height=400)
payload = io.BytesIO()
writer.write(payload)
source = Path(__file__).resolve().parents[1] / 'src'
worker = '\n'.join((source / name).read_text(encoding='utf-8') for name in
                   ('pdf_stream_limits.py', 'pdf_extract.py'))

def run(*args):
    return subprocess.run([sys.executable, '-I', '-B', '-c', worker, *args],
                          input=payload.getvalue(), capture_output=True,
                          timeout=30, check=False)

for args in [(), ('layout',)]:
    result = run(*args)
    assert result.returncode == 0, result.stdout
    output = json.loads(result.stdout)
    for phrase in ['Fictional skills', 'Sample experience']:
        assert phrase in output['text'], (args, output)
    assert output['page_count'] == 2
    assert output['empty_text_pages'] == [2]
    assert output['structurally_blank_pages'] == [2]
    assert output['mixed_image_pages'] == [1]
    assert output['image_inventory_unknown_pages'] == []
    assert output['form_widget_pages'] == []
    assert output['display_annotation_pages'] == []
    assert output['annotation_inventory_unknown_pages'] == []

for args in [('normal',), ('unknown',), ('layout', 'allow-empty')]:
    result = run(*args)
    assert result.returncode != 0 and b'Invalid PDF extraction mode' in result.stdout

appearance = DecodedStreamObject()
appearance.set_data(b'q 0.9 0.1 0.1 rg 0 0 200 30 re f Q '
                    b'BT /F1 14 Tf 5 10 Td (Fictional Level Three) Tj ET')
appearance.update({NameObject('/Type'): NameObject('/XObject'),
                   NameObject('/Subtype'): NameObject('/Form'),
                   NameObject('/BBox'): RectangleObject((0, 0, 200, 30)),
                   NameObject('/Resources'): page['/Resources']})
field = writer._add_object(DictionaryObject({
    NameObject('/Type'): NameObject('/Annot'), NameObject('/Subtype'): NameObject('/Widget'),
    NameObject('/FT'): NameObject('/Tx'), NameObject('/T'): TextStringObject('qualification'),
    NameObject('/V'): TextStringObject('Fictional Level Three'), NameObject('/P'): page.indirect_reference,
    NameObject('/F'): NumberObject(4), NameObject('/Rect'): RectangleObject((30, 260, 230, 290)),
    NameObject('/DA'): TextStringObject('/F1 14 Tf 0 g'),
    NameObject('/AP'): DictionaryObject({NameObject('/N'): writer._add_object(appearance)}),
}))
page[NameObject('/Annots')] = ArrayObject([field])
writer.root_object[NameObject('/AcroForm')] = DictionaryObject({
    NameObject('/Fields'): ArrayObject([field]), NameObject('/DR'): page['/Resources'],
    NameObject('/NeedAppearances'): BooleanObject(False),
})
form_pdf = io.BytesIO()
writer.write(form_pdf)
for args in ((), ('layout',)):
    extracted = subprocess.run([sys.executable, '-I', '-B', '-c', worker, *args],
                               input=form_pdf.getvalue(), capture_output=True, timeout=30, check=False)
    assert extracted.returncode == 0, extracted.stdout
    output = json.loads(extracted.stdout)
    assert output['form_widget_pages'] == [1]
    assert 'Fictional Level Three' not in output['text']
render_worker = '\n'.join((source / name).read_text(encoding='utf-8') for name in
                          ('pdf_stream_limits.py', 'pdf_text_geometry.py', 'pdf_render.py'))
for region in ('0', '0:top'):
    rendered = subprocess.run([sys.executable, '-I', '-B', '-c', render_worker, region],
                              input=form_pdf.getvalue(), capture_output=True, timeout=30, check=False)
    assert rendered.returncode == 0, rendered.stdout
    png = base64.b64decode(json.loads(rendered.stdout)['image'])
    with Image.open(io.BytesIO(png)) as image:
        red_pixels = sum(r > 180 and r > 2 * g and r > 2 * b for r, g, b in image.convert('RGB').get_flattened_data())
    assert red_pixels > 1000, 'The saved form field appearance was missing from the rendered page'

xfa = DecodedStreamObject()
xfa.set_data(b'<template xmlns="http://www.xfa.org/schema/xfa-template/3.3/"/>')
writer.root_object['/AcroForm'][NameObject('/XFA')] = writer._add_object(xfa)
dynamic_pdf = io.BytesIO()
writer.write(dynamic_pdf)
dynamic = subprocess.run([sys.executable, '-I', '-B', '-c', render_worker, '0'],
                         input=dynamic_pdf.getvalue(), capture_output=True, timeout=30, check=False)
assert dynamic.returncode != 0 and b'Dynamic PDF forms need external review' in dynamic.stdout

# These annotation appearances are saved separately from the page body.
# Include native screen controls with and without actual ink.
annotated = PdfWriter()
blue = DecodedStreamObject()
blue.set_data(b'q 0.1 0.2 0.9 rg 0 0 240 32 re f Q '
              b'1 g BT /F1 14 Tf 5 10 Td (Fictional annotation appearance) Tj ET')
blue.update({NameObject('/Type'): NameObject('/XObject'),
             NameObject('/Subtype'): NameObject('/Form'),
             NameObject('/BBox'): RectangleObject((0, 0, 240, 32)),
             NameObject('/Resources'): DictionaryObject({
                 NameObject('/Font'): DictionaryObject({NameObject('/F1'): annotated._add_object(font)}),
             })})
appearance_ref = annotated._add_object(blue)


def annotation_test_page(writer, resources, selectable=True):
    page = writer.add_blank_page(width=350, height=240)
    page.cropbox = RectangleObject((0, 0, 300, 240))
    page[NameObject('/Resources')] = resources
    if selectable:
        content = DecodedStreamObject()
        content.set_data(b'BT /F1 14 Tf 40 205 Td (Fictional selectable body) Tj ET')
        page[NameObject('/Contents')] = writer._add_object(content)
    return page


def annotation_entry(writer, page, subtype, flags=0, rect=None, appearance=None, border=0):
    annotation = DictionaryObject({
        NameObject('/Type'): NameObject('/Annot'),
        NameObject('/Subtype'): NameObject(subtype),
        NameObject('/F'): NumberObject(flags),
        NameObject('/Contents'): TextStringObject('Fictional stored review comment'),
        NameObject('/P'): page.indirect_reference,
        NameObject('/Border'): ArrayObject([NumberObject(0), NumberObject(0), NumberObject(border)]),
    })
    if rect is not None:
        annotation[NameObject('/Rect')] = RectangleObject(rect)
    if appearance is not None:
        annotation[NameObject('/AP')] = DictionaryObject({NameObject('/N'): appearance})
    if subtype == '/Link':
        annotation[NameObject('/Dest')] = ArrayObject([page.indirect_reference, NameObject('/Fit')])
    return writer._add_object(annotation)


scenarios = [
    ('/FreeText', 4, (40, 130, 280, 162), True),  # Visible note
    ('/FreeText', 2, (40, 130, 280, 162), True),  # Hidden
    ('/FreeText', 32, (40, 130, 280, 162), True),  # No view
    ('/FreeText', 1, (40, 130, 280, 162), True),  # Known subtype with an appearance
    ('/FreeText', 4, (250, 130, 490, 162), True),  # Visible within part of crop box
    ('/FreeText', 4, (310, 130, 550, 162), True),  # Clipped out by crop box
    ('/FreeText', 4, (40, 130, 40, 162), True),  # Degenerate rectangle
    ('/FreeText', 4, None, False),  # Geometry unavailable
    ('/Link', 0, (40, 130, 280, 162), False),  # Ordinary link
    ('/Link', 4, (40, 130, 280, 162), True),  # Custom appearance on a link
    ('/Popup', 0, (40, 130, 280, 162), True),  # Interaction-only pop-up
    ('/FictionalExtension', 0, (40, 130, 280, 162), True),  # Saved normal appearance
    ('/FictionalExtension', 0, (40, 130, 280, 162), False),  # Subtype handling unknown
]
for subtype, flags, rect, appearance in scenarios:
    page = annotation_test_page(annotated, blue['/Resources'])
    reference = annotation_entry(annotated, page, subtype, flags, rect, appearance_ref if appearance else None)
    page[NameObject('/Annots')] = ArrayObject([reference])
annotated_pdf = io.BytesIO()
annotated.write(annotated_pdf)
for args in ((), ('layout',), ('allow-empty',)):
    extracted = subprocess.run([sys.executable, '-I', '-B', '-c', worker, *args],
                               input=annotated_pdf.getvalue(), capture_output=True,
                               timeout=30, check=False)
    assert extracted.returncode == 0, extracted.stdout
    evidence = json.loads(extracted.stdout)
    assert evidence['display_annotation_pages'] == [1, 4, 5, 10, 12], evidence
    assert evidence['annotation_inventory_unknown_pages'] == [8, 13], evidence
    assert evidence['form_widget_pages'] == []
    assert all(text.strip() == 'Fictional selectable body' for text in evidence['page_texts'])
    assert 'Fictional stored review comment' not in evidence['text']
    assert 'Fictional annotation appearance' not in evidence['text']
for index, expected in ((0, True), (1, False), (2, False), (3, True), (4, True),
                        (5, False), (6, False), (8, False), (9, True), (10, False), (11, True)):
    rendered = subprocess.run([sys.executable, '-I', '-B', '-c', render_worker, str(index)],
                              input=annotated_pdf.getvalue(), capture_output=True,
                              timeout=30, check=False)
    assert rendered.returncode == 0, rendered.stdout
    png = base64.b64decode(json.loads(rendered.stdout)['image'])
    with Image.open(io.BytesIO(png)) as image, image.convert('RGB') as pixels:
        blue_pixels = sum(b > 180 and b > 2 * r and b > 2 * g for r, g, b in pixels.get_flattened_data())
    assert (blue_pixels > 1000) == expected, (index, blue_pixels)

# Explicit Border sizing on an ordinary link must remain a negative control.
# At the shared per-page inventory bound, report uncertainty for a late widget.
edge = PdfWriter()
resources = DictionaryObject({
    NameObject('/Font'): DictionaryObject({NameObject('/F1'): edge._add_object(font)}),
})
rect = (40, 130, 280, 162)
for border in (0, 4):
    page = annotation_test_page(edge, resources)
    link = annotation_entry(edge, page, '/Link', rect=rect, border=border)
    page[NameObject('/Annots')] = ArrayObject([link])
for count, selectable in ((255, True), (256, True), (256, False)):
    page = annotation_test_page(edge, resources, selectable)
    link = annotation_entry(edge, page, '/Link', rect=rect)
    widget = annotation_entry(edge, page, '/Widget', rect=rect)
    page[NameObject('/Annots')] = ArrayObject([link] * count + [widget])
edge_pdf = io.BytesIO()
edge.write(edge_pdf)
extracted = subprocess.run([sys.executable, '-I', '-B', '-c', worker, 'allow-empty'],
                           input=edge_pdf.getvalue(), capture_output=True, timeout=30, check=False)
assert extracted.returncode == 0, extracted.stdout
evidence = json.loads(extracted.stdout)
assert evidence['display_annotation_pages'] == []
assert evidence['form_widget_pages'] == [3]
assert evidence['annotation_inventory_unknown_pages'] == [4, 5]
assert evidence['empty_text_pages'] == [5]
link_images = []
for index in ('0', '1'):
    rendered = subprocess.run([sys.executable, '-I', '-B', '-c', render_worker, index],
                              input=edge_pdf.getvalue(), capture_output=True, timeout=30, check=False)
    assert rendered.returncode == 0, rendered.stdout
    link_images.append(json.loads(rendered.stdout)['image'])
assert link_images[0] == link_images[1], 'A border-only link changed the rendered page'
print('Fictional PDF text-mode and coverage checks passed.')
