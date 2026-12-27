"""Verify the environment at the shared qualification process boundary."""
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_rehearsal as qualification


class TestQualificationBuildJobs(unittest.TestCase):
    def test_build_uses_one_launch_sample_and_keeps_the_live_reserve(self):
        gib = 1024**3
        # A real build was refused when two samples differed by just 336 KiB.
        cases = [(32 * gib, 6 * gib, 8 * gib), (14 * gib, 6 * gib, 7 * gib),
                 (11 * gib, 6 * gib, 5 * gib), (10 * gib, gib, 5 * gib),
                 (13_107_953_664, 6_830_538_752, 6_277_414_912)]
        for available, reserve, expected in cases:
            with (self.subTest(available=available), patch.object(qualification, 'windows_session_id', return_value=1),
                  patch.object(qualification, 'physical_reserve_bytes', return_value=reserve),
                  patch.object(qualification, 'available_physical_bytes', side_effect=[available]) as sample,
                  patch.object(qualification.subprocess, 'CREATE_NO_WINDOW', 0x08000000, create=True),
                  patch.object(qualification.subprocess, 'Popen') as launch,
                  patch.object(qualification, 'ChildContainment') as job,
                  patch.object(qualification, 'resume_owned_child'),
                  patch.object(qualification, 'ensure_host_reserve') as guard,
                  patch.object(qualification, 'digest')):
                launch.return_value.poll.side_effect = [None, 0, 0]
                log = MagicMock(spec=Path)
                log.stat.return_value.st_size = 0
                result = qualification.run(['cargo', 'test'], {'CARGO_BUILD_JOBS': '1'}, log,
                                           memory_limit_bytes=8 * gib, host_reserve_bytes=gib, minimum_build_mib=5120)
                self.assertEqual(result['job_memory_limit'], expected)
                job.assert_called_once_with(launch.return_value, expected)
                sample.assert_called_once_with()
                guard.assert_called_once_with(reserve)

    def test_build_never_shrinks_below_its_minimum_or_changes_other_stages(self):
        gib = 1024**3
        for free, reserve in ((11, 6), (10, 1)):
            with (self.subTest(free=free), patch.object(qualification, 'physical_reserve_bytes', return_value=reserve * gib),
                  patch.object(qualification, 'available_physical_bytes', return_value=free * gib - 1),
                  patch.object(qualification.subprocess, 'Popen') as launch):
                def run(jobs='1', floor=5120, keep=gib):
                    qualification.run(['cargo'], {'CARGO_BUILD_JOBS': jobs}, Path('unused'),
                                      memory_limit_bytes=8 * gib, host_reserve_bytes=keep, minimum_build_mib=floor)

                with self.assertRaises(qualification.AdmissionRefused) as refused:
                    run()
                self.assertEqual(refused.exception.details, dict(available_bytes=free * gib - 1,
                                                                 required_bytes=free * gib))
                for args in (dict(jobs='2'), dict(floor=True), dict(floor=-1), dict(floor=8193), dict(keep=None)):
                    with self.assertRaises(ValueError):
                        run(**args)
                launch.assert_not_called()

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
