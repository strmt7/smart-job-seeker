"""Bind saved fictional frame images and truth to a verified replay."""

import base64
import hashlib
import json
from pathlib import Path
import struct

REPO = Path(__file__).resolve().parents[1]


def ordinary_input(path):
    """Check the selected existing ordinary retained qualifying image input.

    Args:
        path: Retained input path.

    Returns:
        Admitted input Path.

    Raises:
        ValueError: Input is not an ordinary admitted file.
    """
    if path.is_symlink() or path.is_junction() or not path.is_file():
        raise ValueError("Only ordinary recorded vision files are accepted")
    return path


FRAME_VISION_CASES = {
    'recorded_controls': ('controls-screenshot.base64', 4, 'matches_transcription'),
    'recorded_followup': ('followup-screenshot.base64', 1, 'matches_transcription'),
    'parent_without_child': ('replay-screenshot.base64', 1, 'unobserved'),
}


def recorded_frame_vision(report_path, require_focus=False, require_verified_text=False):
    """Bind bounded fictional images to the native rehearsal denominator."""
    target = (REPO / 'target').resolve(strict=True)
    report_path = ordinary_input(report_path).resolve(strict=True)
    folder = report_path.parent
    if folder.parent != target or not folder.name.startswith('replay-qualification-') or report_path.name != 'result.private.json':
        raise ValueError('Use a retained fictional replay result directly under target')

    def bounded(path, limit):
        checked = ordinary_input(path).resolve(strict=True)
        if checked.parent != folder:
            raise ValueError('Recorded input escaped its qualification folder')
        with checked.open('rb') as stream:
            data = stream.read(limit + 1)
        if not data or len(data) > limit:
            raise ValueError('Recorded input exceeds its byte budget')
        return data

    report_bytes = bounded(report_path, 512 * 1024)
    report = json.loads(report_bytes)
    native_bytes = bounded(folder / 'native.private.json', 128 * 1024)
    native_sha = hashlib.sha256(native_bytes).hexdigest()
    if (report.get('complete') is not True or report.get('frame_controls') is not True
            or report.get('source_engine_unchanged') is not True
            or report.get('tests') != {'executed_tests': 1, 'ignored_tests': 0}
            or report.get('native_sha256') != native_sha):
        raise ValueError('Recorded result lacks verified native frame evidence')
    native = json.loads(native_bytes)
    cases = native.get('vision_cases')
    if (native.get('complete') is not True or native.get('profile_removed') is not True
            or not isinstance(cases, list) or len(cases) != len(FRAME_VISION_CASES)):
        raise ValueError('Missing complete recorded vision criteria')
    def image(filename, expected_digest):
        encoded = bounded(folder / filename, 1024**2)
        if hashlib.sha256(encoded).hexdigest() != expected_digest:
            raise ValueError('Recorded image digest changed')
        png = base64.b64decode(encoded, validate=True)
        if len(png) < 24 or png[:16] != b'\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR' or not all(0 < size <= 4096 for size in struct.unpack('>II', png[16:24])):
            raise ValueError('Recorded image is not a bounded PNG')
        return encoded.decode('ascii')

    output = []
    seen = set()
    keys = {'id','image_file','image_base64_sha256','expected','expected_status'}
    for case in cases:
        if not isinstance(case, dict) or set(case) not in (keys,keys | {'focused_images'}):
            raise ValueError('Unexpected recorded vision case schema')
        name = case['id']
        if not isinstance(name, str) or name not in FRAME_VISION_CASES or name in seen:
            raise ValueError('Unknown or duplicate recorded vision case')
        seen.add(name)
        filename, count, status = FRAME_VISION_CASES[name]
        expected = case['expected']
        if (case['image_file'] != filename or case['expected_status'] != status
                or not isinstance(expected, list) or len(expected) != count
                or any(not isinstance(pair, list) or len(pair) != 2
                       or not all(isinstance(value, str) and 0 < len(value.encode('utf-8')) <= 1000 for value in pair)
                       for pair in expected) or len({pair[0] for pair in expected}) != count):
            raise ValueError('Invalid recorded vision criteria')
        encoded = image(filename, case['image_base64_sha256'])
        focused = case.get('focused_images',[])
        if (not isinstance(focused,list) or (focused and (name!='recorded_controls' or len(focused)!=count))
                or (require_focus and name=='recorded_controls' and len(focused)!=count)):
            raise ValueError('Recorded controls lack separate focused captures')
        focus_images = []
        focus_keys = {'label','image_file','image_base64_sha256'}
        hashes = {case['image_base64_sha256']}
        for index, item in enumerate(focused):
            filename = f'control-focus-{index}.base64'
            if (not isinstance(item,dict) or set(item) not in (focus_keys,focus_keys | {'verified_text_present'})
                    or type(item.get('verified_text_present',False)) is not bool
                    or item['label']!=expected[index][0] or item['image_file']!=filename
                    or not isinstance(item['image_base64_sha256'],str) or item['image_base64_sha256'] in hashes):
                raise ValueError('Focused capture identity is missing, repeated or mismatched')
            hashes.add(item['image_base64_sha256'])
            focus_images.append({'label':item['label'],'image_base64_sha256':item['image_base64_sha256'],
                                 'image':image(filename,item['image_base64_sha256']),
                                 'verified_text_present':item.get('verified_text_present',False)})
        if require_verified_text and name=='recorded_controls' and sum(item['verified_text_present'] for item in focus_images)!=2:
            raise ValueError('Recorded controls lack two independently verified text captures')
        output.append({k:v for k,v in case.items() if k not in ('image_file','focused_images')}
                      | {'image':encoded,'focused_images':focus_images})
    return {'schema':1,'native_sha256':native_sha,'replay_result_sha256':hashlib.sha256(report_bytes).hexdigest(),'cases':output}
