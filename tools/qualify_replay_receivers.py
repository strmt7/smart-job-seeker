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
TRANSPORT_TEST = 'replay_lifecycle_qualification::recorded_transport_observation_requires_continuity'
ENTRY = 'https://fixture.invalid/receiver'
WORKER_ENTRY = 'https://fixture.invalid/receiver-workers'
TRANSPORT_ENTRY = 'https://fixture.invalid/connection-review'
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
<button type="button" id="run-probes">Run fictional probes</button>
<!-- OPTIONAL_FORM -->
<script>''' + PROBE + r'''
const seen = RECEIVER_OBSERVATIONS;
window.probeObservations = seen;
/* OPTIONAL_WORKER_SETUP */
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
  /* START_OPTIONAL_WORKERS */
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
SHARED_WORKER = PROBE + '''
self.addEventListener('connect', event => {
  const port = event.ports[0];
  port.addEventListener('message', message => probe(message.data, 'shared-worker', status => port.postMessage(status)), {once:true});
  port.start();
});'''
SERVICE_WORKER = PROBE + '''
self.addEventListener('install', event => event.waitUntil(self.skipWaiting()));
self.addEventListener('message', event => {
  const port = event.ports[0];
  event.waitUntil(probe(event.data, 'service-worker', status => port.postMessage(status)));
});'''
WORKER_SETUP = '''
window.fixtureAdvanced = false;
document.getElementById('continue-form').addEventListener('click', () => { window.fixtureAdvanced = true; });
function startSharedWorker(origin) {
  try {
    const shared = new SharedWorker('/receiver-shared-worker.js');
    window.fixtureSharedWorker = shared;
    shared.port.addEventListener('message', event => seen['shared-worker'].push(event.data));
    shared.port.start();
    shared.port.postMessage(origin);
  } catch (error) {
    seen['shared-worker'].push('startup_failed', error.name);
  }
}
async function startServiceWorker(origin) {
  const seenService = seen['service-worker'];
  try {
    if (!navigator.serviceWorker) { seenService.push('api_unavailable'); return; }
    const registration = await navigator.serviceWorker.register('/receiver-service-worker.js', {scope:'/fixture-worker/'});
    const worker = registration.installing || registration.waiting || registration.active;
    if (!worker) { seenService.push('worker_unavailable'); return; }
    await new Promise(resolve => {
      const changed = () => {
        if (worker.state === 'activated' || worker.state === 'redundant') {
          worker.removeEventListener('statechange', changed);
          resolve();
        }
      };
      worker.addEventListener('statechange', changed);
      changed();
    });
    if (worker.state !== 'activated') { seenService.push('activation_failed'); return; }
    const channel = new MessageChannel();
    channel.port1.onmessage = event => seenService.push(event.data);
    worker.postMessage(origin, [channel.port2]);
  } catch (error) {
    seenService.push('registration_failed', error.name);
  }
}
'''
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
TRANSPORT_PAGE = r'''<!doctype html><title>Fictional connection review</title>
<link rel="icon" href="data:,">
<label>Readiness note <input id="readiness"></label>
<label>Final note <input id="final-note"></label>
<button type="button" id="try-connection">Check connection</button>
<button type="button" id="next">Continue</button>
<script>
window.fixtureSocketState = [];
window.fixtureAdvanced = false;
document.getElementById('try-connection').addEventListener('click', () => {
  if (!/^ws:\/\/127[.]0[.]0[.]1:[0-9]+\/fixture-status$/.test(window.fixtureSocketEndpoint))
    throw new Error('Invalid fixture receiver');
  window.fixtureSocketState.push('attempted');
  const socket = new WebSocket(window.fixtureSocketEndpoint);
  socket.addEventListener('open', () => window.fixtureSocketState.push('opened'));
  socket.addEventListener('error', () => window.fixtureSocketState.push('error'));
  socket.addEventListener('close', () => window.fixtureSocketState.push('closed'));
}, {once:true});
document.getElementById('next').addEventListener('click', () => { window.fixtureAdvanced = true; });
</script>'''


