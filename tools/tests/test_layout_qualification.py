"""Rendered checks require explicit evidence and confirmed owned cleanup."""
import copy
import importlib.util
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

TOOLS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('layout_qualification', TOOLS / 'qualify_layout.py')
qualification = importlib.util.module_from_spec(spec)
with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
    spec.loader.exec_module(qualification)


class LayoutQualificationTests(unittest.TestCase):
    def visual(self):
        return {'complete': True, 'errors': [], 'cases': ['fictional rendered journey'],
                'cleanup': {'errors': [], 'appExited': True, 'contextClosed': True, 'browserDisconnected': True}}

    def layout(self, zoom=True):
        return {'completed': True, 'failures': [], 'scriptErrors': [], 'cases': [{'label': 'rendered case'}],
                'cleanup': {'errors': [], 'appExited': True}, 'browserZoom': zoom,
                'build': {'compiledAssets': True, 'executableSha256': 'a' * 64},
                'accessibilityChecks': [
                    {'label': f'{size}@1:{view}', 'controls': 3, 'unnamed': []}
                    for size in ('320x568', '1280x960')
                    for view in ('job', 'profile', 'documents', 'settings', 'applications')
                ]}

    def test_incomplete_visual_runs_and_failed_or_unknown_cleanup_never_pass(self):
        qualification.check_native_result('visual-followups', self.visual())
        for field, value in [('complete',False),('complete','true'),('errors',['failure']),
                             ('error','native failure'),('cases',[]),('cases','not a denominator')]:
            report=self.visual();report[field]=value
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                qualification.check_native_result('visual-followups',report)
        for field in ['appExited','contextClosed','browserDisconnected','errors']:
            for value in [None,False,'unknown']:
                report=self.visual();report['cleanup'][field]=value
                with self.subTest(field=field,value=value), self.assertRaises(RuntimeError):
                    qualification.check_native_result('visual-followups',report)
        with self.assertRaises(RuntimeError): qualification.check_native_result('visual-followups',[])

    def test_layout_checks_retain_their_existing_failure_and_cleanup_requirements(self):
        report = self.layout()
        qualification.check_native_result('layout',report)
        for invalid in [self.layout(False), self.layout(None), self.layout(1)]:
            with self.assertRaisesRegex(RuntimeError, 'explicit zoom result'):
                qualification.check_native_result('layout', invalid)
        for field, value in [('cases', []), ('cases', 'unknown'), ('completed', 'true'),
                             ('failures', ['failure']), ('scriptErrors', None), ('cleanup', None)]:
            invalid=copy.deepcopy(report);invalid[field]=value
            with self.subTest(field=field, value=value), self.assertRaises(RuntimeError):
                qualification.check_native_result('layout',invalid)
        report['cleanup']['appExited']=False
        with self.assertRaises(RuntimeError): qualification.check_native_result('layout',report)
        with self.assertRaises(ValueError): qualification.check_native_result('unknown',{})

    def test_viewport_results_require_an_explicit_scope(self):
        qualification.check_native_result('viewport', self.layout(False))
        for invalid in [self.layout(None), self.layout(True), self.layout(0)]:
            with self.assertRaisesRegex(RuntimeError, 'viewport-only'):
                qualification.check_native_result('viewport', invalid)

    def test_asset_scope_and_executable_digest_match_the_requested_run(self):
        report = self.layout()
        qualification.check_native_result('layout', report, executable_sha256='a' * 64)
        with self.assertRaisesRegex(RuntimeError, 'expected executable'):
            qualification.check_native_result('layout', report, executable_sha256='b' * 64)
        report['build']['compiledAssets'] = False
        qualification.check_native_result('layout', report, source_assets=True)
        with self.assertRaisesRegex(RuntimeError, 'requested qualification scope'):
            qualification.check_native_result('layout', report)

    def test_accessible_name_checks_cover_the_expected_rendered_views(self):
        report = self.layout()
        qualification.check_native_result('layout', report)
        for change in ('missing', 'duplicate', 'wrong label', 'zero controls', 'unnamed', 'malformed'):
            invalid = copy.deepcopy(report)
            checks = invalid['accessibilityChecks']
            if change == 'missing': checks.pop()
            elif change == 'duplicate': checks[-1] = checks[0]
            elif change == 'wrong label': checks[0]['label'] = 'other view'
            elif change == 'zero controls': checks[0]['controls'] = 0
            elif change == 'unnamed': checks[0]['unnamed'] = ['button']
            else: checks[0] = None
            with self.subTest(change=change), self.assertRaisesRegex(RuntimeError, 'accessible-name'):
                qualification.check_native_result('layout', invalid)
        report['accessibilityChecks'] = []
        qualification.check_native_result('viewport', {**report, 'browserZoom': False}, quick=True)
        with self.assertRaisesRegex(RuntimeError, 'accessible-name'):
            qualification.check_native_result('layout', report)

    def test_unsupported_fast_visual_mode_cannot_start_a_child(self):
        argv = ['qualify_layout.py', '--flow', 'visual-followups', '--quick', '--node', sys.executable]
        with patch.object(sys, 'argv', argv), patch.object(qualification, 'os', SimpleNamespace(name='nt')), \
                patch.object(qualification, 'run') as run, self.assertRaises(SystemExit):
            qualification.main()
        run.assert_not_called()

    def test_explicit_node_starts_the_controller_without_searching_path(self):
        argv = ['qualify_layout.py', '--flow', 'viewport', '--node', sys.executable]
        with TemporaryDirectory() as folder, patch.object(sys, 'argv', argv), \
                patch.object(qualification, 'os', SimpleNamespace(name='nt', environ={'PATH': ''})), \
                patch.object(qualification.shutil, 'which') as which, \
                patch.object(qualification.tempfile, 'mkdtemp', return_value=folder), \
                patch.object(qualification, 'available_physical_bytes', return_value=1), \
                patch.object(qualification, 'run', side_effect=RuntimeError('test stop')) as run:
            with self.assertRaisesRegex(RuntimeError, 'test stop'):
                qualification.main()
        which.assert_not_called()
        command, env, _, _ = run.call_args.args
        self.assertEqual(command[0], str(Path(sys.executable).resolve()))
        self.assertEqual(command[2:], ['--geometry-only'])
        self.assertEqual(env['PATH'], '')


if __name__ == '__main__': unittest.main()
