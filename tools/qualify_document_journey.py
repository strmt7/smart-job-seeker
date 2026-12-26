"""Run fictional document and PDF checks through the owned native runtime."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import tempfile

from qualification_email import verify_pdf_draft
from native_qualification_profile import add_profile_arguments, select_profile
from owned_process import available_physical_bytes, physical_reserve_bytes
from qualify_history_ui import RamSamples
from qualify_private_rehearsal import digest, source_snapshot
from qualify_rehearsal import run_with_private_scratch, test_denominator

REPO = Path(__file__).resolve().parent.parent
GIB = 1024**3


def private_directory(path):
    """Resolve an existing admitted private qualification directory.

    Args:
        path: Selected local directory.

    Returns:
        Resolved private directory Path.

    Raises:
        ValueError: Directory does not satisfy the private path policy.
    """
    resolved = path.resolve(strict=True)
    if (not resolved.is_relative_to((REPO / 'target').resolve(strict=True))
            or not resolved.is_dir() or path.is_symlink() or path.is_junction()):
        raise ValueError('Use an ordinary test-owned directory under target')
    return resolved


def office_and_pdf(control, include_office):
    """Resolve the admitted document runtime locations for the qualification.

    Args:
        control: Owned runtime control directory.
        include_office: Whether the document converter is required.

    Returns:
        Selected local runtime locations.
    """
    locations = {}
    runtimes = [('pdf-runtime.json', 'pdf-runtimes', 'python.exe')]
    if include_office:
        runtimes.append(
            ('tool-office.json', 'runtime-tools', 'app/dependencies/libreoffice/program/soffice.com')
        )
    for filename, relative, binary in runtimes:
        identifier = json.loads((control / filename).read_bytes()).get('id', '')
        if not isinstance(identifier, str) or not re.fullmatch('[a-fA-F0-9]{32}', identifier):
            raise ValueError('Invalid managed runtime identity')
        path = (control / relative / identifier / binary).resolve(strict=True)
        if not path.is_relative_to(control) or not path.is_file():
            raise ValueError('Managed runtime executable escaped its test-owned directory')
        locations[filename] = path
    return locations


def verify_browser_runtimes(result, flow, profile):
    """Verify the retained browser and model runtime observations for the selected document flow.

    Args:
        result: Retained native qualification result.
        flow: Expected document workflow scope.
        profile: Expected native runtime profile.

    Returns:
        Number of verified runtime stages.
    """
    baseline = result['model_identity']
    stages = {'model-preflight': baseline}
    for document in result['documents']:
        if flow == 'documents':
            stages[f"draft:{document['id']}"] = document['draft_inference']
        stages[f"visual:{document['id']}"] = document['visual']['report']['inference']
    if not result['documents']:
        raise RuntimeError('The document journey did not produce any visual review evidence')
    if flow in {'template', 'template-letter'}:
        routes = {'/api/documents/template-plan-status': 'plan',
                  '/api/documents/template-suggest-status': 'suggestion'}
        seen = set()
        for response in result['responses']:
            stage = routes.get(response['route'])
            if stage:
                stages[f"{stage}:{response['task_id']}"] = response['value'][stage]['inference']
                seen.add(stage)
        if seen != set(routes.values()):
            raise RuntimeError('Missing native template planning or rewriting evidence')
    identity = ('engine', 'version', 'commit', 'backend', 'device', 'weights_sha256',
                'projector_sha256', 'runtime_inventory_sha256', 'launch_args_sha256',
                'allocator_env_sha256', 'context_tokens', 'reasoning_effort')
    for stage, runtime in stages.items():
        profile.verify_runtime(runtime)
        if (runtime.get('stopped') is not True
                or not isinstance(runtime.get('verified_completions'), int)
                or runtime['verified_completions'] <= 0
                or any(key not in baseline or runtime.get(key) != baseline[key] for key in identity)):
            raise RuntimeError(f'The native runtime changed or was not verified at {stage}')
    return len(stages)


def main():
    """Run the explicitly selected fictional native document journey qualification.

    Returns:
        None; retains scoped evidence, not a release.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--control', type=Path, required=True,
                        help='Test-owned private Office/PDF runtime directory under target')
    parser.add_argument('--native-appdata', type=Path,
                        help='Test-owned APPDATA under target with the native runtime and verified model')
    parser.add_argument('--browser', type=Path)
    parser.add_argument('--flow', choices=['documents', 'template', 'template-letter', 'late-template', 'scanned-pdf', 'signature'],
                        default='documents')
    parser.add_argument('--kind', choices=['cv', 'cover_letter'],
                        help='Run one of the two drafts in the documents flow')
    add_profile_arguments(parser)
    args = parser.parse_args()
    shell = shutil.which('pwsh') or shutil.which('powershell')
    node = shutil.which('node')
    if os.name != 'nt' or not shell:
        parser.error('Windows and PowerShell are required')
    with_model = args.flow != 'signature'
    with_browser = args.flow in {'documents', 'template', 'template-letter'}
    if with_model and not args.native_appdata:
        parser.error('The native workflow needs private --native-appdata')
    if with_browser and (not node or not args.browser or not args.browser.is_absolute()
                         or not args.browser.is_file()):
        parser.error('Use Node and an explicit headless Chromium executable')
    if not with_model and args.native_appdata:
        parser.error('The deterministic signature check does not use --native-appdata')
    if not with_model and (args.rocm_candidate or args.vulkan_device_local or args.embedded_mtp):
        parser.error('Select a native-model flow to qualify an inference profile')
    if args.kind and args.flow != 'documents':
        parser.error('--kind applies to the documents flow')
    control = private_directory(args.control)
    appdata = private_directory(args.native_appdata) if with_model else None
    paths = office_and_pdf(control, include_office=args.flow != 'scanned-pdf')
    profile = select_profile(args, parser, REPO / 'target')
    reserve = physical_reserve_bytes()

    folder = Path(tempfile.mkdtemp(prefix='document-journey-run-', dir=REPO / 'target'))
    print('Document journey qualification:', folder, flush=True)
    template = control / 'fictional.docx'
    selected = [*paths.values(), REPO / 'tools/qualification_email.py']
    if with_browser:
        selected.extend([args.browser, template])
    source = source_snapshot(REPO)
    scope = {
        'signature': 'Fictional signature, PDF pagination and text geometry',
        'late-template': 'Fictional late listing and styled DOCX through rewrite, export and blind PDF readback',
        'scanned-pdf': 'Literal readback of fictional full PDF pages and isolated regions',
    }.get(args.flow, 'Fictional profile or template through drafting, PDF export and visual review')
    receipt = {
        'complete': False, 'sources': source, 'launcher_sha256': digest(Path(__file__)),
        'engine': 'llama.cpp' if with_model else None, 'flow': args.flow, 'kind': args.kind,
        'scope': scope,
        'selected_files': {str(path): digest(path) for path in selected},
    }
    if with_model:
        receipt['runtime_profile'] = profile.expected
    if profile.recipe_sha256 is not None:
        receipt['rocm_recipe_sha256'] = profile.recipe_sha256
    memory = RamSamples()
    memory.thread.start()
    try:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(('WAYPOINT_', 'LLAMA_ARG_', 'GGML_'))}
        env.update(WAYPOINT_DOCUMENT_UI_FLOW=args.flow, WAYPOINT_DOCUMENT_UI_KIND=args.kind or '',
                   APPDATA=str(appdata or folder / 'appdata'),
                   WAYPOINT_DOCUMENT_UI_CONTAINED='1',
                   WAYPOINT_DOCUMENT_UI_NODE=node or '', WAYPOINT_DOCUMENT_UI_BROWSER=str(args.browser or ''),
                   WAYPOINT_DOCUMENT_UI_TEMPLATE=str(template), WAYPOINT_PDF_PYTHON=str(paths['pdf-runtime.json']),
                   CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1',
                   PYTHONUTF8='1', CARGO_TERM_COLOR='never')
        env.update(profile.environment)
        if 'tool-office.json' in paths:
            env['WAYPOINT_SOFFICE'] = str(paths['tool-office.json'])
        if args.flow == 'late-template':
            test = 'owned_native_model_carries_late_job_excerpt_through_pdf'
        elif args.flow == 'scanned-pdf':
            test = 'native_transcription_keeps_literal_page_and_region_scopes'
        elif with_browser:
            test = 'resource_gated_rendered_document_pdf_journey'
        else:
            test = 'contained_profile_signature_pdf_journey'
        log = folder / 'native.private.log'
        command = [shell, '-NoProfile', '-NonInteractive', '-File',
                   str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
                   test, '-Ignored', '-NoCapture']
        available = available_physical_bytes()
        # Source and fixture hashing can consume time. Admit against a fresh
        # sample and leave room for small changes before the controller rechecks.
        budget = min(22, (available - reserve) // GIB) * GIB if with_model else 8 * GIB
        if with_model and budget < 17 * GIB:
            raise RuntimeError('The reviewed native profile needs 17 GiB of job capacity in addition to the 6 GiB reserve')
        receipt['job_budget_bytes'] = budget
        run_with_private_scratch(command, env, log, receipt, 3900 if with_model else 600, budget, reserve)
        text = log.read_text(encoding='utf-8')
        matches = re.findall(r'Document journey evidence: (.+)', text)
        if receipt['run']['exit_code'] and not matches:
            raise RuntimeError('Document qualification failed before producing evidence; inspect ' + str(log))
        if len(matches) != 1:
            raise RuntimeError('Missing or ambiguous document evidence directory')
        native = Path(matches[0].strip()).resolve(strict=True)
        if not native.is_relative_to((REPO / 'target').resolve(strict=True)):
            raise RuntimeError('Evidence escaped target')
        receipt['native'] = str(native)
        result = native / 'result.private.json'
        if result.is_file():
            receipt['native_sha256'] = digest(result)
        if receipt['run']['exit_code']:
            raise RuntimeError('Document journey failed; inspect ' + str(log))
        receipt['tests'] = test_denominator(text, 'rust', 1)
        selected_result = json.loads(result.read_bytes()) if result.is_file() else {}
        if selected_result.get('complete') is not True:
            raise RuntimeError('Missing or incomplete end-to-end document evidence')
        if args.flow == 'documents':
            packet = selected_result['email_packet']
            expected = [(document['name'], document['sha256']) for document in selected_result['documents']]
            with (native / 'reviewed-packet.private.eml').open('rb') as stream:
                mime = stream.read(16 * 1024**2 + 1)
            if len(mime) > 16 * 1024**2 or packet['recipient'] != 'document-review@fixture.invalid':
                raise RuntimeError('Unexpected fictional email packet size or destination')
            checked = verify_pdf_draft(mime, packet['recipient'], expected)
            if checked['mime_sha256'] != packet['mime_sha256']:
                raise RuntimeError('The retained MIME differs from the compiled-app draft')
            receipt['email_packet'] = checked
        if with_model:
            if with_browser:
                receipt['verified_model_stages'] = verify_browser_runtimes(selected_result, args.flow, profile)
            else:
                lane = 'outcome' if args.flow == 'late-template' else 'runtime'
                profile.verify_runtime(selected_result[lane]['Ok'][1])
        if (source_snapshot(REPO) != source or digest(Path(__file__)) != receipt['launcher_sha256']
                or not profile.recipe_unchanged()
                or any(digest(Path(path)) != expected
                       for path, expected in receipt['selected_files'].items())):
            raise RuntimeError('Selected qualification inputs changed during the run')
        receipt['complete'] = True
    finally:
        receipt['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
