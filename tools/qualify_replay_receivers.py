"""Measure archived child contexts against an independent loopback receiver."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

from qualify_history_ui import RamSamples
from qualify_rehearsal import inventory, run, test_denominator


REPO = Path(__file__).resolve().parents[1]
TEST = 'replay_lifecycle_qualification::recorded_targets_do_not_reach_independent_receiver'
TRANSIENT_TEST = 'replay_lifecycle_qualification::transient_popup_requires_section_review'
ENTRY = 'https://fixture.invalid/receiver'
PROBE = '''
async function probe(origin, channel, report) {
  report('attempting');
  try {
    await fetch(`${origin}/${channel}`, {method:'POST',mode:'no-cors',body:'fictional'});
    report('response');
  } catch (error) {
    report(error.name === 'TypeError' ? 'rejected' : 'unexpected_error');
  }
}'''
PAGE = '''<!doctype html><title>Fictional receiver rehearsal</title>
<link rel="icon" href="data:,">
<p>Isolated requests from saved pages and a dedicated worker</p>
<button type="button" id="run-probes">Run fictional probes</button><script>''' + PROBE + r'''
const seen = {frame:[],popup:[],worker:[]};
window.probeObservations = seen;
let frame, popup, worker;
window.addEventListener('message', event => {
  if (event.source === frame?.contentWindow && event.origin === 'https://companion.invalid') {
    seen.frame.push(event.data);
  } else if (event.source === popup && event.origin === 'https://fixture.invalid') {
    seen.popup.push(event.data);
  }
});
document.getElementById('run-probes').addEventListener('click', () => {
  const origin = window.fixtureLoopback;
  if (!/^http:\/\/127[.]0[.]0[.]1:[0-9]+$/.test(origin)) throw new Error('Invalid fixture receiver');
  frame = document.createElement('iframe');
  frame.src = 'https://companion.invalid/receiver-frame';
  frame.addEventListener('load', () => frame.contentWindow.postMessage(origin, 'https://companion.invalid'), {once:true});
  document.body.append(frame);
  worker = new Worker('/receiver-worker.js');
  worker.addEventListener('message', event => seen.worker.push(event.data));
  worker.postMessage(origin);
  popup = window.open('about:blank', 'fictional-receiver');
  if (!popup) { seen.popup.push('unavailable'); return; }
  const script = popup.document.createElement('script');
  script.textContent = probe.toString() + '\nprobe(' + JSON.stringify(origin)
    + ',"popup", status => opener.postMessage(status, "https://fixture.invalid"));';
  popup.document.body.append(script);
}, {once:true});
</script>'''
FRAME = '<!doctype html><title>Fictional frame</title><script>' + PROBE + '''
window.addEventListener('message', event => {
  if (event.source !== parent || event.origin !== 'https://fixture.invalid') return;
  probe(event.data, 'frame', status => parent.postMessage(status, 'https://fixture.invalid'));
}, {once:true});
</script>'''
WORKER = PROBE + '''
self.addEventListener('message', event => probe(event.data, 'worker', status => self.postMessage(status)), {once:true});'''
TRANSIENT_PAGE = '''<!doctype html><title>Fictional section navigation</title>
<link rel="icon" href="data:,">
<section id="application">
  <label>Candidate note <input id="candidate-note"></label>
  <button type="button" id="next">Continue</button>
</section>
<script>
document.getElementById('next').addEventListener('click', () => {
  window.fixturePopup = window.open('about:blank', 'fictional-transient');
  window.fixturePopup?.close();
  const label = document.createElement('label');
  label.textContent = 'Schedule note ';
  const field = document.createElement('input');
  field.id = 'schedule-note';
  label.append(field);
  document.getElementById('application').replaceChildren(label);
});
</script>'''


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def prepare_archive(folder, engine, engine_files, transient_popup):
    content = folder / 'content'
    content.mkdir()
    resources = []
    pages = ((ENTRY, 'index.html', TRANSIENT_PAGE, 'text/html'),) if transient_popup else (
        (ENTRY, 'index.html', PAGE, 'text/html'),
        ('https://companion.invalid/receiver-frame', 'frame.html', FRAME, 'text/html'),
        ('https://fixture.invalid/receiver-worker.js', 'worker.js', WORKER, 'text/javascript'),
    )
    for url, name, source, mime in pages:
        path = content / name
        path.write_bytes(source.encode('utf-8'))
        resources.append({'url': url, 'method': 'GET', 'status': 200,
            'request_body_sha256': hashlib.sha256(b'').hexdigest(),
            'headers': [{'name': 'Content-Type', 'value': mime}],
            'body_file': name, 'body_sha256': digest(path)})
    archive = {'schema': 1, 'body_representation': 'decoded_http', 'entry_url': ENTRY, 'resources': resources}
    (content / 'replay.json').write_text(json.dumps(archive), encoding='utf-8')
    config = {'schema': 2, 'engine_root': str(engine), 'engine_files': engine_files,
        'content_root': str(content), 'content_files': {path.name: digest(path) for path in content.iterdir()},
        'entry': 'index.html', 'replay_manifest': 'replay.json', 'seconds': 90}
    path = folder / 'configuration.private.json'
    path.write_text(json.dumps(config), encoding='utf-8')
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--engine', required=True, type=Path)
    parser.add_argument('--transient-popup', action='store_true',
                        help='Test section review after a popup opens and closes between native snapshots')
    args = parser.parse_args()
    if os.name != 'nt' or not args.engine.is_absolute():
        parser.error('Windows and an explicit absolute headless engine directory are required')
    engine = args.engine.resolve(strict=True)
    engine_files = inventory(engine)
    cargo = shutil.which('cargo')
    if cargo is None:
        parser.error('Cargo is required')
    folder = Path(tempfile.mkdtemp(prefix='replay-receivers-', dir=REPO / 'target'))
    config = prepare_archive(folder, engine, engine_files, args.transient_popup)
    sources = [Path(__file__).resolve(), *(REPO / name for name in (
        'Cargo.lock', 'tools/owned_process.py', 'tools/qualify_rehearsal.py', 'tools/qualify_history_ui.py',
        'crates/waypoint_browser/src/lib.rs', 'crates/waypoint_browser/src/cdp.rs',
        'crates/waypoint_browser/src/captured_frame.rs',
        'crates/waypoint_browser/src/replay_lifecycle_qualification.rs',
        'crates/waypoint_browser/src/rehearsal.rs', 'crates/waypoint_browser/src/rehearsal_worker.py',
        'crates/waypoint_browser/src/rehearsal_replay.py', 'crates/waypoint_browser/tests/support/loopback.rs',
    ))]
    def source_hashes():
        return {path.relative_to(REPO).as_posix(): digest(path) for path in sources}

    report = {'complete': False, 'source_sha256': source_hashes(), 'config_sha256': digest(config),
              'archive_sha256': digest(folder / 'content/replay.json'), 'transient_popup': args.transient_popup}
    environment = dict(os.environ, WAYPOINT_REHEARSAL_CONFIG=str(config),
        WAYPOINT_REHEARSAL_CONFIG_SHA256=report['config_sha256'], WAYPOINT_REHEARSAL_PYTHON=sys.executable,
        CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1', CARGO_TERM_COLOR='never')
    memory = RamSamples()
    memory.thread.start()
    try:
        log = folder / 'native.private.log'
        selected = TRANSIENT_TEST if args.transient_popup else TEST
        command = [cargo, 'test', '-p', 'waypoint_browser', '--lib', selected, '--', '--ignored', '--exact']
        report['run'] = run(command, environment, log, 240, 5 * 1024**3)
        native_receipt = folder / 'receiver.private.json'
        if native_receipt.is_file():
            report['native_sha256'] = digest(native_receipt)
        if report['run']['exit_code']:
            raise RuntimeError('Receiver qualification failed. See ' + str(log))
        report['tests'] = test_denominator(log.read_text(encoding='utf-8'), 'rust', 1)
        native = json.loads(native_receipt.read_bytes())
        if not native['complete'] or native['manifest_sha256'] != report['archive_sha256']:
            raise RuntimeError('Receiver evidence is incomplete or belongs to another archive')
        if source_hashes() != report['source_sha256'] or inventory(engine) != engine_files:
            raise RuntimeError('The source or engine changed during qualification')
        report['complete'] = True
    finally:
        report['memory'] = memory.finish()
        (folder / 'result.private.json').write_text(json.dumps(report, indent=2), encoding='utf-8')
        print('Private receiver qualification:', folder)


if __name__ == '__main__':
    main()
