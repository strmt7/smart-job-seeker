"""Qualify grounded drafts and recorded vision through the owned native model."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import tempfile
from owned_process import available_physical_bytes
from qualify_history_ui import RamSamples
from qualify_private_rehearsal import digest, source_snapshot
from qualify_rehearsal import run, test_denominator
from recorded_frame_vision import recorded_frame_vision

REPO = Path(__file__).resolve().parent.parent
SUITES = {
    'history-drafts': (
        'resource_gated_history_backed_document_drafts',
        'History document evidence',
        'Fictional checked history to CV and cover-letter drafts',
    ),
    'grounded-answers': (
        'native_runtime_prepares_grounded_answers_and_refuses_unsupported_experience',
        'Grounded answer evidence',
        'Fictional supported, unsupported and adversarial answer requests',
    ),
    'recorded-frame-vision': (
        'native_runtime_transcribes_recorded_frames',
        'Recorded vision evidence',
        'Blind readback of fictional frame images and scoped focused recovery',
    ),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--native-appdata', type=Path, required=True,
                        help='Private APPDATA under target with the installed native runtime and managed GGUF')
    parser.add_argument('--suite', choices=SUITES, default='history-drafts')
    parser.add_argument('--frame-replay', type=Path, help='Original fictional frame replay result')
    parser.add_argument('--frame-focus', choices=('none', 'plain', 'verified'),
                        help='Also verify every independently bound control crop by default')
    args = parser.parse_args()
    shell = shutil.which('pwsh') or shutil.which('powershell')
    if os.name != 'nt' or not shell:
        parser.error('Windows and PowerShell are required')
    appdata = args.native_appdata.resolve(strict=True)
    if (not appdata.is_relative_to(REPO / 'target') or not appdata.is_dir()
            or args.native_appdata.is_symlink() or args.native_appdata.is_junction()):
        parser.error('Select an ordinary private APPDATA directory under target')
    frame_mode = args.suite == 'recorded-frame-vision'
    if frame_mode != bool(args.frame_replay) or (args.frame_focus and not frame_mode):
        parser.error('--frame-replay and --frame-focus are options for the recorded-frame-vision suite')
    frame_focus = args.frame_focus or 'verified'
    if frame_mode:
        frame_parser = REPO / 'tools/recorded_frame_vision.py'
        parser_sha = digest(frame_parser)
        frame_input = recorded_frame_vision(args.frame_replay, frame_focus != 'none', frame_focus == 'verified')
    gib = 1024**3
    reserve = 6 * gib
    budget = min(22 * gib, available_physical_bytes() - reserve)
    if budget <= 0:
        parser.error('Available physical RAM cannot accommodate the test and host reserve')
    test, evidence, scope = SUITES[args.suite]
    folder = Path(tempfile.mkdtemp(prefix=f'{args.suite}-run-', dir=REPO / 'target'))
    print('Draft qualification:', folder, flush=True)
    scratch = folder / 'scratch'
    scratch.mkdir()
    # Keep the controlled app environment and record the same build scope as rehearsal.
    receipt = {'complete': False, 'scope': scope, 'suite': args.suite,
               'engine': 'llama.cpp', 'sources': source_snapshot(REPO), 'launcher_sha256': digest(Path(__file__))}
    memory = RamSamples()
    memory.thread.start()
    try:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(('WAYPOINT_', 'OLLAMA_', 'LLAMA_ARG_', 'GGML_'))}
        env.update(APPDATA=str(appdata), TEMP=str(scratch), TMP=str(scratch),
                   WAYPOINT_HISTORY_DRAFT_CONTAINED='1', CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1',
                   CARGO_TERM_COLOR='never', PYTHONUTF8='1')
        if frame_mode:
            frames = folder / 'frame-vision-input.private.json'
            frames.write_text(json.dumps(frame_input, separators=(',', ':')), encoding='utf-8')
            receipt['frame_focus'] = frame_focus
            receipt['frame_input_sha256'] = digest(frames)
            receipt['frame_parser_sha256'] = parser_sha
            env.update(WAYPOINT_NATIVE_FRAME_VISION_INPUT=str(frames),
                       WAYPOINT_NATIVE_FRAME_VISION_SHA256=receipt['frame_input_sha256'],
                       WAYPOINT_NATIVE_FRAME_VISION_FOCUS=frame_focus)
        log = folder / 'native.private.log'
        command = [shell, '-NoProfile', '-NonInteractive', '-File',
                   str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
                   test, '-Ignored', '-NoCapture']
        receipt['run'] = run(command, env, log, 2100, memory_limit_bytes=budget,
                             host_reserve_bytes=reserve)
        text = log.read_text(encoding='utf-8')
        matches = re.findall(rf'{re.escape(evidence)}: (.+)', text)
        if len(matches) != 1:
            raise RuntimeError('Missing or ambiguous native evidence directory')
        native = Path(matches[0].strip()).resolve(strict=True)
        if not native.is_relative_to((REPO / 'target').resolve(strict=True)):
            raise RuntimeError('Evidence escaped its private directory')
        result = native / 'results.private.json'
        receipt['native'] = str(native)
        if result.is_file():
            receipt['result_sha256'] = digest(result)
        if receipt['run']['exit_code']:
            raise RuntimeError('Local-model qualification failed; inspect ' + str(log))
        receipt['tests'] = test_denominator(text, 'rust', 1)
        if 'result_sha256' not in receipt:
            raise RuntimeError('Missing native result')
        if args.suite != 'history-drafts' and json.loads(result.read_bytes())['complete'] is not True:
            raise RuntimeError('Model criteria or runtime teardown were not verified')
        if frame_mode and (digest(frames) != receipt['frame_input_sha256']
                           or digest(frame_parser) != receipt['frame_parser_sha256']
                           or recorded_frame_vision(args.frame_replay, frame_focus != 'none', frame_focus == 'verified')
                           != frame_input):
            raise RuntimeError('Recorded vision inputs changed during qualification')
        if (source_snapshot(REPO) != receipt['sources']
                or digest(Path(__file__)) != receipt['launcher_sha256']):
            raise RuntimeError('Selected qualification source changed during the run')
        receipt['complete'] = True
    finally:
        receipt['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
