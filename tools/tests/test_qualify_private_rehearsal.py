"""Verify the private rehearsal launch contract without starting a model."""
from __future__ import annotations

import io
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

    def test_zoom_requires_pixel_verification_before_installation_lookup(self):
        with (patch.object(sys, 'argv', ['qualify', '--strata', '--strata-detail-zoom',
                                        '--fixture', 'case', '--corpus', 'panel', '--case-id', 'example']),
              patch.object(launcher, 'grouped_pixels_available', return_value=False),
              patch.object(launcher, 'installed_directory') as setup,
              patch.object(sys, 'stderr', new_callable=io.StringIO) as errors,
              self.assertRaises(SystemExit)):
            launcher.main()
        self.assertIn('Pillow==13.0.0', errors.getvalue())
        setup.assert_not_called()

    def test_strata_checks_frozen_scope_before_allocating_a_run(self):
        target = launcher.REPO / 'target'
        target.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target) as directory:
            root = Path(directory)
            manifest = root / 'source-page/archive/replay.json'
            manifest.parent.mkdir(parents=True)
            fixture = root / 'fixture.json'
            args = ['qualify_private_rehearsal', '--fixture', str(fixture), '--strata',
                    '--corpus', str(fixture), '--case-id', 'test']
            for schema, history in ((5, False), (6, False), (6, True)):
                argv = args + (['--candidate-snapshot', str(fixture)] if schema == 6 else [])
                for change in (dict(partition='held_out'), dict(source_kind='saved_public'),
                               dict(url='https://example.org/'), dict(url='http://fixture.invalid/'),
                               dict(public_research=True), dict(rehearse=1), {}):
                    url = change.get('url', 'https://fixture.invalid/')
                    manifest.write_bytes(json.dumps(dict(entry_url=url)).encode())
                    digest = launcher.digest(manifest)
                    case = dict(input_manifest_sha256=digest, partition=change.get('partition', 'development'),
                                source_kind=change.get('source_kind', 'fictional'))
                    source = dict(directory=directory, rehearse=change.get('rehearse', True),
                                  public_research=change.get('public_research', False))
                    data = dict(source=source, config=dict(seconds=1800), manifest_sha256=digest)
                    if history:
                        data['checked_history'] = {}
                    fixture.write_bytes(json.dumps(data).encode())
                    with (self.subTest(schema=schema, history=history, change=change),
                          patch.object(sys, 'argv', argv), patch.object(sys, 'stderr', io.StringIO()) as errors,
                          patch.object(launcher, 'installed_directory', return_value=directory),
                          patch.object(launcher, 'grouped_pixels_available', return_value=True),
                          patch.object(launcher, 'physical_reserve_bytes', return_value=8 * launcher.GIB),
                          patch.object(launcher, 'available_physical_bytes', return_value=36 * launcher.GIB),
                          patch.object(launcher, 'bind_case', return_value=dict(schema=schema, case=case)),
                          patch.object(launcher.tempfile, 'mkdtemp', side_effect=RuntimeError('allocate')) as allocate):
                        if change:
                            with self.assertRaises(SystemExit):
                                launcher.main()
                            self.assertIn('fictional development case', errors.getvalue())
                            allocate.assert_not_called()
                        else:
                            with self.assertRaisesRegex(RuntimeError, 'allocate'):
                                launcher.main()
                            allocate.assert_called_once()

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
            binding = dict(schema=5, case=dict(input_manifest_sha256=digest, partition='development',
                                               source_kind='fictional'))
            assets = launcher.strata_assets()
            base_grade = dict(development_only=True, model_engine='Strata', model_digest=assets['weights_sha256'],
                              projector_digest=assets['vision_sha256'], context_length=262_144,
                              runtime_profile_digest='a' * 64, reasoning_effort='xhigh', verified_completions=4)
            paths = {'SJS_STRATA_INSTALL': directory}

            def run(command, environment, log, seconds, **budget):
                self.assertEqual(environment['SJS_STRATA_REHEARSAL'], '1')
                self.assertNotIn('WAYPOINT_STRATA_FORM_BUDGET_GIB', environment)
                self.assertEqual(int(environment['WAYPOINT_REHEARSAL_JOB_BYTES']), budget['memory_limit_bytes'])
                self.assertEqual(environment.get('SJS_STRATA_ENTRY_ORDER'), '1' if ordering else None)
                self.assertEqual(environment.get('SJS_STRATA_DETAIL_ZOOM'), '1' if zoom else None)
                self.assertNotIn('SJS_STRATA_GROUPED_READBACK', environment)
                self.assertEqual(budget['memory_limit_bytes'], 23 * launcher.GIB)
                self.assertEqual(Path(environment['APPDATA']), log.parent / 'scratch/appdata')
                self.assertEqual(budget['host_reserve_bytes'], 8 * launcher.GIB)
                payload = json.loads(Path(environment['WAYPOINT_AUTO_MODEL_FIXTURE']).read_bytes())
                self.assertTrue(payload['collect_only'])
                self.assertNotIn('journey', payload)
                log.write_text('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out\n')
                (log.parent / 'automatic-rehearsal.private.json').write_text(json.dumps(dict(
                    manifest_sha256=digest, rehearsal=rehearsal, model_admission=dict(engine='Strata', mode='private',
                    connection='shared', listener_closed=False, admission_limit=3,
                    session_closed=True, ram_budget_gib=22, ram_reserve_bytes=8 * launcher.GIB, model=launcher.STRATA_PROFILE['model']))))
                return {'exit_code': 0}

            argv = ['qualify_private_rehearsal', '--fixture', str(fixture), '--strata',
                    '--corpus', str(fixture), '--case-id', 'test']
            paths['SJS_STRATA_ENTRY_ORDER'] = '1'
            paths['SJS_STRATA_DETAIL_ZOOM'] = '1'
            paths['SJS_STRATA_GROUPED_READBACK'] = '1'
            paths['WAYPOINT_STRATA_FORM_BUDGET_GIB'] = '10'
            trials = [
                (True, False, 0, False, 0), (False, False, 0, False, 0), (True, True, 1, False, 0),
                (True, True, 0, False, 0), (True, False, 1, False, 0), (True, False, 0, True, 1),
                (True, False, 0, True, 0), (True, False, 0, False, 1)]
            cases = [(trial, {}, {}, False) for trial in trials]
            disabled = dict(grouped_readback_enabled=False)
            cases.extend([
                (trials[0], disabled, {}, False),
                (trials[0], dict(grouped_readback_enabled=True), {}, True),
                (trials[0], dict(grouped_readback_enabled=0), {}, True),
                (trials[0], disabled, dict(matched_text_readbacks=1), True),
                (trials[0], disabled, dict(matched_text_readbacks=0), True),
            ])
            for index, (trial, rehearsal, extra, reject_grouped) in enumerate(cases):
                passed, ordering, observed, zoom, scaled = trial
                grade = dict(base_grade, model_ordered_views=observed, enlarged_text_details=scaled, **extra)
                receipt = root / str(index)
                receipt.mkdir()
                with (self.subTest(trial=trial, rehearsal=rehearsal, extra=extra),
                      patch.object(os, 'environ', {**os.environ, **paths}),
                      patch.object(sys, 'argv', argv + (['--model-entry-order'] if ordering else [])
                                   + (['--strata-detail-zoom'] if zoom else [])),
                      patch.object(launcher, 'physical_reserve_bytes', return_value=8 * launcher.GIB),
                      patch.object(launcher, 'available_physical_bytes', return_value=36 * launcher.GIB),
                      patch.object(launcher, 'RamSamples') as sampler,
                      patch.object(launcher, 'source_snapshot', return_value={}),
                      patch.object(launcher, 'bind_case', return_value=binding),
                      patch.object(launcher, 'grouped_pixels_available', return_value=True),
                      patch.object(launcher, 'evaluate_saved_preview', return_value=grade) as evaluate,
                      patch.object(launcher, 'case_passed', return_value=passed),
                      patch.object(launcher.tempfile, 'mkdtemp', return_value=str(receipt)),
                      patch.object(launcher.shutil, 'which', return_value='pwsh'),
                      patch.object(launcher, 'run', side_effect=run)):
                    sampler.return_value.finish.return_value = {}
                    if reject_grouped:
                        with self.assertRaisesRegex(RuntimeError, 'Grouped readback requires a compiled receipt'):
                            launcher.main()
                    elif ordering != bool(observed):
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
                    self.assertTrue(evaluate.call_args.kwargs['compiled_strata'])
                    report = json.loads((receipt / 'result.private.json').read_bytes())
                    self.assertTrue(report['development_only'])
                    self.assertIs(report['model_entry_order_requested'], ordering)
                    self.assertIs(report['detail_zoom_requested'], zoom)
                    self.assertNotIn('grouped_readback_requested', report)
                    self.assertEqual(report['evaluation'], grade)
                    if reject_grouped:
                        self.assertFalse(report['complete'])
                        self.assertNotIn('verified_model', report)

    def test_budget_distinguishes_the_client_from_the_model(self):
        gib = launcher.GIB
        for client in (1, 4):
            with self.assertRaises(RuntimeError):
                launcher.qualification_budget((client + 8)*gib - 1, 8*gib, client_gib=client)
            for room in (client*gib, 11*gib-1, 23*gib-1, 23*gib, 30*gib):
                budget = launcher.qualification_budget(room + 8*gib, 8*gib, client_gib=client)
                self.assertEqual(budget, min(client + 22, room // gib)*gib)

    def test_only_a_verified_shared_runtime_can_sit_outside_the_rehearsal_job(self):
        gib = launcher.GIB
        shared = dict(ram_budget_gib=22, ram_reserve_bytes=8*gib, connection='shared',
                      listener_closed=False, admission_limit=3)
        owned = dict(shared, connection='owned', listener_closed=True)
        with patch.object(launcher, 'physical_reserve_bytes', return_value=8*gib):
            self.assertEqual(launcher.verify_worker_memory(shared, 7*gib), 22)
            with self.assertRaises(RuntimeError):
                launcher.verify_worker_memory(owned, 23*gib)
            for bad in (owned, dict(shared, listener_closed=True), dict(shared, listener_closed=0),
                        dict(shared, admission_limit=4), dict(shared, connection=None),
                        dict(shared, ram_budget_gib=16), dict(shared, ram_reserve_bytes=8*gib - 1)):
                with self.subTest(bad=bad), self.assertRaises(RuntimeError):
                    launcher.verify_worker_memory(bad, 23*gib - 1)

    def test_no_model_credit_for_unused_sessions(self):
        stop = dict(development_only=True, binding=dict(schema=6), model_unused=True,
                    workflow_completion='verified_declared_manual_review',
                    model_engine=None, verified_completions=0)
        launcher.verify_unused_stop(stop)
        for change in (dict(development_only=False), dict(model_unused=False), dict(model_engine='Strata'),
                       dict(verified_completions=1), dict(verified_completions=False),
                       dict(workflow_completion='verified_declared_final_review'), dict(workflow_completion='failed')):
            with self.subTest(change=change), self.assertRaises(RuntimeError):
                launcher.verify_unused_stop(dict(stop, **change))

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
                        'tools/verify_grouped_pixels.py',
                        'apps/web_app/scripts/build-windows.ps1',
                        'crates/waypoint_inference/src/generation_profile.rs',
                        'crates/waypoint_browser/src/recorded_summary_attachments.js',
                        'third_party/libsqlite3-sys/Cargo.toml',
                    ):
                        self.assertEqual(report['sources'][str(Path(path))], launcher.digest(launcher.REPO / path))
