# Local PDF text worker. Input is stdin; output is UTF-8 stdout.
import io
import json
import math
import sys
try:
    from pypdf import PdfReader
    from pypdf.generic import ArrayObject, DictionaryObject
    configure_pypdf_stream_limits()
    payload = sys.stdin.buffer.read(10 * 1024 * 1024 + 1)
    if not payload.startswith(b"%PDF-") or len(payload) > 10 * 1024 * 1024:
        raise ValueError("Invalid or oversized PDF")
    reader = PdfReader(io.BytesIO(payload), strict=True)
    if sys.argv[1:] not in ([], ["allow-empty"], ["layout"]):
        raise ValueError("Invalid PDF extraction mode")
    layout = sys.argv[1:] == ["layout"]
    if reader.is_encrypted:
        raise ValueError("Encrypted PDFs are not supported")
    if len(reader.pages) > 50:
        raise ValueError("PDF exceeds the 50-page limit")
    page_inventory_limit = 256

    def image_resources(page):
        # Inspect dictionaries only; never decode image streams. Forms may nest.
        remaining = [page_inventory_limit]
        seen = set()
        def visit(resources):
            if resources is None:
                return False
            resources = resources.get_object()
            objects = resources.get("/XObject")
            if objects is None:
                return False
            for obj in objects.get_object().values():
                remaining[0] -= 1
                if remaining[0] < 0:
                    raise ValueError("PDF image resource inventory exceeds limit")
                key = (obj.idnum, obj.generation) if hasattr(obj, "idnum") else id(obj)
                if key in seen:
                    continue
                seen.add(key)
                obj = obj.get_object()
                if obj.get("/Subtype") == "/Image":
                    return True
                if obj.get("/Subtype") == "/Form" and visit(obj.get("/Resources")):
                    return True
            return False
        return visit(page.get("/Resources"))

    display_subtypes = {
        '/Text', '/FreeText', '/Line', '/Square', '/Circle', '/Polygon', '/PolyLine',
        '/Highlight', '/Underline', '/Squiggly', '/StrikeOut', '/Stamp', '/Caret',
        '/Ink', '/FileAttachment', '/Sound', '/Movie', '/Screen', '/Watermark',
        '/3D', '/Redact', '/RichMedia', '/Projection',
    }
    hidden_or_no_view = 2 | 32

    def rectangle_bounds(value):
        rectangle = value.get_object() if value is not None else None
        if not isinstance(rectangle, ArrayObject) or len(rectangle) != 4:
            raise ValueError('Invalid PDF rectangle')
        left, bottom, right, top = (float(item.get_object()) for item in rectangle)
        if not all(math.isfinite(coord) for coord in (left, bottom, right, top)):
            raise ValueError('Invalid PDF rectangle')
        return min(left, right), min(bottom, top), max(left, right), max(bottom, top)

    def normal_appearance(annotation):
        appearance = annotation.get('/AP')
        if appearance is None:
            return False
        normal = appearance.get_object().get('/N')
        return normal is not None and isinstance(normal.get_object(), DictionaryObject)

    def annotation_coverage(page, inspect_display):
        stored = page.get('/Annots')
        if stored is None:
            return False, False, False
        try:
            annotations = stored.get_object()
        except Exception:
            return False, False, True
        if not isinstance(annotations, ArrayObject):
            return False, False, True
        widget = display = False
        unknown = len(annotations) > page_inventory_limit
        page_bounds = None
        for reference in annotations[:page_inventory_limit]:
            try:
                annotation = reference.get_object()
                subtype = annotation.get('/Subtype')
                flags = annotation.get('/F', 0)
                if subtype == '/Widget':
                    if not isinstance(flags, int) or not flags & (1 | hidden_or_no_view):
                        widget = True
                        if not inspect_display:
                            break
                    continue
                if not inspect_display or subtype == '/Popup':
                    continue
                if not isinstance(flags, int):
                    flags = flags.get_object()
                if not isinstance(flags, int) or flags < 0:
                    raise ValueError('Invalid PDF annotation flags')
                # Hidden and NoView are screen exclusions. Invisible alone
                # can still permit a viewer to draw a known appearance.
                if flags & hidden_or_no_view:
                    continue
                if subtype not in display_subtypes and not normal_appearance(annotation):
                    # The review renderer draws saved link appearances. An
                    # ordinary link's Border or BS alone does not add ink.
                    unknown |= subtype != '/Link'
                    continue
                if page_bounds is None:
                    crop = rectangle_bounds(page.cropbox)
                    media = rectangle_bounds(page.mediabox)
                    page_bounds = (max(crop[0], media[0]), max(crop[1], media[1]),
                                   min(crop[2], media[2]), min(crop[3], media[3]))
                left, bottom, right, top = rectangle_bounds(annotation.get('/Rect'))
                display |= (max(left, page_bounds[0]) < min(right, page_bounds[2])
                            and max(bottom, page_bounds[1]) < min(top, page_bounds[3]))
            except Exception:
                unknown = True
        return widget, display, unknown

    parts = []
    size = 0
    empty_pages = []
    structurally_blank_pages = []
    mixed_image_pages = []
    image_inventory_unknown_pages = []
    form_widget_pages = []
    display_annotation_pages = []
    annotation_inventory_unknown_pages = []
    for index, page in enumerate(reader.pages, 1):
        inline_image = [False]
        def observe_operator(operator, operands, ctm, text_matrix):
            if operator == b"INLINE IMAGE":
                inline_image[0] = True
        text = page.extract_text(visitor_operand_before=observe_operator) or ""
        if layout:
            text = (page.extract_text(extraction_mode="layout") or "") if "/Contents" in page else ""
        selectable = bool(text.strip())
        widget, display, annotation_unknown = annotation_coverage(page, selectable)
        if widget:
            form_widget_pages.append(index)
        if annotation_unknown:
            annotation_inventory_unknown_pages.append(index)
        if selectable:
            if display:
                display_annotation_pages.append(index)
            try:
                if inline_image[0] or image_resources(page):
                    mixed_image_pages.append(index)
            except Exception:
                image_inventory_unknown_pages.append(index)
        else:
            empty_pages.append(index)
            if "/Contents" not in page and "/Annots" not in page:
                structurally_blank_pages.append(index)
        size += len(text.encode("utf-8"))
        if size > 200000:
            raise ValueError("PDF text exceeds 200 KB")
        parts.append(text)
    result = "\n".join(parts).strip()
    if not result and sys.argv[1:] != ["allow-empty"]:
        raise ValueError("No selectable text was found; scanned PDFs need OCR")
    response = {
        "text": result, "page_texts": parts, "page_count": len(reader.pages),
        "empty_text_pages": empty_pages, "structurally_blank_pages": structurally_blank_pages,
        "mixed_image_pages": mixed_image_pages, "image_inventory_unknown_pages": image_inventory_unknown_pages,
        "form_widget_pages": form_widget_pages, "display_annotation_pages": display_annotation_pages,
        "annotation_inventory_unknown_pages": annotation_inventory_unknown_pages,
    }
    sys.stdout.buffer.write(json.dumps(response, ensure_ascii=False).encode("utf-8"))
except ImportError:
    print("PDF extraction requires pypdf in the selected Python runtime. Open Settings > Local tools and setup > Set up PDF tools. If WAYPOINT_PDF_PYTHON is set, correct or remove that override first.")
    sys.exit(2)
except Exception as error:
    print("PDF extraction failed: " + str(error)[:500])
    sys.exit(1)
