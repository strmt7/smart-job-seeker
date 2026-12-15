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
