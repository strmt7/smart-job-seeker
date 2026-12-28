"""Compare separate fictional freezes without revealing case-level held-out inputs."""

from argparse import Namespace
from contextlib import redirect_stderr, redirect_stdout
from dataclasses import replace
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
    import compare_form_intakes as comparison
    import evaluate_muse_panel as evaluation
    import qualify_preparation_ui as prep
    import summarize_form_panel as grader
    from form_corpus import sha, strata_assets, strata_rehearsal_digest
    from freeze_form_development_panel import control, digest_bytes, final_row, json_bytes, stage_case, stage_replay


class CompareIntakesTests(unittest.TestCase):
    def setUp(self):
        target = TOOLS.parent / 'target'
        target.mkdir(exist_ok=True)
        directory = tempfile.TemporaryDirectory(dir=target, prefix='compare-form-intakes-')
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.current = self.root / 'development'
        self.archives = self.root / 'archives'
        self.new = self.case(self.current, 'new-layout', 'development')
        self.old = self.case(self.archives, 'old-layout', 'development')
        self.held = self.case(self.archives, 'private-case', 'held_out')
        self.panel = self.freeze(self.current / 'current.json', [self.new])
        self.intake = self.freeze(self.root / 'original.json', [self.held, self.old], self.archives)

    @staticmethod
    def case(root, name, partition, *, source=None, body=None, next_body=None):
        source = source or name
        url = f'https://{source}.fixture.invalid/entry'
        pages = {'index.html': url}
        bodies = {'index.html': body or f'<title>{source}</title>'.encode()}
        if next_body is not None:
            pages['step.html'] = url + '?step=2'
            bodies['step.html'] = next_body
        manifest, _, _ = stage_replay(root / name / 'source-page', source, pages, bodies)
        terminal = dict(kind='manual_review', reason='no_editable_fields',
                        document_url_sha256=digest_bytes(url.encode()), barriers=[])
        provenance = dict(case_revision=1, locale='en', template_ancestors=[name + '-parent'],
                          source_permission='fictional', fixture_kind='authored', route_class='saved',
                          frozen_on='2026-12-26')
        return dict(id=name, family=name + '-family', partition=partition, source_kind='fictional',
                    used_for_tuning=False, input_manifest_sha256=manifest, profile_sha256='1' * 64,
                    candidate_snapshot_sha256='2' * 64, coverage_scope='declared_form', expected_fields=[],
                    workflow=dict(sections=[[]], terminal=terminal), provenance=provenance)

    @staticmethod
    def freeze(path, cases, archives=None):
        path.write_bytes(json_bytes(dict(schema=6, revision=1, corpus_id='example', cases=cases)))
        return comparison.Intake(path, sha(path), archives)

    def test_valid_mixed_intake_allowing_repeated_development_inputs(self):
        repeated = self.case(self.current, 'old-layout', 'development')
        panel = self.freeze(self.panel.corpus, [self.new, repeated])
        result = comparison.compare_intakes(panel, self.intake)
        self.assertTrue(result['disjoint'])
        self.assertEqual(result['overlapping_held_out_cases'], 0)
        self.assertEqual(result['development']['development'], 2)
        self.assertEqual(result['intake'], dict(corpus_sha256=self.intake.sha256, revision=1, development=1, held_out=1))
        self.assertNotIn(self.held['id'], json.dumps(result))

    def test_supplemental_panels_detect_exposures_outside_current_and_original_inputs(self):
        separate = self.root / 'supplement'
        earlier = self.case(separate, 'earlier', 'development', body=b'<title>private-case</title>')
        first = self.freeze(separate / 'first.json', [earlier])
        different = self.case(separate, 'different', 'development')
        different['family'] = self.held['provenance']['template_ancestors'][0]
        second = self.freeze(separate / 'second.json', [different])
        self.assertTrue(comparison.compare_intakes(self.panel, self.intake)['disjoint'])
        report = comparison.compare_intakes(self.panel, self.intake, additional_development=(first, second))
        self.assertEqual(report, comparison.compare_intakes(
            self.panel, self.intake, additional_development=(second, first)))
        self.assertFalse(report['disjoint'])
        self.assertEqual(report['overlapping_held_out_cases'], 1)
        self.assertEqual(report['held_out_cases_by_overlap']['family_or_template'], 1)
        self.assertEqual(report['held_out_cases_by_overlap']['opening_body'], 1)
        self.assertEqual([item['corpus_sha256'] for item in report['additional_development']],
                         sorted((first.sha256, second.sha256)))
        for value in (self.held['id'], 'earlier', str(self.root), earlier['input_manifest_sha256']):
            self.assertNotIn(value, json.dumps(report))

    def test_rejects_duplicate_wrong_partition_and_invalid_supplements(self):
        for extra in ((self.panel,), (self.intake,), (replace(self.panel, sha256='f' * 64),)):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                comparison.compare_intakes(self.panel, self.intake, additional_development=extra)

    def staged_intake(self, count=1):
        """Create disposable input-validation examples. These never qualify a real model."""
        folder = self.root / 'mini'
        cases = []
        for index in range(count):
            name = f'fictional-{index}'
            field = control('given', 'Name', 'text', 'Applicant', 'input', expected={'value': 'Alex'})
            terminal = dict(kind='final_review', reason='no_editable_fields', rows=[final_row(field, 'Alex')])
            bodies = {'index.html': f'<title>{name}</title><input>'.encode(),
                      'review.html': f'<title>{name}</title>Alex'.encode()}
            if index >= 60:
                field = control('other', 'Other', 'text', 'Applicant', 'input')
                terminal = dict(kind='manual_review', reason='required_fields_unverified', barriers=[])
                del bodies['review.html']
            case = stage_case(folder, name, f'family-{index % 10}', 'en' if index % 2 else 'el',
                              {'first_name': 'Alex'}, [field], terminal, bodies=bodies)
            cases.append(dict(case, partition='held_out'))
        return self.freeze(folder / 'corpus.json', cases)

    def test_full_input_preflight_uses_production_composition_without_launching_an_app(self):
        spec = self.staged_intake(84)
        with patch.object(evaluation, 'recorded_panels', return_value={self.panel.sha256}):
            study, report = evaluation.preflight(spec, [self.panel])
        proof = report['held_out_preflight']
        self.assertEqual(study.corpus_sha256, spec.sha256)
        self.assertEqual(study.bindings_sha256, proof['bindings_sha256'])
        self.assertTrue(proof['meets_declared_minima'])
        self.assertEqual(proof['planned'], dict(eligible=60, manual=24, families=10, locales=2))
        self.assertEqual(proof['verified_cases'], 84)
        self.assertRegex(proof['bindings_sha256'], r'^[0-9a-f]{64}$')
        for value in ('fictional-0', 'family-1', 'Alex', str(self.root)):
            self.assertNotIn(value, json.dumps(report))
        segment = self.root / 'empty-run'
        segment.mkdir()
        manifest = dict(partition='held_out', corpus_sha256=spec.sha256, study=study.stamp(),
                        after_case=None, previous_receipt_sha256=None, max_cases=1,
                        cases=['fictional-0'], segment_id='5' * 64)
        (segment / prep.PANEL_RUN_NAME).write_bytes(json_bytes(manifest))
        output = self.root / 'report.json'
        evaluation.regrade(spec, study, report, [segment], output)
        summary = json.loads(output.read_bytes())
        self.assertEqual(summary['counts']['missing_receipts'], 84)
        self.assertFalse(summary['form_outcome_gate']['meets_measured_thresholds'])
        self.assertEqual(summary['form_outcome_gate']['required_final_reviews'], 54)
        self.assertEqual(summary['preflight'], report)
        for obj, change in ((report, dict(disjoint=None)), (report, dict(disjoint=False)),
                            (report['intake'], dict(development=1)), (proof, dict(verified_cases=83)),
                            (proof, dict(meets_declared_minima=False))):
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                evaluation.MuseStudy.from_preflight(report)

    def test_independent_launcher_refuses_missing_history_and_development_options(self):
        required = evaluation.recorded_panels()
        self.assertGreaterEqual(len(required), 10)
        for missing in required:
            panels = [replace(self.panel, sha256=digest) for digest in required - {missing}]
            with (self.subTest(missing=missing), patch.object(evaluation, 'compare_intakes') as compare,
                  self.assertRaisesRegex(ValueError, 'inventory')):
                evaluation.preflight(self.intake, panels)
            compare.assert_not_called()
        flags = ['evaluate', '--corpus', str(self.intake.corpus), '--sha256', self.intake.sha256,
                 '--development', str(self.panel.corpus), self.panel.sha256, 'run',
                 '--package', 'pkg', '--node', 'node', '--playwright', 'pw']
        for flag in ('--model-entry-order', '--strata-grouped-readback', '--strata-detail-zoom',
                     '--after-case', '--strata-seed', '--partition', '--model-directory', '--fixture'):
            with (self.subTest(flag=flag), patch.object(sys, 'argv', [*flags, flag, 'private']),
                  patch.object(evaluation, 'preflight') as check, redirect_stderr(StringIO()) as stderr,
                  self.assertRaises(SystemExit) as failure):
                evaluation.main()
            check.assert_not_called()
            self.assertEqual(failure.exception.code, 2)
            self.assertNotIn('private', stderr.getvalue())

    def test_incomplete_held_out_preflight_stops_before_runtime_selection(self):
        spec = self.staged_intake()
        with (patch.object(evaluation, 'recorded_panels', return_value={self.panel.sha256}),
              patch.object(evaluation, 'installed_directory') as setup, patch.object(evaluation, 'run_panel') as launch,
              patch.object(sys, 'argv', ['evaluate', '--corpus', str(spec.corpus), '--sha256', spec.sha256,
                                         '--development', str(self.panel.corpus), self.panel.sha256, 'run',
                                         '--package', 'pkg', '--node', 'node', '--playwright', 'pw']),
              redirect_stderr(StringIO()) as stderr, self.assertRaises(SystemExit) as failure):
            evaluation.main()
        self.assertEqual(failure.exception.code, 2)
        self.assertNotIn(str(self.root), stderr.getvalue())
        setup.assert_not_called()
        launch.assert_not_called()

    def study_inputs(self):
        """Exercise the controller with two disposable cases. No execution or release qualification."""
        spec = self.staged_intake(2)
        study = evaluation.MuseStudy(spec.sha256, '1' * 64, '2' * 64, strata_rehearsal_digest(strata_assets()))
        args = Namespace(corpus=spec.corpus, run_panel=spec.corpus.parent, partition='held_out', strata=True,
                         after_case=None, max_cases=1)
        (self.root / prep.PACKAGE_MANIFEST).write_bytes(b'{}')
        (self.root / 'package.json').write_bytes(b'{}')
        self.enterContext(patch.object(prep, 'source_snapshot', return_value={}))
        self.enterContext(redirect_stdout(StringIO()))
        # Place even failed segment allocations inside the test's owned temporary directory.
        original = tempfile.mkdtemp

        def segment(*, prefix, dir):
            return original(prefix=prefix, dir=self.root if prefix == 'preparation-panel-' else dir)

        self.enterContext(patch.object(tempfile, 'mkdtemp', side_effect=segment))
        return spec, args, study

    def test_independent_collection_regrades_refusal_and_rejects_relabelled_receipts(self):
        spec, args, study = self.study_inputs()
        package_sha = sha(self.root / prep.PACKAGE_MANIFEST)
        with (patch.object(prep, 'prepare_runtime', return_value=(self.root / 'browser', package_sha)),
              patch.object(prep, 'installed_directory', return_value=str(self.root)),
              patch.object(prep, 'inventory', return_value={}),
              patch.object(prep, 'physical_reserve_bytes', return_value=2**30),
              patch.object(prep, 'run', side_effect=prep.AdmissionRefused(1, 2)) as worker,
              self.assertRaises(prep.AdmissionRefused)):
            prep.run_panel(args, self.root, self.root, self.root, None, study=study)
        worker.assert_called_once()
        directory, = self.root.glob('preparation-panel-*')
        path, = directory.glob('case-*/' + prep.RECEIPT_NAME)
        receipt = json.loads(path.read_bytes())
        self.assertEqual(receipt['study'], study.stamp())
        self.assertEqual(receipt['segment_sha256'], sha(directory / prep.PANEL_RUN_NAME))
        self.assertEqual(receipt['receipt_version'], prep.STUDY_RECEIPT_VERSION)

        def score():
            return grader.summarize(spec.corpus, [], 'held_out', self.root, compiled=True,
                                    receipt_directories=[directory], study=study)

        report = score()
        self.assertEqual(report['counts']['scored'], 0)
        self.assertEqual(report['counts']['planned'], 2)
        self.assertEqual(report['cases'][0]['admission_refusal']['stage'], 'seed')
        evaluation.verify_study_sources(report)
        for key in ('source_sha256', 'qualifier_sha256'):
            with patch.dict(report['compiled_identity'], {key: '0' * 64}), self.assertRaises(ValueError):
                evaluation.verify_study_sources(report)
        with patch.dict(report), self.assertRaises(ValueError):
            del report['compiled_identity']
            evaluation.verify_study_sources(report)
        with self.assertRaises(ValueError):
            grader.summarize(spec.corpus, [path], 'held_out', self.root, compiled=True)
        with self.assertRaises(ValueError):
            grader.summarize(spec.corpus, [path], 'held_out', self.root, compiled=True, study=study)
        for change in (dict(study={}), dict(segment_sha256='0' * 64), dict(receipt_version=8),
                       dict(model_entry_order_requested=True), dict(grouped_readback_requested=True),
                       dict(detail_zoom_requested=True)):
            path.write_bytes(json_bytes(dict(receipt, **change)))
            with self.subTest(change=change), self.assertRaises(ValueError):
                score()

    def test_independent_resume_and_grading_require_original_order_and_same_run(self):
        spec, args, study = self.study_inputs()
        segments, paths = [], []

        def simulate_interrupted_ui(folder, *_, execution, expected_binding, **kwargs):
            receipt = dict(study=study.stamp(), segment_sha256=execution.segment_sha256,
                           receipt_version=prep.STUDY_RECEIPT_VERSION, original_case=expected_binding,
                           scenario='history', complete=False, model_entry_order_requested=False,
                           detail_zoom_requested=False, grouped_readback_requested=False,
                           app_sha256='1' * 64, browser_sha256='2' * 64,
                           source_sha256=prep.preparation_source_digest(execution.source_state[0]),
                           package_manifest_sha256=execution.package_manifest_sha256, sources=execution.source_state[1],
                           steps=[dict(name='seed', exit_code=0), dict(name='build', exit_code=0),
                                  dict(name='ui', interruption=dict(reason='operator_interrupt', owned_tree_drained=True))])
            prep.publish_case_receipt(folder, receipt)
            segments.append(folder.parent)
            paths.append(folder / prep.RECEIPT_NAME)
            return False

        def collect(identity=study):
            with patch.object(prep, 'run_case', side_effect=simulate_interrupted_ui):
                self.assertFalse(prep.run_panel(args, self.root, self.root, self.root, None, study=identity))

        def score(*folders):
            return grader.summarize(spec.corpus, [], 'held_out', self.root, compiled=True,
                                    receipt_directories=folders, study=study)

        for change in (dict(after_case='fictional-0'), dict(model_entry_order=True), dict(strata_detail_zoom=True),
                       dict(strata_grouped_readback=True), dict(partition='development')):
            with self.subTest(change=change), patch.dict(vars(args), change), self.assertRaises(ValueError):
                collect()
        collect()
        collect()
        args.after_receipt = paths[0]
        for key in ('profile_sha256', 'bindings_sha256', 'preflight_sha256', 'corpus_sha256'):
            with self.subTest(key=key), self.assertRaises(ValueError):
                collect(replace(study, **{key: '0' * 64}))
        collect()
        self.assertEqual(len(segments), 3)
        first, unrelated, second = segments
        summary = score(first, second)
        self.assertEqual(summary['counts']['scored'], 0)
        self.assertEqual(summary['study'], study.stamp())
        self.assertEqual(summary['segments'], [sha(path / prep.PANEL_RUN_NAME) for path in (first, second)])
        for invalid in ((second,), (second, first), (first, first), (unrelated, second)):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                score(*invalid)
        paths[0].write_bytes(paths[0].read_bytes() + b' ')
        with self.assertRaises(ValueError):
            score(first, second)

    def test_preflight_separates_missing_coverage_from_a_changed_candidate(self):
        spec = self.staged_intake()
        report = comparison.compare_intakes(self.panel, spec, preflight_held_out=True)
        self.assertTrue(report['disjoint'])
        self.assertFalse(report['held_out_preflight']['meets_declared_minima'])
        (spec.corpus.parent / 'fictional-0/candidate.private.json').write_bytes(b'{}')
        with self.assertRaises(ValueError):
            comparison.compare_intakes(self.panel, spec, preflight_held_out=True)

    def test_preflight_rejects_relabelled_copy_of_the_same_candidate_and_archive(self):
        repeat = dict(self.held, id='relabelled')
        # A second valid archive with the same model inputs must not pad the denominator.
        self.case(self.archives, repeat['id'], 'held_out', source=self.held['id'])
        spec = self.freeze(self.intake.corpus, [self.held, repeat], self.archives)
        with self.assertRaisesRegex(ValueError, 'Repeated held-out'):
            comparison.compare_intakes(self.panel, spec, preflight_held_out=True)

    def test_cli_preflight_keeps_private_values_out_of_coverage_overlap_and_failure_results(self):
        spec = self.staged_intake()
        sibling = self.root / 'sibling'
        other = self.case(sibling, 'private-layout', 'development')

        def run():
            additional = self.freeze(sibling / 'extra.json', [other])
            argv = ['compare_form_intakes.py', '--development-corpus', str(self.panel.corpus),
                    '--development-sha256', self.panel.sha256, '--intake-corpus', str(spec.corpus),
                    '--intake-sha256', spec.sha256, '--additional-development',
                    str(additional.corpus), additional.sha256, '--preflight-held-out']
            out, err = StringIO(), StringIO()
            with patch.object(sys, 'argv', argv), redirect_stdout(out), redirect_stderr(err):
                with self.assertRaises(SystemExit) as stopped:
                    comparison.main()
            for value in (str(self.root), 'private-layout', 'fictional-0', 'family-0', 'Alex'):
                self.assertNotIn(value, out.getvalue() + err.getvalue())
            return stopped.exception.code, json.loads(out.getvalue()) if out.getvalue() else None

        code, result = run()
        self.assertEqual(code, 2)
        self.assertFalse(result['held_out_preflight']['meets_declared_minima'])
        (spec.corpus.parent / 'fictional-0/candidate.private.json').unlink()
        self.assertEqual(run(), (2, None))
        other['family'] = 'family-0'
        code, result = run()
        self.assertEqual(code, 1)
        self.assertNotIn('held_out_preflight', result)

    def test_shared_family_template_and_cross_named_ancestor_each_block(self):
        for change in (dict(family=self.new['family']), dict(provenance=self.new['provenance']),
                       dict(family=self.new['provenance']['template_ancestors'][0])):
            with self.subTest(change=change):
                intake = self.freeze(self.intake.corpus, [dict(self.held, **change)], self.archives)
                result = comparison.compare_intakes(self.panel, intake)
                self.assertFalse(result['disjoint'])
                self.assertEqual(result['held_out_cases_by_overlap']['family_or_template'], 1)

    def test_manifest_and_case_id_overlap_count_each_held_out_case_once(self):
        renamed = self.case(self.archives, 'renamed', 'held_out', source=self.new['id'])
        same_id = self.case(self.archives, self.new['id'], 'held_out', source='different')
        same_id['family'] = 'unrelated'
        same_id['provenance']['template_ancestors'] = ['unrelated-parent']
        intake = self.freeze(self.intake.corpus, [renamed, same_id], self.archives)
        result = comparison.compare_intakes(self.panel, intake)
        self.assertEqual(result['overlapping_held_out_cases'], 2)
        self.assertEqual(result['held_out_cases_by_overlap'],
                         dict(case_id=1, family_or_template=0, manifest=1, opening_body=1,
                              additional_document_body=0))

    def add_variant(self, case, index):
        page = self.archives / case['id'] / 'source-page'
        manifest = page / 'archive/replay.json'
        inventory = page / 'inventory.json'
        data, listing = json.loads(manifest.read_bytes()), json.loads(inventory.read_bytes())
        data['schema'] = 2
        first = data['resources'][index]
        first['headers'].append(dict(name='Vary', value='Origin, Accept'))
        first.update(request_origin_absent=True, request_accept='text/html')
        alternate = manifest.with_name('alternate.html')
        alternate.write_bytes((self.current / self.new['id'] / 'source-page/archive/index.html').read_bytes())
        data['resources'].append(dict(first, request_accept='application/xhtml+xml',
                                      body_file=alternate.name, body_sha256=sha(alternate)))
        manifest.write_bytes(json_bytes(data))
        listing['files'].update({alternate.name: sha(alternate), manifest.name: sha(manifest)})
        inventory.write_bytes(json_bytes(listing))
        case['input_manifest_sha256'] = sha(manifest)

    def test_exact_body_match_in_alternate_opening_with_an_unrelated_origin(self):
        self.add_variant(self.held, 0)
        intake = self.freeze(self.intake.corpus, [self.held], self.archives)
        result = comparison.compare_intakes(self.panel, intake)
        self.assertFalse(result['disjoint'])
        self.assertEqual(result['held_out_cases_by_overlap'],
                         dict(case_id=0, family_or_template=0, manifest=0, opening_body=1,
                              additional_document_body=0))

    def test_later_step_uses_all_variants_and_rejects_changed_response_bytes(self):
        held = self.case(self.archives, 'later', 'held_out', next_body=b'<title>Different</title>')
        held['workflow']['terminal']['document_url_sha256'] = digest_bytes(
            b'https://later.fixture.invalid/entry?step=2')
        self.add_variant(held, 1)
        intake = self.freeze(self.intake.corpus, [held], self.archives)
        report = comparison.compare_intakes(self.panel, intake)
        self.assertFalse(report['disjoint'])
        self.assertEqual(report['held_out_cases_by_overlap']['additional_document_body'], 1)
        (self.archives / 'later/source-page/archive/alternate.html').write_bytes(b'changed')
        with self.assertRaises((ValueError, RuntimeError)):
            comparison.compare_intakes(self.panel, intake)

    def test_control_in_nested_frame_matches_direct_form_even_with_a_fragment(self):
        held = self.case(self.archives, 'frame', 'held_out', next_body=b'<title>new-layout</title>')
        origin = 'https://frame.fixture.invalid'
        field = control('code', 'Registration', 'text', 'Applicant', 'input')
        field['control']['origin'] = origin
        field['control']['logical'].update(document_url=origin + '/entry', scopes=[
            dict(kind='shadow', owner_selector='main'),
            dict(kind='frame', owner_selector='iframe', document_url=origin + '/entry?step=2#code')])
        held['expected_fields'] = [field]
        held['workflow']['sections'] = [['code']]
        held['workflow']['terminal']['document_url_sha256'] = digest_bytes(
            (origin + '/entry?step=2#code').encode())
        intake = self.freeze(self.intake.corpus, [held], self.archives)
        report = comparison.compare_intakes(self.panel, intake)
        self.assertFalse(report['disjoint'])
        self.assertEqual(report['held_out_cases_by_overlap']['opening_body'], 0)
        self.assertEqual(report['held_out_cases_by_overlap']['additional_document_body'], 1)
        self.assertEqual(report['unresolved_declared_documents'], {'development': 0, 'held_out': 0})

    def test_terminal_reuse_across_origins_and_both_opening_directions(self):
        shared = b'<title>private-case</title>'
        old = self.case(self.archives, 'retired', 'development', next_body=shared)
        secondary = self.case(self.archives, 'other', 'held_out', next_body=shared)
        direct = self.case(self.archives, 'direct', 'held_out', next_body=b'<title>new-layout</title>')
        for case in (old, secondary, direct):
            url = f"https://{case['id']}.fixture.invalid/entry?step=2"
            case['workflow']['terminal']['document_url_sha256'] = digest_bytes(url.encode())
        intake = self.freeze(self.intake.corpus, [self.held, secondary, direct, old], self.archives)
        report = comparison.compare_intakes(self.panel, intake)
        self.assertFalse(report['disjoint'])
        self.assertEqual(report['overlapping_held_out_cases'], 3)
        self.assertEqual(report['held_out_cases_by_overlap']['additional_document_body'], 3)
        self.assertNotIn('private-case', json.dumps(report))

    def test_unrelated_html_is_not_a_declared_step_and_missing_route_is_unresolved(self):
        held = self.case(self.archives, 'notice', 'held_out', next_body=b'<title>new-layout</title>')
        intake = self.freeze(self.intake.corpus, [held], self.archives)
        self.assertTrue(comparison.compare_intakes(self.panel, intake)['disjoint'])
        held['workflow']['terminal']['document_url_sha256'] = digest_bytes(
            b'https://notice.fixture.invalid/entry?step=3')
        intake = self.freeze(self.intake.corpus, [held], self.archives)
        report = comparison.compare_intakes(self.panel, intake)
        self.assertIsNone(report['disjoint'])
        self.assertEqual(report['unresolved_declared_documents']['held_out'], 1)
        self.assertNotIn('step=', json.dumps(report))

    def test_resource_at_declared_url_cannot_supply_a_missing_html_document(self):
        held = self.case(self.archives, 'payload', 'held_out', next_body=b'<title>new-layout</title>')
        held['workflow']['terminal']['document_url_sha256'] = digest_bytes(
            b'https://payload.fixture.invalid/entry?step=2')
        page = self.archives / 'payload/source-page'
        manifest, inventory = page / 'archive/replay.json', page / 'inventory.json'
        data, listing = json.loads(manifest.read_bytes()), json.loads(inventory.read_bytes())
        data['resources'][1]['headers'][0]['value'] = 'text/plain'
        manifest.write_bytes(json_bytes(data))
        held['input_manifest_sha256'] = listing['files'][manifest.name] = sha(manifest)
        inventory.write_bytes(json_bytes(listing))
        intake = self.freeze(self.intake.corpus, [held], self.archives)
        report = comparison.compare_intakes(self.panel, intake)
        self.assertIsNone(report['disjoint'])
        self.assertEqual(report['overlapping_held_out_cases'], 0)
        self.assertEqual(report['unresolved_declared_documents']['held_out'], 1)

    def test_historical_development_opening_still_matters_after_it_leaves_the_new_panel(self):
        previous = self.case(self.archives, 'retired-layout', 'development', body=b'<title>private-case</title>')
        intake = self.freeze(self.intake.corpus, [self.held, previous], self.archives)
        self.assertEqual(comparison.compare_intakes(self.panel, intake)['overlapping_held_out_cases'], 1)

    def test_missing_provenance_wrong_partitions_and_changed_freezes_cannot_pass(self):
        for current, frozen in ((self.intake, self.panel), (self.panel, self.panel),
                                (replace(self.panel, sha256='a' * 64), self.intake),
                                (self.panel, replace(self.intake, sha256='b' * 64)),
                                (replace(self.panel, corpus=TOOLS / 'compare_form_intakes.py'), self.intake),
                                (self.panel, replace(self.intake, archives=TOOLS))):
            with self.assertRaises(ValueError):
                comparison.compare_intakes(current, frozen)
        del self.held['provenance']
        incomplete = self.freeze(self.intake.corpus, [self.held], self.archives)
        with self.assertRaisesRegex(ValueError, 'provenance'):
            comparison.compare_intakes(self.panel, incomplete)

    def test_partial_archive_transfer_cannot_give_a_clean_result(self):
        for root, case in ((self.current, self.new), (self.archives, self.old), (self.archives, self.held)):
            path = root / case['id'] / 'source-page/inventory.json'
            original = path.read_bytes()
            path.unlink()
            with self.subTest(case=case['id']), self.assertRaises(OSError):
                comparison.compare_intakes(self.panel, self.intake)
            path.write_bytes(original)

    def test_cli_argument_errors_are_private_and_help_is_available(self):
        private = 'target/private-sentinel/case.json'
        argv = ['compare_form_intakes.py', '--development-corpus', private, '--development-sha256', '0' * 64,
                '--intake-corpus', private, '--intake-sha256', '1' * 64]
        for extra in (['--unknown', private], [f'--help={private}'], ['--intake-archives'], ['--help']):
            out, err = StringIO(), StringIO()
            with (self.subTest(extra=extra), patch.object(sys, 'argv', argv + extra),
                  redirect_stdout(out), redirect_stderr(err), patch.object(comparison, 'compare_intakes') as verify):
                with self.assertRaises(SystemExit) as stopped:
                    comparison.main()
                verify.assert_not_called()
                self.assertNotIn(private, out.getvalue() + err.getvalue())
                if extra == ['--help']:
                    self.assertEqual(stopped.exception.code, 0)
                    self.assertIn('--intake-corpus', out.getvalue())
                    self.assertEqual(err.getvalue(), '')
                else:
                    self.assertEqual(stopped.exception.code, 2)
                    self.assertEqual(out.getvalue(), '')
                    self.assertEqual(err.getvalue(), 'Invalid arguments. Use --help for the expected options.\n')

    def test_cli_fails_closed_without_case_or_path_disclosure(self):
        def run():
            argv = ['compare_form_intakes.py', '--development-corpus', str(self.panel.corpus),
                    '--development-sha256', self.panel.sha256, '--intake-corpus', str(self.intake.corpus),
                    '--intake-sha256', self.intake.sha256, '--intake-archives', str(self.archives)]
            out, err = StringIO(), StringIO()
            with patch.object(sys, 'argv', argv), redirect_stdout(out), redirect_stderr(err):
                try:
                    comparison.main()
                except SystemExit as error:
                    code = error.code
                else:
                    code = 0
            for value in (self.held['id'], str(self.root), self.held['input_manifest_sha256']):
                self.assertNotIn(value, out.getvalue() + err.getvalue())
            return code, out.getvalue()

        self.assertEqual(run()[0], 0)
        terminal = self.held['workflow']['terminal']
        original = terminal['document_url_sha256']
        terminal['document_url_sha256'] = '0' * 64
        self.intake = self.freeze(self.intake.corpus, [self.held, self.old], self.archives)
        code, result = run()
        self.assertEqual(code, 2)
        self.assertIsNone(json.loads(result)['disjoint'])
        terminal['document_url_sha256'] = original
        self.held['family'] = self.new['family']
        self.intake = self.freeze(self.intake.corpus, [self.held, self.old], self.archives)
        code, result = run()
        self.assertEqual(code, 1)
        self.assertFalse(json.loads(result)['disjoint'])
        (self.archives / self.held['id'] / 'source-page/archive/index.html').write_bytes(b'changed')
        self.assertEqual(run(), (2, ''))


if __name__ == '__main__':
    unittest.main()