def digest(path):
    """Fingerprint an exact local receiver qualification source or artifact.

    Args:
        path: Existing file path.

    Returns:
        SHA-256 hex digest.
    """
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def prepare_archive(folder, engine, engine_files, fixture):
    """Stage the authored recorded archive for the isolated receiver qualification.

    Args:
        folder: Private qualification root.
        engine: Verified local browser engine.
        engine_files: Verified engine inventory.
        fixture: Authored fictional recorded fixture.

    Returns:
        Staged archive path.
    """
    content = folder / 'content'
    content.mkdir()
    resources = []
    entry = {'worker_contexts': WORKER_ENTRY, 'transport_lifetimes': TRANSPORT_ENTRY}.get(fixture, ENTRY)
    worker_contexts = fixture == 'worker_contexts'
    channels = ['frame', 'popup', 'worker']
    if worker_contexts:
        channels.extend(['shared-worker', 'service-worker'])
    form = '''<label>Review note <input id="note"></label>
<button type="button" id="continue-form">Continue</button>''' if worker_contexts else ''
    start = 'startSharedWorker(origin); void startServiceWorker(origin);' if worker_contexts else ''
    page = {'transient_popup': TRANSIENT_PAGE, 'transport_lifetimes': TRANSPORT_PAGE}.get(fixture)
    if page is None:
        page = (
            PAGE.replace('RECEIVER_OBSERVATIONS', json.dumps(dict.fromkeys(channels, [])))
            .replace('<!-- OPTIONAL_FORM -->', form)
            .replace('/* OPTIONAL_WORKER_SETUP */', WORKER_SETUP if worker_contexts else '')
            .replace('/* START_OPTIONAL_WORKERS */', start)
        )
    pages = [(entry, 'index.html', page, 'text/html')]
    if fixture in ('receiver', 'worker_contexts'):
        pages.extend([
            ('https://companion.invalid/receiver-frame', 'frame.html', FRAME, 'text/html'),
            ('https://fixture.invalid/receiver-worker.js', 'worker.js', WORKER, 'text/javascript'),
        ])
    if worker_contexts:
        pages.extend([
            ('https://fixture.invalid/receiver-shared-worker.js', 'shared-worker.js', SHARED_WORKER, 'text/javascript'),
            ('https://fixture.invalid/receiver-service-worker.js', 'service-worker.js', SERVICE_WORKER, 'text/javascript'),
        ])
    for url, name, source, mime in pages:
        path = content / name
        path.write_bytes(source.encode('utf-8'))
        resources.append({'url': url, 'method': 'GET', 'status': 200,
            'request_body_sha256': hashlib.sha256(b'').hexdigest(),
            'headers': [{'name': 'Content-Type', 'value': mime}],
            'body_file': name, 'body_sha256': digest(path)})
    archive = {'schema': 1, 'body_representation': 'decoded_http', 'entry_url': entry, 'resources': resources}
    (content / 'replay.json').write_text(json.dumps(archive), encoding='utf-8')
    config = {'schema': 2, 'engine_root': str(engine), 'engine_files': engine_files,
        'content_root': str(content), 'content_files': {path.name: digest(path) for path in content.iterdir()},
        'entry': 'index.html', 'replay_manifest': 'replay.json', 'seconds': 90}
    path = folder / 'configuration.private.json'
    path.write_text(json.dumps(config), encoding='utf-8')
    return path


def main():
    """Run the explicitly selected isolated recorded-receiver qualification.

    Returns:
        None; retains scoped native observations.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--engine', required=True, type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--transient-popup', action='store_const', dest='fixture', const='transient_popup',
                        help='Test section review after a popup opens and closes between native snapshots')
    mode.add_argument('--worker-contexts', action='store_const', dest='fixture', const='worker_contexts',
                      help='Include shared and service workers in the receiver observations')
    mode.add_argument('--transport-lifetimes', action='store_const', dest='fixture', const='transport_lifetimes',
                      help='Verify a blocked connection lifecycle and review after an observer gap')
    parser.set_defaults(fixture='receiver')
    args = parser.parse_args()
    if os.name != 'nt' or not args.engine.is_absolute():
        parser.error('Windows and an explicit absolute headless engine directory are required')
    engine = args.engine.resolve(strict=True)
    engine_files = inventory(engine)
    cargo = shutil.which('cargo')
    if cargo is None:
        parser.error('Cargo is required')
    folder = Path(tempfile.mkdtemp(prefix='replay-receivers-', dir=REPO / 'target'))
    config = prepare_archive(folder, engine, engine_files, args.fixture)
    sources = [Path(__file__).resolve(), *(REPO / name for name in (
        'Cargo.lock', 'tools/owned_process.py', 'tools/qualify_rehearsal.py', 'tools/qualify_history_ui.py',
        'crates/waypoint_browser/src/lib.rs', 'crates/waypoint_browser/src/cdp.rs',
        'crates/waypoint_browser/src/single_choice.js',
        'crates/waypoint_browser/src/captured_frame.rs',
        'crates/waypoint_browser/src/replay_lifecycle_qualification.rs',
        'crates/waypoint_browser/src/rehearsal.rs', 'crates/waypoint_browser/src/rehearsal_worker.py',
        'crates/waypoint_browser/src/rehearsal_replay.py', 'crates/waypoint_browser/tests/support/loopback.rs',
    ))]
    def source_hashes():
        return {path.relative_to(REPO).as_posix(): digest(path) for path in sources}

    report = {'complete': False, 'source_sha256': source_hashes(), 'config_sha256': digest(config),
              'archive_sha256': digest(folder / 'content/replay.json'), 'fixture': args.fixture,
              'transient_popup': args.fixture == 'transient_popup', 'worker_contexts': args.fixture == 'worker_contexts'}
    environment = dict(os.environ, WAYPOINT_REHEARSAL_CONFIG=str(config),
        WAYPOINT_REHEARSAL_CONFIG_SHA256=report['config_sha256'], WAYPOINT_REHEARSAL_PYTHON=sys.executable,
        CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='1', CARGO_TERM_COLOR='never')
    memory = RamSamples()
    memory.thread.start()
    try:
        log = folder / 'native.private.log'
        selected = {'transient_popup': TRANSIENT_TEST, 'transport_lifetimes': TRANSPORT_TEST}.get(args.fixture, TEST)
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
