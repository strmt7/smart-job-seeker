"""Qualify drafts, templates and form vision through the owned native model."""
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
from qualify_rehearsal import QualificationInterrupted, run, test_denominator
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
    'form-mapping-grammar': (
        'native_model_keeps_guarded_form_mapping_grammar',
        'Form mapping grammar evidence',
        'Fictional applicant and referee controls with native schema and lesson verification',
    ),
    'template-planning': (
        'native_model_uses_requirements_late_in_the_listing',
        'Template planning evidence',
        'Fictional DOCX with a requirement late in the job listing',
    ),
    'recorded-frame-vision': (
        'native_runtime_transcribes_recorded_frames',
        'Recorded vision evidence',
        'Blind readback of fictional frame images and scoped focused recovery',
    ),
    'rendered-form-vision': (
        'native_runtime_verifies_rendered_form_values',
        'Rendered form vision evidence',
        'Blind readback and native verification of fictional rendered forms',
    ),
    'literal-vision': (
        'compares_literal_and_deliberative_readback',
        'Literal vision evidence',
        'Repeated blind readback of frozen fictional control images',
    ),
    'paired-image-vision': (
        'native_runtime_reads_ordered_image_pair',
        'Paired image evidence',
        'Blind label readback on two ordered fictional captures',
    ),
}


