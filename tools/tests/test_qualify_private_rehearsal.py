"""Verify the private rehearsal launch contract without starting a model."""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import URLError

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_private_rehearsal as launcher


@unittest.skipUnless(os.name == 'nt', 'The private rehearsal launcher targets Windows')
class PrivateRehearsalLaunchTest(unittest.TestCase):
    def test_only_connection_refused_counts_as_no_shared_listener(self):
        with patch.object(launcher, 'local', side_effect=URLError(ConnectionRefusedError())) as local:
            self.assertEqual(launcher.idle_shared_runtime(), {'state': 'not_listening'})
            local.assert_called_once_with('/api/ps')
        with patch.object(launcher, 'local', side_effect=URLError(TimeoutError())):
            with self.assertRaises(URLError):
                launcher.idle_shared_runtime()
        for inventory in ({}, {'models': [{'name': 'active'}]}):
            with patch.object(launcher, 'local', return_value=inventory) as local:
                with self.assertRaisesRegex(ValueError, 'active or unverified'):
                    launcher.idle_shared_runtime()
                local.assert_called_once_with('/api/ps')

    def test_source_snapshot_observes_new_changed_and_removed_build_inputs(self):
        target = launcher.REPO / 'target'
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='rehearsal-sources-', dir=target) as directory:
            root = Path(directory).resolve()
            subprocess.run(['git', '-C', str(root), 'init', '--quiet', '-b', 'main'], check=True)
            browser = root / 'crates/browser'
            browser.mkdir(parents=True)
            tracked = browser / 'observation.js'
            tracked.write_bytes(b'original')
            subprocess.run(['git', '-C', str(root), 'add', '--', 'crates'], check=True)
            original = launcher.source_snapshot(root)
            self.assertEqual(original, {str(tracked.relative_to(root)): launcher.digest(tracked)})

            new = browser / 'new-control.js'
            new.write_bytes(b'new')
            tracked.write_bytes(b'updated')
            self.assertEqual(launcher.source_snapshot(root), {
                str(tracked.relative_to(root)): launcher.digest(tracked),
                str(new.relative_to(root)): launcher.digest(new),
            })
            tracked.unlink()
            self.assertEqual(launcher.source_snapshot(root), {
                str(new.relative_to(root)): launcher.digest(new),
            })

    def test_full_journey_uses_admitted_memory_and_full_native_duration(self):
        model = 'fictional:27b'
        digest = 'b' * 64
        journey = {'sections': [[['Name', 'Avery']]], 'conditional_replans': 0,
                   'final_review': {'attachments': {}, 'untouched': ['Website']}}
        history = {'version': 1, 'employment': [], 'education': []}
        responses = {
            '/api/ps': {'models': []},
            '/api/version': {'version': 'fixture'},
        }
        target = launcher.REPO / 'target'
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='private-rehearsal-test-', dir=target) as directory:
            root = Path(directory)
            manifest = root / 'source-page/archive/replay.json'
            manifest.parent.mkdir(parents=True)
            manifest.write_text(json.dumps({'entry_url': 'https://example.org/fictional'}), encoding='utf-8')
            fixture = root / 'fixture.json'
            fixture.write_text(json.dumps({
                'source': {'rehearse': True, 'directory': str(root)},
                'python': str(sys.executable), 'config': {'seconds': 3600},
                'manifest_sha256': launcher.digest(manifest), 'journey': journey,
                'checked_history': history, 'include_fictional_contacts': True,
            }), encoding='utf-8')
            choice = {'name': model, 'digest': digest, 'directory': str(root), 'size_bytes': 12 * launcher.GIB}

            def run(command, environment, log, seconds, **budget):
                payload = Path(environment['WAYPOINT_AUTO_MODEL_FIXTURE'])
                staged = json.loads(payload.read_bytes())
                self.assertEqual(staged['journey'], journey)
                self.assertEqual(staged['checked_history'], history)
                self.assertIs(staged['include_fictional_contacts'], True)
                self.assertEqual(staged['selection']['choice'], choice)
                self.assertEqual(environment['WAYPOINT_AUTO_MODEL_FIXTURE_SHA256'], launcher.digest(payload))
                self.assertEqual(environment['WAYPOINT_OWNED_RUNTIME_TRACE'], '1')
                self.assertEqual(budget['watched_logs'], (receipt / 'ollama-native.private.log',))
                self.assertEqual(budget['memory_limit_bytes'], 14 * launcher.GIB)
                self.assertEqual(budget['host_reserve_bytes'], 6 * launcher.GIB)
                self.assertEqual(seconds, 3900)
                self.assertEqual(command[-3:], [launcher.TEST, '-Ignored', '-NoCapture'])
                if mutation in ('ram-stop', 'unverified-stop'):
                    answers = receipt / 'automatic-rehearsal/answers'
                    answers.mkdir(parents=True)
                    progress = {'schema': 2, 'scope': 'partial_entry_checkpoint',
                                'final_review': False, 'entry_index': 1, 'fields': [{'native_verified': True}]}
                    (answers / 'progress-entries-001.json').write_text(json.dumps(progress), encoding='utf-8')
                    (answers / 'progress-entries-002.json').write_text('{"partial":', encoding='utf-8')
                    stop = launcher.QualificationInterrupted(
                        'host_ram_reserve', 'Fixture crossed the host RAM reserve',
                        available_bytes=5 * launcher.GIB, required_bytes=6 * launcher.GIB,
                    )
                    stop.result = {'exit_code': 1, 'interruption': {
                        **stop.details, 'owned_tree_drained': mutation == 'ram-stop',
                    }}
                    raise stop
                passed = 'test result: ok. 1 passed; 0 failed; 0 ignored;\n'
                log.write_text(passed * (2 if mutation == 'runner' else 1), encoding='utf-8')
                if mutation == 'fixture':
                    payload.write_bytes(payload.read_bytes() + b'\n')
                (receipt / 'automatic-rehearsal.private.json').write_text(json.dumps({
                    'model_admission': {'mode': 'private', 'session_closed': True, 'model': model,
                                        'digest': 'e' * 64 if mutation == 'model' else digest},
                    'manifest_sha256': launcher.digest(manifest),
                }), encoding='utf-8')
                return {'exit_code': 0}

            argv = ['qualify_private_rehearsal', '--fixture', str(fixture), '--model', model,
                    '--digest', digest, '--model-store', str(root), '--trace-native']
            for mutation, message in (
                ('unchanged', None),
                ('ram-stop', 'Fixture crossed the host RAM reserve'),
                ('unverified-stop', 'Fixture crossed the host RAM reserve'),
                ('runner', 'Missing or ambiguous Rust test denominator'),
                ('fixture', 'Qualification fixture or archive changed'),
                ('model', 'Private model or archive observation differs'),
            ):
                with self.subTest(mutation=mutation):
                    receipt = root / ('receipt-' + mutation)
                    receipt.mkdir()
                    with (patch.object(sys, 'argv', argv),
                          patch.object(launcher, 'local', side_effect=responses.__getitem__),
                          patch.object(launcher, 'resolve_model', return_value=choice) as resolve,
                          patch.object(launcher, 'available_physical_bytes', return_value=20 * launcher.GIB),
                          patch.object(launcher, 'RamSamples') as sampler,
                          patch.object(launcher.tempfile, 'mkdtemp', return_value=str(receipt)),
                          patch.object(launcher.shutil, 'which', return_value='pwsh'),
                          patch.object(launcher, 'run', side_effect=run)):
                        sampler.return_value.finish.return_value = {}
                        if message:
                            with self.assertRaisesRegex(RuntimeError, message):
                                launcher.main()
                        else:
                            launcher.main()
                        resolve.assert_called_once_with(root.resolve(strict=True), model)
                    report = json.loads((receipt / 'result.private.json').read_bytes())
                    self.assertEqual(report['complete'], message is None)
                    self.assertEqual(report['shared_before'], {
                        'state': 'observed_empty', 'version': responses['/api/version'],
                    })
                    if message is None:
                        self.assertEqual(report['shared_after'], report['shared_before'])
                    if mutation in ('ram-stop', 'unverified-stop'):
                        self.assertIs(report['complete'], False)
                        self.assertEqual(report['run']['interruption']['reason'], 'host_ram_reserve')
                        self.assertNotIn('native_result_sha256', report)
                        if mutation == 'ram-stop':
                            file = 'automatic-rehearsal/answers/progress-entries-001.json'
                            self.assertEqual(report['partial_evidence'], {
                                'checkpoints': [{'file': file, 'entry_index': 1,
                                                 'sha256': launcher.digest(receipt / file)}],
                                'unreadable_checkpoints': 1,
                            })
                        else:
                            self.assertNotIn('partial_evidence', report)
                    for path in (
                        'apps/web_app/src/form_preview.rs',
                        'apps/web_app/scripts/build-windows.ps1',
                        'crates/waypoint_inference/src/generation_profile.rs',
                        'crates/waypoint_browser/src/recorded_summary_attachments.js',
                        'third_party/libsqlite3-sys/Cargo.toml',
                    ):
                        self.assertEqual(report['sources'][str(Path(path))], launcher.digest(launcher.REPO / path))
