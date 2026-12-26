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

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_private_rehearsal as launcher


@unittest.skipUnless(os.name == 'nt', 'The private rehearsal launcher targets Windows')
class PrivateRehearsalLaunchTest(unittest.TestCase):
    def test_failed_worker_diagnostic_excludes_private_or_ambiguous_log_content(self):
        prefix = 'called `Result::unwrap()` on an `Err` value: "'
        generation = (prefix + 'Generation 6: Strata generation stopped without a final answer '
                      '(length, 8192/8192 tokens, prompt=558, image=243, context=65536, '
                      'no_closing_think, repeated_tail=5091, period=721)"')
        memory = prefix + 'Strata stopped after available physical RAM fell by more than 10 GiB"'
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder) / 'log'

            def read(message):
                log.write_text('fictional private data\n' + message + '\n', encoding='utf-8')
                return launcher.failed_strata_diagnostic(log)

            self.assertEqual(read(memory), dict(kind='host_memory_delta', resource='physical RAM',
                                                threshold_gib=10))
            self.assertEqual(read(generation), dict(kind='generation_stop', sequence=6, reason='length',
                generated_tokens=8192, output_limit=8192, prompt_tokens=558, image_tokens=243,
                context_tokens=65536, boundary='no_closing_think', tokens_after_boundary=None,
                repeated_tail_tokens=5091, period_tokens=721))
            self.assertEqual(read(generation.replace('no_closing_think', 'after_closing_think=0'))[
                'tokens_after_boundary'], 0)
            for message in (generation + '\n' + memory, generation.replace('length', 'private'),
                            generation[:-1], memory.replace('10', 'private'), ''):
                self.assertIsNone(read(message))

    def test_pre_inference_stop_requires_matching_native_barrier(self):
        entry = dict(blocked=True, barriers=['private detail'], barrier_count=1)
        stop = dict(status='stopped', reason='page_needs_review', view=1, barriers=entry['barriers'])
        run = dict(halted=True, fields=[], sections=[stop])
        result = dict(manifest_sha256='archive', rehearsal=run,
                      model_admission=dict(mode='unused', session_closed=True),
                      views=[dict(kind='page', independent_entry=entry), dict(kind='frame')])
        self.assertEqual(launcher.unused_model_stop(result, 'archive'),
                         dict(reason='page_needs_review', view=1, barrier_count=1, saved_frame_views=1))
        for change in (dict(manifest_sha256='other'), dict(model_admission=dict(mode='private')),
                       dict(rehearsal=dict(run, fields=[{}])), dict(views=[{}]),
                       dict(rehearsal=dict(run, sections=[dict(stop, view=True)])),
                       dict(rehearsal=dict(run, sections=[dict(stop, barriers=['different'])]))):
            with self.subTest(change=change):
                self.assertIsNone(launcher.unused_model_stop({**result, **change}, 'archive'))

    def test_frozen_contact_staging_preserves_truth_and_rejects_drift(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            contacts = {'city': 'Montréal', 'country': 'Canada'}
            profile = root / 'profile.json'
            profile.write_bytes(json.dumps(contacts, ensure_ascii=False, separators=(',', ':')).encode())
            fingerprint = launcher.digest(profile)
            snapshot = dict(schema=5, source_profile_sha256=fingerprint, contacts=contacts, documents=[])
            source = root / 'source.json'
            corpus = root / 'original.json'
            manifest = root / 'replay.json'

            def stage(value, url='https://fictional.invalid/application'):
                source.write_bytes(json.dumps(value).encode())
                case = dict(id='test', source_kind='fictional', profile_sha256=fingerprint,
                            candidate_snapshot_sha256=launcher.digest(source), expected_fields=['unchanged'])
                corpus.write_bytes(json.dumps(dict(cases=[case])).encode())
                binding = dict(case=case, corpus_sha256=launcher.digest(corpus))
                return launcher.stage_contacts(root, source, binding, corpus, manifest, profile, 'job', url)

            with patch.object(launcher, 'bind_case', return_value={}) as bind:
                self.assertEqual(stage(snapshot)[0], contacts)
                staged = bind.call_args.kwargs['candidate_snapshot']
                self.assertEqual(json.loads(staged.read_bytes()), dict(schema=5, contacts=contacts,
                    job_id='job', source_profile_sha256=fingerprint))
                frozen = json.loads(corpus.read_bytes())['cases'][0]
                projected = json.loads(bind.call_args.args[0].read_bytes())['cases'][0]
                self.assertEqual(projected, dict(frozen, candidate_snapshot_sha256=launcher.digest(staged)))
                for change in (dict(contacts={'city': 'Elsewhere'}), dict(documents=['cv']),
                               dict(job_id='wrong'), dict(history='unselected'), dict(schema=3)):
                    with self.subTest(change=change), self.assertRaises(ValueError):
                        stage(dict(snapshot, **change))
                with self.assertRaises(ValueError):
                    stage(snapshot, 'https://example.org/application')
                bind.assert_called_once()

    def test_strata_uses_isolated_settings_and_requires_a_graded_journey(self):
        target = launcher.REPO / 'target'
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target) as directory:
            root = Path(directory)
            manifest = root / 'source-page/archive/replay.json'
            manifest.parent.mkdir(parents=True)
            manifest.write_text('{"entry_url":"https://fixture.invalid/"}', encoding='utf-8')
            digest = launcher.digest(manifest)
            fixture = root / 'fixture.json'
            fixture.write_text(json.dumps(dict(source=dict(rehearse=True, directory=directory),
                python=sys.executable, config=dict(seconds=1800), manifest_sha256=digest)), encoding='utf-8')
            binding = dict(schema=5, case=dict(input_manifest_sha256=digest))
            assets = launcher.strata_assets()
            grade = dict(development_only=True, model_engine='Strata', model_digest=assets['weights_sha256'],
                         projector_digest=assets['vision_sha256'], context_length=524288,
                         runtime_profile_digest='a' * 64, reasoning_effort='xhigh', verified_completions=4)
            paths = {'SJS_STRATA_INSTALL': directory}

            def run(command, environment, log, seconds, **budget):
                self.assertEqual(environment['SJS_STRATA_REHEARSAL'], '1')
                self.assertNotIn('WAYPOINT_STRATA_FORM_BUDGET_GIB', environment)
                self.assertEqual(int(environment['WAYPOINT_REHEARSAL_JOB_BYTES']), budget['memory_limit_bytes'])
                self.assertEqual(environment.get('SJS_STRATA_ENTRY_ORDER'), '1' if ordering else None)
                self.assertEqual(environment.get('SJS_STRATA_DETAIL_ZOOM'), '1' if zoom else None)
                self.assertEqual(budget['memory_limit_bytes'], 23 * launcher.GIB)
                self.assertEqual(Path(environment['APPDATA']), log.parent / 'scratch/appdata')
                self.assertEqual(budget['host_reserve_bytes'], 8 * launcher.GIB)
                payload = json.loads(Path(environment['WAYPOINT_AUTO_MODEL_FIXTURE']).read_bytes())
                self.assertTrue(payload['collect_only'])
                self.assertNotIn('journey', payload)
                log.write_text('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out\n')
                (log.parent / 'automatic-rehearsal.private.json').write_text(json.dumps(dict(
                    manifest_sha256=digest, model_admission=dict(engine='Strata', mode='private',
                    session_closed=True, ram_budget_gib=22, ram_reserve_bytes=8 * launcher.GIB, model=launcher.STRATA_PROFILE['model']))))
                return {'exit_code': 0}

            argv = ['qualify_private_rehearsal', '--fixture', str(fixture), '--strata',
                    '--corpus', str(fixture), '--case-id', 'test']
            paths['SJS_STRATA_ENTRY_ORDER'] = '1'
            paths['SJS_STRATA_DETAIL_ZOOM'] = '1'
            paths['WAYPOINT_STRATA_FORM_BUDGET_GIB'] = '10'
            for passed, ordering, observed, zoom, scaled in [
                    (True, False, 0, False, 0), (False, False, 0, False, 0), (True, True, 1, False, 0),
                    (True, True, 0, False, 0), (True, False, 1, False, 0), (True, False, 0, True, 1),
                    (True, False, 0, True, 0), (True, False, 0, False, 1)]:
                grade['model_ordered_views'] = observed
                grade['enlarged_text_details'] = scaled
                receipt = root / f'{passed}-{ordering}-{observed}-{zoom}-{scaled}'
                receipt.mkdir()
                with (patch.object(os, 'environ', {**os.environ, **paths}),
                      patch.object(sys, 'argv', argv + (['--model-entry-order'] if ordering else [])
                                   + (['--strata-detail-zoom'] if zoom else [])),
                      patch.object(launcher, 'physical_reserve_bytes', return_value=8 * launcher.GIB),
                      patch.object(launcher, 'available_physical_bytes', return_value=36 * launcher.GIB),
                      patch.object(launcher, 'RamSamples') as sampler,
                      patch.object(launcher, 'source_snapshot', return_value={}),
                      patch.object(launcher, 'bind_case', return_value=binding),
                      patch.object(launcher, 'evaluate_saved_preview', return_value=grade) as evaluate,
                      patch.object(launcher, 'case_passed', return_value=passed),
                      patch.object(launcher.tempfile, 'mkdtemp', return_value=str(receipt)),
                      patch.object(launcher.shutil, 'which', return_value='pwsh'),
                      patch.object(launcher, 'run', side_effect=run)):
                    sampler.return_value.finish.return_value = {}
                    if ordering != bool(observed):
                        with self.assertRaisesRegex(RuntimeError, 'Observed model entry ordering'):
                            launcher.main()
                    elif zoom != bool(scaled):
                        with self.assertRaisesRegex(RuntimeError, 'Observed detail scaling'):
                            launcher.main()
                    elif passed:
                        launcher.main()
                    else:
                        with self.assertRaisesRegex(RuntimeError, 'outcome gate'):
                            launcher.main()
                    evaluate.assert_called_once()
                    report = json.loads((receipt / 'result.private.json').read_bytes())
                    self.assertTrue(report['development_only'])
                    self.assertEqual(report['evaluation'], grade)

    def test_automatic_job_admission_requests_only_usable_worker_tiers(self):
        gib = launcher.GIB
        for room, tier in [(11*gib-1, 0), (23*gib-1, 0), (23*gib, 23), (30*gib, 23)]:
            self.assertEqual(launcher.default_job_budget(room, True), tier*gib)
            self.assertEqual(launcher.default_job_budget(room, False), min(room, 22*gib))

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
        journey = {'sections': [[['Name', 'Avery']]], 'conditional_replans': 0,
                   'final_review': {'attachments': {}, 'untouched': ['Website']}}
        history = {'version': 1, 'employment': [], 'education': []}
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
            catalogue = json.loads((launcher.REPO / 'apps/web_app/native-model.json').read_bytes())

            def run(command, environment, log, seconds, **budget):
                payload = Path(environment['WAYPOINT_AUTO_MODEL_FIXTURE'])
                staged = json.loads(payload.read_bytes())
                self.assertEqual(staged['journey'], journey)
                self.assertEqual(staged['checked_history'], history)
                self.assertIs(staged['include_fictional_contacts'], True)
                self.assertNotIn('selection', staged)
                self.assertEqual(environment['APPDATA'], str(root))
                self.assertEqual(environment['WAYPOINT_AUTO_MODEL_FIXTURE_SHA256'], launcher.digest(payload))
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
                    'model_admission': {
                        'engine': 'llama.cpp', 'mode': 'private', 'session_closed': True,
                        'stopped': True, 'model': catalogue['weights']['name'],
                        'weights_sha256': 'e' * 64 if mutation == 'model' else catalogue['weights']['sha256'],
                        'projector_sha256': 'f' * 64 if mutation == 'projector' else catalogue['projector']['sha256'],
                        'profile_sha256': 'a' * 64, 'context_tokens': 65_536,
                        'reasoning_effort': 'xhigh', 'verified_completions': 3,
                    },
                    'manifest_sha256': launcher.digest(manifest),
                }), encoding='utf-8')
                return {'exit_code': 0}

            argv = ['qualify_private_rehearsal', '--fixture', str(fixture), '--native-appdata', str(root)]
            for mutation, message in (
                ('unchanged', None),
                ('ram-stop', 'Fixture crossed the host RAM reserve'),
                ('unverified-stop', 'Fixture crossed the host RAM reserve'),
                ('runner', 'Missing or ambiguous Rust test denominator'),
                ('fixture', 'Qualification fixture or archive changed'),
                ('model', 'Private model or archive observation differs'),
                ('projector', 'Private model or archive observation differs'),
            ):
                with self.subTest(mutation=mutation):
                    receipt = root / ('receipt-' + mutation)
                    receipt.mkdir()
                    with (patch.object(sys, 'argv', argv),
                          patch.object(launcher, 'physical_reserve_bytes', return_value=6 * launcher.GIB),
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
                    report = json.loads((receipt / 'result.private.json').read_bytes())
                    self.assertEqual(report['complete'], message is None)
                    self.assertNotIn('shared_before', report)
                    self.assertNotIn('shared_after', report)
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
