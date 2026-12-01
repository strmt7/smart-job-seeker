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
print('Fictional PDF text-mode and coverage checks passed.')
