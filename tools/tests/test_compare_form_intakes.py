"""Compare separate fictional freezes without revealing case-level held-out inputs."""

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
    from form_corpus import sha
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
        report = comparison.compare_intakes(self.panel, spec, preflight_held_out=True)
        proof = report['held_out_preflight']
        self.assertTrue(proof['meets_declared_minima'])
        self.assertEqual(proof['planned'], dict(eligible=60, manual=24, families=10, locales=2))
        self.assertEqual(proof['verified_cases'], 84)
        self.assertRegex(proof['bindings_sha256'], r'^[0-9a-f]{64}$')
        for value in ('fictional-0', 'family-1', 'Alex', str(self.root)):
            self.assertNotIn(value, json.dumps(report))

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
