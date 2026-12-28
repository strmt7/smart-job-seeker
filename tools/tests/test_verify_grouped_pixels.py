"""Fictional byte-only tests of the grouped readback grader."""

from io import BytesIO
from pathlib import Path
import struct
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import zlib

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import verify_grouped_pixels as pixels


class GroupedDecoderTests(unittest.TestCase):
    def test_trial_refuses_missing_wrong_or_permissive_decoder(self):
        for module in (None, SimpleNamespace(Image=None, ImageFile=None, __version__='0'),
                       SimpleNamespace(Image=None, ImageFile=SimpleNamespace(LOAD_TRUNCATED_IMAGES=True),
                                       __version__='13.0.0')):
            with self.subTest(module=module), patch.dict(sys.modules, PIL=module):
                self.assertFalse(pixels.grouped_pixels_available())
                with self.assertRaisesRegex(ValueError, 'Pillow==13.0.0'):
                    pixels.verify_grouped_pixels(b'', b'', [])

    def test_header_limits_precede_pixel_allocation(self):
        header = b'\x89PNG\r\n\x1a\n\0\0\0\rIHDR'
        tail = bytes(16) + b'\0\0\0\0IEND\xaeB\x60\x82'

        def png(w=640, h=256, depth=8, color=2, interlaced=0):
            return header + struct.pack('>IIBBBBB', w, h, depth, color, 0, 0, interlaced) + tail

        self.assertEqual(pixels.grouped_png_size(png()), (640, 256))
        for bad in (None, png()[:-1], png(w=0), png(h=0), png(depth=16), png(color=3),
                    png(interlaced=1), png(w=2049, h=2048, color=6), png() + bytes(3 * 1024**2) + tail):
            with self.assertRaises(ValueError):
                pixels.grouped_png_size(bad)


