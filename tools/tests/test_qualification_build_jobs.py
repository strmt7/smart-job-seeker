"""Verify the environment at the shared qualification process boundary."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_rehearsal as qualification


class TestQualificationBuildJobs(unittest.TestCase):
    def launch(self, command, parent, environment):
        original_command = command.copy()
        original_parent = parent.copy()
        original_environment = environment.copy()
        with (
            patch.object(qualification, 'os', SimpleNamespace(name='nt', environ=parent)),
            patch.object(qualification, 'windows_session_id', return_value=1),
            patch.object(qualification, 'physical_reserve_bytes', return_value=1024**3),
            patch.object(qualification, 'available_physical_bytes', return_value=16 * 1024**3),
            patch.object(qualification.subprocess, 'CREATE_NO_WINDOW', 0x08000000, create=True),
            patch.object(qualification.subprocess, 'Popen') as launch,
            patch.object(qualification, 'ChildContainment'),
            patch.object(qualification, 'resume_owned_child'),
            patch.object(qualification, 'digest'),
        ):
            launch.return_value.poll.return_value = launch.return_value.wait.return_value = 0
            qualification.run(command, environment, MagicMock(spec=Path), host_reserve_bytes=1024**3)
        self.assertEqual(parent, original_parent)
        self.assertEqual(environment, original_environment)
        self.assertEqual(launch.call_args.args[0], original_command)
        child = launch.call_args.kwargs['env']
        self.assertEqual(child['WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY'], '1')
        return child

    def test_single_job_survives_nested_qualifiers_and_build_wrappers(self):
        parent = {'CARGO_BUILD_JOBS': '1'}
        for command in (
            ['python', '-B', 'qualify_rehearsal.py'],
            ['pwsh', '-File', 'build-windows.ps1', '-Test', '-Ignored'],
            ['cargo', 'test', '--', '--ignored', '--test-threads=1'],
        ):
            with self.subTest(command=command):
                requested = dict(parent, CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='4')
                parent = self.launch(command, parent, requested)
                self.assertEqual(parent['CARGO_BUILD_JOBS'], '1')
                self.assertEqual(parent['RUST_TEST_THREADS'], '4')

    def test_qualifier_limits_still_apply_without_a_single_job_request(self):
        for value in (None, '2', '8', 'default', '-1', '0', 'invalid'):
            parent = {} if value is None else {'CARGO_BUILD_JOBS': value}
            for limit in ('1', '2'):
                with self.subTest(value=value, limit=limit):
                    child = self.launch(['cargo', 'test'], parent, {'CARGO_BUILD_JOBS': limit})
                    self.assertEqual(child['CARGO_BUILD_JOBS'], limit)

    def test_does_not_add_build_settings_to_filtered_environments(self):
        child = self.launch(['node', 'ui.cjs'], {'CARGO_BUILD_JOBS': '1'}, {})
        self.assertNotIn('CARGO_BUILD_JOBS', child)
