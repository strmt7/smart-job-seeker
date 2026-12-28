"""Verify grouped strips and enlarged summaries against their original PNG samples."""

from io import BytesIO
import struct
import zlib


_PILLOW = '13.0.0'
_GUTTER = 24
# recorded_pixels.rs limits the base64 input to 4 MiB and the raster to 16 MiB.
_MAX_PNG = 3 * 1024**2
_MAX_RASTER = 16 * 1024**2


def _decoder():
    """Load the pinned decoder only when a trial needs exact sample verification."""
    try:
        from PIL import Image, ImageFile, __version__
    except (ImportError, OSError):
        raise ValueError(f'Grouped readback verification requires Pillow=={_PILLOW}') from None
    if __version__ != _PILLOW or ImageFile.LOAD_TRUNCATED_IMAGES:
        raise ValueError(f'Grouped readback verification requires strict Pillow=={_PILLOW}')
    return Image


def grouped_pixels_available() -> bool:
    """Return whether the optional strict PNG decoder is available for this trial."""
    try:
        _decoder()
    except ValueError:
        return False
    return True


def grouped_png_size(data: bytes) -> tuple[int, int]:
    """Read bounded dimensions for native-box conversion before decoding either raster."""
    if (not isinstance(data, bytes) or not 57 <= len(data) <= _MAX_PNG
            or data[:16] != b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR'
            or data[24] != 8 or data[25] not in (2, 6) or data[26:29] != bytes(3)
            or data[-12:] != b'\0\0\0\0IEND\xaeB\x60\x82'):
        raise ValueError('Invalid matched text PNG')
    width, height = struct.unpack_from('>II', data, 16)
    channels = 3 if data[25] == 2 else 4
    if not width or not height or width * height * channels > _MAX_RASTER:
        raise ValueError('Invalid matched text raster')
    return width, height


def _samples(data, image):
    """Restrict the screenshot envelope before Pillow checks CRCs and decodes all samples."""
    # Browser screenshots can carry fixed-size color and density metadata.
    # Exclude animations, transparency keys and compressed ancillary payloads.
    metadata = {b'sRGB': 1, b'gAMA': 4, b'cHRM': 32, b'pHYs': 9}
    offset = 33
    while offset < len(data) - 12:
        length, tag = struct.unpack_from('>I4s', data, offset)
        if tag != b'IDAT' and metadata.pop(tag, None) != length:
            raise ValueError('Unsupported matched text PNG metadata')
        offset += length + 12
    if offset != len(data) - 12:
        raise ValueError('Invalid matched text PNG framing')
    try:
        with image.open(BytesIO(data), formats=('PNG',)) as png:
            png.verify()
        # verify() checks the file structure without reading out the pixels.
        with image.open(BytesIO(data), formats=('PNG',)) as png:
            return png.tobytes()
    except (OSError, EOFError, ValueError, SyntaxError, OverflowError, struct.error,
            zlib.error, image.DecompressionBombError):
        raise ValueError('Unable to decode matched text PNG') from None


def verify_compact_pixels(source_data: bytes, data: bytes) -> None:
    """Reconstruct the only allowed reduction of a white gap from the original PNG.

    Check every retained sample, including alpha, outer margins and grid padding.
    No coordinates or sample claims from the application are used.
    """
    image = _decoder()
    width, height = grouped_png_size(source_data)
    w, h = grouped_png_size(data)
    if width > 2048 or height > 2000 or data[25] != source_data[25] or w * h >= width * height:
        raise ValueError('Invalid compact review canvas')
    channels = 3 if data[25] == 2 else 4
    stride = width * channels
    white = bytes([255]) * stride
    source = _samples(source_data, image)
    occupied = [y for y in range(height) if source[y * stride:(y + 1) * stride] != white]
    gaps = sorted(((bottom - top - 1, bottom) for top, bottom in zip(occupied, occupied[1:])), reverse=True)
    if not gaps or gaps[0][0] <= height // 2:
        raise ValueError('No dominant interior white gap')
    gap, end = gaps[0]
    second = gaps[1][0] if len(gaps) > 1 else 0
    removed = gap - max(4 * _GUTTER, second + _GUTTER)
    if removed <= 0 or w != (width + 27) // 28 * 28 or h != (height - removed + 27) // 28 * 28:
        raise ValueError('Unexpected compact review dimensions')
    actual = _samples(data, image)
    for y in range(h):
        original = y if y < end - removed else y + removed
        line = source[original * stride:(original + 1) * stride].ljust(w * channels, b'\xff')
        if actual[y * w * channels:(y + 1) * w * channels] != line:
            raise ValueError('Compact review pixels differ from the original')