@unittest.skipUnless(pixels.grouped_pixels_available(), 'Grouped pixel comparisons require Pillow==13.0.0')
class GroupedPixelTests(unittest.TestCase):
    # The caption is below the control on the page. Its strip still comes first.
    boxes = [(32, 192, 368, 240), (12, 4, 178, 52), (16, 72, 560, 152)]
    strips = [(24, 24, 360, 72), (24, 96, 190, 144), (24, 168, 568, 248)]

    @staticmethod
    def image(size, boxes=(), mode='RGB', changed=None):
        from PIL import Image

        def color(*samples):
            return samples[:len(mode)]

        with Image.new(mode, size, color(128, 128, 128, 255)) as image:
            for n, box in enumerate(boxes):
                image.paste(color(20 + n, 40 + n, 60 + n, 100 + n), box)
                image.putpixel(box[:2], color(200, 80, 5, 0))
            if changed:
                position, sample = changed
                pixel = list(image.getpixel(position))
                pixel[sample] ^= 1
                image.putpixel(position, tuple(pixel))
            buf = BytesIO()
            image.save(buf, format='PNG')
            return buf.getvalue()

    def test_compact_review_preserves_all_ink_and_only_removes_white_rows(self):
        from PIL import Image

        def encode(mode, size, samples):
            with Image.new(mode, size, (255,) * len(mode)) as frame:
                for position, color in samples.items():
                    frame.putpixel(position, color)
                stream = BytesIO()
                frame.save(stream, format='PNG')
                return stream.getvalue()

        for mode in ('RGB', 'RGBA'):
            ink = (0, 0, 0, 255)[:len(mode)]
            faint = (255,) * (len(mode) - 1) + (254,)
            source = {(10, 4): ink, (47, 33): faint, (80, 512): ink}
            target = {(10, 4): ink, (47, 33): faint, (80, 130): ink}
            original = encode(mode, (81, 540), source)
            compact = encode(mode, (84, 168), target)
            pixels.verify_compact_pixels(original, compact)
            for change in [{(83, 2): ink}, {(50, 165): faint}, {(47, 33): ink}, {(80, 130): faint}]:
                with self.assertRaises(ValueError):
                    pixels.verify_compact_pixels(original, encode(mode, (84, 168), target | change))
            for change in [{(0, 270): faint}, {(0, 100): ink}]:
                with self.assertRaises(ValueError):
                    pixels.verify_compact_pixels(encode(mode, (81, 540), source | change), compact)
            with self.assertRaises(ValueError):
                pixels.verify_compact_pixels(original, encode(mode, (84, 167), target))

    def test_zoom_summary_keeps_color_alpha_white_gutters_and_exact_doubled_pixels(self):
        from PIL import Image

        def png(size, mode, samples):
            with Image.new(mode, size, (255,) * len(mode)) as frame:
                for pos, value in samples.items():
                    frame.putpixel(pos, value)
                buf = BytesIO()
                frame.save(buf, format='PNG')
                return buf.getvalue()

        for mode in ('RGB', 'RGBA'):
            tint = (254, 255, 255, 255)[:len(mode)]
            black = (0, 0, 0, 255)[:len(mode)]
            edge = (255, 255, 254) if mode == 'RGB' else (255, 255, 255, 254)
            samples = {(13, 9): tint, (15, 21): black, (29, 22): edge}
            source = png((160, 90), mode, samples)
            expected = {(48 + (x - 13) * 2 + i, 48 + (y - 9) * 2 + j): sample
                        for (x, y), sample in samples.items() for i in range(2) for j in range(2)}
            zoom = png((192, 128), mode, expected)
            pixels.verify_summary_pixels(source, zoom)
            for point in [(0, 0), (48, 48), (53, 73), (80, 74), (191, 127)]:
                changed = expected.copy()
                if point in changed:
                    del changed[point]
                else:
                    changed[point] = tint
                with self.subTest(mode=mode, point=point), self.assertRaisesRegex(ValueError, 'pixels differ'):
                    pixels.verify_summary_pixels(source, png((192, 128), mode, changed))
            for invalid in [png((160, 90), mode, {}), png((160, 90), mode, {**samples, (0, 0): edge}),
                            png((160, 90), mode, {**samples, (159, 89): edge}), source[:-5]]:
                with self.assertRaises(ValueError):
                    pixels.verify_summary_pixels(invalid, zoom)
            with self.assertRaises(ValueError):
                pixels.verify_summary_pixels(source, png((256, 128), mode, expected))

    def test_caption_label_control_order_and_all_margin_samples(self):
        for mode in ('RGB', 'RGBA'):
            source = self.image((640, 256), self.boxes, mode)
            focused = self.image((608, 288), self.strips, mode)
            pixels.verify_grouped_pixels(source, focused, self.boxes)
            for point in ((24, 24), (25, 96), (567, 247), (24, 80), (607, 287)):
                with self.subTest(mode=mode, point=point), self.assertRaisesRegex(ValueError, 'pixels differ'):
                    changed = self.image((608, 288), self.strips, mode, (point, len(mode) - 1))
                    pixels.verify_grouped_pixels(source, changed, self.boxes)
            with self.assertRaisesRegex(ValueError, 'pixels differ'):
                pixels.verify_grouped_pixels(source, focused, [self.boxes[1], self.boxes[0], self.boxes[2]])

    def test_nested_caption_strips_preserve_both_owners_in_native_order(self):
        # The two legends have equal extents and differ only in their pixels.
        boxes = [(32, 252, 368, 300), (32, 192, 368, 240), *self.boxes[1:]]
        strips = [(24, 24, 360, 72), (24, 96, 360, 144), (24, 168, 190, 216), (24, 240, 568, 320)]
        source = self.image((640, 320), boxes)
        focused = self.image((608, 352), strips)
        pixels.verify_grouped_pixels(source, focused, boxes)
        with self.assertRaisesRegex(ValueError, 'pixels differ'):
            pixels.verify_grouped_pixels(source, focused, [boxes[1], boxes[0], *boxes[2:]])
        with self.assertRaisesRegex(ValueError, 'Invalid matched text canvas'):
            pixels.verify_grouped_pixels(source, focused, boxes[1:])

    def test_same_size_pre_entry_strip_cannot_stand_in_for_post_entry(self):
        before = self.image((608, 288), self.strips)
        after = self.image((640, 256), self.boxes, changed=((16, 72), 0))
        with self.assertRaisesRegex(ValueError, 'pixels differ'):
            pixels.verify_grouped_pixels(after, before, self.boxes)
        # A change in the control is visible even under a zero alpha sample.
        source = self.image((640, 256), self.boxes, 'RGBA')
        hidden = self.image((608, 288), self.strips, 'RGBA', ((24, 168), 0))
        with self.assertRaisesRegex(ValueError, 'pixels differ'):
            pixels.verify_grouped_pixels(source, hidden, self.boxes)

    def test_do_not_trust_matching_headers_or_invalid_geometry(self):
        source = self.image((640, 256), self.boxes)
        focused = self.image((608, 288), self.strips)
        for boxes in ([], self.boxes[:2], self.boxes * 7, [self.boxes[0], *self.boxes],
                      [(False, 192, 368, 240), *self.boxes[1:]], [(32, 192, 641, 240), *self.boxes[1:]]):
            with self.assertRaises(ValueError):
                pixels.verify_grouped_pixels(source, focused, boxes)
        for bad in (None, self.image((608, 288), self.strips, 'RGBA'), self.image((640, 288), self.strips)):
            with self.assertRaises(ValueError):
                pixels.verify_grouped_pixels(source, bad, self.boxes)
        for data in (source, focused):
            # Damage the IDAT checksum, retain an invalid image stream with
            # a valid checksum, or add an animation header before the image.
            for bad in (data[:-13] + bytes([data[-13] ^ 1]) + data[-12:],
                        data[:33] + self.chunk(b'IDAT', zlib.compress(b'bad')) + data[-12:],
                        data[:33] + self.chunk(b'acTL', struct.pack('>II', 1, 0)) + data[33:]):
                with self.assertRaises(ValueError):
                    if data is source:
                        pixels.verify_grouped_pixels(bad, focused, self.boxes)
                    else:
                        pixels.verify_grouped_pixels(source, bad, self.boxes)

    @staticmethod
    def chunk(tag, payload):
        return struct.pack('>I', len(payload)) + tag + payload + struct.pack('>I', zlib.crc32(tag + payload))

    def test_reject_out_of_scale_images_even_with_correct_padding(self):
        for dim, size in ((16, (64, 128)), (1024, (1088, 864))):
            boxes = [(0, i * dim // 4, dim, (i + 1) * dim // 4) for i in range(3)]
            with self.assertRaisesRegex(ValueError, 'Invalid matched text canvas'):
                pixels.verify_grouped_pixels(self.image((dim, dim)), self.image(size), boxes)


if __name__ == '__main__':
    unittest.main()
