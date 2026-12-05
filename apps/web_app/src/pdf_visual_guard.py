"""Compare bounded rendered pages while allowing one reviewed text region."""
def changed_outside(before, after, allowed):
    """Return outside-area status and bounds, plus whether any pixels changed."""
    from PIL import ImageChops, ImageDraw
    if before.size != after.size:
        return True, None, False
    left = before.convert('RGB')
    right = after.convert('RGB')
    difference = ImageChops.difference(left, right)
    left.close()
    right.close()
    full_bounds = difference.getbbox()
    bounds = full_bounds
    if allowed is not None and full_bounds is not None:
        rectangles = allowed if isinstance(allowed, list) else [allowed]
        draw = ImageDraw.Draw(difference)
        for rectangle in rectangles:
            draw.rectangle(rectangle, fill=(0, 0, 0))
        bounds = difference.getbbox()
    difference.close()
    return bounds is not None, bounds, full_bounds is not None


def changed_passage_spans(before, after, offset):
    """Find old and new changed ranges after removing their common prefix and suffix.

    Args:
        before: Original passage text.
        after: Replacement passage text.
        offset: Passage start in the page text.

    Returns:
        Pair of half-open old and new page-text spans.
    """
    start = 0
    while start < min(len(before), len(after)) and before[start] == after[start]:
        start += 1
    old_end, new_end = len(before), len(after)
    while min(old_end, new_end) > start and before[old_end - 1] == after[new_end - 1]:
        old_end -= 1
        new_end -= 1
    return (offset + start, offset + old_end), (offset + start, offset + new_end)


def require_passage_paint(page, bitmap, image, scale, expected_text, span):
    """Require rendered paint in each changed glyph's box on the exact page."""
    from contextlib import closing
    import ctypes
    from PIL import ImageChops
    from pypdfium2 import raw

    start, end = span
    if not expected_text[start:end].strip():
        return
    reason = 'Could not verify the original or replacement text is visible. Open the PDF to review manually'
    get_active = getattr(raw, 'FPDFPageObj_GetIsActive', None)
    set_active = getattr(raw, 'FPDFPageObj_SetIsActive', None)
    char_index = getattr(raw, 'FPDFText_GetCharIndexFromTextIndex', None)
    if get_active is None or set_active is None or char_index is None or not hasattr(bitmap, 'get_posconv'):
        raise ValueError(reason)
    converter = bitmap.get_posconv(page)
    objects = {}
    glyphs = []
    with closing(page.get_textpage()) as text:
        count = text.count_chars()
        if count > 200000 or text.get_text_range() != expected_text:
            raise ValueError(reason)
        for offset in range(start, end):
            char = expected_text[offset]
            if char.isspace():
                continue
            # Extraction may omit unrelated PDFium characters, so string
            # offsets are mapped explicitly before collecting glyph boxes.
            i = char_index(text, offset)
            if not 0 <= i < count or raw.FPDFText_GetUnicode(text, i) != ord(char):
                raise ValueError(reason)
            owner = raw.FPDFText_GetTextObject(text, i)
            box = text.get_charbox(i)
            if not owner or not visible_glyph_box(box):
                raise ValueError(reason)
            address = ctypes.cast(owner, ctypes.c_void_p).value
            if address not in objects:
                # Modes that only clip or that change later clipping are
                # outside a direct glyph-paint comparison.
                active = raw.FPDF_BOOL()
                if not get_active(owner, ctypes.byref(active)) or not active.value:
                    raise ValueError(reason)
                mode = raw.FPDFTextObj_GetTextRenderMode(owner)
                if mode not in (
                    raw.FPDF_TEXTRENDERMODE_FILL, raw.FPDF_TEXTRENDERMODE_STROKE,
                    raw.FPDF_TEXTRENDERMODE_FILL_STROKE,
                ):
                    raise ValueError(reason)
                objects[address] = owner
            left, bottom, right, top = box
            x0, y0 = converter.to_bitmap(left, top)
            x1, y1 = converter.to_bitmap(right, bottom)
            glyphs.append((max(0, x0), max(0, y0),
                           min(image.width, x1 + 1), min(image.height, y1 + 1)))

    # This is an in-memory render of the same page. Never generate or save
    # content from the temporary inactive-object state.
    inactive = []
    try:
        for owner in objects.values():
            if not set_active(owner, False):
                raise ValueError(reason)
            inactive.append(owner)
        with closing(page.render(scale=scale)) as without_text:
            with image.convert('RGB') as original, without_text.to_pil().convert('RGB') as background:
                with ImageChops.difference(original, background) as paint:
                    for x0, y0, x1, y1 in glyphs:
                        if x0 >= x1 or y0 >= y1:
                            raise ValueError(reason)
                        with paint.crop((x0, y0, x1, y1)) as glyph:
                            if glyph.getbbox() is None:
                                raise ValueError(reason)
    finally:
        restored = True
        for owner in inactive:
            restored = bool(set_active(owner, True)) and restored
        if not restored:
            raise ValueError(reason)


def blank_right_extension(image, start, end, top, bottom):
    """Accept only a bounded, completely white area in the original rendering."""
    if not (0 <= start < end <= image.width and 0 <= top < bottom <= image.height):
        return False
    crop = image.crop((start, top, end, bottom)).convert('RGB')
    extrema = crop.getextrema()
    crop.close()
    return all(low == 255 and high == 255 for low, high in extrema)


def visible_word_gap(previous, following):
    """Test whether adjacent glyph boxes have a sufficiently visible word gap.

    Args:
        previous: Earlier glyph box in page coordinates.
        following: Following glyph box in the same coordinates.

    Returns:
        True only for finite positive glyph height and an adequate gap.
    """
    import math
    height = min(previous[3] - previous[1], following[3] - following[1])
    gap = following[0] - previous[2]
    return (all(math.isfinite(x) for x in (height, gap))
            and height > 0 and gap >= max(0.5, height * 0.2))


def visible_glyph_box(box):
    """Check that a glyph box has finite coordinates and nontrivial dimensions.

    Args:
        box: Left, bottom, right, top in page coordinates.

    Returns:
        True for width and height at least 0.2 page units.
    """
    import math
    left, bottom, right, top = box
    return (all(math.isfinite(value) for value in box)
            and right - left >= 0.2 and top - bottom >= 0.2)
