"""Qualification summaries must prove that the selected live tests ran."""
import importlib.util
import json
from pathlib import Path
import sys
from types import SimpleNamespace
import unittest
import tempfile
from unittest.mock import MagicMock, patch

TOOLS = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('rehearsal_qualification', TOOLS / 'qualify_rehearsal.py')
qualification = importlib.util.module_from_spec(spec)
with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
    spec.loader.exec_module(qualification)
    import qualify_history_ui
    import qualify_replay_receivers as receivers
    from native_qualification_profile import NativeQualificationProfile
    from qualify_document_journey import verify_browser_runtimes


class TestRecordedCases(unittest.TestCase):
    def test_form_activity_uses_one_separate_pdf_and_one_archived_lookup(self):
        with tempfile.TemporaryDirectory() as root:
            for case in ('form_activity', 'receiver', 'worker_contexts', 'transport_lifetimes', 'transient_popup'):
                folder = Path(root) / case
                folder.mkdir()
                path = receivers.prepare_archive(folder, folder / 'engine', {}, case)
                config = json.loads(path.read_bytes())
                content = Path(config['content_root'])
                manifest = json.loads((content / config['replay_manifest']).read_bytes())
                if case != 'form_activity':
                    self.assertNotIn('attachments', config)
                    self.assertNotEqual(manifest['entry_url'], receivers.FORM_ENTRY)
                    continue
                self.assertEqual(manifest['entry_url'], receivers.FORM_ENTRY)
                self.assertEqual([resource['url'] for resource in manifest['resources']],
                                 [receivers.FORM_ENTRY, 'https://fixture.invalid/saved-regions'])
                self.assertEqual(set(config['content_files']), {'index.html', 'regions.txt', 'replay.json'})
                attachment = config['attachments']
                sample = Path(attachment['root']) / 'sample-resume.pdf'
                self.assertFalse(sample.is_relative_to(content))
                self.assertEqual(sample.read_bytes(), qualification.fictional_pdf())
                self.assertEqual(attachment['files'], {sample.name: qualification.digest(sample)})

    def test_attachment_inputs_are_distinct_and_local_to_the_case(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for case in qualification.RECORDED_CASES:
                folder = root / case
                folder.mkdir()
                path = qualification.recorded_inputs(folder, root, {}, case)
                config = json.loads(path.read_bytes())
                self.assertEqual(config['content_files']['index.html'],
                                 qualification.digest(folder / 'content/index.html'))
                if case != 'nested-attachments':
                    self.assertNotIn('attachments', config)
                    self.assertEqual(config['schema'], 1)
                    continue
                self.assertEqual(config['schema'], 2)
                material = config['attachments']
                self.assertEqual(Path(material['root']), folder / 'rehearsal-attachments')
                self.assertEqual(set(material['files']), {'sample-resume.pdf', 'sample-cover-letter.pdf'})
                self.assertEqual(len(set(material['files'].values())), 2)
                for name, expected in material['files'].items():
                    self.assertEqual(qualification.digest(Path(material['root']) / name), expected)

    def test_recorded_cases_are_isolated_and_named(self):
        for extra in (['retained-answers', '--network-controls'], ['parent-change', '--public-egress'],
                      ['localized-answers', '--network-controls'], ['scrolling-review', '--public-egress'],
                      ['changed-answer', '--long-form-only'], ['arbitrary']):
            with self.subTest(extra=extra), patch.object(qualification, 'os', SimpleNamespace(name='nt')), \
                    patch.object(qualification, 'windows_session_id', return_value=0), \
                    patch.object(sys, 'argv', ['check', '--engine', 'unused', '--recorded-case', *extra]), \
                    patch.object(sys, 'stderr'), patch.object(qualification, 'inventory') as inventory:
                with self.assertRaises(SystemExit) as failure:
                    qualification.main()
                self.assertEqual(failure.exception.code, 2)
                inventory.assert_not_called()


class TestDocumentNativeProof(unittest.TestCase):
    def test_document_journey_verifies_the_runtime_at_each_producing_stage(self):
        profile = NativeQualificationProfile({}, {'backend': 'ROCm', 'draft_mode': 'embedded_mtp'}, None)
        runtime = {
            'engine': 'llama.cpp', 'version': 'fixture', 'commit': 'fixture', 'backend': 'ROCm',
            'device': 'ROCm0', 'weights_sha256': 'weights', 'projector_sha256': 'projector',
            'runtime_inventory_sha256': 'inventory', 'launch_args_sha256': 'arguments',
            'allocator_env_sha256': 'allocator', 'context_tokens': 65_536,
            'reasoning_effort': 'xhigh', 'stopped': True, 'verified_completions': 1,
            'draft_mode': 'embedded_mtp', 'decode_timing': {'drafts': {'proposed': 15, 'accepted': 8}},
        }
        visual = dict(runtime)
        journey = {'model_identity': runtime, 'documents': [{'id': 'fictional',
                   'draft_inference': dict(runtime), 'visual': {'report': {'inference': visual}}}]}
        self.assertEqual(verify_browser_runtimes(journey, 'documents', profile), 3)

        visual['launch_args_sha256'] = 'different'
        with self.assertRaisesRegex(RuntimeError, 'was not verified at visual'):
            verify_browser_runtimes(journey, 'documents', profile)
        visual['launch_args_sha256'] = 'arguments'
        visual['decode_timing'] = {'drafts': {'proposed': 15, 'accepted': 0}}
        with self.assertRaisesRegex(RuntimeError, 'accepted draft tokens'):
            verify_browser_runtimes(journey, 'documents', profile)


class TestQualificationDenominators(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(qualification, 'physical_reserve_bytes', return_value=3 * 1024**3))
        self.enterContext(patch.object(qualification, 'available_physical_bytes', return_value=24 * 1024**3))

    def test_explicit_reserve_cannot_lower_machine_minimum(self):
        gib = 1024**3
        with patch.object(qualification, 'physical_reserve_bytes', return_value=8 * gib), \
                patch.object(qualification, 'available_physical_bytes', return_value=12 * gib - 1), \
                patch.object(qualification.subprocess, 'Popen') as launch:
            with self.assertRaises(qualification.AdmissionRefused):
                qualification.run(['unused'], {}, Path('unused'), memory_limit_bytes=4 * gib,
                                  host_reserve_bytes=6 * gib)
            launch.assert_not_called()

    def test_long_form_rejects_network_controls_even_in_session_zero(self):
        for flag in ('--network-controls', '--public-egress'):
            with self.subTest(flag=flag), \
                    patch.object(qualification, 'os', SimpleNamespace(name='nt')), \
                    patch.object(qualification, 'windows_session_id', return_value=0), \
                    patch.object(sys, 'argv', ['check', '--engine', 'unused', '--long-form-only', flag]), \
                    patch.object(sys, 'stderr'), patch.object(qualification, 'inventory') as inventory:
                with self.assertRaises(SystemExit) as failure:
                    qualification.main()
                self.assertEqual(failure.exception.code, 2)
                inventory.assert_not_called()

    def test_interactive_controls_are_refused_before_allocating_a_runtime(self):
        for option in ['--network-controls', '--public-egress']:
            argv = ['qualify_rehearsal.py', '--engine', 'unused', option]
            with self.subTest(option=option), \
                    patch.object(qualification, 'os', SimpleNamespace(name='nt')), \
                    patch.object(qualification, 'windows_session_id', return_value=1), \
                    patch.object(sys, 'argv', argv), patch.object(sys, 'stderr'), \
                    patch.object(qualification, 'inventory') as inventory, \
                    patch.object(qualification.tempfile, 'mkdtemp') as allocate, \
                    patch.object(qualification, 'run') as launch:
                with self.assertRaises(SystemExit) as failure:
                    qualification.main()
                self.assertEqual(failure.exception.code, 2)
                inventory.assert_not_called()
                allocate.assert_not_called()
                launch.assert_not_called()

    def test_default_qualification_keeps_session_zero_isolated(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            argv = ['qualify_rehearsal.py', '--engine', temp]
            environment = {'WAYPOINT_BROWSER': 'unexpected-browser.exe'}
            with patch.object(qualification, 'os', SimpleNamespace(name='nt', environ=environment)), \
                    patch.object(qualification, 'windows_session_id', return_value=0), \
                    patch.object(sys, 'argv', argv), \
                    patch.object(qualification, 'inventory', return_value={}), \
                    patch.object(qualification.shutil, 'which', return_value='fixture-cargo'), \
                    patch.object(qualification.tempfile, 'mkdtemp', return_value=temp), \
                    patch.object(qualification, 'run', side_effect=RuntimeError('before launch')) as launch:
                with self.assertRaisesRegex(RuntimeError, 'before launch'):
                    qualification.main()
            command, child_environment, _ = launch.call_args.args
            self.assertIn('isolated_driver_fills_navigates_captures_and_removes_profile', command)
            self.assertEqual(child_environment['WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY'], '1')
            self.assertNotIn('WAYPOINT_BROWSER', child_environment)
            self.assertFalse((folder / 'control-engine').exists())

    def test_ram_monitor_keeps_observing_after_history_fills(self):
        available = [2] + [8] * 900 + [4]
        readings = iter(available)
        kernel = MagicMock()

        def sample(status):
            status._obj.available_physical = next(readings)
            status._obj.total_physical = 16
            return True

        kernel.GlobalMemoryStatusEx.side_effect = sample
        with patch.object(qualify_history_ui.ctypes, 'WinDLL', return_value=kernel, create=True):
            monitor = qualify_history_ui.RamSamples()
        with patch.object(monitor.stop, 'wait', side_effect=[False] * (len(available) - 1) + [True]):
            monitor.thread.start()
            monitor.thread.join(timeout=2)
        report = monitor.finish()

        self.assertEqual(report['observed_count'], len(available))
        self.assertEqual(report['count'], 900)
        self.assertEqual(report['minimum_available_bytes'], available[0])
        self.assertEqual([row['available_bytes'] for row in report['samples']], available[-900:])

    def test_explicit_memory_budget_requires_admission_before_launch(self):
        with tempfile.TemporaryDirectory() as temp, \
                patch.object(qualification, 'admit_child_memory_bytes', side_effect=ValueError('too large')) as admission, \
                patch.object(qualification.subprocess, 'Popen') as launch:
            with self.assertRaises(ValueError):
                qualification.run(['fictional-child'], {}, Path(temp) / 'run.log', memory_limit_bytes=20 * 1024**3)
            admission.assert_called_once_with(20 * 1024**3)
            launch.assert_not_called()

    def test_owned_child_inherits_isolated_browser_mode_only_on_desktop(self):
        environment = {'WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY': 'caller'}
        for session in [0, 1]:
            with self.subTest(session=session), tempfile.TemporaryDirectory() as temp, \
                    patch.object(qualification, 'os', SimpleNamespace(name='nt')), \
                    patch.object(qualification, 'windows_session_id', return_value=session), \
                    patch.object(qualification, 'admit_child_memory_bytes', return_value=4 * 1024**3), \
                    patch.object(qualification.subprocess, 'CREATE_NO_WINDOW', 0x08000000, create=True), \
                    patch.object(qualification.subprocess, 'Popen') as launch, \
                    patch.object(qualification, 'ChildContainment'), \
                    patch.object(qualification, 'resume_owned_child'):
                child = launch.return_value
                child.poll.return_value = child.wait.return_value = 0
                result = qualification.run(['fictional-child'], environment, Path(temp) / 'run.log')
                self.assertEqual(result['exit_code'], 0)
                self.assertEqual(launch.call_args.kwargs['env']['WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY'],
                                 '1' if session else 'caller')
        self.assertEqual(environment, {'WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY': 'caller'})

    def test_live_reserve_refuses_low_or_unavailable_memory(self):
        with patch.object(qualification, 'available_physical_bytes', return_value=3 * 1024**3):
            qualification.ensure_host_reserve()
        with patch.object(qualification, 'available_physical_bytes', return_value=3 * 1024**3 - 1):
            with self.assertRaisesRegex(RuntimeError, 'host RAM reserve'):
                qualification.ensure_host_reserve()
        with patch.object(qualification, 'available_physical_bytes', side_effect=OSError('unknown')):
            with self.assertRaises(OSError):
                qualification.ensure_host_reserve()

    def test_pressure_retains_the_stop_and_verifies_only_the_owned_containment(self):
        gib = 1024**3
        for cleanup_error in (None, RuntimeError('shutdown proof unavailable')):
            child = MagicMock()
            child.poll.return_value = None
            child.wait.return_value = 1
            containment = MagicMock()
            containment.peak_job_commit_bytes.return_value = gib
            containment.close.side_effect = cleanup_error
            with self.subTest(cleanup_error=cleanup_error), tempfile.TemporaryDirectory() as temp, \
                    patch.object(qualification, 'available_physical_bytes', side_effect=[16 * gib, 5 * gib]), \
                    patch.object(qualification.subprocess, 'CREATE_NO_WINDOW', 0x08000000, create=True), \
                    patch.object(qualification.subprocess, 'Popen', return_value=child), \
                    patch.object(qualification, 'ChildContainment', return_value=containment), \
                    patch.object(qualification, 'resume_owned_child'):
                log = Path(temp) / 'run.log'
                with self.assertRaisesRegex(qualification.QualificationInterrupted, 'host RAM reserve') as stopped:
                    qualification.run(['fictional-child'], {}, log, memory_limit_bytes=4 * gib,
                                      host_reserve_bytes=6 * gib)
                result = stopped.exception.result
                self.assertEqual(result['exit_code'], 1)
                self.assertEqual(result['peak_job_commit_bytes'], gib)
                self.assertEqual(result['log_sha256'], qualification.digest(log))
                expected = {'reason': 'host_ram_reserve', 'available_bytes': 5 * gib,
                            'required_bytes': 6 * gib, 'owned_tree_drained': cleanup_error is None}
                if cleanup_error is not None:
                    expected['cleanup_error_type'] = 'RuntimeError'
                self.assertEqual(result['interruption'], expected)
                self.assertIs(stopped.exception.__cause__, cleanup_error)
            containment.close.assert_called_once()
            child.wait.assert_called_once_with(timeout=5)
            child.kill.assert_not_called()

    def test_operator_interrupt_retains_the_log_and_owned_process_outcome(self):
        gib = 1024**3
        for cleanup_error in (None, OSError('shutdown proof unavailable')):
            child = MagicMock()
            child.poll.return_value = None
            child.wait.return_value = 1
            containment = MagicMock()
            containment.peak_job_commit_bytes.return_value = gib
            containment.close.side_effect = cleanup_error
            with self.subTest(cleanup_error=cleanup_error), tempfile.TemporaryDirectory() as temp, \
                    patch.object(qualification, 'available_physical_bytes', return_value=16 * gib), \
                    patch.object(qualification.subprocess, 'CREATE_NO_WINDOW', 0x08000000, create=True), \
                    patch.object(qualification.subprocess, 'Popen', return_value=child), \
                    patch.object(qualification, 'ChildContainment', return_value=containment), \
                    patch.object(qualification, 'resume_owned_child'), \
                    patch.object(qualification.time, 'sleep', side_effect=KeyboardInterrupt):
                log = Path(temp) / 'run.log'
                with self.assertRaises(qualification.QualificationInterrupted) as stopped:
                    qualification.run(['fictional-child'], {}, log, memory_limit_bytes=4 * gib,
                                      host_reserve_bytes=6 * gib)
                result = stopped.exception.result
                self.assertEqual(result['interruption']['reason'], 'operator_interrupt')
                self.assertIs(result['interruption']['owned_tree_drained'], cleanup_error is None)
                self.assertEqual(result['log_sha256'], qualification.digest(log))
                self.assertIs(stopped.exception.__cause__, cleanup_error)
            containment.close.assert_called_once()
            child.wait.assert_called_once_with(timeout=5)
            child.kill.assert_not_called()

    def test_exact_rust_and_python_runs_are_counted(self):
        self.assertEqual(qualification.test_denominator(
            'test result: \x1b[32mok\x1b[0m. 2 passed; 0 failed; 0 ignored; 0 measured;', 'rust', 2),
            {'executed_tests': 2, 'ignored_tests': 0})
        self.assertEqual(qualification.test_denominator('Ran 6 tests in 1.0s\n\nOK\n', 'python', 6),
                         {'executed_tests': 6, 'ignored_tests': 0})

    def test_zero_ignored_failed_or_ambiguous_runs_are_refused(self):
        for summary in [
            'test result: ok. 0 passed; 0 failed; 0 ignored;',
            'test result: ok. 1 passed; 0 failed; 1 ignored;',
            'test result: ok. 2 passed; 1 failed; 0 ignored;',
            'test result: ok. 2 passed; 0 failed; 0 ignored;\n' * 2,
            'compilation succeeded',
        ]:
            with self.subTest(summary=summary), self.assertRaises(RuntimeError):
                qualification.test_denominator(summary, 'rust', 2)
        for summary in ['Ran 6 tests in 1.0s\nOK (skipped=1)\n', 'Ran 0 tests in 0.0s\nOK\n', 'OK']:
            with self.subTest(summary=summary), self.assertRaises(RuntimeError):
                qualification.test_denominator(summary, 'python', 6)

    def test_control_cleanup_removes_only_the_owned_execution_directory(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            control = folder / 'control-engine'
            control.mkdir()
            (control / 'fixture.bin').write_bytes(b'fictional runtime')
            source = folder / 'source.bin'
            source.write_bytes(b'preserve source')
            qualification.cleanup_control_runtime(folder)
            self.assertFalse(control.exists())
            self.assertEqual(source.read_bytes(), b'preserve source')

    def test_cleanup_failure_cannot_leave_a_successful_receipt(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            evidence = {'complete': True}
            with patch.object(qualification, 'cleanup_control_runtime', side_effect=RuntimeError('fixture')):
                with self.assertRaises(RuntimeError): qualification.finish_evidence(evidence, folder)
            self.assertFalse(evidence['complete'])
            self.assertFalse(evidence['control_cleanup_complete'])
            self.assertTrue((folder / 'result.private.json').is_file())


class TestReplaySelection(unittest.TestCase):
    def test_frame_control_selection_refuses_mixed_denominators_before_any_runtime_work(self):
        spec = importlib.util.spec_from_file_location('replay_selection', TOOLS / 'qualify_replay.py')
        replay = importlib.util.module_from_spec(spec)
        with patch.object(sys, 'path', [str(TOOLS), *sys.path]):
            spec.loader.exec_module(replay)
        for option in ['--frame-churn', '--alias-lifecycle']:
            with self.subTest(option=option), \
                    patch.object(sys, 'argv', ['qualify_replay.py', '--engine', 'unused', '--frame-controls', option]), \
                    patch.object(replay, 'inventory') as inventory, \
                    patch.object(replay.tempfile, 'mkdtemp') as allocate, \
                    patch.object(replay, 'run') as launch, \
                    patch.object(sys, 'stderr'):
                with self.assertRaises(SystemExit) as failure:
                    replay.main()
                self.assertEqual(failure.exception.code, 2)
                inventory.assert_not_called()
                allocate.assert_not_called()
                launch.assert_not_called()


if __name__ == '__main__':
    unittest.main()
