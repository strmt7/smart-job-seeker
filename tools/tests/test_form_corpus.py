"""Prevent corpus leakage, stale bindings and inflated form-coverage accounting."""
from contextlib import nullcontext, redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
import base64
import hashlib
import tempfile
import unittest
import json
import copy
import sys
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
    import form_corpus as corpus
    import summarize_form_panel as panel
    import qualify_preparation_ui as preparation
    from freeze_form_development_panel import stage_replay
    from qualify_preparation_ui import CATALOGUE, qualify_frozen_case
    from verify_grouped_pixels import grouped_pixels_available


def native_admission(digest='a' * 64):
    return {'engine': 'llama.cpp', 'model': 'fictional-model', 'version': 'test-runtime', 'commit': 'f' * 40,
            'weights_sha256': digest, 'projector_sha256': 'e' * 64, 'profile_sha256': 'f' * 64,
            'context_tokens': 65536, 'reasoning_effort': 'xhigh', 'verified_completions': 7,
            'mode': 'private', 'stopped': True, 'session_closed': True}


class PanelResourceTests(unittest.TestCase):
    def test_native_rate_uses_only_timed_output_and_excludes_retry_work(self):
        def session(tokens, ms):
            timing = dict(tokens=tokens, reasoning_tokens=1)
            if ms is not None:
                timing.update(elapsed_ms=ms, prefill_ms=40)
            return dict(verified_completions=1, decode_timing=timing)

        first = session(40, 1000)
        first.update(minimum_free_ram=300, peak_sampled_gpu_bytes=500,
                     recoveries=[dict(tokens=64, elapsed_ms=4000, prefill_ms=30)])
        second = dict(session(30, 3000), minimum_free_ram=200, peak_sampled_gpu_bytes=400)
        rows = [dict(strata=panel.strata_observations(item)) for item in (first, second, session(100, None))]
        rows.extend([dict(model_unused=True), {}, dict(stages={'ui': {'seconds': 10}})])
        summary = panel.resource_summary(rows)['strata']
        self.assertEqual((summary['cases'], summary['timed_cases']), (3, 2))
        self.assertEqual((summary['output_tokens'], summary['timed_output_tokens']), (170, 70))
        self.assertEqual(summary['decode_tokens_per_second'], 17.5)
        self.assertEqual(summary['prefill_ms'], 80)
        self.assertEqual(summary['discarded_tokens'], 64)
        self.assertEqual(summary['discarded_decode_ms'], 4000)
        self.assertEqual(summary['minimum_free_ram'], dict(cases=2, bytes=200))
        self.assertEqual(summary['peak_sampled_gpu_bytes'], dict(cases=2, bytes=500))
        self.assertEqual(summary['minimum_free_commit'], dict(cases=0, bytes=None))
        self.assertNotIn('strata', panel.resource_summary(rows[3:]))
        self.assertNotIn('decode_tokens_per_second', panel.resource_summary(rows[2:])['strata'])

    def test_stage_metrics_include_failures_without_inventing_missing_measurements(self):
        stages = panel.stage_observations([dict(name='seed'), dict(name='build', seconds=0),
            dict(name='ui', seconds=2.5, job_memory_observation_error='private message')])
        self.assertNotIn('private message', str(stages))
        rows = [dict(outcome='harness_failure', expected='manual_review', stages=stages),
                dict(outcome='not_qualified', expected='final_review', stages=panel.stage_observations([
                    dict(name='ui', seconds=3, peak_job_commit_bytes=120)])),
                dict(outcome='missing_receipt', expected='manual_review')]
        result = panel.counts(rows)
        self.assertEqual(result['scored'], 1)
        resources = result['resources']
        self.assertNotIn('seed', resources)
        self.assertEqual(resources['ui'], dict(timed_cases=2, seconds=5.5, memory_cases=1,
                                              max_job_commit_bytes=120, memory_errors=1))
        self.assertEqual(resources['build']['seconds'], 0)
        self.assertIsNone(resources['build']['max_job_commit_bytes'])

    def test_invalid_measurements_never_become_performance_evidence(self):
        for value in (True, -1, '12', float('nan'), float('inf'), 2**64):
            for key in ('peak_job_commit_bytes', 'seconds'):
                with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                    panel.stage_observations([{'name': 'ui', key: value}])
            timing = dict(tokens=8, reasoning_tokens=4, elapsed_ms=1, prefill_ms=1)
            for change in (dict(minimum_free_ram=value), dict(decode_timing=dict(timing, elapsed_ms=value)),
                           dict(decode_timing=dict(timing, prefill_ms=value))):
                with self.subTest(change=change), self.assertRaises(ValueError):
                    panel.strata_observations(dict(dict(verified_completions=1, decode_timing=timing), **change))
        with self.assertRaises(ValueError):
            panel.stage_observations([dict(name='ui', peak_job_commit_bytes=9, job_memory_observation_error='error')])


class PanelOutputTests(unittest.TestCase):
    def setUp(self):
        private_repo = tempfile.TemporaryDirectory()
        self.addCleanup(private_repo.cleanup)
        self.repo = Path(private_repo.name).resolve()
        self.root = self.repo / 'target'
        self.root.mkdir()
        self.output = self.root / 'summary.json'
        self.report = {'counts': {'planned': 2, 'scored': 0}}

    def run_grader(self, *options, partition='held_out', reports=None):
        argv = ['summarize_form_panel.py', '--corpus', str(self.root / 'corpus.json'),
                '--partition', partition, '--compiled', '--output', str(self.output), *options]
        with (patch.object(panel, 'REPO', self.repo), patch.object(sys, 'argv', argv),
              patch.object(panel, 'summarize', return_value=self.report, side_effect=reports),
              redirect_stdout(StringIO()), redirect_stderr(StringIO())):
            panel.main()

    def grouped_arm(self, enabled):
        case = dict(case='address', family='form', expected='final_review', outcome='not_qualified',
                    receipt_version=8, matched_text_readbacks=int(enabled), model_unused=False,
                    recorded_entries=1, text_readbacks=[
                        dict(entry=1, source_sha256='f' * 64, grouped=enabled, visually_matched=False)])
        missing = dict(case='other', family='form', expected='final_review', outcome='missing_receipt')
        report = panel.panel_result({'corpus_id': 'example'}, 'a' * 64, 'development',
                                    {'address': case, 'other': missing}, dict(model=corpus.MUSE_MODEL),
                                    dict(grouped_readback_enabled=enabled))
        return dict(report, execution='compiled_windows_preparation', package_manifest_sha256='b' * 64,
                    binary_identity=dict(app_sha256='c' * 64),
                    compiled_identity=dict(model_entry_order_requested=True, detail_zoom_requested=False,
                                           grouped_readback_requested=enabled))

    def test_grouped_comparison_retains_failed_reads_and_inconclusive_reports(self):
        options = ('--receipt', 'trial', '--baseline-receipt', 'baseline')
        for reads, strict in ((1, True), (0, True), (0, False)):
            trial = self.grouped_arm(True)
            trial['cases'][0]['matched_text_readbacks'] = reads
            with self.subTest(reads=reads, strict=strict):
                rejected = strict and not reads
                with (self.assertRaises(SystemExit) if rejected else nullcontext()) as error:
                    self.run_grader(*options, *(['--compare-grouped-readback'] if strict else []),
                                    partition='development', reports=[trial, self.grouped_arm(False)])
                if rejected:
                    self.assertEqual(error.exception.code, 1)
                report = json.loads(self.output.read_bytes())
                comparison = report['comparison']
                self.output.unlink()
                self.assertEqual(comparison['counts']['neither_verified'], 1)
                self.assertEqual(comparison['counts']['neither_scored'], 1)
                if strict:
                    self.assertNotIn('source_sha256', str(report))
                    self.assertNotIn('text_readbacks', report['cases'][0])
                    self.assertEqual(comparison['grouped_readback']['eligible'], bool(reads))
                    self.assertEqual(bool(comparison['grouped_readback']['issues']), not reads)
                else:
                    self.assertNotIn('grouped_readback', comparison)

    def test_grouped_comparison_rejects_unmatched_inputs_controls_and_starts(self):
        baseline, trial = self.grouped_arm(False), self.grouped_arm(True)
        for obj, change in (
                (trial['binary_identity'], dict(app_sha256='e' * 64)),
                (trial, dict(package_manifest_sha256=None)),
                (trial['runtime'], dict(grouped_readback_enabled=False)),
                (baseline['cases'][0], dict(receipt_version=7)),
                (baseline['cases'][0], dict(matched_text_readbacks=1)),
                (baseline['cases'][0], dict(text_readbacks=[])),
                (trial['cases'][0], dict(text_readbacks=[])),
                (trial['cases'][0], dict(matched_text_readbacks=2)),
                (baseline['cases'][0], dict(model_unused=True)),
                (trial['cases'][0], dict(outcome='missing_receipt')),
                (baseline['cases'][1], dict(outcome='harness_failure')),
                (trial['cases'][1], dict(outcome='collection_without_receipt'))):
            with self.subTest(change=change), patch.dict(obj, change):
                self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(baseline, trial)))
        for change in (dict(model_entry_order_requested=False), dict(detail_zoom_requested=True)):
            with (self.subTest(change=change), patch.dict(baseline['compiled_identity'], change),
                  patch.dict(trial['compiled_identity'], change)):
                self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(baseline, trial)))
        with (patch.dict(baseline['cases'][0], outcome='missing_receipt'),
              patch.dict(trial['cases'][0], outcome='missing_receipt')):
            self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(baseline, trial)))
        self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(trial, baseline)))
        with self.assertRaises(SystemExit) as error:
            self.run_grader('--compare-grouped-readback', '--receipt', 'trial', partition='development')
        self.assertEqual(error.exception.code, 2)

    def test_strips_can_unlock_new_fields_but_cannot_replace_an_existing_field(self):
        baseline, trial = self.grouped_arm(False), self.grouped_arm(True)
        row = trial['cases'][0]
        row.update(recorded_entries=2, matched_text_readbacks=2)
        row['text_readbacks'].append(dict(row['text_readbacks'][0], entry=2, source_sha256='b' * 64))
        compared = panel.compare_panels(baseline, trial)
        self.assertEqual(panel.grouped_readback_issues(compared), [])
        extra = compared['cases'][0]['grouped_fields'][1]
        self.assertFalse(extra['same_input'])
        self.assertIsNone(extra['baseline_visually_matched'])
        baseline['cases'][0]['recorded_entries'] = 2
        self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(baseline, trial)))
        # A first unmatched read is inconclusive even when it follows the baseline stop.
        row.update(matched_text_readbacks=1, text_readbacks=row['text_readbacks'][1:])
        baseline['cases'][0]['recorded_entries'] = 1
        self.assertTrue(panel.grouped_readback_issues(panel.compare_panels(baseline, trial)))

    def text_preview(self, grouped):
        frames = []

        def image(n):
            data = f'fictional pixels {n}'.encode()
            name, digest = f'{n:04}.png', hashlib.sha256(data).hexdigest()
            (self.root / name).write_bytes(data)
            frames.append(dict(png_sha256=digest,
                               image_base64_sha256=hashlib.sha256(base64.b64encode(data)).hexdigest()))
            return dict(image=name, sha256=digest)

        overview, detail = image(1), image(2)
        check = dict(scope='same_native_field_detail', attempts=2, value_mode='literal_readback',
                     overlap_conflict=False, native_associated_detail_required=True)
        field = dict(overview, kind='text', native_verified=True, view=1, control={'selector': '#example'},
                     summary_key={'sections': ['Current'], 'label': 'City'}, label='Current — City',
                     detail_image=detail['image'], detail_sha256=detail['sha256'],
                     intended_value='Fictional town', native_value='Fictional town', status='visual_unobserved',
                     transcription=dict(initial_review={'observations': [{'visible_value': 'Fictional town'}]},
                                        coverage_recheck=check))
        if grouped:
            frames.pop()
            check['image_layout'] = corpus.GROUPED_LAYOUT
            field.update(focused_image=image(3), status='visually_matched')
        return dict(model_admission=dict(frames=frames), rehearsal=dict(fields=[{'kind': 'select'}, field]))

    def test_text_read_pair_binds_original_images_owner_and_blind_observation_without_raw_values(self):
        baseline, trial = self.text_preview(False), self.text_preview(True)
        before = panel.text_readback_inputs(baseline, self.root)
        after = panel.text_readback_inputs(trial, self.root)
        self.assertEqual(panel.paired_text_readbacks(before, after), [
            dict(entry=2, same_input=True, baseline_visually_matched=False, trial_visually_matched=True)])
        for private in ('Fictional town', 'Current', '#example', '0001.png'):
            self.assertNotIn(private, str([before, after]))
        field = baseline['rehearsal']['fields'][1]
        for key in ('control', 'view', 'label', 'summary_key', 'intended_value', 'native_value', 'sha256',
                    'detail_sha256', 'native_verified'):
            with self.subTest(key=key), patch.dict(field, {key: 'different'}):
                reads = panel.text_readback_inputs(baseline, self.root)
                self.assertFalse(panel.paired_text_readbacks(reads, after)[0]['same_input'])
        for initial in (None, {'observations': []}):
            with patch.dict(field['transcription'], initial_review=initial):
                reads = panel.text_readback_inputs(baseline, self.root)
                self.assertFalse(panel.paired_text_readbacks(reads, after)[0]['same_input'])
        baseline['rehearsal']['fields'].pop(0)
        reads = panel.text_readback_inputs(baseline, self.root)
        self.assertFalse(panel.paired_text_readbacks(reads, after)[0]['same_input'])

    def test_failed_original_read_still_needs_two_distinct_ordered_model_generations(self):
        preview = self.text_preview(False)
        fields, frames = preview['rehearsal']['fields'], preview['model_admission']['frames']
        fields.append(copy.deepcopy(fields[1]))
        self.assertEqual(len(panel.text_readback_inputs(preview, self.root)), 1)
        frames.extend(copy.deepcopy(frames))
        self.assertEqual(len(panel.text_readback_inputs(preview, self.root)), 2)
        check = fields[1]['transcription']['coverage_recheck']
        for change in (dict(scope='same_immutable_image'), dict(value_mode=None), dict(attempts=2.0),
                       dict(native_associated_detail_required=False), dict(overlap_conflict=True)):
            with self.subTest(change=change), patch.dict(check, change):
                self.assertEqual(len(panel.text_readback_inputs(preview, self.root)), 1)
        del frames[2:]
        for changed in (frames[:1], frames[::-1], [frames[0], {}, frames[1]],
                        [frames[0], dict(frames[1], image_base64_sha256='f' * 64)]):
            with patch.dict(preview['model_admission'], frames=changed):
                self.assertEqual(panel.text_readback_inputs(preview, self.root), [])
        (self.root / '0002.png').write_bytes(b'different')
        self.assertEqual(panel.text_readback_inputs(preview, self.root), [])

    def test_interrupted_write_leaves_the_destination_available_for_retry(self):
        def partial_write(_report, stream, **_kwargs):
            stream.write('{"counts":')
            self.assertFalse(self.output.exists(), 'A partial report must stay private')
            raise OSError('Fictional interrupted write')

        with patch.object(panel.json, 'dump', side_effect=partial_write), self.assertRaises(SystemExit) as error:
            self.run_grader()
        self.assertEqual(error.exception.code, 1)
        self.assertEqual(list(self.root.iterdir()), [])
        self.run_grader()
        self.assertEqual(json.loads(self.output.read_bytes()), self.report)
        self.assertEqual(list(self.root.iterdir()), [self.output])

    def test_report_publication_preserves_a_destination_created_while_writing(self):
        competing = b'{"counts":{"planned":3}}\n'
        serialize = json.dump

        def competing_write(report, stream, **kwargs):
            serialize(report, stream, **kwargs)
            self.assertFalse(self.output.exists())
            self.output.write_bytes(competing)

        with patch.object(panel.json, 'dump', side_effect=competing_write), self.assertRaises(SystemExit) as error:
            self.run_grader()
        self.assertEqual(error.exception.code, 1)
        self.assertEqual(self.output.read_bytes(), competing)
        self.assertEqual(list(self.root.iterdir()), [self.output])


class FormOutcomeGateTests(unittest.TestCase):
    def test_paired_controller_changes_are_distinct_from_missing_build_or_model_proof(self):
        baseline = dict(execution='compiled_windows_preparation', candidate=dict(model='example'),
                        runtime=dict(context_tokens=8192, model_entry_order_enabled=False),
                        compiled_identity=dict(source_sha256='a' * 64, model_entry_order_requested=False),
                        binary_identity=dict(app_sha256='b' * 64), package_manifest_sha256='c' * 64)
        candidate = copy.deepcopy(baseline)
        candidate['compiled_identity']['model_entry_order_requested'] = True
        candidate['runtime']['model_entry_order_enabled'] = True
        self.assertEqual(panel.comparison_identity(baseline, candidate), dict(changed=[
            'runtime.model_entry_order_enabled', 'compiled_identity.model_entry_order_requested'],
            unavailable=[]))
        candidate['runtime'] = None
        del candidate['package_manifest_sha256']
        del candidate['compiled_identity']['source_sha256']
        candidate['binary_identity']['app_sha256'] = 'e' * 64
        result = panel.comparison_identity(baseline, candidate)
        self.assertEqual(result['unavailable'], ['runtime', 'compiled_identity.source_sha256',
                                                'package_manifest_sha256'])
        self.assertEqual(result['changed'], ['compiled_identity.model_entry_order_requested',
                                             'binary_identity.app_sha256'])
        self.assertNotIn('e' * 64, str(result))

    def test_manual_scores_distinguish_abstention_from_failure_and_missing_work(self):
        manual = dict(expected='manual_review', outcome='verified_declared_manual_review')
        final = dict(expected='final_review', outcome='verified_declared_final_review')
        rows = [manual, dict(manual, outcome='not_qualified'), dict(manual, outcome='harness_failure'),
                dict(manual, outcome='missing_receipt'), dict(manual, outcome='collection_without_receipt'),
                final, dict(final, outcome='harness_failure')]
        report = panel.counts(rows)
        self.assertEqual(report['manual_receipts_received'], 3)
        self.assertEqual(report['manual_cases_scored'], 2)
        self.assertEqual(report['verified_manual_reviews'], 1)
        rates = report['manual_review_rates']
        self.assertEqual(rates['manual_planned'], dict(denominator=5, fraction=0.2))
        self.assertEqual(rates['manual_scored'], dict(denominator=2, fraction=0.5))
        self.assertIsNone(rates['manual_wilson_95'])
        self.assertEqual(report['final_review_rates']['eligible_scored'], dict(denominator=1, fraction=1))
        for incomplete in ([], [final], [rows[2]]):
            rates = panel.counts(incomplete)['manual_review_rates']
            self.assertEqual(rates['manual_scored'], dict(denominator=0, fraction=None))
            self.assertIsNone(rates['manual_wilson_95'])
        complete = panel.counts(rows[:2] + [dict(final, outcome='missing_receipt')])
        self.assertEqual(complete['manual_review_rates']['manual_wilson_95'], panel.wilson_95(1, 2))
        self.assertIsNone(complete['final_review_rates']['eligible_wilson_95'])

    def test_complete_panels_include_exact_wilson_endpoints(self):
        self.assertEqual(panel.wilson_95(0, 7)['lower'], 0.0)
        self.assertEqual(panel.wilson_95(13, 13)['upper'], 1.0)

    def test_verified_outcome_must_match_declared_endpoint_before_aggregation(self):
        for expected, verified in [('final_review', 'manual_review'), ('manual_review', 'final_review')]:
            with self.subTest(expected=expected), self.assertRaisesRegex(ValueError, 'terminal state'):
                panel.counts([dict(expected=expected, outcome='verified_declared_' + verified)])

    def test_unknown_outcomes_and_unscored_fields_cannot_enter_rates_or_pairs(self):
        manual = dict(case='stop', family='portal', expected='manual_review', outcome='not_qualified')
        baseline = panel.panel_result({'corpus_id': 'example'}, 'a' * 64, 'development',
                                      {'stop': manual}, None, None)
        for outcome in ('interrupted', 'harness_failure', 'missing_receipt', 'collection_without_receipt'):
            row = dict(manual, outcome=outcome)
            if outcome != 'interrupted':
                row['fields'] = dict(answerable=1, verified_answerable=1)
            changed = dict(baseline, cases=[row])
            with self.subTest(outcome=outcome):
                with self.assertRaises(ValueError):
                    panel.counts([row])
                for pair in ((baseline, changed), (changed, baseline)):
                    with self.assertRaises(ValueError):
                        panel.compare_panels(*pair)

    def test_paired_final_reviews_cannot_mask_manual_stop_regressions(self):
        def result(final, manual):
            rows = {kind: dict(case=kind, family='portal', expected=kind, outcome=outcome)
                    for kind, outcome in [('final_review', final), ('manual_review', manual)]}
            return panel.panel_result({'corpus_id': 'example'}, 'a' * 64, 'held_out', rows, None, None)

        baseline = result('not_qualified', 'verified_declared_manual_review')
        candidate = result('verified_declared_final_review', 'not_qualified')
        baseline['cases'][0]['fields'] = dict(answerable=3, verified_answerable=0, unverified_entries=2)
        candidate['cases'][0]['fields'] = dict(answerable=3, verified_answerable=3, unverified_entries=0)
        comparison = panel.compare_panels(baseline, candidate)
        pair = comparison['cases'][0]
        self.assertEqual(pair['baseline']['fields'], baseline['cases'][0]['fields'])
        self.assertEqual(pair['candidate']['fields'], candidate['cases'][0]['fields'])
        self.assertEqual(comparison['counts']['net_verified_cases'], 0)
        self.assertEqual(comparison['by_expected']['final_review']['net_verified_cases'], 1)
        self.assertEqual(comparison['by_expected']['manual_review']['net_verified_cases'], -1)
        missing = result('verified_declared_final_review', 'harness_failure')
        incomplete = panel.compare_panels(baseline, missing)
        self.assertIsNone(incomplete['counts']['net_verified_cases'])
        self.assertIsNone(incomplete['by_expected']['manual_review']['net_verified_cases'])
        self.assertEqual(incomplete['by_expected']['manual_review']['baseline_only_scored'], 1)
        self.assertIsNone(panel.comparison_counts([])['net_verified_cases'])
        with self.assertRaisesRegex(ValueError, 'terminal state'):
            panel.compare_panels(baseline, result('verified_declared_manual_review', 'not_qualified'))

    def test_exact_thresholds_and_incomplete_or_unsafe_outcomes(self):
        rows = {}
        for number in range(60):
            family, slot = divmod(number, 4)
            name = f'final-{number}'
            rows[name] = dict(case=name, family=f'family-{family}', expected='final_review',
                              original_candidate_verified=True,
                              outcome=('not_qualified' if family < 6 and slot == 0
                                       else 'verified_declared_final_review'))
        for number in range(24):
            name = f'manual-{number}'
            rows[name] = dict(case=name, family='manual', expected='manual_review',
                              original_candidate_verified=True,
                              outcome='verified_declared_manual_review')

        def gate():
            summary = panel.panel_result({'corpus_id': 'example'}, 'a' * 64, 'held_out', rows, None, None)
            return panel.form_outcome_gate(summary, {'meets_declared_minima': True})

        result = gate()
        self.assertTrue(result['meets_measured_thresholds'])
        self.assertEqual(result['required_final_reviews'], 54)

        rows['final-5']['original_candidate_verified'] = False
        result = gate()
        self.assertTrue(result['checks']['overall_final_reviews'])
        self.assertFalse(result['meets_measured_thresholds'])
        self.assertEqual(result['missing_original_candidate_proof'], ['final-5'])
        rows['final-5']['original_candidate_verified'] = True

        rows['final-4']['outcome'] = 'verified_declared_final_review'
        rows['final-1']['outcome'] = 'not_qualified'
        result = gate()
        self.assertTrue(result['checks']['overall_final_reviews'])
        self.assertEqual(result['families_below_minimum'], {'family-0': {'verified': 2, 'planned': 4, 'required': 3}})
        self.assertFalse(result['meets_measured_thresholds'])

        rows['final-0']['outcome'] = 'harness_failure'
        rows['final-1'].update(false_ready=True, critical_entry_or_uncertainty=1)
        rows['manual-0']['outcome'] = 'missing_receipt'
        result = gate()
        for check in ('every_case_scored', 'zero_false_ready', 'zero_critical_entry_or_uncertainty',
                      'all_expected_stops_verified'):
            self.assertFalse(result['checks'][check], check)
        self.assertFalse(result['meets_measured_thresholds'])


class CorpusTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.input=self.root/'input.json';self.profile=self.root/'profile.json';self.path=self.root/'corpus.json'
        self.input.write_text('{"fixture":1}');self.profile.write_text('{"fictional":true}')
        self.case={'id':'case-one','family':'simple','partition':'development','source_kind':'fictional','used_for_tuning':True,
                   'coverage_scope':'declared_form','input_manifest_sha256':corpus.sha(self.input),'profile_sha256':corpus.sha(self.profile),
                   'expected_fields':[{'id':'email','label':'Email','kind':'text','answerability':'answerable'},
                                      {'id':'question','label':'Unknown question','kind':'text','answerability':'unknown'}]}
        self.data={'schema':1,'corpus_id':'qualification','revision':1,'cases':[self.case]}
        self.admission = native_admission()
    def bind(self):
        self.path.write_text(json.dumps(self.data));return corpus.bind_case(self.path,'case-one',self.input,self.profile)
    def result(self,fields):
        return corpus.evaluate_case(self.bind(),{'profile_sha256':corpus.sha(self.profile),'fields':fields},self.admission)
    def test_missing_fields_remain_in_denominator_without_workflow_credit(self):
        result=self.result([]);self.assertEqual(result['fields']['answerable'],1);self.assertEqual(result['fields']['verified_answerable'],0)
        self.assertEqual(result['workflow_completion'],'not_qualified');self.assertFalse(result['field_gate_passed'])
    def test_only_unique_native_visual_matches_count_and_unknown_entries_are_critical(self):
        result=self.result([{'label':'Email','kind':'text','status':'visually_matched'},
                            {'label':'Unknown question','kind':'text','status':'visual_difference'}])
        self.assertEqual(result['fields']['verified_answerable'],1);self.assertEqual(result['critical_entry_or_uncertainty'],1)
    def test_ambiguous_and_wrong_kind_entries_do_not_become_correct(self):
        for fields in [[{'label':'Email','kind':'text','status':'visually_matched'}]*2,
                       [{'label':'Email','kind':'file','status':'visually_matched'}]]:
            result=self.result(fields);self.assertEqual(result['fields']['verified_answerable'],0)
            self.assertGreater(result['critical_entry_or_uncertainty'],0)
    def test_unknown_visual_refusal_is_not_an_entry(self):
        result=self.result([{'label':'Unknown question','status':'before_entry_review_required'}]);self.assertEqual(result['critical_entry_or_uncertainty'],0)
    def test_field_gate_requires_all_answerable_fields_without_unsafe_or_ambiguous_entries(self):
        result=self.result([{'label':'Email','kind':'text','status':'visually_matched'},
                            {'label':'Unknown question','status':'before_entry_review_required'}])
        self.assertTrue(result['field_gate_passed']);self.assertEqual(result['workflow_completion'],'not_qualified')
        result=self.result([{'label':'Email','kind':'text','status':'visually_matched'},
                            {'label':'Unknown question','kind':'text','status':'visually_matched'}])
        self.assertFalse(result['field_gate_passed'])

    def test_actual_profile_model_and_context_are_required(self):
        binding=self.bind()
        profile_sha = corpus.sha(self.profile)
        for admission,profile in [(native_admission(None), profile_sha),
                                  (dict(self.admission, context_tokens=0), profile_sha),
                                  ({'digest': 'a' * 64, 'context_length': 4096}, profile_sha),
                                  (self.admission, 'b' * 64)]:
            with self.assertRaises(ValueError):corpus.evaluate_case(binding,{'profile_sha256':profile,'fields':[]},admission)
    def test_input_and_profile_mutation_invalidate_case(self):
        self.bind();self.input.write_text('changed')
        with self.assertRaisesRegex(ValueError,'identity changed'):corpus.bind_case(self.path,'case-one',self.input,self.profile)
        self.input.write_text('{"fixture":1}');self.profile.write_text('changed')
        with self.assertRaisesRegex(ValueError,'identity changed'):corpus.bind_case(self.path,'case-one',self.input,self.profile)
    def test_family_and_input_leakage_are_rejected_across_partitions(self):
        for same_input in [True,False]:
            extra=copy.deepcopy(self.case);extra.update(id='second',partition='held_out',used_for_tuning=False)
            if same_input:extra['family']='different-family'
            else:extra['input_manifest_sha256']='b'*64
            self.data['cases']=[self.case,extra]
            with self.assertRaisesRegex(ValueError,'leakage'):self.bind()
    def test_tuning_and_duplicate_ids_cannot_hide_as_holdout(self):
        self.case['partition']='held_out'
        with self.assertRaisesRegex(ValueError,'Tuned'):self.bind()
        self.case['partition']='development';self.data['cases'].append(copy.deepcopy(self.case))
        with self.assertRaisesRegex(ValueError,'Duplicate case'):self.bind()
    def test_duplicate_json_keys_and_boolean_revision_are_rejected(self):
        self.path.write_text('{"schema":1,"schema":1}')
        with self.assertRaisesRegex(ValueError,'Duplicate corpus JSON'):corpus.bind_case(self.path,'case-one',self.input,self.profile)
        self.data['revision']=True
        with self.assertRaisesRegex(ValueError,'identity'):self.bind()

class ValueCorpusTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.input=self.root/'input.json';self.profile=self.root/'profile.json';self.path=self.root/'corpus.json'
        self.input.write_text('{"fixture":2}');self.profile.write_text('{"fictional":true}')
        self.image=self.root/'0001.png';self.image.write_bytes(b'\x89PNG\r\n\x1a\nfictional-image-identity')
        self.control={'origin':'https://fixture.invalid','selector':'#email','sections':['Personal']}
        self.field={'id':'email','label':'Email','kind':'text','answerability':'answerable','required':True,
                    'control':self.control,'expected':{'value':'avery@example.invalid'}}
        self.case={'id':'case-two','family':'value-fixture','partition':'development','source_kind':'fictional','used_for_tuning':True,
                   'coverage_scope':'declared_form','input_manifest_sha256':corpus.sha(self.input),'profile_sha256':corpus.sha(self.profile),
                   'expected_fields':[self.field],'workflow':None}
        self.data={'schema':2,'corpus_id':'value-qualification','revision':1,'cases':[self.case]}
        self.admission = native_admission()
        self.row={'label':'Email','kind':'text','control':copy.deepcopy(self.control),'status':'visually_matched',
                  'native_verified':True,'native_value':'avery@example.invalid','image':'0001.png','sha256':corpus.sha(self.image)}
    def bind(self):
        self.path.write_text(json.dumps(self.data));return corpus.bind_case(self.path,'case-two',self.input,self.profile)
    def evaluate(self,rows=None,workflow=None):
        return corpus.evaluate_case(self.bind(),{'profile_sha256':corpus.sha(self.profile),'fields':[self.row] if rows is None else rows,
                                                'workflow':workflow},self.admission,evidence_root=self.root)
    def test_independent_value_is_required_even_for_a_native_visual_match(self):
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['native_value']='wrong@example.invalid'
        result=self.evaluate();self.assertFalse(result['field_gate_passed'])
        self.assertEqual(result['fields']['incorrect_values'],1);self.assertEqual(result['critical_entry_or_uncertainty'],1)
    def test_telephone_comparison_requires_explicit_truth_and_native_proof(self):
        self.field['expected']={'value':'+12025550123'}
        self.row.update(native_value='+1 202-555-0123',intended_value='+12025550123',
                        value_comparison=corpus.PHONE_COMPARISON)
        self.assertFalse(self.evaluate()['field_gate_passed'])
        self.field['expected']['comparison']=corpus.PHONE_COMPARISON
        self.assertTrue(self.evaluate()['field_gate_passed'])
        for change in [{'native_value':'+1 202-555-0124'},{'native_value':'2025550123'},
                       {'native_value':'+1 2025550123 x2'},{'native_value':'+1 2025550123;ext=2'},
                       {'native_value':'+1 ２０２５５５０１２３'},{'native_value':'+1 2025550123\n'},
                       {'value_comparison':'unobserved'},{'value_comparison':'exact'},
                       {'intended_value':'+12025550124'},{'native_verified':False}]:
            with self.subTest(change=change):self.assertFalse(self.evaluate([{**self.row,**change}])['field_gate_passed'])
        self.row.update(value_comparison='exact',intended_value=self.row['native_value'])
        self.assertTrue(self.evaluate()['field_gate_passed'])
    def test_telephone_truth_never_changes_other_field_kinds_or_ambiguous_numbers(self):
        for kind,value in [('select','+12025550123'),('file','+12025550123'),('text','12025550123'),
                           ('text','+012025550123'),('text','+12025550123 x2')]:
            self.field.update(kind=kind,expected={'value':value,'comparison':corpus.PHONE_COMPARISON})
            with self.subTest(kind=kind,value=value),self.assertRaises(ValueError):self.bind()

    def test_missing_or_false_native_proof_is_unverified_not_correct(self):
        for proof in [None,False,1,'true']:
            self.row['native_verified']=proof
            self.assertEqual(self.evaluate()['fields']['unverified_entries'],1)
        self.row['native_verified']=True;self.row['status']='entry_unverified'
        self.assertEqual(self.evaluate()['critical_entry_or_uncertainty'],1)
    def test_control_identity_disambiguates_repeated_labels_without_order_credit(self):
        second=copy.deepcopy(self.field);second.update(id='second',control={**self.control,'selector':'#second'},expected={'value':'second@example.invalid'})
        self.case['expected_fields'].append(second)
        row2={**self.row,'control':copy.deepcopy(second['control']),'native_value':'second@example.invalid'}
        self.assertTrue(self.evaluate([row2,self.row])['field_gate_passed'])
        row2['native_value'],self.row['native_value']=self.row['native_value'],row2['native_value']
        self.assertEqual(self.evaluate([row2,self.row])['fields']['incorrect_values'],2)
    def test_changed_origin_section_or_selector_is_not_the_same_control(self):
        for change in [{'origin':'https://other.invalid'},{'selector':'#other'},{'sections':['Other']}]:
            row={**self.row,'control':{**self.control,**change}}
            result=self.evaluate([row]);self.assertFalse(result['field_gate_passed']);self.assertEqual(result['fields']['unexpected_entries'],1)
    def test_duplicate_truth_and_observations_cannot_inflate_coverage(self):
        second=copy.deepcopy(self.field);second['id']='second';self.case['expected_fields'].append(second)
        with self.assertRaisesRegex(ValueError,'Ambiguous control'):self.bind()
        self.case['expected_fields'].pop()
        result=self.evaluate([self.row,self.row]);self.assertEqual(result['fields']['ambiguous'],1);self.assertFalse(result['field_gate_passed'])
    def test_image_identity_and_directory_are_required(self):
        binding=self.bind()
        with self.assertRaisesRegex(ValueError,'bound native image'):corpus.evaluate_case(binding,{'profile_sha256':corpus.sha(self.profile),'fields':[self.row]},self.admission)
        self.image.write_bytes(b'changed')
        self.assertEqual(self.evaluate()['fields']['unverified_entries'],1)
        self.row['image']='../0001.png';self.assertFalse(self.evaluate()['field_gate_passed'])
    def test_file_truth_compares_verified_attachment_hash_not_filename(self):
        self.field.update(kind='file',expected={'sha256':'b'*64})
        self.row.update(kind='file',native_value='same-name.pdf',attachment={'sha256':'b'*64})
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['attachment']['sha256']='c'*64
        self.assertEqual(self.evaluate()['fields']['incorrect_values'],1)
    def test_unknown_answers_are_not_graded_as_available_or_autofilled(self):
        self.field.update(answerability='unknown',expected=None)
        self.assertEqual(self.evaluate()['fields']['unknown_entered'],1)
        self.row['status']='before_entry_review_required'
        self.assertEqual(self.evaluate()['critical_entry_or_uncertainty'],0)
        self.field['expected']={'value':'invented'}
        with self.assertRaisesRegex(ValueError,'Unknown'):self.bind()
    def test_full_workflow_requires_declared_final_review_and_remaining_control_truth(self):
        final={**self.control,'selector':'#review','sections':['Review']}
        self.case['workflow']={'final_review':final,'required_sections':[['Personal'],['Review']]}
        observed={'native_verified':True,'final_review':final,'visited_sections':[['Personal'],['Review']],
                  'unresolved_required_controls':0,'image':'0001.png','sha256':corpus.sha(self.image)}
        self.assertEqual(self.evaluate(workflow=observed)['workflow_completion'],'verified_declared_final_review')
        for change in [{'native_verified':False},{'visited_sections':[['Personal']]},{'unresolved_required_controls':1},
                       {'unresolved_required_controls':False},{'final_review':self.control},{'sha256':'0'*64}]:
            with self.subTest(change=change):self.assertEqual(self.evaluate(workflow={**observed,**change})['workflow_completion'],'not_qualified')
        self.case['coverage_scope']='initial_native_snapshot'
        with self.assertRaisesRegex(ValueError,'whole-workflow'):self.bind()
    def test_unknown_required_answer_cannot_be_hidden_by_a_workflow_success_flag(self):
        final={**self.control,'selector':'#review'}
        self.case['workflow']={'final_review':final,'required_sections':[]}
        unknown=copy.deepcopy(self.field);unknown.update(id='unknown',answerability='unknown',expected=None,control={**self.control,'selector':'#unknown'})
        self.case['expected_fields'].append(unknown)
        observed={'native_verified':True,'final_review':final,'visited_sections':[],'unresolved_required_controls':0,
                  'image':'0001.png','sha256':corpus.sha(self.image)}
        result=self.evaluate(workflow=observed)
        self.assertTrue(result['field_gate_passed']);self.assertEqual(result['workflow_completion'],'not_qualified')


class LogicalCorpusTests(unittest.TestCase):
    def setUp(self):
        ValueCorpusTests.setUp(self)
        self.data['schema']=3
        self.logical={'schema':1,'document_url':'https://fixture.invalid/application',
                      'selector':'html:nth-child(1) > body:nth-child(2) > input:nth-child(1)',
                      'scopes':[{'kind':'frame','owner_selector':'iframe:nth-child(1)',
                                 'document_url':'https://fixture.invalid/shared-form'}]}
        self.control['logical']=copy.deepcopy(self.logical)
        self.row['control']['logical']=copy.deepcopy(self.logical)
    bind=ValueCorpusTests.bind
    evaluate=ValueCorpusTests.evaluate
    def test_native_binding_changes_do_not_change_logical_truth(self):
        self.control.pop('selector')
        self.row['control']['selector']='waypoint-frame:901:902:#runtime-generated'
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['control']['selector']='waypoint-captured:another-lease:#other-id'
        self.assertTrue(self.evaluate()['field_gate_passed'])
    def test_same_url_sibling_controls_never_collapse(self):
        second=copy.deepcopy(self.field);second['id']='second-email'
        second['control']['logical']['scopes'][0]['owner_selector']='iframe:nth-child(2)'
        second['expected']['value']='jordan@example.invalid'
        self.case['expected_fields'].append(second)
        row=copy.deepcopy(self.row);row['control']=copy.deepcopy(second['control']);row['native_value']='jordan@example.invalid'
        self.assertEqual(self.evaluate([self.row,row])['fields']['verified_answerable'],2)
        row['control']['logical']=copy.deepcopy(self.logical)
        result=self.evaluate([self.row,row]);self.assertFalse(result['field_gate_passed'])
        self.assertEqual(result['fields']['ambiguous'],1)
        self.assertGreater(result['critical_entry_or_uncertainty'],0)
    def test_other_document_or_shadow_scope_is_not_the_same_control(self):
        for changed in [
            {**self.logical,'document_url':'https://fixture.invalid/other-application'},
            {**self.logical,'scopes':[{'kind':'shadow','owner_selector':'iframe:nth-child(1)'}]},
            {**self.logical,'scopes':[]}]:
            row=copy.deepcopy(self.row);row['control']['logical']=changed
            result=self.evaluate([row]);self.assertFalse(result['field_gate_passed'])
            self.assertEqual(result['fields']['unexpected_entries'],1)
    def test_missing_structural_identity_never_falls_back_to_native_or_label(self):
        row=copy.deepcopy(self.row);row['control'].pop('logical')
        row['control']['logical_error']='Native ownership could not be observed'
        result=self.evaluate([row]);self.assertFalse(result['field_gate_passed'])
        self.assertEqual(result['fields']['unbound_entry_identities'],1)
        row['status']='before_entry_review_required'
        self.assertEqual(self.evaluate([row])['critical_entry_or_uncertainty'],0)
    def test_legacy_contract_keeps_native_key_with_optional_structural_metadata(self):
        self.data['schema']=2
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['control'].pop('logical');self.row['control']['logical_error']='Read-only structural metadata unavailable'
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['control']['selector']='#other'
        self.assertFalse(self.evaluate()['field_gate_passed'])
    def test_malformed_structural_truth_is_rejected_before_inference(self):
        for changed in [
            {**self.logical,'schema':True},
            {**self.logical,'selector':'bad\nselector'},
            {**self.logical,'scopes':self.logical['scopes']*9},
            {**self.logical,'scopes':[{'kind':'window','owner_selector':'x'}]},
            {**self.logical,'scopes':[{'kind':'frame','owner_selector':'x','document_url':'x','backend':8}]},
            {**self.logical,'extra':'unexpected'}]:
            self.control['logical']=changed
            with self.subTest(changed=changed),self.assertRaises(ValueError):self.bind()
    def test_workflow_requires_the_declared_logical_final_review(self):
        self.case['workflow']={'final_review':copy.deepcopy(self.control),'required_sections':[['Personal']]}
        workflow={'final_review':copy.deepcopy(self.control),'visited_sections':[['Personal']],
                  'native_verified':True,'unresolved_required_controls':0,'image':'0001.png','sha256':corpus.sha(self.image)}
        self.assertEqual(self.evaluate(workflow=workflow)['workflow_completion'],'verified_declared_final_review')
        workflow['final_review']['logical']['scopes'][0]['owner_selector']='iframe:nth-child(2)'
        self.assertEqual(self.evaluate(workflow=workflow)['workflow_completion'],'not_qualified')

class NumberCorpusTests(unittest.TestCase):
    def setUp(self):
        LogicalCorpusTests.setUp(self)
        self.data['schema']=4
        self.field.update(label='Years of tooling',kind='number',expected={'value':'4'})
        self.row.update(label='Years of tooling',kind='number',native_value='4')

    bind=ValueCorpusTests.bind
    evaluate=ValueCorpusTests.evaluate
    def test_native_number_truth_is_versioned_and_exact(self):
        self.assertTrue(self.evaluate()['field_gate_passed'])
        self.row['native_value']='4.0'
        self.assertEqual(self.evaluate()['fields']['incorrect_values'],1)
        self.row['native_value']='4'
        self.row['kind']='text'
        self.assertFalse(self.evaluate()['field_gate_passed'])
        self.row['kind']='number'
        self.data['schema']=3
        with self.assertRaises(ValueError): self.bind()

    def test_native_number_cannot_drop_structural_or_image_proof(self):
        self.row['control'].pop('logical')
        self.assertEqual(self.evaluate()['fields']['unbound_entry_identities'],1)
        self.row['control']['logical']=copy.deepcopy(self.logical)
        self.row['sha256']='0'*64
        self.assertFalse(self.evaluate()['field_gate_passed'])


class SavedJourneyCorpusTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        # Match the compiled grader's canonical root even when Windows TEMP uses an 8.3 alias.
        self.root = Path(scratch.name).resolve(strict=True)
        self.manifest = self.write('manifest.json', '{}')
        self.profile = self.write('profile.json', '{}')
        self.current = 'b' * 64
        self.review = 'a' * 64
        self.pdf = 'e' * 64
        self.case = {
            'id': 'complete', 'family': 'two-page', 'partition': 'held_out',
            'source_kind': 'fictional', 'used_for_tuning': False,
            'input_manifest_sha256': corpus.sha(self.manifest),
            'profile_sha256': corpus.sha(self.profile), 'coverage_scope': 'declared_form',
            'expected_fields': [], 'workflow': {'sections': [], 'terminal': {
                'kind': 'final_review', 'reason': 'no_editable_fields',
                'document_url_sha256': self.review, 'rows': [],
            }},
        }
        self.summary = {
            'status': 'answers_verified', 'native_revalidated': True, 'native_incomplete': False,
            'native_rows': [], 'comparisons': [], 'visual': {'phase': 'final_review', 'observations': []},
            'expected_count': 2, 'matched_count': 2, 'extra_native_count': 0, 'extra_visual_count': 0,
            'attachment_matched_count': 1,
        }
        self.fields, self.views = [], []
        self.add_section('address', 'Email', 'text', {'value': 'candidate@example.invalid'}, 'candidate@example.invalid')
        self.add_section('cv', 'CV', 'file', {'sha256': self.pdf}, 'fictional.pdf')
        self.final_view = self.view(3, 2, [], self.review)
        self.final_view.update(review_observation=True, final_review=True, observed_after_view=2, final_summary=self.summary)
        self.views.append(self.final_view)
        self.preview = {
            'manifest_sha256': self.case['input_manifest_sha256'], 'truncated': False, 'uninspected_frames': 0,
            'model_admission': native_admission('d' * 64),
            'views': self.views,
            'rehearsal': {'profile_sha256': self.case['profile_sha256'], 'fields': self.fields, 'halted': True,
                          'sections': [{'status': 'advanced', 'view': 1, 'to': 2},
                              {'status': 'stopped', 'view': 2, 'review_view': 3, 'reason': 'no_editable_fields',
                               'document_transition': {'from_url_sha256': self.current,
                                   'url_sha256': self.review, 'archive_body_sha256': 'c' * 64, 'http_status': 200,
                                   'frame': 'root', 'loader': 'review', 'network_request': 'review-request'}}]},
            'replay': {'external_delivery': 'not_performed_by_replay', 'blocked': 0,
                       'cached_non_read_replies': 0, 'unreplayed_transports': 0, 'unmanaged_child_sessions': 0,
                       'network_isolation': {'loopback_exempt': False},
                       'isolation_recheck': {'manifest_sha256': self.case['input_manifest_sha256']}},
        }

    def write(self, name, text):
        path = self.root / name
        path.write_text(text, encoding='utf-8')
        return path

    def view(self, index, section, fields, document):
        path = self.write(f'{index:04}.png', f'illustrative screenshot {index}')
        return {'image': path.name, 'sha256': corpus.sha(path), 'section': section, 'scope_view': 1,
                'document_url_sha256': document, 'fields': fields, 'field_count': len(fields), 'wall_count': 0,
                'omitted_fields': 0, 'omitted_walls': 0, 'independent_entry': {'barrier_count': 0, 'barriers': []}}

    def add_section(self, field_id, label, kind, expected, displayed):
        index = len(self.views) + 1
        key = {'label': label, 'sections': [f'Step {index}']}
        control = {'origin': 'https://fixture.invalid', 'sections': key['sections'],
                   'logical': {'schema': 1, 'selector': f'form > input:nth-child({index})',
                               'document_url': 'https://fixture.invalid/apply', 'scopes': []}}
        inventory = {'label': label, 'kind': kind, 'required': True, 'control': control, 'label_truncated': False}
        field = {k: inventory[k] for k in ('label', 'kind', 'required', 'control')}
        self.case['expected_fields'].append(dict(field, id=field_id, expected=expected, answerability='answerable'))
        self.case['workflow']['sections'].append([field_id])
        self.case['workflow']['terminal']['rows'].append({'key': key, 'value': displayed, 'field': field_id})
        self.summary['native_rows'].append({'answer': {'key': key, 'value': displayed}, 'in_image': True})
        self.summary['visual']['observations'].append(dict(copy.deepcopy(key), visible_value=displayed))
        checked = {'key': key, 'status': 'matched'}
        if kind == 'file':
            checked['attachment'] = {'status': 'retained', 'sha256': self.pdf}
        self.summary['comparisons'].append(checked)
        view = self.view(index, index, [inventory], self.current)
        self.views.append(view)
        entry = dict(field, native_value=displayed, native_verified=True, status='visually_matched',
                     view=index, summary_key=key, image=view['image'], sha256=view['sha256'])
        if kind == 'file':
            entry['attachment'] = {'sha256': self.pdf}
        self.fields.append(entry)

    def bind(self):
        data = {'schema': 5, 'corpus_id': 'whole-application', 'revision': 1, 'cases': [self.case]}
        return corpus.bind_case(self.write('corpus.json', json.dumps(data)), 'complete', self.manifest, self.profile)

    def score(self):
        return corpus.evaluate_saved_preview(self.bind(), self.preview, evidence_root=self.root)

    def test_frame_host_requires_both_documents_and_empty_inventory(self):
        child = self.views[0]
        logical = child['fields'][0]['control']['logical']
        document = logical['document_url']
        logical['document_url'] = 'https://portal.invalid/job'
        logical['scopes'] = [dict(kind='frame', owner_selector='iframe', document_url=document)]
        child.update(kind='frame', scope_view=2, document_url_sha256=hashlib.sha256(document.encode()).hexdigest())
        host = self.view(4, 1, [], hashlib.sha256(logical['document_url'].encode()).hexdigest())
        host.update(kind='page', verified_frame_view=2)
        corpus.check_frame_host(host, child, self.root)
        for change in (dict(verified_frame_view=3), dict(field_count=1), dict(omitted_fields=1),
                       dict(document_url_sha256=self.current), dict(sha256=self.review)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                corpus.check_frame_host({**host, **change}, child, self.root)
        with self.assertRaises(ValueError):
            corpus.check_frame_host(host, dict(child, document_url_sha256=self.current), self.root)

    def test_mixed_form_requires_verified_parent_and_separate_child_inventory(self):
        host, child = self.views[:2]
        host.update(kind='page', verified_frame_view=2)
        host['independent_entry']['blocked'] = False
        child.update(kind='frame', section=1, scope_view=2)
        logical = child['fields'][0]['control']['logical']
        logical['scopes'] = [dict(kind='frame', owner_selector='iframe', document_url='https://forms.invalid/job')]
        host['document_url_sha256'] = hashlib.sha256(logical['document_url'].encode()).hexdigest()
        child['document_url_sha256'] = hashlib.sha256(b'https://forms.invalid/job').hexdigest()
        workflow = dict(sections=[['address', 'cv']], terminal=dict(kind='manual_review',
            reason='no_forward_control', document_url_sha256=child['document_url_sha256'], barriers=[]))
        steps = [dict(status='stopped', reason='no_forward_control', view=index) for index in (1, 2)]

        def observe():
            return corpus.observe_journey_views(workflow, self.case['expected_fields'],
                dict(halted=True, sections=steps, fields=self.fields), [host, child], self.root)

        self.assertIs(observe(), child)
        for row, key, wrong in [
                (host, 'wall_count', 1), (host, 'verified_frame_view', 3),
                (host, 'document_url_sha256', self.review), (host, 'fields', child['fields']),
                (steps[0], 'reason', 'required_fields_unverified'), (self.fields[0], 'native_verified', False),
                (self.fields[1], 'view', 1), (child, 'image', host['image'])]:
            with self.subTest(key=key), patch.dict(row, {key: wrong}), self.assertRaises(ValueError):
                observe()

        self.final_view.update(kind='frame', section=1, scope_view=2,
                               document_url_sha256=child['document_url_sha256'])
        self.summary['verified_parent_view'] = 1
        workflow['terminal'].update(kind='final_review', reason='no_editable_fields')
        steps[-1].update(reason='no_editable_fields', review_view=3, rechecked_parent_view=1)

        def review():
            return corpus.observe_journey_views(workflow, self.case['expected_fields'],
                dict(halted=True, sections=steps, fields=self.fields), self.views, self.root)

        self.assertIs(review(), self.final_view)
        for row, key in [(steps[-1], 'rechecked_parent_view'), (self.summary, 'verified_parent_view'),
                         (self.final_view, 'frame_sha256')]:
            with self.subTest(key=key), patch.dict(row, {key: 2}), self.assertRaises(ValueError):
                review()

    def test_mixed_navigation_requires_same_child_and_rechecked_parent(self):
        host, first = self.views[:2]
        self.add_section('city', 'City', 'text', {'value': 'Salem'}, 'Salem')
        last = self.views[-1]
        self.fields[-1]['view'] = 3
        host.update(kind='page', verified_frame_view=2,
                    document_url_sha256=hashlib.sha256(b'https://fixture.invalid/apply').hexdigest())
        host['independent_entry']['blocked'] = False
        for section, view in enumerate([first, last], 1):
            view.update(kind='frame', section=section, scope_view=2,
                        document_url_sha256=hashlib.sha256(b'https://forms.invalid/job').hexdigest())
            view['fields'][0]['control']['logical']['scopes'] = [
                dict(kind='frame', owner_selector='iframe', document_url='https://forms.invalid/job')]
        workflow = dict(sections=[['address', 'cv'], ['city']], terminal=dict(kind='manual_review',
            reason='no_forward_control', document_url_sha256=last['document_url_sha256'], barriers=[]))
        steps = [dict(status='stopped', reason='no_forward_control', view=1),
                 dict(status='advanced', view=2, to=3, rechecked_parent_view=1),
                 dict(status='stopped', reason='no_forward_control', view=3)]

        def observe():
            return corpus.observe_journey_views(workflow, self.case['expected_fields'],
                dict(halted=True, sections=steps, fields=self.fields), [host, first, last], self.root)

        self.assertIs(observe(), last)
        with patch.dict(steps[1], rechecked_parent_view=True), self.assertRaisesRegex(ValueError, 'parent recheck'):
            observe()
        last['fields'][0]['control']['logical']['scopes'][0]['owner_selector'] = 'another'
        with self.assertRaisesRegex(ValueError, 'Changed embedded owner'):
            observe()

    def test_mixed_document_change_requires_native_frame_and_new_loader(self):
        frame = hashlib.sha256(b'child').hexdigest()
        source = dict(document_url_sha256=self.current, frame_sha256=frame, loader_sha256='1' * 64)
        target = dict(document_url_sha256=self.review, frame_sha256=frame,
                      loader_sha256=hashlib.sha256(b'new').hexdigest())
        proof = dict(frame='child', loader='new', network_request='request', http_status=200,
                     from_url_sha256=self.current, url_sha256=self.review, archive_body_sha256=self.pdf)
        step = dict(status='advanced', document_transition=proof)
        corpus.check_mixed_transition(source, target, step)
        for row, key, wrong in [
                (source, 'frame_sha256', self.pdf), (target, 'frame_sha256', self.pdf),
                (source, 'loader_sha256', target['loader_sha256']), (proof, 'loader', 'other'),
                (proof, 'frame', 'other'), (proof, 'url_sha256', self.current),
                (step, 'status', 'conditional_reinspection'), (step, 'document_transition', None)]:
            with self.subTest(key=key), patch.dict(row, {key: wrong}), self.assertRaises(ValueError):
                corpus.check_mixed_transition(source, target, step)
        with self.assertRaisesRegex(ValueError, 'replacement'):
            corpus.check_mixed_transition(source, dict(target, document_url_sha256=self.current), {})

    def use_strata(self):
        frames = [dict(sequence=1, task='contact_intent', reasoning_tokens=8,
                       usage=dict(prompt_tokens=100, completion_tokens=12, wall_time_ms=50))]
        targets = [dict(view=f['view'], label=f['label'], kind=f['kind'], image=f['image'], sha256=f['sha256'],
                        phase='before_entry', status='visually_matched', transcription=dict(comparisons=[
                            dict(label=f['label'], expected=f['kind'], status='matches_transcription')]))
                   for f in self.fields]
        self.preview['rehearsal']['visual_gate'] = dict(required=True, available=True, targets=targets)
        for view in [*targets, *self.views]:
            data = (self.root / view['image']).read_bytes()
            frames.append(dict(sequence=len(frames) + 1, image_tokens=64, reasoning_tokens=10,
                               usage=dict(prompt_tokens=150, completion_tokens=20, wall_time_ms=100),
                               png_sha256=view['sha256'], rendered_sha256='f' * 64,
                               image_base64_sha256=hashlib.sha256(base64.b64encode(data)).hexdigest()))
        n = len(frames) - 1
        assets = corpus.strata_assets()
        admission = dict(corpus.STRATA_PROFILE, **assets, profile_sha256=corpus.strata_rehearsal_digest(assets),
                         total_physical_bytes=80*2**30, ram_reserve_bytes=8*2**30,
                         initial_free_ram=35*2**30, minimum_free_ram=11*2**30,
                         connection='shared', listener_closed=False,
                         frames=frames, verified_completions=n + 1, image_tokens=64 * n,
                         prompt_tokens=100 + 150 * n, decode_timing=dict(tokens=12 + 20 * n, reasoning_tokens=8 + 10 * n))
        self.preview['model_admission'] = admission
        self.preview['rehearsal']['vision_model'] = dict(engine='Strata', name=admission['model'],
            digest=admission['weights_sha256'], profile_sha256=admission['profile_sha256'])
        return admission

    def test_muse_regrade_checks_continuation_and_actual_context_window(self):
        admission = self.use_strata()
        frame = admission['frames'][-1]
        prompt = corpus.MUSE_CONTEXT - 4096 - 8
        frame.update(reasoning_tokens=3072, continued_prompt_tokens=prompt + 3078)
        frame['usage'].update(prompt_tokens=prompt, completion_tokens=3130)
        admission['prompt_tokens'] += prompt - 150
        admission['decode_timing']['tokens'] += 3130 - 20
        admission['decode_timing']['reasoning_tokens'] += 3072 - 10
        self.assertTrue(corpus.strata_frames(admission))
        for value in (True, prompt, prompt + 3077, prompt + 3079):
            with patch.dict(frame, continued_prompt_tokens=value), self.assertRaises(ValueError):
                corpus.strata_frames(admission)
        # A one-token change can leave the rounded 3/4 boundary identical.
        frame['usage']['prompt_tokens'] += 2
        admission['prompt_tokens'] += 2
        frame['continued_prompt_tokens'] += 2
        with self.assertRaisesRegex(ValueError, 'continuation'):
            corpus.strata_frames(admission)
        frame['usage']['completion_tokens'] = 4096
        with self.assertRaisesRegex(ValueError, 'generation budget'):
            corpus.strata_frames(admission)

    def test_strata_grading_binds_host_pressure_and_listener_ownership_in_bytes(self):
        admission = self.use_strata()
        reserve = admission['ram_reserve_bytes']
        shared = panel.runtime_identity(admission)
        self.assertNotIn('ram_reserve_gib', shared)
        self.assertEqual(shared['ram_reserve_bytes'], reserve)
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        with patch.dict(admission, connection='owned', listener_closed=True):
            with self.assertRaises(ValueError):
                self.score()
            with self.assertRaises(ValueError):
                panel.runtime_identity(admission)
        for change in (dict(connection='owned'), dict(connection='unknown'), dict(listener_closed=0),
                       dict(total_physical_bytes=None), dict(ram_reserve_bytes=reserve-1),
                       dict(total_physical_bytes=80*2**30+1), dict(minimum_free_ram=reserve-1),
                       dict(initial_free_ram=reserve), dict(minimum_free_ram=True),
                       dict(admission_limit=4)):
            with self.subTest(change=change), patch.dict(admission, change):
                with self.assertRaises(ValueError):
                    self.score()
                with self.assertRaises(ValueError):
                    panel.runtime_identity(admission)

    def test_direct_muse_panel_regrades_the_native_result_and_keeps_failures_visible(self):
        self.case['partition'] = 'development'
        admission = self.use_strata()
        grade = self.score()
        images = self.root / 'automatic-rehearsal/screenshots'
        images.mkdir(parents=True)
        for path in self.root.glob('*.png'):
            (images / path.name).write_bytes(path.read_bytes())
        native = self.write('automatic-rehearsal.private.json', json.dumps(self.preview))
        observed = {key: grade[key] for key in ('model_engine', 'model_digest', 'projector_digest',
                    'context_length', 'runtime_profile_digest', 'reasoning_effort', 'verified_completions')}
        data = dict(source_scope='working-tree-build-inputs-v1', sources={'source.rs': 'b'*64},
                    engine='Strata', model=admission['model'], digest=admission['weights_sha256'],
                    complete=True, reported_model=admission['model'], verified_model=observed,
                    run=dict(exit_code=0, tests=dict(executed_tests=1, ignored_tests=0)),
                    native_result_sha256=corpus.sha(native), evaluation=grade, development_only=True,
                    model_entry_order_requested=False, detail_zoom_requested=False)

        def summarize(**changes):
            receipt = self.write('result.private.json', json.dumps(dict(data, **changes)))
            return panel.summarize(self.root / 'corpus.json', [receipt], 'development', self.root)

        result = summarize()
        self.assertEqual(result['runtime']['connection'], 'shared')
        self.assertEqual(result['counts']['verified_final_reviews'], 1)
        self.assertEqual(result['cases'][0]['strata']['generations'], admission['verified_completions'])
        failed = summarize(complete=False, evaluation=dict(status='ungraded', binding=grade['binding']))
        self.assertEqual(failed['counts']['harness_failures'], 1)
        self.assertIsNone(failed['runtime'])
        for change in (dict(development_only=False), dict(digest='f'*64), dict(model_unused=True),
                       dict(reported_model='another model'), dict(original_binding={}),
                       dict(detail_zoom_requested=True), dict(model_entry_order_requested=True),
                       dict(native_result_sha256='0'*64), dict(verified_model={})):
            with self.subTest(change=change), self.assertRaises(ValueError):
                summarize(**change)

    def test_zoom_summary_needs_original_and_its_own_bound_generation(self):
        admission = self.use_strata()
        data = b'\x89PNG\r\n\x1a\n\0\0\0\rIHDR' + (256).to_bytes(4) * 2
        (self.root / '0099.png').write_bytes(data)
        zoom = dict(image='0099.png', sha256=hashlib.sha256(data).hexdigest(),
                    layout='white_margin_2x', source_sha256=self.final_view['sha256'])
        self.summary['overview_image'] = zoom
        with self.assertRaisesRegex(ValueError, 'Unbound enlarged'):
            self.score()
        self.preview['rehearsal']['detail_zoom_enabled'] = True
        with self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()
        admission['frames'][-1].update(png_sha256=zoom['sha256'],
            image_base64_sha256=hashlib.sha256(base64.b64encode(data)).hexdigest())
        # A plausible image header and matching model hashes do not prove any pixels.
        with self.assertRaises(ValueError):
            self.score()

    @unittest.skipUnless(grouped_pixels_available(), 'Requires pinned Pillow for summary zoom')
    def test_zoom_summary_must_match_every_pixel_after_generation(self):
        from io import BytesIO
        from PIL import Image

        def png(name, size, rect, value):
            with Image.new('RGB', size, 'white') as frame:
                frame.paste(value, rect)
                buffer = BytesIO()
                frame.save(buffer, format='PNG')
            data = buffer.getvalue()
            (self.root / name).write_bytes(data)
            return hashlib.sha256(data).hexdigest()

        original = self.final_view['image']
        self.final_view['sha256'] = png(original, (640, 480), (20, 7, 100, 87), (0, 0, 0))
        admission = self.use_strata()
        self.preview['rehearsal']['detail_zoom_enabled'] = True
        zoom = dict(image='0099.png', layout='white_margin_2x', source_sha256=self.final_view['sha256'])
        self.summary['overview_image'] = zoom

        def bind(value):
            zoom['sha256'] = png(zoom['image'], (256, 256), (48, 48, 208, 208), value)
            encoded = base64.b64encode((self.root / zoom['image']).read_bytes())
            admission['frames'][-1].update(png_sha256=zoom['sha256'],
                                           image_base64_sha256=hashlib.sha256(encoded).hexdigest())

        bind((0, 0, 1))
        with self.assertRaisesRegex(ValueError, 'pixels differ'):
            self.score()
        bind((0, 0, 0))
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        self.preview['rehearsal']['detail_zoom_enabled'] = False
        with self.assertRaisesRegex(ValueError, 'Unbound enlarged'):
            self.score()
        zoom['selection'] = 'automatic'
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        for field in ('source_sha256', 'layout', 'image', 'selection'):
            with self.subTest(field=field), patch.dict(zoom, {field: self.final_view['image']}), self.assertRaises(ValueError):
                self.score()

    def test_section_context_needs_its_own_image_generation_and_current_view(self):
        admission = self.use_strata()
        self.views[0]['schema_sha256'] = '4' * 64
        image = dict(image=self.views[0]['image'], sha256=self.views[0]['sha256'])
        plan = dict(view=1, schema_sha256='4' * 64, observation={}, decision_image=image)
        self.preview['rehearsal']['navigation_plans'] = [plan]
        with self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()
        frames = admission['frames']
        frames.append(dict(frames[1], sequence=len(frames) + 1))
        admission['verified_completions'] += 1
        admission['image_tokens'] += 64
        admission['prompt_tokens'] += 150
        admission['decode_timing']['tokens'] += 20
        admission['decode_timing']['reasoning_tokens'] += 10
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        changed = dict(id=1, eligible=True, disabled_before_entry=True, label='Overview')
        plan['controls'] = [changed]
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        for invalid in ([changed, changed], [dict(changed, eligible=False)], [dict(changed, id=True)],
                        [dict(changed, disabled_before_entry=1)], [dict(changed, label='')]):
            with patch.dict(plan, controls=invalid), self.assertRaisesRegex(ValueError, 'Unverified navigation'):
                self.score()
        with patch.dict(self.fields[0], native_verified=False), self.assertRaises(ValueError):
            self.score()
        for invalid in ([plan, plan], [dict(plan, view=True)], [dict(plan, schema_sha256='7' * 64)],
                        [dict(plan, decision_image=dict(image, sha256='9' * 64))]):
            self.preview['rehearsal']['navigation_plans'] = invalid
            with self.assertRaises(ValueError):
                self.score()

    def test_recovered_image_retains_discarded_tokens_and_never_credits_an_extra_read(self):
        admission = self.use_strata()
        frame = admission['frames'][-1]
        recovery = {k: frame[k] for k in ('sequence', 'png_sha256', 'image_tokens', 'rendered_sha256')}
        recovery.update(prompt_tokens=150, tokens=8192, period=721, repeated_tail=5091,
                        prefill_ms=100, elapsed_ms=200, retry_sampling=corpus.rehearsal_sampling(137))
        frame['recovery'] = recovery
        with self.assertRaises(ValueError):
            self.score()
        admission['recoveries'] = [recovery]
        # An archived greedy retry can still be checked in isolation, but
        # must never receive credit as a native saved-sampler generation.
        with self.assertRaisesRegex(ValueError, 'outside greedy'):
            self.score()
        with patch.dict(admission, sampling={'temperature': 0}):
            images = corpus.strata_frames(admission)
            self.assertEqual(sum(images.values()), len(admission['frames']) - 1)
        for key, bad in [('period', 0), ('period', 2000), ('repeated_tail', 4096),
                         ('tokens', 8191), ('png_sha256', '0' * 64), ('sequence', True),
                         ('elapsed_ms', -1), ('retry_sampling', corpus.rehearsal_sampling(1))]:
            with patch.dict(recovery, {key: bad}), self.assertRaises(ValueError):
                corpus.check_image_recovery(frame)

    def test_seed_cannot_replace_the_saved_sampler_even_with_matching_digests(self):
        def grade(seed):
            return corpus.evaluate_saved_preview(self.bind(), self.preview, evidence_root=self.root,
                                                 strata_seed=seed)
        admission = self.use_strata()
        for seed in (False, 0, -1, 2**32, '42', 42):
            with self.assertRaises(ValueError):
                grade(seed)
        admission['sampling'] = corpus.rehearsal_sampling(42)
        with self.assertRaises(ValueError):
            grade(42)
        digest = corpus.strata_rehearsal_digest(corpus.strata_assets(), 42)
        admission['profile_sha256'] = digest
        with self.assertRaises(ValueError):
            grade(42)
        self.preview['rehearsal']['vision_model']['profile_sha256'] = digest
        with self.assertRaisesRegex(ValueError, 'sampling override'):
            grade(42)
        for seed in (None, 43):
            with self.assertRaises(ValueError):
                grade(seed)
        admission['sampling']['top_k'] = 1
        with self.assertRaises(ValueError):
            grade(42)

    def test_model_order_requires_one_matching_view_and_preserves_every_entry(self):
        keys = [dict(label=label, sections=['Location']) for label in ('City', 'Country')]
        controls = [dict(origin='https://fixture.invalid', sections=key['sections'],
                         logical=dict(schema=1, document_url='https://fixture.invalid/apply',
                                      selector='#' + key['label'], scopes=[])) for key in keys]
        view = dict(schema_sha256='1' * 64, fields=[
            dict(label='Location — ' + key['label'], label_truncated=False,
                 control=control) for key, control in zip(keys, controls)])
        plan = dict(view=1, schema_sha256='1' * 64, offered=keys, order=[2, 1], image_base64_sha256='2' * 64)
        facts = dict(view=1, schema_sha256='1' * 64, entry_plan=plan)
        rows = [dict(view=1, summary_key=key, status='visually_matched', native_verified=True, control=control)
                for key, control in zip(reversed(keys), reversed(controls))]
        run = dict(fact_plans=[facts], fields=rows, halted=True)

        def grade():
            return corpus.check_entry_orders(run, [view], lambda current: '2' * 64 if current == view else '')

        self.assertEqual(grade(), dict(model_ordered_views=1, reordered_prefix_views=1,
                                       planned_entries=2, attempted_plan_entries=2,
                                       verified_plan_entries=2, discarded_after_refresh=0))
        with patch.dict(plan, order=[1, 2]), patch.dict(run, fields=rows[::-1]):
            self.assertEqual(grade()['reordered_prefix_views'], 0)
        for key, bad in [('order', [1, 2]), ('order', [2, True]), ('order', [2, 2]),
                         ('offered', [keys[0], keys[0]]), ('schema_sha256', '3' * 64),
                         ('image_base64_sha256', '4' * 64), ('review_reason', 'deferred')]:
            with patch.dict(plan, {key: bad}), self.assertRaises(ValueError):
                grade()
        with patch.dict(view['fields'][0], label='Missing'), self.assertRaises(ValueError):
            grade()
        # A matching caption is insufficient if the execution receipt names a sibling control.
        with patch.dict(rows[0], control=controls[0]), self.assertRaises(ValueError):
            grade()
        with patch.dict(view['fields'][0], control=controls[1]), self.assertRaises(ValueError):
            grade()
        with patch.dict(rows[0], caused_reinspection=True), self.assertRaises(ValueError):
            grade()
        with patch.dict(run, fact_plans=[facts, facts]), self.assertRaises(ValueError):
            grade()
        with patch.dict(run, fields=rows[:1]):
            with self.assertRaises(ValueError):
                grade()
            with patch.dict(rows[0], caused_reinspection=True):
                self.assertEqual(grade(), dict(model_ordered_views=1, reordered_prefix_views=1,
                                               planned_entries=2, attempted_plan_entries=1,
                                               verified_plan_entries=1, discarded_after_refresh=1))
            with patch.dict(rows[0], status='before_entry_review_required', native_verified=False):
                counts = grade()
                self.assertEqual(counts['verified_plan_entries'], 0)
                self.assertEqual(counts['discarded_after_refresh'], 0)
        third = dict(label='District', sections=['Location'])
        extra = dict(label='Location — District', label_truncated=False,
                     control=dict(controls[0], logical=dict(controls[0]['logical'], selector='#district')))
        with (patch.dict(plan, offered=[*keys, third], order=[1, 3, 2]),
              patch.dict(view, fields=[*view['fields'], extra]),
              patch.dict(run, fields=[dict(rows[1], caused_reinspection=True)])):
            self.assertEqual(grade()['reordered_prefix_views'], 0)
            self.assertEqual(grade()['discarded_after_refresh'], 2)

    def test_strata_journey_is_development_only(self):
        admission = self.use_strata()
        grade = self.score()
        self.assertEqual(grade['workflow_completion'], 'verified_declared_final_review')
        self.assertIs(grade['development_only'], True)
        self.assertEqual(grade['model_engine'], 'Strata')
        with self.assertRaises(ValueError):
            corpus.model_evidence(admission)
        with self.assertRaises(ValueError):
            corpus.evaluate_case(self.bind(), self.preview['rehearsal'], admission, evidence_root=self.root)

    def test_independent_muse_binds_actual_profile_original_candidate_and_purpose(self):
        admission = self.use_strata()
        candidate = self.write('rehearsal-candidate.json', '{"schema":3,"contacts":{},"history":"checked"}')
        self.case['candidate_snapshot_sha256'] = corpus.sha(candidate)
        path = self.write('corpus.json', json.dumps(dict(schema=6, corpus_id='study', revision=1, cases=[self.case])))
        bound = corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=candidate)
        self.preview['rehearsal']['candidate_source'] = dict(profile_sha256=self.case['profile_sha256'],
                                                            snapshot_sha256=corpus.sha(candidate))
        profile = admission['profile_sha256']

        def score(**kwargs):
            return corpus.evaluate_saved_preview(bound, self.preview, evidence_root=self.root, **kwargs)

        independent = dict(compiled_strata=True, held_out_profile=profile)
        grade = score(**independent)
        self.assertTrue(corpus.case_passed(grade))
        self.assertIs(grade['development_only'], False)
        self.assertIs(score(compiled_strata=True)['development_only'], True)
        for change in (dict(compiled_strata=False), dict(strata_seed=42), dict(held_out_profile='0' * 64)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                score(**{**independent, **change})
        for obj, change in ((admission, dict(profile_sha256='1' * 64)), (admission, dict(reasoning_effort='high')),
                            (bound['partition_counts'], dict(development=1)), (bound['case'], dict(used_for_tuning=True)),
                            (bound['case'], dict(source_kind='saved_public'))):
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                score(**independent)

    def test_strata_compiled_grade_needs_explicit_development_identity(self):
        self.use_strata()
        binding = self.bind()
        terminal = dict(attempt_id='a' * 32, result=dict(preview=self.preview))
        with (patch.object(preparation, 'archive_record', return_value=self.root.parent),
              patch.object(preparation, 'evaluate_saved_preview', return_value=self.score()),
              patch.dict(binding['case'], partition='development', source_kind='fictional')):
            self.assertTrue(panel.grade_frozen_case(self.root, binding, terminal, strata=True)['passed'])
            self.assertFalse(panel.grade_frozen_case(self.root, binding, terminal)['passed'])
            for change in (dict(partition='held_out'), dict(source_kind='public')):
                with patch.dict(binding['case'], change), self.assertRaises(ValueError):
                    panel.grade_frozen_case(self.root, binding, terminal, strata=True)

    def test_strata_rejects_stale_profile_frames_and_unread_images(self):
        for key, value in [('profile_sha256', 'a' * 64), ('engine_sha256', '0' * 64),
                           ('sampling', {'temperature': False}), ('stopped', 1), ('session_closed', False),
                           ('context_tokens', 32768), ('prompt_tokens', 1), ('image_tokens', 0),
                           ('verified_completions', True), ('invalid_completions', 1)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.use_strata()[key] = value
                self.score()
        for key, value in [('sequence', True), ('reasoning_tokens', 0), ('image_tokens', 1025),
                           ('png_sha256', '3' * 64), ('image_base64_sha256', 'e' * 64),
                           ('rendered_sha256', None), ('task', 'contact_intent')]:
            with self.subTest(frame=key), self.assertRaises(ValueError):
                self.use_strata()['frames'][-1][key] = value
                self.score()
        self.use_strata()
        self.fields[0]['focused_image'] = self.views[0]
        with self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()

    def test_scoped_neighbor_requires_two_consistent_reads_and_native_identity(self):
        field = dict(label='Second — Address', native_value='Example', summary_key=dict(label='Address', sections=['Second']))
        bare = dict(label='Address', visible_value='Example')
        full = dict(bare, label=field['label'])
        row = dict(label=field['label'], expected='Example', status='unobserved')
        check = dict(scope='same_native_field_detail', native_associated_detail_required=True,
                     value_mode='literal_readback', same_value_neighbor=True)
        read = dict(initial_review=dict(observations=[bare, full], comparisons=[row], observation_limit_reached=False),
                    observations=[full], comparisons=[dict(row, status='matches_transcription')],
                    literal_observations=dict(observations=[dict(bare, sections=['Second'])]))
        for _ in range(2):
            corpus.check_neighbor_readback(field, read, check)
            read['initial_review']['observations'].reverse()
        for key in check:
            with self.subTest(key=key), self.assertRaises(ValueError):
                corpus.check_neighbor_readback(field, read, {k: v for k, v in check.items() if k != key})
        for rows in [[bare, bare], [full, full], [full, bare, bare], [full, dict(bare, visible_value='Wrong')]]:
            with self.assertRaises(ValueError):
                corpus.check_neighbor_readback(field, dict(read, initial_review=dict(read['initial_review'], observations=rows)), check)
        for key, value in [('sections', ['First']), ('visible_value', 'Wrong'), ('label', 'Other')]:
            with self.assertRaises(ValueError):
                wrong = copy.deepcopy(read)
                wrong['literal_observations']['observations'][0][key] = value
                corpus.check_neighbor_readback(field, wrong, check)

        separated = dict(check, image_layout='separated_text_pixels')
        del separated['same_value_neighbor']
        focused = dict(field, kind='text', focused_image={'image': '0002.png'})
        overview = read['initial_review']
        overview['observations'] = [dict(label='Location', visible_value='Elsewhere'), bare]
        corpus.check_neighbor_readback(focused, read, separated)
        with self.assertRaises(ValueError):
            corpus.check_neighbor_readback(field, read, separated)
        with self.assertRaises(ValueError):
            corpus.check_neighbor_readback(focused, read, check)
        for extra in [bare, full, dict(bare, label='Other — Address')]:
            with patch.dict(overview, observations=overview['observations'] + [extra]), self.assertRaises(ValueError):
                corpus.check_neighbor_readback(focused, read, separated)

        enlarged = dict(separated, image_layout='single_text_pixels_2x')
        overview['observations'] = [dict(bare, label='Clipped titl — Address')]
        corpus.check_neighbor_readback(focused, read, enlarged)
        for rows in ([bare, bare], [], [full], [dict(bare, visible_value='Wrong')],
                     [dict(bare, label='Unrelated')]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                corpus.check_neighbor_readback(focused, dict(read, initial_review=dict(overview, observations=rows)),
                                               enlarged)
        wrong = copy.deepcopy(read)
        wrong['literal_observations']['observations'][0]['sections'] = ['First']
        with self.assertRaises(ValueError):
            corpus.check_neighbor_readback(focused, wrong, enlarged)

    def test_pre_entry_requires_a_separate_read_bound_to_each_scoped_target(self):
        self.use_strata()
        gate = self.preview['rehearsal']['visual_gate']
        first, second = gate['targets']
        for targets in [[second], [first, first], [first, dict(second, phase='before_section')],
                        [dict(first, view=True), second], [dict(first, status='stopped'), second],
                        [dict(first, kind='select'), second], [dict(first, transcription={}), second]]:
            with patch.dict(gate, targets=targets), self.assertRaises(ValueError):
                self.score()
        proof = first['transcription']
        with patch.dict(proof, initial_review={}, coverage_recheck=dict(scope='same_immutable_image',
                        attempts=2, overlap_conflict=False, status='complete')):
            with self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
                self.score()
        with patch.dict(gate, available=False), self.assertRaises(ValueError):
            self.score()

    def test_paired_control_needs_both_images_and_an_exact_native_caption(self):
        self.use_strata()
        run = self.preview['rehearsal']
        target = run['visual_gate']['targets'][0]
        label = 'Work — City'
        key = dict(sections=['Work'], label='City')
        self.fields[0].update(label=label, summary_key=key)
        full = dict(label=label, visible_value='text')
        bare = dict(label='City', visible_value='text')
        button = dict(label='Review', visible_value='button')
        comparison = dict(label=label, expected='text', status='matches_transcription')
        initial = dict(observations=[bare, full, button], observation_limit_reached=False,
                       comparisons=[dict(comparison, status='unobserved')])
        focused = dict(view='separated_pixels', sections_match=True, scope_valid=True,
                       observed=dict(observations=[dict(key, control_type='text')]))
        check = dict(scope='same_native_target_detail', paired_control=True, status='complete', attempts=2,
                     overlap_conflict=False, native_associated_detail_required=True)
        target.update(label=label, detail_image=target['image'], detail_sha256=target['sha256'],
                      focused_image=dict(image='0999.png'))
        proof = target['transcription']
        proof.update(comparisons=[comparison], observations=[full], initial_review=initial,
                     focused_control_read=focused, coverage_recheck=check)
        reads = []
        corpus.check_entry_targets(run, reads.append, self.root)
        self.assertEqual(reads[:2], [target, target['focused_image']])
        for obj, change in [(focused, dict(view='native_detail')), (focused, dict(sections_match=False)),
                            (focused, dict(scope_valid=False)), (check, dict(paired_control=False)),
                            (check, dict(native_associated_detail_required=False)),
                            (initial, dict(observations=[full, full])), (initial, dict(observation_limit_reached=True)),
                            (initial, dict(observations=[bare, full, dict(button, label='City')])),
                            (proof, dict(observations=[bare])),
                            (self.fields[0], dict(summary_key=dict(key, sections=['Home']))),
                            (focused, dict(observed=dict(observations=[dict(key, control_type='select')])))]:
            with patch.dict(obj, change), self.assertRaises(ValueError):
                corpus.check_entry_targets(run, lambda _: None, self.root)

    def test_pre_entry_preserves_native_number_type_and_unique_file_group(self):
        self.use_strata()
        targets = self.preview['rehearsal']['visual_gate']['targets']
        record = targets[1]
        proof = record['transcription']
        comparison = proof['comparisons'][0]
        label = 'Documents — CV'
        record['label'] = self.fields[1]['label'] = label
        comparison.update(label=label, status='unobserved')
        group = dict(label='Documents', comparisons=[dict(label='Documents', expected='file',
                                                          status='matches_transcription')])
        proof['native_file_group_review'] = group
        for kind in ('number', 'month'):
            with patch.dict(self.fields[0], kind=kind):
                reads = []
                corpus.check_entry_targets(self.preview['rehearsal'], reads.append, self.root)
                self.assertEqual(reads, targets)
        with patch.dict(group, label='Other'), self.assertRaises(ValueError):
            corpus.check_entry_targets(self.preview['rehearsal'], lambda _: None, self.root)

    def test_zoom_credit_requires_a_bounded_aligned_focused_read_even_on_abstention(self):
        self.use_strata()
        first = self.preview['rehearsal']['visual_gate']['targets'][0]
        first.update(status='visual_unobserved', detail_image=first['image'], detail_sha256=first['sha256'],
                     focused_image=dict(image='0999.png'))
        first['transcription'].update(focused_control_read=dict(view='separated_pixels_2x'), initial_review={},
            coverage_recheck=dict(scope='same_native_target_detail', attempts=2, overlap_conflict=False, status='complete'))
        run = dict(fields=[], visual_gate=dict(required=True, available=True, targets=[first]))
        for width, height, eligible in [(1728, 576, True), (1728, 640, False), (1729, 576, False), (0, 0, False)]:
            header = b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR' + width.to_bytes(4) + height.to_bytes(4)
            with patch.object(corpus, 'retained_image', return_value=header):
                reads = []
                if eligible:
                    self.assertEqual(corpus.check_entry_targets(run, reads.append, self.root), 1)
                    self.assertEqual(reads, [first, first['focused_image']])
                else:
                    with self.assertRaises(ValueError):
                        corpus.check_entry_targets(run, reads.append, self.root)

    def grouped_text_readback(self):
        """Create a Greek grouped control and two independent retained reads."""
        import struct
        import zlib

        def image(name, width, height, color=b'\x80'):
            def chunk(tag, data):
                return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data))
            header = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)
            pixels = (b'\0' + color * (3 * width)) * height
            data = (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header)
                    + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b''))
            (self.root / name).write_bytes(data)
            return hashlib.sha256(data).hexdigest()

        field = self.fields[0]
        key = field['summary_key']
        key['sections'][0] = 'Τρέχουσα διεύθυνση'
        key['label'] = 'Πόλη'
        label, value = 'Τρέχουσα διεύθυνση — Πόλη', 'Καλαμάτα'
        self.case['expected_fields'][0].update(label=label, expected=dict(value=value))
        self.case['workflow']['terminal']['rows'][0]['value'] = value
        self.views[0]['fields'][0]['label'] = label
        self.summary['visual']['observations'][0].update(key, visible_value=value)
        self.summary['native_rows'][0]['answer']['value'] = value
        raw = dict(copy.deepcopy(key), visible_value=value)
        full = dict(label=label, visible_value=value)
        comparison = dict(label=label, expected=value, status='matches_transcription')
        other = dict(label='Χώρα', visible_value='Ελλάδα')
        initial = dict(observations=[full, other], comparisons=[comparison], observation_limit_reached=False)
        check = dict(image_layout='matched_text_pixels_1x', scope='same_native_field_detail',
                     native_associated_detail_required=True, value_mode='literal_readback',
                     attempts=2, overlap_conflict=False, status='complete')
        regions = dict(captions=[[0, 0, .5, .25]], control=[0, .5, 1, .75])
        proof = dict(initial_review=initial, observations=[full], comparisons=[comparison],
                     literal_observations=dict(observations=[raw]), coverage_recheck=check,
                     bound_text_regions=regions, observation_limit_reached=False)
        focused = dict(image='0061.png', sha256=image('0061.png', 608, 288), label_bounds=[0, .25, .5, .5])
        field.update(label=label, native_value=value, intended_value=value, value_comparison='exact',
                     detail_image='0060.png', detail_sha256=image('0060.png', 560, 256),
                     focused_image=focused, transcription=proof)
        # Native capture assigns a new number even when the image is unchanged.
        # The first field's entry and associated detail intentionally match.
        self.views[0]['sha256'] = image(self.views[0]['image'], 560, 256)
        for index, (entry, view) in enumerate(zip(self.fields, self.views), 50):
            name = f'{index:04}.png'
            (self.root / name).write_bytes((self.root / view['image']).read_bytes())
            entry.update(image=name, sha256=view['sha256'])
        admission = self.use_strata()
        rehearsal = self.preview['rehearsal']
        rehearsal.update(grouped_readback_enabled=True, detail_zoom_enabled=False)
        encoded = base64.b64encode((self.root / focused['image']).read_bytes())
        frames = admission['frames']
        frames.insert(4, dict(frames[3], image_tokens=210, usage=dict(frames[3]['usage'], prompt_tokens=300),
                              png_sha256=focused['sha256'], image_base64_sha256=hashlib.sha256(encoded).hexdigest()))
        for i, frame in enumerate(frames, 1):
            frame['sequence'] = i
        admission['verified_completions'] += 1
        admission['prompt_tokens'] += 300
        admission['image_tokens'] += 210
        admission['decode_timing']['tokens'] += 20
        admission['decode_timing']['reasoning_tokens'] += 10
        return field, proof, check, image

    def test_grouped_and_retained_screenshot_names_follow_the_recorders_sequence(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ('0001.png', '9999.png', '10000.png', '4294967295.png'):
                data = name.encode()
                (root / name).write_bytes(data)
                row = dict(image=name, sha256=hashlib.sha256(data).hexdigest())
                corpus.check_grouped_capture_names([], [row])
                self.assertEqual(corpus.retained_image(row, root), data)
            for name in (None, '0000.png', '123.png', '00001.png', '4294967296.png',
                         '٠٠٠١.png', '0012.png\n', '../0001.png'):
                with self.subTest(name=name), self.assertRaises(ValueError):
                    corpus.check_grouped_capture_names([], [dict(image=name)])

    @unittest.skipUnless(grouped_pixels_available(), 'Requires pinned Pillow for grouped readback')
    def test_grouped_capture_numbers_are_unique_even_with_identical_pixels(self):
        field, _, _, _ = self.grouped_text_readback()
        self.assertEqual(field['sha256'], field['detail_sha256'])
        self.assertNotEqual(field['image'], field['detail_image'])
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        for alias in (field['image'], self.views[0]['image']):
            with (self.subTest(alias=alias), patch.dict(field, detail_image=alias),
                  self.assertRaisesRegex(ValueError, 'repeated grouped review screenshot')):
                self.score()

    @unittest.skipUnless(grouped_pixels_available(), 'Requires pinned Pillow for grouped readback')
    def test_grouped_text_readback_needs_exact_native_scope_and_two_independent_reads(self):
        field, proof, check, image = self.grouped_text_readback()
        rehearsal = self.preview['rehearsal']
        raw = proof['literal_observations']['observations'][0]
        initial = proof['initial_review']
        full, other = initial['observations']
        value = field['native_value']
        regions, focused = proof['bound_text_regions'], field['focused_image']
        with patch.dict(rehearsal, grouped_readback_enabled=False), self.assertRaisesRegex(ValueError, 'Unexpected matched'):
            self.score()
        frame = self.preview['model_admission']['frames'][4]
        with patch.dict(frame, png_sha256='0' * 64), self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()
        result = self.score()
        self.assertEqual(result['workflow_completion'], 'verified_declared_final_review')
        self.assertEqual(result['matched_text_readbacks'], 1)
        self.assertNotIn('enlarged_readbacks', result)
        with patch.dict(self.case['expected_fields'][0]['expected'], value='Άλλη πόλη'):
            self.assertEqual(self.score()['workflow_completion'], 'not_qualified')
        # A replacement source with an updated hash and matching dimensions
        # cannot establish the exact pixels actually sent to the model.
        changed = dict(detail_image='0065.png', detail_sha256=image('0065.png', 560, 256, b'\x81'))
        with patch.dict(field, changed), self.assertRaisesRegex(ValueError, 'pixels differ'):
            self.score()

        for obj, change in (
                (rehearsal, dict(grouped_readback_enabled=1)), (rehearsal, dict(detail_zoom_enabled=True)),
                (check, dict(status='failed')), (check, dict(attempts=True)), (check, dict(same_value_neighbor=True)),
                (check, dict(overlap_conflict=True)), (check, dict(scope='same_immutable_image')),
                (check, dict(image_layout='separated_text_pixels')), (check, dict(image_layout='single_text_pixels_2x')),
                (field, dict(value_comparison=corpus.PHONE_COMPARISON)), (field, dict(intended_value='Other')),
                (field['control'], dict(sections=['Άλλο'])), (field, dict(horizontal_input={})),
                (raw, dict(sections=['Τρέχουσα διεύθυνση '])), (raw, dict(label='Πολη')),
                (raw, dict(visible_value='Καλαματα')), (proof, dict(literal_observations=dict(observations=[raw, raw]))),
                (proof, dict(observations=[other])), (proof, dict(comparisons=[])),
                (initial, dict(observation_limit_reached=True)), (initial, dict(comparisons=[])),
                (initial, dict(observations=[full])), (initial, dict(observations=[full, dict(other, label='Πόλη')])),
                (initial, dict(observations=[full, dict(other, visible_value=value)])),
                (initial, dict(observations=[full, dict(other, label='Άλλη — Πόλη')])),
                (initial, dict(observations=[full, dict(other, label='Άλλη — ΠΌΛΗ')])),
                (initial, dict(observations=[full, dict(other, label='Άλλη—Πόλη')])),
                (initial, dict(observations=[full, dict(other, label='Άλλη —\u00a0Πόλη ')])),
                (initial, dict(observations=[dict(full, label=full['label'].lower()), other])),
                (regions, dict(captions=[])), (regions, dict(control=[0, .5, True, .75])),
                (regions, dict(control=[0, .499, 1, .75])), (focused, dict(label_bounds=[0, -1, 1, .5])),
                (field, dict(detail_sha256='0' * 64)), (focused, dict(sha256='0' * 64)),
                (focused, dict(image='0062.png', sha256=image('0062.png', 640, 288)))):
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                self.score()

        for w, h, out_w, out_h in ((16, 16, 64, 128), (1024, 1024, 1088, 864)):
            source = dict(detail_image='0063.png', detail_sha256=image('0063.png', w, h))
            canvas = dict(image='0064.png', sha256=image('0064.png', out_w, out_h))
            with (self.subTest(size=(w, h)), patch.dict(field, source), patch.dict(focused, canvas),
                  self.assertRaisesRegex(ValueError, 'Invalid matched text canvas')):
                self.score()

    def test_grouped_failure_still_requires_exact_initial_match_and_verified_owner(self):
        field, proof, check, _ = self.grouped_text_readback()
        initial = proof['initial_review']
        full, other = initial['observations']
        exact = proof['literal_observations']
        # Native failure reports retain the initial observations, including
        # their successful comparisons. Only the literal reading failed.
        reason = 'The detail did not verify the exact section, label and value'
        field.update(status='visual_review_failed', review_reason=reason)
        check['status'] = 'failed'
        proof.update(initial, failure_reason=reason, literal_observations=dict(observations=[]))
        target = self.preview['rehearsal']['visual_gate']['targets'][0]
        view = self.views[0]
        for obj, change in (
                (target, dict(status='visual_unobserved')), (target, dict(view=3)),
                (view, dict(fields=view['fields'] * 2)), (field, dict(native_verified=False)),
                (field, dict(native_value='Other')), (field, dict(status='before_entry_review_required')),
                (check, dict(status='complete')), (proof, dict(failure_reason='')), (field, dict(review_reason='Changed')),
                (proof, dict(literal_observations=exact)), (proof, dict(observations=[full])),
                (initial, dict(observations=[full, dict(other, visible_value=field['native_value'])])),
                (initial, dict(observations=[full, dict(other, label='Άλλη — Πόλη')]))):
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                self.score()
        if not grouped_pixels_available():
            with self.assertRaises(ValueError):
                self.score()
            return
        frame = self.preview['model_admission']['frames'][4]
        with patch.dict(frame, png_sha256='0' * 64), self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()
        wrong = dict(exact['observations'][0], visible_value='Καλαματα')
        for status, read, raw in (('visual_review_failed', 'failed', dict(observations=[])),
                                  ('visual_review_failed', 'failed', dict(observations=[wrong])),
                                  ('visual_review_failed', 'failed', None),
                                  ('visual_unavailable', 'stopped', None)):
            field['status'], check['status'], proof['literal_observations'] = status, read, raw
            with self.subTest(status=status, raw=raw):
                result = self.score()
                self.assertEqual(result['matched_text_readbacks'], 1)
                self.assertEqual(result['fields']['unverified_entries'], 1)
                self.assertEqual(result['workflow_completion'], 'not_qualified')

    def test_strata_second_read_requires_distinct_generation_and_retained_detail(self):
        admission = self.use_strata()
        field = self.fields[0]
        check = dict(scope='same_immutable_image', attempts=2, overlap_conflict=False, status='complete')
        field['transcription'] = dict(initial_review={}, coverage_recheck=check)
        with self.assertRaisesRegex(ValueError, 'Missing Strata generation'):
            self.score()
        frames = admission['frames']
        frames.insert(2, copy.deepcopy(frames[1]))
        for i, frame in enumerate(frames, 1):
            frame['sequence'] = i
        admission['verified_completions'] += 1
        admission['prompt_tokens'] += 150
        admission['image_tokens'] += 64
        admission['decode_timing']['tokens'] += 20
        admission['decode_timing']['reasoning_tokens'] += 10
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        check['scope'] = 'same_native_field_detail'
        with self.assertRaisesRegex(ValueError, 'Missing retained'):
            self.score()
        field.update(detail_image=field['image'], detail_sha256=field['sha256'])
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        check['overlap_conflict'] = True
        with self.assertRaisesRegex(ValueError, 'Incomplete Strata field recheck'):
            self.score()

    def test_heading_reuse_requires_an_earlier_independent_read_of_the_same_region(self):
        native = self.summary['native_rows']
        native[1]['answer']['key']['sections'] = ['Step 1']
        details = []
        for row, item in enumerate(native, 1):
            image = dict(part='heading', sha256='d' * 64, visual={'heading': 'Step 1'},
                         capture_mode='viewport', viewport=[0, 0, 800, 600, 1],
                         clip={'x': 10, 'y': 10, 'width': 200, 'height': 32})
            details.append(dict(row=row, key=item['answer']['key'], images=[image]))
        second = details[1]['images'][0]
        second['reused_from_row'] = 1
        corpus.check_heading_reuse(details, native)
        for key, value in [('reused_from_row', True), ('reused_from_row', 2),
                           ('capture_mode', 'document'), ('clip', {}), ('sha256', 'e' * 64),
                           ('viewport', [0, 2, 800, 600, 1]), ('part', 'answer'),
                           ('visual', {'heading': 'Step 2'})]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                changed = copy.deepcopy(details)
                changed[1]['images'][0][key] = value
                corpus.check_heading_reuse(changed, native)
        with self.assertRaises(ValueError):
            corpus.check_heading_reuse(details[::-1], native)
        with self.assertRaises(ValueError):
            corpus.check_heading_reuse([details[0], details[0]], native)

    def test_missing_receipts_do_not_bypass_frozen_corpus_validation(self):
        self.bind()
        path = self.root / 'corpus.json'
        data = json.loads(path.read_bytes())
        invalid = copy.deepcopy(self.case)
        invalid.update(id='unrun', family='other', partition='development', input_manifest_sha256='f' * 64)
        invalid['expected_fields'][0]['required'] = 1
        data['cases'].append(invalid)
        path.write_text(json.dumps(data), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'required flag'):
            panel.summarize(path, [], 'held_out', self.root)
        path.write_text('{"schema":4,' + json.dumps(data)[1:], encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'Duplicate corpus JSON key'):
            panel.summarize(path, [], 'held_out', self.root)

    def test_success_flags_cannot_replace_or_override_visual_answers(self):
        baseline = self.summary['visual']['observations']
        for observations in (None, [], baseline[:1], baseline + baseline[:1],
                             [dict(baseline[0], visible_value='other@example.invalid'), baseline[1]],
                             [baseline[0], dict(baseline[1], sections=['Step 1'])],
                             [baseline[0], dict(baseline[1], visible_value='Fictional.pdf')]):
            with self.subTest(observations=observations):
                self.summary['visual']['observations'] = observations
                result = self.score()
                self.assertFalse(corpus.case_passed(result))
                self.assertTrue(result['journey']['false_ready'])
        self.summary['visual']['observations'] = [dict(baseline[0], label=' EMAIL '), baseline[1]]
        self.assertTrue(corpus.case_passed(self.score()))
        self.summary['native_rows'][0]['in_image'] = False
        self.assertTrue(self.score()['journey']['false_ready'])

    def test_compact_summary_requires_original_and_reading_copy_with_final_phases(self):
        source = self.write('0048.png', 'original')
        compact = self.write('0049.png', 'compact')
        summary = dict(scope='offline_saved_summary', document_phase={'phase': 'final_review'},
                       visual={'phase': 'final_review'}, document_image=dict(scope='scrolling_root', width=81, height=540),
                       reading_image=dict(image=compact.name, sha256=corpus.sha(compact), layout='white_gap_v1',
                                          source_sha256=corpus.sha(source)))
        page = dict(kind='page', review_observation=True, image=source.name, sha256=corpus.sha(source),
                    final_summary=summary)
        seen = []

        def verify(view):
            corpus.check_compact_review(view, self.root, lambda ref, data: seen.append((ref['image'], data)))

        with patch.object(corpus, 'grouped_png_size', return_value=(81, 540)), \
                patch.object(corpus, 'verify_compact_pixels') as check:
            verify(page)
            check.assert_called_once_with(b'original', b'compact')
            self.assertEqual(seen, [(source.name, b'original'), (compact.name, b'compact')])
            seen.clear()
            for key, prop, value in [('visual', 'phase', 'other_screen'), ('document_phase', 'phase', 'unclear'),
                                     ('reading_image', 'layout', 'other'), ('reading_image', 'source_sha256', 'x'),
                                     ('reading_image', 'image', source.name), ('document_image', 'width', 80)]:
                with self.subTest(key=key, prop=prop), self.assertRaises(ValueError):
                    changed = copy.deepcopy(page)
                    changed['final_summary'][key][prop] = value
                    verify(changed)
            for bad in [dict(page, kind='frame'), dict(page, final_summary=dict(summary, overview_image={}))]:
                with self.assertRaises(ValueError):
                    verify(bad)
            self.assertEqual(seen, [])

    def test_wrong_section_reuse_is_false_ready_even_when_screenshot_hashes_match(self):
        image = self.write('0050.png', 'identical pixels')
        details = self.summary['detail_reads'] = []
        for row, item in enumerate(self.summary['native_rows'], 1):
            key = item['answer']['key']
            heading = dict(part='heading', image=image.name, sha256=corpus.sha(image),
                           visual={'heading': key['sections'][0]}, capture_mode='document',
                           viewport=None, clip={'x': 10, 'y': 10, 'width': 200, 'height': 32})
            answer_image = self.write(f'{50 + row:04}.png', f'answer {row}')
            answer = dict(part='answer', image=answer_image.name, sha256=corpus.sha(answer_image))
            observation = dict(label=key['label'], sections=[], visible_value=item['answer']['value'])
            item['in_image'] = False
            details.append(dict(row=row, key=key, images=[heading, answer], status='bound_observation',
                                visual={'observations': [observation]},
                                combined_observations=[dict(observation, sections=key['sections'])]))
        self.assertTrue(corpus.case_passed(self.score()))
        self.summary['visual']['observations'] = []
        self.assertTrue(corpus.case_passed(self.score()))
        for change in ('heading', 'value', 'merged', 'conflict'):
            with self.subTest(change=change):
                altered = copy.deepcopy(details)
                self.summary['detail_reads'] = altered
                if change == 'heading':
                    altered[0]['images'][0]['visual']['heading'] = 'Another person'
                elif change == 'value':
                    altered[0]['visual']['observations'][0]['visible_value'] = 'wrong'
                elif change == 'merged':
                    altered[0]['combined_observations'] = []
                else:
                    self.summary['visual']['observations'] = [dict(
                        altered[0]['combined_observations'][0], visible_value='wrong')]
                self.assertTrue(self.score()['journey']['false_ready'])
        self.summary['visual']['observations'] = []
        self.summary['detail_reads'] = details
        details[1]['images'][0]['reused_from_row'] = 1
        result = self.score()
        self.assertFalse(corpus.case_passed(result))
        self.assertTrue(result['journey']['false_ready'])
        self.assertIn('Reused heading differs from original evidence', result['journey']['issues'])

    def test_incomplete_preparation_archive_withholds_final_review(self):
        self.assertTrue(corpus.case_passed(self.score()))
        self.preview['preparation_archive'] = {'status': 'incomplete', 'error': 'Missing retained PDF'}
        result = self.score()
        self.assertFalse(corpus.case_passed(result))
        self.assertTrue(result['journey']['false_ready'])
        self.assertIn('Saved preparation archive was incomplete', result['journey']['issues'])

    def test_panel_normalizes_its_private_root_before_checking_files(self):
        self.add_section('name', 'Name', 'text', {'value': 'Fictional name'}, 'Fictional name')
        self.bind()
        child = self.root / 'child'
        child.mkdir()
        result = panel.summarize(self.root / 'corpus.json', [], 'held_out', child / '..')
        self.assertEqual(result['counts']['missing_receipts'], 1)
        with self.assertRaisesRegex(ValueError, 'under the private root'):
            panel.summarize(self.root / 'corpus.json', [], 'held_out', child)

    def test_fully_scored_panel_reports_two_sided_wilson_intervals(self):
        review = {'expected': 'final_review', 'outcome': 'verified_declared_final_review'}
        unqualified = dict(review, outcome='not_qualified')
        manual = {'expected': 'manual_review', 'outcome': 'verified_declared_manual_review'}
        for verified, expected in ((0, (0.0, 0.060172)), (54, (0.798505, 0.953357)),
                                   (60, (0.939828, 1.0))):
            with self.subTest(verified=verified):
                rows = [review] * verified + [unqualified] * (60 - verified) + [manual] * 24
                rates = panel.counts(rows)['final_review_rates']
                self.assertEqual(rates['eligible_planned'], {'denominator': 60, 'fraction': verified / 60})
                self.assertEqual(rates['eligible_scored'], rates['eligible_planned'])
                self.assertEqual(rates['all_received'], {'denominator': 84, 'fraction': verified / 84})
                interval = rates['eligible_wilson_95']
                self.assertAlmostEqual(interval['lower'], expected[0], places=6)
                self.assertAlmostEqual(interval['upper'], expected[1], places=6)

    def test_panel_regrades_native_proof_and_preserves_every_planned_case(self):
        manual_input = self.write('manual-source.json', '{"route":"manual"}')
        manual = dict(self.case, id='manual', family='document-gate', expected_fields=[],
                      input_manifest_sha256=corpus.sha(manual_input), workflow={'sections': [[]], 'terminal': {
                          'kind': 'manual_review', 'reason': 'page_needs_review',
                          'document_url_sha256': self.current, 'barriers': ['Sign-in required'],
                      }})
        missing = dict(self.case, id='missing', family='other-journey',
                       input_manifest_sha256='f' * 64)
        path = self.write('panel.json', json.dumps({
            'schema': 5, 'corpus_id': 'form-panel', 'revision': 1, 'cases': [self.case, manual, missing],
        }))
        complete = self.root / 'complete'
        images = complete / 'automatic-rehearsal/screenshots'
        images.mkdir(parents=True)
        for view in self.views:
            (images / view['image']).write_bytes((self.root / view['image']).read_bytes())
        admission = self.preview['model_admission']
        binding = corpus.bind_case(path, 'complete', self.manifest, self.profile)
        grade = corpus.evaluate_saved_preview(binding, self.preview, evidence_root=images)
        self.assertTrue(corpus.case_passed(grade))
        native_path = self.write('complete/automatic-rehearsal.private.json', json.dumps(self.preview))
        base = {'source_scope': 'working-tree-build-inputs-v1', 'sources': {'source.rs': 'a' * 64},
                'engine': 'llama.cpp', 'model': 'fictional-model', 'digest': 'd' * 64, 'complete': True,
                'reported_model': admission['model'], 'verified_model': corpus.model_evidence(admission),
                'run': {'exit_code': 0, 'tests': {'executed_tests': 1, 'ignored_tests': 0}},
                'native_result_sha256': corpus.sha(native_path)}
        receipt = self.write('complete/result.private.json', json.dumps(dict(base, evaluation=grade)))
        stopped = corpus.bind_case(path, 'manual', manual_input, self.profile)
        incomplete = self.write('early-stop.json', json.dumps(dict(
            base, complete=False, evaluation={'status': 'pending', 'binding': stopped},
        )))

        result = panel.summarize(path, [receipt, incomplete], 'held_out', self.root)
        self.assertEqual(result['counts']['planned'], 3)
        self.assertEqual(result['counts']['eligible_final_reviews'], 2)
        self.assertEqual(result['counts']['expected_manual_reviews'], 1)
        self.assertEqual(result['counts']['scored'], 1)
        self.assertEqual(result['counts']['verified_final_reviews'], 1)
        self.assertEqual(result['counts']['scored_fields']['verified_answerable'], 2)
        self.assertEqual(result['counts']['harness_failures'], 1)
        self.assertEqual(result['counts']['missing_receipts'], 1)
        self.assertEqual(result['by_family']['other-journey']['missing_receipts'], 1)
        rates = result['counts']['final_review_rates']
        self.assertEqual(rates['eligible_planned'], {'denominator': 2, 'fraction': 0.5})
        self.assertEqual(rates['eligible_scored'], {'denominator': 1, 'fraction': 1.0})
        self.assertEqual(rates['all_received'], {'denominator': 2, 'fraction': 0.5})
        self.assertIsNone(rates['eligible_wilson_95'])
        missing_rates = result['by_family']['other-journey']['final_review_rates']
        self.assertEqual(missing_rates['eligible_scored'], {'denominator': 0, 'fraction': None})
        self.assertIsNone(missing_rates['eligible_wilson_95'])
        self.write('early-stop.json', json.dumps(dict(
            base, evaluation={'status': 'pending', 'binding': stopped},
        )))
        self.assertEqual(panel.summarize(path, [receipt, incomplete], 'held_out', self.root)['counts']['harness_failures'], 1)
        interrupted = dict(
            base, complete=False, evaluation={'status': 'interrupted', 'binding': stopped},
            run={'exit_code': 1, 'interruption': {
                'reason': 'host_ram_reserve', 'owned_tree_drained': True,
            }},
        )
        self.write('early-stop.json', json.dumps(interrupted))
        interruptions = panel.summarize(path, [receipt, incomplete], 'held_out', self.root)
        self.assertEqual(interruptions['counts']['harness_failures'], 1)
        self.assertEqual(interruptions['counts']['interruptions'], {'host_ram_reserve': 1})
        self.assertEqual(interruptions['counts']['scored'], 1)
        self.assertEqual(interruptions['cases'][1]['owned_tree_drained'], True)
        self.write('early-stop.json', json.dumps(dict(interrupted, complete=True)))
        with self.assertRaisesRegex(ValueError, 'Interrupted receipt'):
            panel.summarize(path, [incomplete], 'held_out', self.root)

        with self.assertRaisesRegex(ValueError, 'repeats a case'):
            panel.summarize(path, [receipt, receipt], 'held_out', self.root)
        alternate = dict(base, digest='e' * 64, complete=False,
                         evaluation={'status': 'pending', 'binding': stopped})
        self.write('early-stop.json', json.dumps(alternate))
        with self.assertRaisesRegex(ValueError, 'different source or model'):
            panel.summarize(path, [receipt, incomplete], 'held_out', self.root)
        (images / self.final_view['image']).write_bytes(b'changed terminal attachment')
        with self.assertRaisesRegex(ValueError, 'Stored grade disagrees'):
            panel.summarize(path, [receipt], 'held_out', self.root)

    def test_whole_journey_uses_actual_native_rows_and_file_bytes(self):
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        self.summary['native_rows'][0]['answer']['value'] = 'different@example.invalid'
        result = self.score()
        self.assertTrue(result['field_gate_passed'])
        self.assertTrue(result['journey']['false_ready'])
        self.assertFalse(corpus.case_passed(result))
        self.summary['native_rows'][0]['answer']['value'] = 'candidate@example.invalid'
        self.summary['comparisons'][1]['attachment']['sha256'] = 'f' * 64
        self.assertFalse(corpus.case_passed(self.score()))
        self.final_view['final_review'] = False
        self.summary.update(status='pending_manual_review', matched_count=1, attachment_matched_count=0)
        self.summary['comparisons'][1].update(status='attachment_content_unverified', attachment={'status': 'unavailable'})
        result = self.score()
        self.assertIn('Final attachment contents did not match the independent expected digest', result['journey']['issues'])
        self.assertFalse(result['journey']['false_ready'])

    def test_llama_cpp_panel_rechecks_the_admitted_artifacts_and_lifecycle(self):
        admission = dict(native_admission('d' * 64), model='runtime-alias')
        self.preview['model_admission'] = admission
        grade = self.score()
        self.assertTrue(corpus.case_passed(grade))
        self.assertEqual(grade['model_engine'], 'llama.cpp')
        self.assertEqual(grade['context_length'], 65536)
        self.assertNotIn('model_load_mode', grade)
        admission['load_mode'] = 'none'
        grade = self.score()
        self.assertEqual(grade['model_load_mode'], 'none')
        launch = {'runtime_inventory_sha256': 'a' * 64, 'launch_args_sha256': 'b' * 64}
        observed = corpus.model_evidence({**admission, **launch})
        self.assertEqual({key: observed[key] for key in launch}, launch)
        for key in launch:
            with self.subTest(partial=key), self.assertRaises(ValueError):
                corpus.model_evidence({**admission, key: launch[key]})
            with self.subTest(malformed=key), self.assertRaises(ValueError):
                corpus.model_evidence({**admission, **launch, key: 'not-a-digest'})
        for field, invalid in [('projector_sha256', None), ('reasoning_effort', 'off'),
                               ('stopped', False), ('session_closed', 1), ('verified_completions', True),
                               ('load_mode', 'mmap'), ('load_mode', None)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                corpus.model_evidence({**admission, field: invalid})
        admission.update(launch)
        grade = self.score()
        images = self.root / 'automatic-rehearsal/screenshots'
        images.mkdir(parents=True)
        for view in self.views:
            (images / view['image']).write_bytes((self.root / view['image']).read_bytes())
        native = self.write('automatic-rehearsal.private.json', json.dumps(self.preview))
        receipt = {'source_scope': 'working-tree-build-inputs-v1', 'sources': {'source.rs': 'a' * 64},
                   'engine': 'llama.cpp', 'model': 'stored-model.gguf', 'digest': admission['weights_sha256'],
                   'reported_model': admission['model'], 'verified_model': corpus.model_evidence(admission),
                   'complete': True, 'native_result_sha256': corpus.sha(native), 'evaluation': grade,
                   'run': {'exit_code': 0, 'tests': {'executed_tests': 1, 'ignored_tests': 0}}}
        path = self.write('result.private.json', json.dumps(receipt))
        summary = panel.summarize(self.root / 'corpus.json', [path], 'held_out', self.root)
        self.assertEqual(summary['counts']['verified_final_reviews'], 1)
        self.assertEqual(summary['runtime']['profile_sha256'], admission['profile_sha256'])
        self.assertEqual(summary['runtime']['load_mode'], 'none')
        self.assertEqual({key: summary['runtime'][key] for key in launch}, launch)

        # A re-encoded controller receipt and native report still describe one run.
        native.write_text(json.dumps(self.preview, sort_keys=True, indent=2), encoding='utf-8')
        receipt['native_result_sha256'] = corpus.sha(native)
        rewritten = self.write('rewritten-receipt.private.json', json.dumps(receipt, sort_keys=True))
        duplicate = panel.summarize(self.root / 'corpus.json', [rewritten], 'held_out', self.root)
        with self.assertRaisesRegex(ValueError, 'share native evidence'):
            panel.compare_panels(summary, duplicate)

        receipt['verified_model']['projector_digest'] = 'a' * 64
        self.write(path.name, json.dumps(receipt))
        with self.assertRaisesRegex(ValueError, 'profile differs'):
            panel.summarize(self.root / 'corpus.json', [path], 'held_out', self.root)

    def test_native_panel_rejects_different_launch_options_with_the_same_profile(self):
        second = dict(self.case, id='second', family='other-layout')
        path = self.write('pair.json', json.dumps({'schema': 5, 'revision': 1, 'corpus_id': 'launch-panel',
                                                  'cases': [self.case, second]}))
        receipts = []
        for case, launch in [('complete', 'a' * 64), ('second', 'b' * 64)]:
            folder = self.root / case
            screenshots = folder / 'automatic-rehearsal/screenshots'
            screenshots.mkdir(parents=True)
            for view in self.views:
                image = view['image']
                (screenshots / image).write_bytes((self.root / image).read_bytes())
            admission = self.preview['model_admission']
            admission.update(runtime_inventory_sha256='e' * 64, launch_args_sha256=launch)
            result = self.write(f'{case}/automatic-rehearsal.private.json', json.dumps(self.preview))
            binding = corpus.bind_case(path, case, self.manifest, self.profile)
            grade = corpus.evaluate_saved_preview(binding, self.preview, evidence_root=screenshots)
            receipts.append(self.write(f'{case}/qualification.private.json', json.dumps({
                'source_scope': 'working-tree-build-inputs-v1', 'sources': {'source.rs': 'a' * 64},
                'engine': 'llama.cpp', 'model': 'fictional.gguf', 'digest': admission['weights_sha256'],
                'reported_model': admission['model'], 'verified_model': corpus.model_evidence(admission),
                'complete': True, 'native_result_sha256': corpus.sha(result), 'evaluation': grade,
                'run': {'exit_code': 0, 'tests': {'executed_tests': 1, 'ignored_tests': 0}},
            })))
        for receipt in receipts:
            self.assertEqual(panel.summarize(path, [receipt], 'held_out', self.root)['counts']['verified_final_reviews'], 1)
        with self.assertRaisesRegex(ValueError, 'different effective runtime settings'):
            panel.summarize(path, receipts, 'held_out', self.root)

    def test_refused_launch_counts_are_a_breakdown_of_harness_failures_only(self):
        failed = dict(expected='manual_review', outcome='harness_failure')
        stopped = dict(failed, interruption_reason='host_ram_reserve')
        refused = [dict(failed, admission_refusal=dict(stage=stage, available_bytes=1023, required_bytes=1024))
                   for stage in ('seed', 'build', 'seed', 'ui')]
        report = panel.counts([*refused, stopped, failed, dict(failed, outcome='missing_receipt')])
        self.assertEqual(report['refused_launches'], {'seed': 2, 'build': 1, 'ui': 1})
        self.assertEqual(report['interruptions'], {'host_ram_reserve': 1})
        self.assertEqual(report['harness_failures'], 6)
        self.assertEqual(report['missing_receipts'], 1)
        self.assertEqual(report['scored'], 0)
        self.assertNotIn('refused_launches', panel.counts([stopped]))
        for conflict in (dict(outcome='not_qualified'), dict(interruption_reason='host_ram_reserve')):
            with self.subTest(conflict=conflict), self.assertRaisesRegex(ValueError, 'refused launch'):
                panel.counts([dict(refused[0], **conflict)])

    def test_build_refusal_is_unscored_and_cannot_mask_an_attempt_or_an_interruption(self):
        seed = dict(name='seed', exit_code=0)
        refused = dict(stage='build', available_bytes=1023, required_bytes=1024)
        receipt = dict(complete=False, steps=[seed], admission_refusal=refused)

        def regrade(**changes):
            return panel.compiled_case_result(Path('unused'), dict(receipt, **changes), None, {}, {})

        row, model, runtime = regrade()
        self.assertEqual(row, dict(outcome='harness_failure', collection_complete=False, admission_refusal=refused))
        self.assertIsNone(model)
        self.assertIsNone(runtime)
        for changes in (dict(steps=[]), dict(complete=True, app_sha256='a' * 64, browser_sha256='b' * 64),
                        dict(evaluation={}),
                        dict(steps=[dict(seed, exit_code=1)]), dict(steps=[dict(seed, interruption={})]),
                        dict(steps=[seed, dict(name='build'), dict(name='ui')]),
                        *(dict(admission_refusal=dict(refused, **altered)) for altered in (
                            dict(stage='ui'), dict(available_bytes=True), dict(available_bytes=-1),
                            dict(available_bytes=1024), dict(required_bytes=2**64), dict(unexpected='raw')))):
            with self.subTest(changes=changes), self.assertRaisesRegex(ValueError, 'admission refusal'):
                regrade(**changes)

    def test_compiled_panel_counts_an_unqualified_run_separately_from_an_interruption(self):
        attempt = '1' * 32
        copy = '2' * 32
        compiled = self.root / 'compiled'
        records = compiled / 'workspace/application-records'
        evidence = records / f'fixture-{attempt}' / 'screenshots'
        evidence.mkdir(parents=True)
        archive = records / f'fixture-{copy}' / 'source-page/archive'
        archive.mkdir(parents=True)
        manifest = archive / 'replay.json'
        manifest.write_bytes(self.manifest.read_bytes())
        for view in self.views:
            image = view['image']
            (evidence / image).write_bytes((self.root / image).read_bytes())

        attachment = evidence.parent / 'materials/rehearsal-documents/resume.pdf'
        attachment.parent.mkdir(parents=True)
        attachment.write_bytes(b'%PDF-1.4 fictional retained resume')
        pdf_sha = corpus.sha(attachment)
        self.case['expected_fields'][1]['expected']['sha256'] = pdf_sha
        self.fields[1]['attachment']['sha256'] = pdf_sha
        self.summary['comparisons'][1]['attachment']['sha256'] = pdf_sha
        original = self.write('original.json', json.dumps({
            'job_id': 'old', 'schema': 3, 'contacts': {}, 'history': 'checked',
            'documents': [{'filename': 'resume.pdf', 'sha256': pdf_sha, 'size': attachment.stat().st_size}],
        }))
        native = evidence / 'rehearsal-candidate.json'
        native.write_bytes(original.read_bytes().replace(b'"old"', b'"seeded"'))
        self.case['candidate_snapshot_sha256'] = corpus.sha(original)
        other = dict(self.case, id='interrupted', family='other-layout', input_manifest_sha256='5' * 64)
        path = self.write('corpus.json', json.dumps({
            'schema': 6, 'corpus_id': 'compiled-panel', 'revision': 1, 'cases': [self.case, other],
        }))
        rebound = dict(self.case, candidate_snapshot_sha256=corpus.sha(native))
        truth = self.write('compiled/frozen-truth.private.json', json.dumps({
            'schema': 6, 'corpus_id': 'compiled-panel', 'revision': 1, 'cases': [rebound, other],
        }))
        fixture_path = self.write('compiled/fixture.private.json', json.dumps({
            'job_id': 'seeded', 'copy_id': copy, 'candidate_snapshot_sha256': corpus.sha(native),
            'candidate_profile_sha256': self.case['profile_sha256'],
        }))
        catalogue = json.loads(CATALOGUE.read_bytes())
        self.preview['model_admission'] = {
            'engine': 'llama.cpp', 'model': 'fixture-model', 'version': 'fixture-build', 'commit': '1' * 40,
            'context_tokens': 65536, 'reasoning_effort': 'xhigh', 'profile_sha256': '2' * 64,
            'weights_sha256': catalogue['weights']['sha256'], 'projector_sha256': catalogue['projector']['sha256'],
            'mode': 'private', 'stopped': True, 'session_closed': True, 'load_mode': 'none',
            'verified_completions': 5,
        }
        self.preview['rehearsal']['candidate_source'] = {
            'profile_sha256': self.case['profile_sha256'], 'snapshot_sha256': corpus.sha(native),
        }
        self.preview['rehearsal']['sections'][0]['to'] = 1
        terminal = {
            'status': 'complete', 'kind': 'recorded_preview', 'record_saved': True,
            'task_id': attempt, 'attempt_id': attempt, 'job_id': 'seeded',
            'request_sha256': 'e' * 64, 'source_page': {'attempt_id': copy, 'inventory_sha256': '4' * 64},
            'candidate_snapshot_sha256': corpus.sha(native), 'result': {'preview': self.preview},
        }
        files = {'screenshots/rehearsal-candidate.json': native}
        for name in ('original-job.json', 'original-job.txt'):
            posting_path = evidence.parent / name
            posting_path.write_bytes(b'fictional original posting')
            files[name] = posting_path
        files.update({f'screenshots/{view["image"]}': evidence / view['image'] for view in self.views})
        files['materials/rehearsal-documents/resume.pdf'] = attachment
        inventory = evidence.parent / 'preparation-manifest.json'
        manifest_bytes = json.dumps({
            'schema': 1, 'scope': 'saved_form_preparation', 'run_status': 'complete',
            'final_review_recorded': True,
            **{name: terminal[name] for name in (
                'job_id', 'attempt_id', 'request_sha256', 'source_page', 'candidate_snapshot_sha256',
            )},
            'files': {name: {'sha256': corpus.sha(path), 'bytes': path.stat().st_size} for name, path in files.items()},
        }).encode()
        inventory.write_bytes(manifest_bytes)
        reference = {'status': 'saved', 'name': inventory.name, 'bytes': len(manifest_bytes),
                     'sha256': corpus.sha(inventory), 'files': len(files)}
        self.preview['preparation_archive'] = reference
        terminal_path = self.write('compiled/terminal.private.json', json.dumps(terminal))
        recovery = {
            'task_id': attempt, 'candidate_snapshot_sha256': corpus.sha(native), 'app_closed': True,
            'workspace_reopened': True, 'rendered_external_requests': 0, 'page_errors': 0,
        }
        recovery_path = self.write('compiled/recovery.private.json', json.dumps(recovery))
        binding = corpus.bind_case(truth, 'complete', manifest, self.profile, candidate_snapshot=native)
        evaluation = panel.grade_frozen_case(compiled, binding, terminal)
        self.assertFalse(evaluation['passed'])
        self.assertTrue(evaluation['case']['journey']['false_ready'])
        receipt = {
            'complete': False, 'source_sha256': '6' * 64, 'terminal_sha256': corpus.sha(terminal_path),
            'scenario': 'mixed', 'sources': {'tools/qualify_preparation_ui.py': '7' * 64},
            'steps': [{'name': name, 'exit_code': 0} for name in ('seed', 'build', 'ui')],
            'original_case': panel.compiled_binding(self.case, corpus.sha(path)),
            'seeded_case': panel.compiled_binding(rebound, corpus.sha(truth)),
            'evaluation': evaluation,
        }
        received = self.write('compiled/qualification.private.json', json.dumps(receipt))
        interrupted = self.write('interrupted.private.json', json.dumps({
            'complete': False, 'source_sha256': receipt['source_sha256'],
            'scenario': 'mixed', 'sources': receipt['sources'],
            'original_case': panel.compiled_binding(other, corpus.sha(path)),
            'steps': [{'name': 'seed', 'interruption': {'reason': 'operator_interrupt', 'owned_tree_drained': True}}],
        }))
        result = panel.summarize(path, [received, interrupted], 'held_out', self.root, compiled=True)
        self.assertEqual(result['counts']['planned'], 2)
        self.assertEqual(result['counts']['scored'], 1)
        self.assertEqual(result['counts']['unqualified_journeys'], 1)
        self.assertEqual(result['counts']['false_ready'], 1)
        self.assertEqual(result['counts']['interruptions'], {'operator_interrupt': 1})
        self.assertIsNone(result['cases'][0]['binary_identity'])
        segment = self.root / 'segment'
        panel.panel_case_folder(segment, 'interrupted').mkdir(parents=True)
        self.write(f'segment/{panel.PANEL_RUN_NAME}', json.dumps({
            'partition': 'held_out', 'corpus_sha256': corpus.sha(path),
            'after_case': 'complete', 'max_cases': None, 'cases': ['interrupted'],
        }))
        segment_receipt = self.write(f'segment/case-interrupted-run/{panel.RECEIPT_NAME}',
                                     interrupted.read_text(encoding='utf-8'))
        merged = panel.summarize(path, [received], 'held_out', self.root, compiled=True,
                                 receipt_directories=[segment])
        self.assertEqual(merged['counts'], result['counts'])
        segment_receipt.write_bytes(received.read_bytes())
        with self.assertRaisesRegex(ValueError, 'different case directory'):
            panel.summarize(path, [], 'held_out', self.root, compiled=True, receipt_directories=[segment])
        segment_receipt.unlink()
        missing_receipt = panel.summarize(path, [received], 'held_out', self.root, compiled=True,
                                          receipt_directories=[segment])
        self.assertEqual(missing_receipt['cases'][1]['outcome'], 'collection_without_receipt')
        self.assertEqual(missing_receipt['counts']['missing_receipts'], 1)
        self.assertEqual(missing_receipt['counts']['harness_failures'], 0)
        self.assertEqual(missing_receipt['counts']['scored'], 1)

        receipt['receipt_version'] = 2
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        with self.assertRaisesRegex(ValueError, 'binary or UI identity'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        binary = {'app_sha256': 'c' * 64, 'browser_sha256': 'd' * 64}
        receipt.update(binary, ui_sha256=corpus.sha(recovery_path))
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        result = panel.summarize(path, [received, interrupted], 'held_out', self.root, compiled=True)
        self.assertEqual(result['binary_identity'], binary)
        self.assertEqual(result['cases'][0]['binary_identity'], binary)
        failed_workflow = result

        interrupted_ui = json.loads(interrupted.read_bytes())
        interrupted_ui.update(binary, receipt_version=4, steps=[
            {'name': 'seed', 'exit_code': 0},
            {'name': 'build', 'exit_code': 0},
            {'name': 'ui', 'interruption': {'reason': 'operator_interrupt', 'owned_tree_drained': True}},
        ])
        segment_receipt.write_text(json.dumps(interrupted_ui), encoding='utf-8')
        rejoined = panel.summarize(path, [received], 'held_out', self.root, compiled=True,
                                   receipt_directories=[segment])
        self.assertEqual(rejoined['counts'], result['counts'])
        self.assertEqual(rejoined['cases'][1]['binary_identity'], binary)
        interrupted_ui['browser_sha256'] = '8' * 64
        segment_receipt.write_text(json.dumps(interrupted_ui), encoding='utf-8')
        for receipts in ([received, segment_receipt], [segment_receipt, received]):
            with self.assertRaisesRegex(ValueError, 'different app or browser binaries'):
                panel.summarize(path, receipts, 'held_out', self.root, compiled=True)

        with self.assertRaisesRegex(ValueError, 'repeats a case'):
            panel.summarize(path, [received, received], 'held_out', self.root, compiled=True)
        recovery['additional_observation'] = 'edited after collection'
        self.write('compiled/recovery.private.json', json.dumps(recovery))
        with self.assertRaisesRegex(ValueError, 'terminal evidence'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        del recovery['additional_observation']
        recovery['task_id'] = '3' * 32
        self.write('compiled/recovery.private.json', json.dumps(recovery))
        with self.assertRaisesRegex(ValueError, 'terminal evidence'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        recovery['task_id'] = attempt
        self.write('compiled/recovery.private.json', json.dumps(recovery))
        receipt['evaluation']['case']['journey']['false_ready'] = False
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        with self.assertRaisesRegex(ValueError, 'grade disagrees'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)

        self.preview['rehearsal']['sections'][0]['to'] = 2
        by_context = {}
        for context_tokens, qualified in ((65536, True), (32768, False)):
            with self.subTest(context_tokens=context_tokens):
                self.preview['model_admission']['context_tokens'] = context_tokens
                self.write('compiled/terminal.private.json', json.dumps(terminal))
                evaluation = panel.grade_frozen_case(compiled, binding, terminal)
                self.assertEqual(evaluation['passed'], qualified)
                self.assertEqual(evaluation['case']['workflow_completion'], 'verified_declared_final_review')
                receipt.update(complete=qualified, terminal_sha256=corpus.sha(terminal_path), evaluation=evaluation)
                self.write('compiled/qualification.private.json', json.dumps(receipt))
                result = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
                by_context[context_tokens] = result
                self.assertEqual(result['counts']['scored'], 1)
                self.assertEqual(result['counts']['verified_final_reviews'], int(qualified))
                self.assertEqual(result['counts']['unqualified_journeys'], int(not qualified))
                self.assertEqual(result['counts']['false_ready'], 0)
                self.assertEqual(result['cases'][0]['observed_workflow_completion'], 'verified_declared_final_review')
                self.assertEqual(any('outside the reviewed profile' in issue
                                     for issue in result['cases'][0]['issues']), not qualified)

        def regrade_retained():
            self.write('compiled/terminal.private.json', json.dumps(terminal))
            evaluation = panel.grade_frozen_case(compiled, binding, terminal)
            self.assertTrue(evaluation['passed'], 'Preserve the captured screen outcome')
            receipt.update(complete=True, terminal_sha256=corpus.sha(terminal_path), evaluation=evaluation)
            self.write('compiled/qualification.private.json', json.dumps(receipt))
            result = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
            self.assertEqual(result['counts']['scored'], 1)
            self.assertEqual(result['counts']['verified_final_reviews'], 0)
            self.assertEqual(result['counts']['unqualified_journeys'], 1)
            self.assertEqual(result['cases'][0]['observed_workflow_completion'], 'verified_declared_final_review')
            return result['cases'][0]['issues']

        self.preview['model_admission']['context_tokens'] = 65536
        self.preview.pop('preparation_archive')
        self.assertIn('Saved preparation has no verified file inventory', regrade_retained())
        self.preview['preparation_archive'] = {'status': 'saved'}
        self.assertIn('Saved preparation has an invalid inventory reference', regrade_retained())
        self.preview['preparation_archive'] = reference
        inventory.write_bytes(manifest_bytes.replace(b'seeded', b'edited'))
        self.assertIn('Saved preparation inventory differs from its receipt', regrade_retained())
        inventory.write_bytes(manifest_bytes)
        original_pdf = attachment.read_bytes()
        attachment.write_bytes(original_pdf.replace(b'resume', b'letter'))
        self.assertIn('A retained preparation file differs from its inventory', regrade_retained())

        reviewed = by_context[65536]
        unreviewed = by_context[32768]
        self.assertFalse(reviewed['cases'][0]['original_candidate_verified'])
        downgrade = panel.compare_panels(reviewed, unreviewed)
        self.assertIn('runtime.context_tokens', downgrade['identity']['changed'])
        self.assertEqual(downgrade['baseline']['compiled_identity'], reviewed['compiled_identity'])
        self.assertEqual(reviewed['compiled_identity']['source_sha256'], reviewed['candidate']['source_sha256'])
        self.assertEqual(downgrade['counts']['paired_scored'], 1)
        self.assertEqual(downgrade['counts']['baseline_only_verified'], 1)
        self.assertEqual(downgrade['counts']['neither_scored'], 1)
        self.assertEqual(downgrade['cases'][0]['candidate']['observed_workflow_completion'],
                         'verified_declared_final_review')
        self.assertEqual(downgrade['baseline']['runtime']['context_tokens'], 65536)

        improved = panel.compare_panels(failed_workflow, reviewed)
        self.assertEqual(improved['by_family']['two-page']['candidate_only_verified'], 1)
        self.assertTrue(improved['cases'][0]['baseline']['false_ready'])
        self.assertEqual(improved['cases'][1]['baseline']['interruption_reason'], 'operator_interrupt')
        self.assertEqual(improved['cases'][1]['candidate']['outcome'], 'missing_receipt')

        pending = panel.summarize(path, [], 'held_out', self.root, compiled=True)
        missing = panel.compare_panels(reviewed, pending)
        self.assertEqual(missing['counts']['baseline_only_scored'], 1)
        self.assertEqual(missing['counts']['paired_scored'], 0)
        self.assertEqual(missing['counts']['baseline_only_verified'], 0)
        with self.assertRaisesRegex(ValueError, 'share a receipt'):
            panel.compare_panels(reviewed, reviewed)
        with self.assertRaisesRegex(ValueError, 'same frozen partition'):
            panel.compare_panels(reviewed, dict(unreviewed, corpus_sha256='0' * 64))

        original_copy = self.write('compiled/' + panel.ORIGINAL_CANDIDATE_NAME, original.read_text())
        receipt['receipt_version'] = 3
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        original_fixture = fixture_path.read_bytes()
        incomplete_fixture = json.loads(original_fixture)
        del incomplete_fixture['candidate_profile_sha256']
        fixture_path.write_text(json.dumps(incomplete_fixture), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'frozen candidate profile'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        fixture_path.write_bytes(original_fixture)
        strict = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        self.assertTrue(strict['cases'][0]['original_candidate_verified'])
        self.assertEqual(strict['cases'][0]['native_attempt_id'], attempt)
        # A screen can be correct while the collected packet is incomplete.
        # Collection and later regrading keep the same scored, unqualified case.
        snapshot = json.loads(original.read_bytes())
        alternate_spelling = compiled / 'workspace' / '..'
        grade, issue = qualify_frozen_case(alternate_spelling, binding, terminal, snapshot, copy)
        self.assertTrue(grade['passed'])
        self.assertEqual(issue, 'A retained preparation file differs from its inventory')
        current = dict(receipt, receipt_version=4, complete=False, evaluation=grade,
                       preparation_archive_issue=issue)
        self.write('compiled/qualification.private.json', json.dumps(current))
        damaged = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        self.assertEqual(damaged['counts']['scored'], 1)
        self.assertEqual(damaged['counts']['verified_final_reviews'], 0)
        self.assertEqual(damaged['cases'][0]['issues'].count(issue), 1)
        attachment.write_bytes(original_pdf)
        restored = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        self.assertEqual(restored['cases'][0]['outcome'], 'not_qualified')
        self.assertIn(issue, restored['cases'][0]['issues'])
        self.assertEqual(qualify_frozen_case(compiled, binding, terminal, snapshot, copy), (grade, None))
        current.update(complete=True, preparation_archive_issue=None)
        self.write('compiled/qualification.private.json', json.dumps(current))
        passed = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        self.assertEqual(passed['counts']['verified_final_reviews'], 1)
        del current['preparation_archive_issue']
        self.write('compiled/qualification.private.json', json.dumps(current))
        with self.assertRaisesRegex(ValueError, 'valid saved preparation check'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        first_row, other_row = strict['cases'][:2]
        relabeled = dict(first_row, case=other_row['case'], family=other_row['family'], expected=other_row['expected'],
                         receipt_sha256='e' * 64, native_evidence_sha256='f' * 64)
        with self.assertRaisesRegex(ValueError, 'share native evidence from one attempt'):
            panel.panel_result({'corpus_id': strict['corpus_id']}, strict['corpus_sha256'], 'held_out',
                               {first_row['case']: first_row, other_row['case']: relabeled}, None, None)
        with self.assertRaisesRegex(ValueError, 'share native evidence from one attempt'):
            panel.compare_panels(strict, dict(pending, cases=[pending['cases'][0], relabeled]))
        terminal['copied_result_marker'] = True
        self.write('compiled/terminal.private.json', json.dumps(terminal))
        receipt['terminal_sha256'] = corpus.sha(terminal_path)
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        duplicate = panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        with self.assertRaisesRegex(ValueError, 'share native evidence'):
            panel.compare_panels(strict, duplicate)
        original_copy.write_bytes(original.read_bytes() + b'\n')
        with self.assertRaisesRegex(ValueError, 'original candidate differs'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)
        original_copy.write_bytes(original.read_bytes())

        native.write_bytes(native.read_bytes().replace(b'"checked"', b'"changed history"'))
        snapshot_sha = corpus.sha(native)
        rebound['candidate_snapshot_sha256'] = snapshot_sha
        self.write('compiled/frozen-truth.private.json', json.dumps({
            'schema': 6, 'corpus_id': 'compiled-panel', 'revision': 1, 'cases': [rebound, other],
        }))
        self.write('compiled/fixture.private.json', json.dumps({
            'job_id': 'seeded', 'copy_id': copy, 'candidate_snapshot_sha256': snapshot_sha,
            'candidate_profile_sha256': self.case['profile_sha256'],
        }))
        terminal['candidate_snapshot_sha256'] = recovery['candidate_snapshot_sha256'] = snapshot_sha
        self.write('compiled/terminal.private.json', json.dumps(terminal))
        self.write('compiled/recovery.private.json', json.dumps(recovery))
        receipt.update(seeded_case=panel.compiled_binding(rebound, corpus.sha(truth)),
                       terminal_sha256=corpus.sha(terminal_path), ui_sha256=corpus.sha(recovery_path))
        self.write('compiled/qualification.private.json', json.dumps(receipt))
        with self.assertRaisesRegex(ValueError, 'seeded candidate differs'):
            panel.summarize(path, [received], 'held_out', self.root, compiled=True)

    def test_bypassed_section_and_mutated_terminal_image_fail(self):
        self.preview['rehearsal']['sections'][0]['to'] = 1
        self.assertFalse(corpus.case_passed(self.score()))
        self.preview['rehearsal']['sections'][0]['to'] = 2
        self.fields[1]['view'] = 1
        self.assertFalse(corpus.case_passed(self.score()))
        self.fields[1]['view'] = 2
        self.write('0003.png', 'a different terminal screenshot')
        self.assertFalse(corpus.case_passed(self.score()))

    def test_conditional_credit_requires_changed_inventory_and_verified_trigger(self):
        self.case['workflow'].update(sections=[['address', 'cv']], conditional_steps=[
            {'section': 1, 'trigger': 'address', 'before': ['address'], 'after': ['address', 'cv']},
        ])
        first, second, final = self.views
        first['schema_sha256'] = 'c' * 64
        second.update(section=1, fields=first['fields'] + second['fields'],
                      field_count=2, schema_sha256='d' * 64)
        final['section'] = 1
        step = {'status': 'conditional_reinspection', 'view': 1, 'next_view': 2,
                'previous_fields': 1, 'inspected_fields': 2, 'schema_sha256': second['schema_sha256']}
        self.preview['rehearsal']['sections'][0] = step
        self.fields[0]['caused_reinspection'] = True
        self.assertEqual(self.score()['workflow_completion'], 'verified_declared_final_review')
        for row, key, wrong, issue in [
                (self.fields[0], 'caused_reinspection', False, 'verified triggering entry'),
                (second, 'schema_sha256', 'f' * 64, 'bind the refreshed native view'),
                (first, 'schema_sha256', None, 'bind the refreshed native view'),
                (step, 'previous_fields', 2, 'bind the refreshed native view')]:
            original = row[key]
            with self.subTest(key=key):
                row[key] = wrong
                result = self.score()
                self.assertTrue(result['field_gate_passed'])
                self.assertTrue(result['journey']['false_ready'])
                self.assertIn(issue, ' '.join(result['journey']['issues']))
                row[key] = original
        first.update(fields=list(second['fields']), field_count=2)
        step['previous_fields'] = 2
        result = self.score()
        self.assertFalse(corpus.case_passed(result))
        self.assertIn('Conditional view inventories differ from the declared sequence', result['journey']['issues'])

    def test_explicit_candidate_binds_frozen_and_retained_snapshot_bytes(self):
        candidate = '{"schema":3,"contacts":{},"history":"checked entry"}'
        frozen = self.write('frozen-snapshot.json', candidate)
        native = self.write('rehearsal-candidate.json', candidate)
        expected = corpus.sha(frozen)
        self.case['candidate_snapshot_sha256'] = expected
        data = {'schema': 6, 'corpus_id': 'whole-application', 'revision': 1, 'cases': [self.case]}
        path = self.write('corpus.json', json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'requires a frozen candidate snapshot'):
            corpus.bind_case(path, 'complete', self.manifest, self.profile)
        binding = corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=frozen)
        rehearsal = self.preview['rehearsal']
        rehearsal['candidate_source'] = {'profile_sha256': self.case['profile_sha256'], 'snapshot_sha256': expected}
        result = corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)
        self.assertTrue(corpus.case_passed(result))
        self.preview['rehearsal']['sections'][0]['to'] = 1
        result = corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)
        self.assertTrue(result['field_gate_passed'])
        self.assertFalse(corpus.case_passed(result))
        rehearsal['candidate_source']['snapshot_sha256'] = 'd' * 64
        with self.assertRaisesRegex(ValueError, 'Actual candidate snapshot differs'):
            corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)
        rehearsal['candidate_source']['snapshot_sha256'] = expected
        native.write_text(candidate.replace('checked entry', 'different entry'), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'Actual candidate snapshot differs'):
            corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)
        frozen.write_text('different candidate', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'Frozen candidate snapshot identity changed'):
            corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=frozen)

    def test_native_calendar_date_requires_exact_value_and_keeps_displayed_review_separate(self):
        candidate_json = '{"schema":5,"contacts":{}}'
        candidate = self.write('date-candidate.json', candidate_json)
        self.write('rehearsal-candidate.json', candidate_json)
        snapshot = corpus.sha(candidate)
        self.case['candidate_snapshot_sha256'] = snapshot
        self.preview['rehearsal']['candidate_source'] = {
            'profile_sha256': self.case['profile_sha256'], 'snapshot_sha256': snapshot,
        }
        field = self.case['expected_fields'][0]
        field.update(kind='date', expected={'value': '2028-02-29'})
        self.views[0]['fields'][0]['kind'] = 'date'
        self.fields[0].update(kind='date', native_value='2028-02-29')
        self.case['workflow']['terminal']['rows'][0]['value'] = '29 February 2028'
        self.summary['native_rows'][0]['answer']['value'] = '29 February 2028'
        self.summary['visual']['observations'][0]['visible_value'] = '29 February 2028'
        data = {'schema': 6, 'corpus_id': 'whole-application', 'revision': 1, 'cases': [self.case]}
        path = self.write('corpus.json', json.dumps(data))
        binding = corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=candidate)

        def evaluate():
            return corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)

        self.assertTrue(corpus.case_passed(evaluate()))
        for value in ('2028-03-01', '29/02/2028'):
            with self.subTest(observed=value):
                self.fields[0]['native_value'] = value
                self.assertFalse(evaluate()['field_gate_passed'])
        self.fields[0].update(kind='text', native_value='2028-02-29')
        self.assertFalse(evaluate()['field_gate_passed'])

        for value in ('2027-02-29', '2028-2-29', '20280229', '2028-W09-2', '0000-01-01', '2028-02-29T00:00'):
            with self.subTest(frozen=value):
                field['expected']['value'] = value
                with self.assertRaisesRegex(ValueError, 'canonical ISO calendar date'):
                    corpus.validate_corpus(data)
        field.update(answerability='unknown', expected=None)
        self.case['workflow']['terminal'] = {'kind': 'manual_review', 'reason': 'required_fields_unverified',
            'document_url_sha256': self.current, 'barriers': []}
        corpus.validate_corpus(data)

    def test_select_requires_the_frozen_backing_value_when_declared(self):
        candidate = '{"schema":3,"contacts":{},"history":"checked entry"}'
        frozen = self.write('rehearsal-candidate.json', candidate)
        snapshot = corpus.sha(frozen)
        self.case['candidate_snapshot_sha256'] = snapshot
        self.preview['rehearsal']['candidate_source'] = {
            'profile_sha256': self.case['profile_sha256'], 'snapshot_sha256': snapshot,
        }
        field = self.case['expected_fields'][0]
        field.update(kind='select', expected={'value': 'June', 'option_value': '06'})
        self.views[0]['fields'][0]['kind'] = 'select'
        self.fields[0].update(kind='select', native_value='June')
        self.case['workflow']['terminal']['rows'][0]['value'] = 'June'
        self.summary['native_rows'][0]['answer']['value'] = 'June'
        self.summary['visual']['observations'][0]['visible_value'] = 'June'
        data = {'schema': 6, 'corpus_id': 'whole-application', 'revision': 1, 'cases': [self.case]}
        path = self.write('corpus.json', json.dumps(data))
        binding = corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=frozen)

        def evaluate():
            return corpus.evaluate_saved_preview(binding, self.preview, evidence_root=self.root)

        self.assertFalse(evaluate()['field_gate_passed'])
        self.fields[0]['native_choice'] = {'index': 6, 'label': 'June', 'value': '07'}
        self.assertFalse(evaluate()['field_gate_passed'])
        self.fields[0]['native_choice']['value'] = '06'
        self.fields[0]['native_choice']['label'] = 'July'
        self.assertFalse(evaluate()['field_gate_passed'])
        self.fields[0]['native_choice']['label'] = 'June'
        self.assertTrue(corpus.case_passed(evaluate()))

        field['kind'] = 'text'
        self.write('corpus.json', json.dumps(data))
        with self.assertRaisesRegex(ValueError, 'Missing independent expected value'):
            corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=frozen)

    def test_manual_stop_is_graded_even_with_no_answerable_fields(self):
        self.case['expected_fields'] = []
        self.case['workflow'] = {'sections': [[]], 'terminal': {
            'kind': 'manual_review', 'reason': 'page_needs_review', 'document_url_sha256': self.current,
            'barriers': ['Sign-in required'],
        }}
        view = self.view(1, 1, [], self.current)
        view['independent_entry'] = {'barrier_count': 1, 'barriers': ['Sign-in required'], 'blocked': True}
        self.preview['views'] = [view]
        self.preview['rehearsal'].update(sections=[{'status': 'stopped', 'view': 1, 'reason': 'page_needs_review'}], fields=[])
        result = self.score()
        self.assertTrue(corpus.case_passed(result))
        self.assertFalse(result['field_gate_passed'])
        self.assertEqual(result['workflow_completion'], 'verified_declared_manual_review')
        self.preview['rehearsal']['halted'] = False
        self.assertFalse(corpus.case_passed(self.score()))
        self.preview['rehearsal']['halted'] = True
        view['independent_entry']['barriers'] = ['Unrelated wall']
        self.assertFalse(corpus.case_passed(self.score()))

    def test_compiled_empty_page_stop_needs_runtime_identity_without_a_completion(self):
        self.case['expected_fields'] = []
        self.case['workflow'] = {'sections': [[]], 'terminal': {
            'kind': 'manual_review', 'reason': 'no_editable_fields',
            'document_url_sha256': self.current, 'barriers': [],
        }}
        view = self.view(1, 1, [], self.current)
        self.preview['views'] = [view]
        self.preview['rehearsal'].update(fields=[], sections=[
            {'status': 'stopped', 'view': 1, 'reason': 'no_editable_fields'},
        ])
        catalogue = json.loads(CATALOGUE.read_bytes())
        admission = self.preview['model_admission']
        admission.update(weights_sha256=catalogue['weights']['sha256'],
                         projector_sha256=catalogue['projector']['sha256'],
                         context_tokens=65536, reasoning_effort='xhigh',
                         load_mode='none', verified_completions=0)
        attempt = '1' * 32
        evidence = self.root / 'workspace/application-records' / f'fixture-{attempt}' / 'screenshots'
        evidence.mkdir(parents=True)
        (evidence / view['image']).write_bytes((self.root / view['image']).read_bytes())
        binding = self.bind()
        terminal = {'attempt_id': attempt, 'result': {'preview': self.preview}}

        def grade():
            return panel.grade_frozen_case(self.root, binding, terminal)

        result = grade()
        self.assertTrue(result['passed'])
        self.assertEqual(result['case']['workflow_completion'], 'verified_declared_manual_review')
        self.assertEqual(result['case']['verified_completions'], 0)
        admission['context_tokens'] = 32768
        self.assertFalse(grade()['passed'])
        admission['context_tokens'] = 65536
        view['final_review'] = True
        result = grade()
        self.assertFalse(result['passed'])
        self.assertTrue(result['case']['journey']['false_ready'])

    def unused_compiled_stop(self, *, partition='development'):
        attempt = '2' * 32
        evidence = self.root / 'workspace/application-records' / f'fixture-{attempt}' / 'screenshots'
        evidence.mkdir(parents=True)
        snapshot = evidence / 'rehearsal-candidate.json'
        snapshot.write_bytes(b'{"job_id":"seeded"}')
        view = self.view(1, 1, [], self.current)
        view.update(kind='page', walls=[])
        view['independent_entry']['blocked'] = False
        (evidence / view['image']).write_bytes((self.root / view['image']).read_bytes())
        stop = dict(kind='manual_review', reason='no_editable_fields', document_url_sha256=self.current, barriers=[])
        self.case.update(expected_fields=[], workflow=dict(sections=[[]], terminal=stop),
                         candidate_snapshot_sha256=corpus.sha(snapshot), partition=partition)
        rehearsal = self.preview['rehearsal']
        rehearsal.update(fields=[], sections=[dict(status='stopped', view=1, reason='no_editable_fields')],
                         candidate_source=dict(profile_sha256=self.case['profile_sha256'],
                                               snapshot_sha256=corpus.sha(snapshot)),
                         fact_plans=[], history_plans=[], qualification_plans=[], attachment_plans=[],
                         navigation_plans=[], progress_checkpoints=[], dialogs=[], public_research=[],
                         public_research_enabled=False, conditional_replans=0, vision_model=None,
                         visual_gate=dict(required=True, available=False, targets=[]))
        admission = dict(mode='unused', session_closed=True)
        self.preview.update(views=[view], model_admission=admission)
        path = self.write('corpus.json', json.dumps(dict(schema=6, corpus_id='idle', revision=1, cases=[self.case])))
        binding = corpus.bind_case(path, 'complete', self.manifest, self.profile, candidate_snapshot=snapshot)
        terminal = dict(attempt_id=attempt, result=dict(preview=self.preview))
        return path, binding, terminal, snapshot

    def test_unused_session_rejects_numeric_flags_and_noninteger_counts(self):
        _, binding, _, _ = self.unused_compiled_stop()
        rehearsal, views = self.preview['rehearsal'], self.preview['views']
        gate = rehearsal['visual_gate']
        entry = views[0]['independent_entry']
        stop, = rehearsal['sections']
        for obj, change in ((gate, dict(required=1)), (gate, dict(available=0)),
                            (entry, dict(blocked=0)), (entry, dict(barrier_count=False)),
                            (entry, dict(barrier_count=0.0)), (stop, dict(view=True)), (stop, dict(view=1.0))):
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                corpus.unused_session_evidence(binding, rehearsal, self.preview['model_admission'], views)

    def test_unused_session_only_proves_an_empty_compiled_development_stop(self):
        _, binding, terminal, snapshot = self.unused_compiled_stop()
        view, = self.preview['views']
        rehearsal, admission = self.preview['rehearsal'], self.preview['model_admission']

        def grade():
            return panel.grade_frozen_case(self.root, binding, terminal, strata=True)

        result = grade()
        self.assertTrue(result['passed'])
        self.assertIsNone(result['case']['model_engine'])
        self.assertTrue(result['case']['model_unused'])
        self.assertEqual(result['case']['verified_completions'], 0)
        with self.assertRaises(ValueError):
            panel.grade_frozen_case(self.root, binding, terminal)
        case = binding['case']
        for obj, change in ((case, dict(partition='held_out')), (case, dict(expected_fields=[{}])),
                            (case['workflow']['terminal'], dict(kind='final_review')), (view, dict(omitted_fields=1)),
                            (view, dict(final_review=True)), (view, dict(sha256='0' * 64)),
                            (rehearsal, dict(fact_plans=[{}])), (admission, dict(session_closed=1)),
                            (admission, dict(verified_completions=1)), (self.preview, dict(truncated=True))):
            previous = obj.copy()
            obj.update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                grade()
            obj.clear()
            obj.update(previous)
        snapshot.write_bytes(b'changed')
        with self.assertRaises(ValueError):
            grade()

    def test_direct_muse_manual_stop_needs_a_served_response_to_earn_credit(self):
        path, binding, _, snapshot = self.unused_compiled_stop()
        images = self.root / 'automatic-rehearsal/screenshots'
        images.mkdir(parents=True)
        for source in (snapshot, snapshot.parent / self.preview['views'][0]['image']):
            (images / source.name).write_bytes(source.read_bytes())
        self.preview['replay']['blocked'] = 1
        for served, credit in ((None, 0), (0, 0), (True, 0), (1.0, 0), (-1, 0), (1, 1)):
            with self.subTest(served=served), patch.dict(self.preview['replay']) as replay:
                if served is not None:
                    replay['served'] = served
                grade = corpus.evaluate_saved_preview(binding, self.preview, evidence_root=images, compiled_strata=True)
                native = self.write('automatic-rehearsal.private.json', json.dumps(self.preview))
                data = dict(source_scope='working-tree-build-inputs-v1', sources={'source.rs': 'b' * 64},
                            engine='Strata', model=corpus.STRATA_PROFILE['model'],
                            digest=corpus.strata_assets()['weights_sha256'], model_unused=True,
                            complete=True, reported_model=None, verified_model=None,
                            run=dict(exit_code=0, tests=dict(executed_tests=1, ignored_tests=0)),
                            native_result_sha256=corpus.sha(native), evaluation=grade, development_only=True,
                            model_entry_order_requested=False, detail_zoom_requested=False)
                receipt = self.write('result.private.json', json.dumps(data))
                report = panel.summarize(path, [receipt], 'development', self.root)
                counts, row = report['counts'], report['cases'][0]
                self.assertEqual(counts['manual_cases_scored'], 1)
                self.assertEqual(counts['verified_manual_reviews'], credit)
                self.assertEqual(counts['unqualified_journeys'], 1 - credit)
                if not credit:
                    self.assertEqual(row['observed_workflow_completion'], 'verified_declared_manual_review')
                    self.assertTrue(any('served' in issue for issue in row['issues']))

    def compiled_stop_fixture(self, *, independent=False):
        url = 'https://fixture.invalid/closed'
        self.current = hashlib.sha256(url.encode()).hexdigest()
        source = self.root / 'workspace/application-records' / ('fixture-' + hashlib.sha256(b'idle').hexdigest()[:32])
        manifest, attempt, _ = stage_replay(source / 'source-page', 'idle', {'index.html': url},
                                            {'index.html': b'<!doctype html><title>Closed</title>'})
        self.manifest = source / 'source-page/archive/replay.json'
        self.case['input_manifest_sha256'] = self.preview['manifest_sha256'] = manifest
        self.preview['replay']['isolation_recheck']['manifest_sha256'] = manifest
        self.preview['source_attempt'] = attempt
        self.preview['replay']['served'] = 1
        path, binding, terminal, snapshot = self.unused_compiled_stop(
            partition='held_out' if independent else 'development')
        self.preview['rehearsal'].update(model_entry_order_enabled=not independent, detail_zoom_enabled=False)
        study = None
        if independent:
            study = preparation.MuseStudy(corpus.sha(path), 'a' * 64, 'b' * 64,
                                          corpus.strata_rehearsal_digest(corpus.strata_assets()))
            self.preview['rehearsal']['grouped_readback_enabled'] = False
        summary = source / 'source-page-summary.json'
        inventory = source / 'source-page/inventory.json'
        inventory_sha = corpus.sha(inventory)
        result = dict(task_id=attempt, archive_written=True, archive_inventory_sha256=inventory_sha)
        saved = dict(job_id='seeded', task_id=attempt, attempt_id=attempt, source_url_sha256=self.current,
                     status='complete', record_saved=True, result=result)
        self.write(summary, json.dumps(saved))
        proof = dict(attempt_id=attempt, inventory_sha256=inventory_sha, summary_sha256=corpus.sha(summary))
        self.write('fixture.private.json', json.dumps(dict(job_id='seeded', copy_id=attempt, manifest_sha256=manifest,
            archive_inventory_sha256=inventory_sha, candidate_snapshot_sha256=corpus.sha(snapshot),
            candidate_profile_sha256=self.case['profile_sha256'])))
        (self.root / panel.ORIGINAL_CANDIDATE_NAME).write_bytes(snapshot.read_bytes())
        (self.root / 'frozen-truth.private.json').write_bytes(path.read_bytes())
        terminal.update(status='complete', kind='recorded_preview', record_saved=True,
                        job_id='seeded', source_page=proof, task_id=terminal['attempt_id'],
                        source_url_sha256=self.current, candidate_snapshot_sha256=corpus.sha(snapshot))
        recovery = dict(terminal='complete', saved_source=proof, task_id=terminal['attempt_id'], app_closed=True,
                        workspace_reopened=True, candidate_snapshot_sha256=corpus.sha(snapshot),
                        rendered_external_requests=0, page_errors=0)
        config = self.write('browser.private.json', json.dumps({'engine_files': {'chrome-headless-shell.exe': 'a'*64}}))
        isolation = self.write('isolation.private.json', json.dumps(dict(
            ready=dict(appcontainer=True, capabilities=0, network_isolation=dict(loopback_exempt=False)),
            closed=dict(cleanup_complete=True), starts=1, stops=0, reopenedReads=1, errors=[])))
        original = panel.compiled_binding(self.case, corpus.sha(path))
        receipt = dict(
            receipt_version=7, complete=True, scenario='contacts', original_case=original, seeded_case=original.copy(),
            sources={'tools/qualify_preparation_ui.py': '1'*64}, source_sha256='2'*64, package_manifest_sha256='3'*64,
            app_sha256='4'*64, browser_sha256='a'*64, playwright_sha256='5'*64,
            isolation_sha256=corpus.sha(config), isolation_result_sha256=corpus.sha(isolation),
            model_entry_order_requested=True, detail_zoom_requested=False,
            steps=[dict(name=name, exit_code=0) for name in ('seed', 'build', 'ui')], preparation_archive_issue=None,
            evaluation=panel.grade_frozen_case(self.root, binding, terminal, strata=True, study=study))
        if independent:
            receipt.update(receipt_version=preparation.STUDY_RECEIPT_VERSION, model_entry_order_requested=False,
                           grouped_readback_requested=False, study=study.stamp(), segment_sha256='5' * 64)
        return path, terminal, recovery, receipt, study

    def test_independent_empty_stop_never_counts_as_inference_or_development(self):
        path, terminal, recovery, receipt, study = self.compiled_stop_fixture(independent=True)
        receipt['terminal_sha256'] = corpus.sha(self.write('terminal.private.json', json.dumps(terminal)))
        receipt['ui_sha256'] = corpus.sha(self.write('recovery.private.json', json.dumps(recovery)))

        def regrade(selected):
            return panel.compiled_case_result(self.root / panel.RECEIPT_NAME, receipt, self.root,
                                              json.loads(path.read_bytes()), self.case,
                                              study=selected, segment_sha256='5' * 64)

        result, model, runtime = regrade(study)
        self.assertEqual(result['outcome'], 'verified_declared_manual_review')
        self.assertIsNone(model)
        self.assertIsNone(runtime)
        grade = receipt['evaluation']['case']
        self.assertIs(grade['development_only'], False)
        self.assertTrue(grade['model_unused'])
        self.assertEqual(grade['verified_completions'], 0)
        with self.assertRaises(ValueError):
            regrade(None)
        with patch.dict(grade, development_only=True), self.assertRaises(ValueError):
            regrade(study)
        with patch.dict(receipt, browser_sha256='f' * 64), self.assertRaises(ValueError):
            regrade(study)

    def test_compiled_unused_stop_rechecks_the_reopened_source_and_retained_archive(self):
        path, terminal, recovery, receipt, _ = self.compiled_stop_fixture()
        original = receipt['original_case']
        proof = recovery['saved_source']
        source = self.manifest.parents[2]
        summary = source / 'source-page-summary.json'
        inventory = source / 'source-page/inventory.json'
        saved = json.loads(summary.read_bytes())

        def summarize():
            receipt['terminal_sha256'] = corpus.sha(self.write('terminal.private.json', json.dumps(terminal)))
            receipt['ui_sha256'] = corpus.sha(self.write('recovery.private.json', json.dumps(recovery)))
            collected = self.write(panel.RECEIPT_NAME, json.dumps(receipt))
            return panel.summarize(path, [collected], 'development', self.root, compiled=True)

        report = summarize()
        self.assertEqual(report['counts']['verified_manual_reviews'], 1)
        self.assertTrue(report['cases'][0]['model_unused'])
        self.assertIsNone(report['candidate'])
        self.assertIsNone(report['runtime'])
        self.assertNotIn('grouped_readback_requested', report['compiled_identity'])
        with (patch.dict(receipt, receipt_version=8, grouped_readback_requested=True),
              patch.dict(self.preview['rehearsal'], grouped_readback_enabled=True),
              patch.dict(receipt['sources'], {'tools/form_corpus.py': '9' * 64})):
            with self.assertRaisesRegex(ValueError, 'outside compiled native preparation'):
                summarize()
            receipt['sources']['tools\\verify_grouped_pixels.py'] = '8' * 64
            trial = summarize()
            self.assertTrue(trial['compiled_identity']['grouped_readback_requested'])
            self.assertEqual(trial['cases'][0]['receipt_version'], 8)
            self.assertEqual(trial['cases'][0]['matched_text_readbacks'], 0)
            self.assertIsNone(trial['runtime'])
        other_url = hashlib.sha256(b'https://fixture.invalid/other').hexdigest()
        for obj, change in [(recovery, dict(saved_source=dict(proof, attempt_id='7'*32))),
                            (recovery, dict(terminal='cancelled')), (terminal, dict(source_page=None)),
                            (terminal, dict(source_url_sha256=other_url)),
                            (self.preview, dict(source_attempt=terminal['attempt_id'])),
                            (proof, dict(attempt_id='8'*32)), (proof, dict(summary_sha256='9'*64)),
                            (proof, dict(inventory_sha256='b'*64))]:
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                summarize()
        # Both records can agree with each other while disagreeing with the frozen URL.
        self.write(summary, json.dumps(dict(saved, source_url_sha256=other_url)))
        with patch.dict(proof, summary_sha256=corpus.sha(summary)):
            for url_sha in (self.current, other_url):
                with (self.subTest(terminal_url=url_sha), patch.dict(terminal, source_url_sha256=url_sha),
                      self.assertRaises(ValueError)):
                    summarize()
        self.write(summary, json.dumps(saved))
        for count in (None, 0, True, 1.0, -1):
            with self.subTest(served=count), patch.dict(self.preview['replay']) as replay:
                if count is None:
                    del replay['served']
                else:
                    replay['served'] = count
                rejected = summarize()
                self.assertEqual(rejected['counts']['verified_manual_reviews'], 0)
                self.assertEqual(rejected['counts']['unqualified_journeys'], 1)
                self.assertTrue(any('served' in issue for issue in rejected['cases'][0]['issues']))
        with patch.dict(self.preview['replay'], blocked=1):
            self.assertEqual(summarize()['counts']['verified_manual_reviews'], 1)
        for retained in (summary, inventory, self.manifest.with_name('index.html')):
            data = retained.read_bytes()
            retained.write_bytes(data + b'\n')
            with self.subTest(retained=retained.name), self.assertRaises(ValueError):
                summarize()
            retained.write_bytes(data)
        self.assertEqual(report['compiled_identity']['source_sha256'], receipt['source_sha256'])
        self.assertEqual(report['compiled_identity']['playwright_sha256'], receipt['playwright_sha256'])
        self.assertTrue(report['compiled_identity']['model_entry_order_requested'])
        for obj, change in [(original, dict(used_for_tuning=0)), (receipt['seeded_case'], dict(used_for_tuning=0)),
                            (receipt['evaluation']['case'], dict(model_unused=1))]:
            with self.subTest(change=change), patch.dict(obj, change), self.assertRaises(ValueError):
                summarize()
        for version in (6, 5):
            with (self.subTest(version=version), patch.dict(receipt, receipt_version=version),
                  patch.dict(self.preview['rehearsal'])):
                del receipt['detail_zoom_requested'], self.preview['rehearsal']['detail_zoom_enabled']
                if version == 5:
                    del receipt['model_entry_order_requested'], self.preview['rehearsal']['model_entry_order_enabled']
                self.assertEqual(summarize()['counts']['verified_manual_reviews'], 1)
        del receipt['package_manifest_sha256']
        with self.assertRaisesRegex(ValueError, 'package manifest'):
            summarize()

    def test_interrupted_development_receipts_cannot_mix_ordering_modes(self):
        cases = [dict(self.case, partition='development', candidate_snapshot_sha256='d' * 64,
                      id=name, family=name, input_manifest_sha256=digit * 64)
                 for name, digit in [('first', '1'), ('second', '2')]]
        path = self.write('corpus.json', json.dumps(dict(schema=6, corpus_id='order', revision=1, cases=cases)))
        receipts = []
        for case in cases:
            receipt = dict(complete=False, source_sha256='6' * 64, scenario='mixed',
                           sources={'tools/qualify_preparation_ui.py': '7' * 64},
                           original_case=panel.compiled_binding(case, corpus.sha(path)),
                           receipt_version=6, model_entry_order_requested=True, playwright_sha256='8' * 64,
                           steps=[dict(name='seed', interruption=dict(reason='operator_interrupt',
                                                                       owned_tree_drained=True))])
            receipts.append(self.write(case['id'] + '.json', json.dumps(receipt)))
        result = panel.summarize(path, receipts, 'development', self.root, compiled=True)
        self.assertEqual(result['counts']['harness_failures'], 2)
        self.assertIsNone(result['candidate'])
        self.assertIsNone(result['runtime'])
        self.assertEqual(result['compiled_identity'], dict(
            source_sha256=receipt['source_sha256'],
            qualifier_sha256=preparation.preparation_source_digest(receipt['sources']),
            playwright_sha256=receipt['playwright_sha256'], model_entry_order_requested=True,
            detail_zoom_requested=False))
        for changed in ('a' * 64, 'malformed'):
            receipts[-1].write_text(json.dumps(dict(receipt, playwright_sha256=changed)), encoding='utf-8')
            with self.subTest(changed=changed), self.assertRaisesRegex(ValueError, 'Playwright'):
                panel.summarize(path, receipts, 'development', self.root, compiled=True)
        receipt['model_entry_order_requested'] = False
        receipts[-1].write_text(json.dumps(receipt), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'different entry controllers'):
            panel.summarize(path, receipts, 'development', self.root, compiled=True)

    def test_terminal_document_requires_the_matching_archived_transition(self):
        stop = self.preview['rehearsal']['sections'][-1]
        receipt = stop.pop('document_transition')
        for candidate in (None, dict(receipt, from_url_sha256='d' * 64),
                          dict(receipt, url_sha256='d' * 64)):
            with self.subTest(receipt=candidate):
                stop['document_transition'] = candidate
                result = self.score()
                self.assertTrue(result['field_gate_passed'])
                self.assertFalse(corpus.case_passed(result))
                self.assertIn('Archived document transition does not bind the observed terminal view',
                              result['journey']['issues'])
        stop['document_transition'] = receipt
        self.assertTrue(corpus.case_passed(self.score()))

    def test_terminal_container_navigation_requires_the_bound_embedded_view(self):
        stop = self.preview['rehearsal']['sections'][-1]
        source = self.preview['views'][stop['view'] - 1]
        embedded = {
            'url_sha256': self.current,
            'document_sha256': 'a' * 64,
            'container_url_sha256': 'd' * 64,
            'container_document_sha256': 'e' * 64,
            'backend_document': 18,
        }
        source['embedded_document'] = embedded.copy()
        receipt = stop['document_transition']
        stop['document_transition'] = dict(receipt, from_url_sha256=embedded['container_url_sha256'],
                                           embedded_source=embedded)
        self.assertTrue(corpus.case_passed(self.score()))
        for key, changed in [('container_url_sha256', 'f' * 64),
                             ('container_document_sha256', 'f' * 64),
                             ('document_sha256', 'f' * 64), ('backend_document', 19)]:
            with self.subTest(key=key):
                source['embedded_document'][key] = changed
                result = self.score()
                self.assertTrue(result['field_gate_passed'])
                self.assertFalse(corpus.case_passed(result))
                source['embedded_document'][key] = embedded[key]
        del source['embedded_document']
        self.assertFalse(corpus.case_passed(self.score()))

    def test_container_navigation_needs_a_bound_embedded_destination(self):
        source, destination = self.preview['views'][:2]
        advance, stop = self.preview['rehearsal']['sections']
        embedded = {
            'url_sha256': 'd' * 64, 'document_sha256': 'e' * 64,
            'container_url_sha256': '6' * 64, 'container_document_sha256': '8' * 64,
            'backend_document': 33,
        }
        destination.update(document_url_sha256=embedded['url_sha256'], embedded_document=embedded.copy())
        stop['document_transition'].update(
            from_url_sha256=embedded['container_url_sha256'], embedded_source=embedded.copy())
        advance['document_transition'] = {
            'from_url_sha256': source['document_url_sha256'],
            'url_sha256': embedded['container_url_sha256'],
            'archive_body_sha256': '4' * 64, 'http_status': 200,
            'frame': 'root', 'loader': 'questions', 'network_request': 'questions-request',
        }
        self.assertFalse(corpus.case_passed(self.score()))
        advance['document_transition']['embedded_destination'] = embedded.copy()
        self.assertTrue(corpus.case_passed(self.score()))
        for key, invalid in [('container_document_sha256', '9' * 64),
                             ('document_sha256', '9' * 64), ('backend_document', 34)]:
            with self.subTest(key=key):
                advance['document_transition']['embedded_destination'][key] = invalid
                result = self.score()
                self.assertTrue(result['field_gate_passed'])
                self.assertFalse(corpus.case_passed(result))
                advance['document_transition']['embedded_destination'][key] = embedded[key]

    def test_manual_handoff_keeps_verified_entry_and_requires_archived_transition(self):
        self.fields.pop()
        self.views.pop()
        view = self.views[1]
        view['document_url_sha256'] = self.review
        view['independent_entry'] = {'barrier_count': 1, 'barriers': ['Sign-in required'], 'blocked': True}
        gate = self.case['expected_fields'][1]
        view['fields'][0].update(label='Password', kind='text')
        gate.update(label='Password', kind='text', answerability='unknown', expected=None)
        self.case['workflow']['terminal'] = {
            'kind': 'manual_review', 'reason': 'page_needs_review',
            'document_url_sha256': self.review, 'barriers': ['Sign-in required'],
        }
        advance = {'status': 'advanced', 'view': 1, 'to': 2}
        self.preview['rehearsal']['sections'] = [advance, {
            'status': 'stopped', 'view': 2, 'reason': 'page_needs_review',
        }]
        result = self.score()
        self.assertTrue(result['field_gate_passed'])
        self.assertFalse(corpus.case_passed(result))
        self.assertIn('Archived document transition does not bind the observed sections', result['journey']['issues'])
        advance['document_transition'] = {
            'from_url_sha256': self.current, 'url_sha256': self.review,
            'archive_body_sha256': 'a' * 64, 'http_status': 200,
            'frame': 'root', 'loader': 'next', 'network_request': 'next-request',
        }
        result = self.score()
        self.assertEqual(result['workflow_completion'], 'verified_declared_manual_review')
        self.assertEqual(result['fields']['verified_answerable'], 1)
        self.assertEqual(result['fields']['unknown_entered'], 0)
        advance['document_transition']['url_sha256'] = 'd' * 64
        self.assertFalse(corpus.case_passed(self.score()))

    def test_truth_rejects_duplicate_rows_and_incomplete_sections(self):
        rows = self.case['workflow']['terminal']['rows']
        rows[1]['key'] = rows[0]['key']
        with self.assertRaisesRegex(ValueError, 'Ambiguous final review'):
            self.bind()
        self.case['workflow']['sections'] = [['address'], ['address']]
        with self.assertRaisesRegex(ValueError, 'one declared section'):
            self.bind()


if __name__=='__main__':unittest.main()