def verify_summary_pixels(source_data: bytes, data: bytes) -> None:
    """Check that the enlarged overview retained every nonwhite sample of the original.

    Both images must be bounded, still RGB or RGBA screenshots. Reject missing
    content, altered samples, nonwhite margins and changed placement or scale.
    """
    image = _decoder()
    size = grouped_png_size(source_data)
    scaled = grouped_png_size(data)
    if data[25] != source_data[25] or scaled[0] * scaled[1] > 1024 * 32**2:
        raise ValueError('Invalid enlarged summary canvas')
    mode = 'RGB' if data[25] == 2 else 'RGBA'
    with image.frombytes(mode, size, _samples(source_data, image)) as source:
        # The default RGBA bounding box would only test opacity. A single
        # near-white component, including alpha, must keep its entire pixel.
        with source.point(lambda sample: 255 - sample) as ink:
            bounds = ink.getbbox(alpha_only=False)
        if bounds is None:
            raise ValueError('Enlarged summary has no visible content')
        left, top, right, bottom = bounds
        w = (right - left + 2 * _GUTTER + 31) // 32 * 32
        h = (bottom - top + 2 * _GUTTER + 31) // 32 * 32
        if scaled != (2 * w, 2 * h):
            raise ValueError('Invalid enlarged summary canvas')
        with image.new(mode, (w, h), (255,) * len(mode)) as canvas:
            with source.crop(bounds) as region:
                canvas.paste(region, (_GUTTER, _GUTTER))
            with canvas.resize(scaled, image.Resampling.NEAREST) as expected:
                if expected.tobytes() != _samples(data, image):
                    raise ValueError('Enlarged summary pixels differ from the original review')


def verify_grouped_pixels(source_data: bytes, data: bytes, boxes: list[tuple[int, int, int, int]]) -> None:
    """Require the exact native-scale RGB or RGBA strip canvas consumed by the model.

    Args:
        source_data: Retained post-entry detail PNG bytes.
        data: Retained focused PNG bytes bound to the second generation.
        boxes: Integer half-open rectangles in caption, label and control order.

    Raises:
        ValueError: Missing decoder, invalid images, ambiguous geometry or differing samples.
    """
    image = _decoder()
    width, height = grouped_png_size(source_data)
    size = grouped_png_size(data)
    if not isinstance(boxes, (list, tuple)) or not 3 <= len(boxes) <= 18:
        raise ValueError('Expected native caption, label and control regions')
    for index, box in enumerate(boxes):
        if (not isinstance(box, (list, tuple)) or len(box) != 4 or any(type(n) is not int for n in box)
                or not 0 <= box[0] < box[2] <= width or not 0 <= box[1] < box[3] <= height):
            raise ValueError('Invalid matched text bounds')
        left, top, right, bottom = box
        if any(left < r and l < right and top < b and t < bottom for l, t, r, b in boxes[:index]):
            raise ValueError('Overlapping matched text regions')

    # Match the 24-pixel gutters and trailing 32-pixel padding of the Rust
    # canvas. Muse's 28-pixel merged patches have a separate scale envelope.
    w = max(r - l for l, _, r, _ in boxes) + 2 * _GUTTER
    h = sum(b - t + _GUTTER for _, t, _, b in boxes) + _GUTTER
    w, h = (w + 31) // 32 * 32, (h + 31) // 32 * 32
    if size != (w, h) or data[25] != source_data[25] or not 64 * 28**2 <= w * h <= 1024 * 28**2:
        raise ValueError('Invalid matched text canvas')

    background = b'\x80\x80\x80' if data[25] == 2 else b'\x80\x80\x80\xff'
    channels = len(background)
    source = memoryview(_samples(source_data, image))
    expected = bytearray(background) * (w * h)
    row = _GUTTER
    for left, top, right, bottom in boxes:
        length = (right - left) * channels
        for y in range(top, bottom):
            start = (y * width + left) * channels
            dest = (row * w + _GUTTER) * channels
            expected[dest:dest + length] = source[start:start + length]
            row += 1
        row += _GUTTER
    if expected != _samples(data, image):
        raise ValueError('Focused text pixels differ from the post-entry detail')
