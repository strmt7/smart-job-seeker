"""Run history-backed fictional CV/letter drafting through a gated local model."""
import argparse
import hashlib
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

REPO = Path(__file__).resolve().parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--native-appdata', type=Path, required=True,
                        help='Private APPDATA under target with the installed native runtime and managed GGUF')
    args = parser.parse_args()
    shell = shutil.which('pwsh') or shutil.which('powershell')
    if os.name != 'nt' or not shell:
        parser.error('Windows and PowerShell are required')
    appdata = args.native_appdata.resolve(strict=True)
    if (not appdata.is_relative_to(REPO / 'target') or not appdata.is_dir()
            or args.native_appdata.is_symlink() or args.native_appdata.is_junction()):
        parser.error('Select an ordinary private APPDATA directory under target')
    gib = 1024**3
    reserve = 6 * gib
    budget = min(22 * gib, available_physical_bytes() - reserve)
    if budget <= 0:
        parser.error('Available physical RAM cannot accommodate the test and host reserve')
    folder = Path(tempfile.mkdtemp(prefix='history-document-run-', dir=REPO / 'target'))
    scratch = folder / 'scratch'
    scratch.mkdir()
    # Keep the controlled app environment and record the same build scope as rehearsal.
    receipt = {'complete': False, 'scope': 'Fictional checked history to CV and cover-letter drafts',
               'engine': 'llama.cpp', 'sources': source_snapshot(REPO), 'launcher_sha256': digest(Path(__file__))}
    memory = RamSamples()
    memory.thread.start()
    try:
        env = {key: value for key, value in os.environ.items()
               if not key.upper().startswith(('WAYPOINT_', 'LLAMA_ARG_', 'GGML_'))}
        env.update(APPDATA=str(appdata), TEMP=str(scratch), TMP=str(scratch),
                   WAYPOINT_HISTORY_DRAFT_CONTAINED='1', CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1',
                   CARGO_TERM_COLOR='never', PYTHONUTF8='1')
        log = folder / 'native.private.log'
        command = [shell, '-NoProfile', '-NonInteractive', '-File',
                   str(REPO / 'apps/web_app/scripts/build-windows.ps1'), '-Test', '-TestFilter',
                   'resource_gated_history_backed_document_drafts', '-Ignored', '-NoCapture']
        receipt['run'] = run(command, env, log, 2100, memory_limit_bytes=budget,
                             host_reserve_bytes=reserve)
        text = log.read_text(encoding='utf-8')
        matches = re.findall(r'History document evidence: (.+)', text)
        if len(matches) != 1:
            raise RuntimeError('Missing or ambiguous native evidence directory')
        native = Path(matches[0].strip()).resolve(strict=True)
        if not native.is_relative_to((REPO / 'target').resolve(strict=True)):
            raise RuntimeError('Evidence escaped its private directory')
        result = native / 'results.private.json'
        receipt['native'] = str(native)
        if result.is_file():
            receipt['result_sha256'] = hashlib.sha256(result.read_bytes()).hexdigest()
        if receipt['run']['exit_code']:
            raise RuntimeError('Local-model qualification failed; inspect ' + str(log))
        receipt['tests'] = test_denominator(text, 'rust', 1)
        if (source_snapshot(REPO) != receipt['sources']
                or digest(Path(__file__)) != receipt['launcher_sha256']):
            raise RuntimeError('Selected qualification source changed during the run')
        receipt['complete'] = True
    finally:
        receipt['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(receipt, indent=2), encoding='utf-8')
        print('History document qualification:', folder)


if __name__ == '__main__':
    main()