def run_with_private_scratch(command, environment, log, receipt, seconds, budget, reserve):
    """Release newly allocated scratch after the controller verifies tree exit."""
    folder = log.parent.resolve(strict=True)
    scratch = tempfile.TemporaryDirectory(prefix='scratch-', dir=folder, delete=False)
    scratch_path = Path(scratch.name)
    scratch_identity = scratch_path.stat()
    scratch_status = {'directory': scratch_path.name, 'state': 'retained_unconfirmed'}
    receipt['scratch'] = scratch_status
    env = {**environment, 'TEMP': str(scratch_path), 'TMP': str(scratch_path)}
    drained = False
    try:
        receipt['run'] = run(command, env, log, seconds, memory_limit_bytes=budget,
                             host_reserve_bytes=reserve)
        drained = True
    except QualificationInterrupted as error:
        if error.result is not None:
            receipt['run'] = error.result
            drained = error.result.get('interruption', {}).get('owned_tree_drained') is True
        raise
    finally:
        if drained:
            try:
                resolved = scratch_path.resolve()
                if resolved != scratch_path or resolved.parent != folder:
                    raise RuntimeError('Qualification scratch path changed')
                if os.path.lexists(scratch_path) and not os.path.samestat(scratch_identity, scratch_path.lstat()):
                    raise RuntimeError('Qualification scratch ownership changed')
                scratch.cleanup()
                if os.path.lexists(scratch_path):
                    raise RuntimeError('Qualification scratch still exists')
            except (OSError, RuntimeError) as error:
                scratch_status.update(state='cleanup_failed', error_type=type(error).__name__)
                raise
            scratch_status['state'] = 'removed'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--native-appdata', type=Path, required=True,
                        help='Private APPDATA under target with the installed native runtime and managed GGUF')
    parser.add_argument('--suite', choices=SUITES, default='history-drafts')
    parser.add_argument('--frame-replay', type=Path, help='Original fictional frame replay result')
    parser.add_argument('--frame-focus', choices=('none', 'plain', 'verified'),
                        help='Also verify every independently bound control crop by default')
    parser.add_argument('--browser-bundle', type=Path,
                        help='Verified private Chromium engine directory for rendered-form-vision')
    parser.add_argument('--literal-fixture', type=Path,
                        help='Frozen fictional image fixture for literal-vision')
    parser.add_argument('--literal-only', action='store_true',
                        help='Use the two literal reads from the retained comparison')
    parser.add_argument('--paired-fixture', type=Path,
                        help='Frozen capture pair and read mode for paired-image-vision')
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
    rendered_mode = args.suite == 'rendered-form-vision'
    if rendered_mode != bool(args.browser_bundle):
        parser.error('Select --browser-bundle only for rendered-form-vision')
    if rendered_mode:
        engine = args.browser_bundle.resolve(strict=True)
        binary = engine / 'chrome-headless-shell.exe'
        if (not engine.is_relative_to(REPO / 'target') or not engine.is_dir()
                or args.browser_bundle.is_symlink() or args.browser_bundle.is_junction()
                or binary.is_symlink() or not binary.is_file()):
            parser.error('Select an ordinary packaged headless engine directory under target')
    frame_focus = args.frame_focus or 'verified'
    if frame_mode:
        frame_parser = REPO / 'tools/recorded_frame_vision.py'
        parser_sha = digest(frame_parser)
        frame_input = recorded_frame_vision(args.frame_replay, frame_focus != 'none', frame_focus == 'verified')
    literal_mode = args.suite == 'literal-vision'
    if literal_mode != bool(args.literal_fixture) or (args.literal_only and not literal_mode):
        parser.error('--literal-fixture and --literal-only apply to literal-vision')
    if literal_mode:
        original_literal = args.literal_fixture.resolve(strict=True)
        if (not original_literal.is_relative_to(REPO / 'target') or not original_literal.is_file()
                or args.literal_fixture.is_symlink() or original_literal.stat().st_size > 128 * 1024):
            parser.error('Select a bounded fictional image fixture under target')
        literal_bytes = original_literal.read_bytes()
        literal_input = json.loads(literal_bytes)
        if (not isinstance(literal_input, dict) or 'cases' not in literal_input
                or set(literal_input) - {'cases', 'python', 'selection', 'literal_only'}):
            parser.error('Unexpected literal image fixture schema')
    paired_mode = args.suite == 'paired-image-vision'
    if paired_mode != bool(args.paired_fixture):
        parser.error('Select --paired-fixture only for paired-image-vision')
    if paired_mode:
        original_pair = args.paired_fixture.resolve(strict=True)
        if (not original_pair.is_relative_to(REPO / 'target') or not original_pair.is_file()
                or args.paired_fixture.is_symlink() or args.paired_fixture.is_junction()
                or original_pair.stat().st_size > 128 * 1024):
            parser.error('Select a bounded paired image fixture under target')
        pair_bytes = original_pair.read_bytes()
    gib = 1024**3
    reserve = 6 * gib
    budget = min(22, (available_physical_bytes() - reserve) // gib) * gib
    if budget < 20 * gib:
        parser.error('The qualification needs a 20 GiB job and 6 GiB host reserve')
    test, evidence, scope = SUITES[args.suite]
    folder = Path(tempfile.mkdtemp(prefix=f'{args.suite}-run-', dir=REPO / 'target'))
    print('Draft qualification:', folder, flush=True)
    # Keep the controlled app environment and record the same build scope as rehearsal.
    receipt = {'complete': False, 'scope': scope, 'suite': args.suite,
               'engine': 'llama.cpp', 'sources': source_snapshot(REPO), 'launcher_sha256': digest(Path(__file__))}
    memory = RamSamples()
    memory.thread.start()
    try:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(('WAYPOINT_', 'LLAMA_ARG_', 'GGML_'))}
        env.update(APPDATA=str(appdata), WAYPOINT_HISTORY_DRAFT_CONTAINED='1',
                   CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1',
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
        if rendered_mode:
            receipt['browser_sha256'] = digest(binary)
            env.update(WAYPOINT_NATIVE_VISION_BROWSER=str(engine))
        if literal_mode:
            literal = folder / 'literal-vision-input.private.json'
            literal.write_text(json.dumps({
                'cases': literal_input['cases'],
                'literal_only': args.literal_only or literal_input.get('literal_only', False),
            }, separators=(',', ':')), encoding='utf-8')
            receipt['literal_original_sha256'] = digest(original_literal)
            receipt['literal_input_sha256'] = digest(literal)
            env.update(WAYPOINT_LITERAL_VISION_FIXTURE=str(literal),
                       WAYPOINT_LITERAL_VISION_FIXTURE_SHA256=receipt['literal_input_sha256'])
        if paired_mode:
            pair = folder / 'paired-vision-input.private.json'
            pair.write_bytes(pair_bytes)
            receipt['paired_fixture_sha256'] = digest(pair)
            env.update(WAYPOINT_PAIRED_VISION_FIXTURE=str(pair),
                       WAYPOINT_PAIRED_VISION_FIXTURE_SHA256=receipt['paired_fixture_sha256'])
        log = folder / 'native.private.log'
        command = [shell, '-NoProfile', '-NonInteractive', '-File',
                   str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
                   test, '-Ignored', '-NoCapture']
        # The template planner shares the document workflow's one-hour deadline.
        seconds = 3930 if args.suite == 'template-planning' else 2100
        run_with_private_scratch(command, env, log, receipt, seconds, budget, reserve)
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
        if rendered_mode and digest(binary) != receipt['browser_sha256']:
            raise RuntimeError('The selected headless engine changed during qualification')
        if literal_mode and (original_literal.read_bytes() != literal_bytes
                             or digest(literal) != receipt['literal_input_sha256']):
            raise RuntimeError('Literal vision inputs changed during qualification')
        if paired_mode and (original_pair.read_bytes() != pair_bytes
                           or digest(pair) != receipt['paired_fixture_sha256']):
            raise RuntimeError('Paired vision inputs changed during qualification')
        if (source_snapshot(REPO) != receipt['sources']
                or digest(Path(__file__)) != receipt['launcher_sha256']):
            raise RuntimeError('Selected qualification source changed during the run')
        receipt['complete'] = True
    finally:
        receipt['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
