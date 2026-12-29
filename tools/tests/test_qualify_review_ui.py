"""Replaying a review requires a current, independently reopened cancellation result."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_review_ui as ui


class ReviewReplayTests(unittest.TestCase):
    def test_page_review_passes_only_the_strata_registration_location(self):
        env = dict(SJS_STRATA_MODEL='other', SJS_STRATA_INSTALL='installed',
                   WAYPOINT_STRATA_VISION_SEED='7', WAYPOINT_STRATA_SHARED_ONLY='0', PATH='kept')
        with patch.dict(ui.os.environ, env, clear=True):
            self.assertEqual(ui.review_environment(True), dict(SJS_STRATA_INSTALL='installed', PATH='kept'))
            self.assertEqual(ui.review_environment(False), dict(PATH='kept'))

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name).resolve()
        target = root / 'target'
        self.folder = target / 'rendered-form-vision-run-fixture'
        self.folder.mkdir(parents=True)
        native = target / 'rendered-form-vision-native-fixture'
        native.mkdir()
        (root / 'tools').mkdir()
        launcher = root / 'tools/qualify_history_drafts.py'
        launcher.write_bytes(b'launcher')
        self.report = native / 'results.private.json'
        self.report.write_text(json.dumps({'mapping': {'cancellation': {
            'first_token': True, 'browser_closed': True, 'scratch_removed': True,
            'observed_non_read_requests': 0, 'result': {'status': 'failed'},
            'workspace': {'requested': {'status': 'stopping'}}, 'private_detail': 'excluded',
        }}}), encoding='utf-8')
        counts = {'executed_tests': 1, 'ignored_tests': 0}
        self.trial = dict(complete=True, engine='Strata', suite='rendered-form-vision',
                          tests=counts, reopen={'tests': counts}, browser_sha256='engine',
                          launcher_sha256=ui.digest(launcher), native=str(native),
                          sources={'app.js': 'source'}, result_sha256=ui.digest(self.report))
        self.enterContext(patch.object(ui, 'REPO', root))
        self.enterContext(patch.object(ui, 'source_snapshot', return_value={'app.js': 'source'}))

    def replay(self):
        (self.folder / 'result.private.json').write_text(json.dumps(self.trial), encoding='utf-8')
        return ui.recorded_rescan(self.folder, 'engine')

    def test_only_workspace_replies_reach_the_browser_controller(self):
        replies, digest = self.replay()
        self.assertEqual(set(replies), {'requested', 'result'})
        self.assertEqual(digest, self.trial['result_sha256'])

    def test_changed_evidence_is_refused(self):
        self.report.write_bytes(b'{}')
        with self.assertRaisesRegex(ValueError, 'native result changed'):
            self.replay()

    def test_wrong_profile_unfinished_reopen_and_stale_sources_are_refused(self):
        for key, value in [('browser_sha256', 'other'), ('complete', False),
                           ('reopen', {'tests': {}}), ('sources', {'app.js': 'old'})]:
            with self.subTest(key=key), patch.dict(self.trial, {key: value}), self.assertRaises(ValueError):
                self.replay()


class NativePageCasesTests(unittest.TestCase):
    def test_ranking_requires_complete_and_distinct_evidence(self):
        cases = [dict(fixture=name, image_sha256=digit * 64, visual=True, ranked=True, writes=0,
                      unchanged=True, replaced=True, eligible=count, message='private')
                 for name, digit, count in zip(ui.RANKING_CASES, 'ab', [12, 3], strict=True)]

        def verify(rows):
            return ui.ranking_receipts('\n'.join('test ... Link advice ' + json.dumps(row) for row in rows))

        self.assertEqual([row['eligible'] for row in verify(cases)], [12, 3])
        self.assertNotIn('private', json.dumps(verify(cases)))
        for key, value in [('writes', 1), ('visual', False), ('ranked', False), ('unchanged', False),
                           ('replaced', False), ('eligible', 10), ('image_sha256', 'b' * 64)]:
            with self.subTest(key=key), patch.dict(cases[0], {key: value}), self.assertRaises(RuntimeError):
                verify(cases)
        for rows in (cases[:1], cases[::-1], cases * 2):
            with self.assertRaises(RuntimeError):
                verify(rows)

    def test_only_employer_fixtures_are_staged_for_ranking(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            manifest = ui.stage_page_cases(folder, folder / 'browser', {}, ranking=True)
            config = json.loads(manifest.read_bytes())
            self.assertEqual(config['entry'], ui.RANKING_CASES[0])
            self.assertEqual(set(config['content_files']), set(ui.RANKING_CASES))
            for name in ui.RANKING_CASES:
                page = folder / 'content' / name
                self.assertEqual(ui.digest(page), config['content_files'][name])
                self.assertNotIn('<script', page.read_text(encoding='utf-8').lower())

    def test_only_the_frozen_fictional_pages_are_staged(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            manifest = ui.stage_page_cases(folder, folder / 'browser', {'engine': 'hash'})
            config = json.loads(manifest.read_bytes())
            self.assertEqual(config['entry'], 'form.html')
            content = Path(config['content_root'])
            self.assertEqual(content, folder / 'content')
            self.assertEqual(set(config['content_files']), set(ui.PAGE_CASES))
            self.assertEqual(config['content_files'], {p.name: ui.digest(p) for p in content.iterdir()})
            for page in content.iterdir():
                self.assertNotIn('<script', page.read_text(encoding='utf-8').lower())
            self.assertIn('Register your interest', (content / 'listing.html').read_text(encoding='utf-8'))

    def test_missing_and_duplicate_outputs_cannot_pass(self):
        rows = ['test ... Page advice ' + json.dumps(dict(fixture=name, image_sha256='a'*64, message='private'))
                for name in ui.PAGE_CASES]
        records = ui.page_receipts('\n'.join(rows))
        self.assertEqual([row['fixture'] for row in records], list(ui.PAGE_CASES))
        self.assertNotIn('private', json.dumps(records))
        for bad in (rows[:-1], rows + rows[:1], rows[::-1], [rows[1], rows[1], rows[2]],
                    [rows[0].replace('a'*64, 'x'*64), *rows[1:]]):
            with self.assertRaises(RuntimeError):
                ui.page_receipts('\n'.join(bad))

    def test_regional_pages_are_distinct_from_single_listing_controls(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            manifest = ui.stage_page_cases(folder, folder / 'browser', {}, regional=True)
            config = json.loads(manifest.read_bytes())
            self.assertEqual(config['entry'], 'locations.html')
            self.assertEqual(set(config['content_files']), {'locations.html', 'branches.html'})
            for name, title in zip(ui.REGIONAL_CASES, ('Field Operations Coordinator', 'Αναλυτής Δεδομένων')):
                html = (Path(config['content_root']) / name).read_text(encoding='utf-8')
                self.assertEqual(html.count('<h2>' + title + '</h2>'), 2)
                self.assertNotIn('<script', html.lower())

    def test_regional_receipt_keeps_baseline_misses_and_rejects_repeated_views(self):
        def log(entries):
            return '\n'.join('Regional advice ' + json.dumps(row) for row in entries)
        rows = [dict(fixture=name, document_match=True, viewport_match=False,
                     document_hash='a'*64, viewport_hash='b'*64, writes=0, document='private')
                for name in ui.REGIONAL_CASES]
        result = ui.regional_receipts(log(rows))
        self.assertFalse(result[0]['viewport_match'])
        self.assertNotIn('private', json.dumps(result))
        for bad in (rows[:1], rows[::-1], rows + rows,
                    [dict(rows[0], document_match=False), rows[1]],
                    [dict(rows[0], viewport_hash='a'*64), rows[1]],
                    [dict(rows[0], writes=1), rows[1]]):
            with self.assertRaises(RuntimeError):
                ui.regional_receipts(log(bad))
