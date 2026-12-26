"""Use only small fictional files, including for the registered-input branch."""
from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import measure_strata_verification as probe


class VerificationTests(unittest.TestCase):
    def setUp(self):
        target = probe.REPO / 'target'
        target.mkdir(exist_ok=True)
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory(dir=target))).resolve()
        self.enterContext(patch.object(probe, 'REPO', self.root))
        self.enterContext(patch.object(probe, 'installed_directory', return_value=str(self.root)))
        # Rewriting the actual Windows environment drops empty values inherited
        # by later subprocesses, including Git's per-command configuration.
        self.enterContext(patch.object(probe.os, 'environ', {**probe.os.environ, 'SJS_STRATA_MODEL': probe.control.MUSE}))

    def invoke(self, *args, status=0):
        with redirect_stdout(io.StringIO()) as output:
            self.assertEqual(probe.main(args), status)
        self.assertNotIn(self.root.name, output.getvalue())
        return json.loads(output.getvalue())

    def test_default_checks_failures_and_measures_one_pass_only(self):
        with patch.object(probe.worker, 'hold', wraps=probe.worker.hold) as hold:
            result = self.invoke('--tiles', '5')
        probe.installed_directory.assert_not_called()
        self.assertEqual(result['mode'], 'synthetic')
        self.assertTrue(result['synthetic_size_and_digest_rejected'])
        self.assertEqual(hold.call_count, 5)  # two rejection checks and three measured files
        observed = result['observed']
        self.assertEqual(observed['hold_calls'], 3)
        self.assertEqual(observed['verified_files'], 3)
        self.assertGreater(observed['elapsed_ns'], 0)
        size = sum(call.args[3] for call in hold.call_args_list[2:])
        self.assertEqual(observed['bytes_read'], size)
        self.assertEqual(result['projected']['fresh_per_tile'],
                         dict(clients=5, hold_calls=15, logical_bytes=5 * size))
        self.assertEqual(result['projected']['one_client'], dict(clients=1, hold_calls=3, logical_bytes=size))
        self.assertFalse(any((self.root / 'target').iterdir()))

    def test_registered_mode_checks_each_pin_and_suppresses_invalid_projections(self):
        self.enterContext(patch.object(probe, 'host_guard', return_value=lambda: None))
        args = []
        for flag, role in (('--draft', 'DFLASH'), ('--model', 'MUSE_WEIGHTS'), ('--mmproj', 'MUSE_PROJECTOR')):
            path = self.root / (role + '.gguf')
            path.write_bytes(b'abc')
            args.extend((flag, str(path)))
            self.enterContext(patch.object(probe.control, role, (path.name, 3, hashlib.sha256(b'abc').hexdigest())))
        profile = self.root / f'strata-{probe.control.MUSE}.json'
        config = dict(model_name=probe.control.MUSE, backend='hip', arch='muse-glimmer',
                      exe='component:strata-glimmer', args=args)
        profile.write_text(json.dumps(config))
        self.assertEqual(self.invoke('--installed')['observed']['bytes_read'], 9)
        path.write_bytes(b'bad')
        report = self.invoke('--installed', status=1)
        self.assertEqual(report['observed']['bytes_read'], 9)
        self.assertEqual(report['observed']['verified_files'], 2)
        self.assertNotIn('projected', report)
        path.write_bytes(b'wrong size')
        self.assertEqual(self.invoke('--installed', status=1)['observed'], {})
        path.write_bytes(b'abc')
        for change in (dict(model_name='other'), dict(args=args + args[:2]), dict(args=args[:-2]),
                       dict(args=args[:-1] + [args[1]]), dict(before_load='unexpected')):
            with self.subTest(keys=list(change)):
                profile.write_text(json.dumps({**config, **change}))
                self.assertEqual(self.invoke('--installed', status=1)['observed'], {})

    def test_pressure_mid_digest_retains_partial_counts_and_releases_file(self):
        path = self.root / 'input'
        path.write_bytes(b'x' * 1024**2)
        observed = {}

        def pressure():
            if observed['bytes_read']:
                raise probe.Refused('pressure')

        with self.assertRaisesRegex(probe.Refused, 'pressure'):
            probe.measure([(self.root, (path.name, path.stat().st_size, '0' * 64))], observed, pressure)
        self.assertTrue(0 < observed['bytes_read'] < path.stat().st_size)
        self.assertEqual(observed['verified_files'], 0)
        path.unlink()

    def test_registration_error_does_not_disclose_a_private_path(self):
        with (patch.object(probe, 'host_guard', return_value=lambda: None),
              patch.object(probe, 'installed_directory', side_effect=OSError(str(self.root)))):
            report = self.invoke('--installed', status=1)
        self.assertEqual(report['observed'], {})
        self.assertNotIn('projected', report)

    def test_busy_cpu_and_changed_free_memory_stop_work(self):
        gib = 2**30
        normal = (16 * gib, 40 * gib, 64 * gib)
        with (patch.object(probe, 'os', SimpleNamespace(name='nt')),
              patch.object(probe.time, 'sleep'),
              patch.object(probe.time, 'monotonic', side_effect=[0, .3, 0, .3, .6]),
              patch.object(probe.worker, 'available', side_effect=[normal] * 4 + [(6 * gib, *normal[1:])]),
              patch.object(probe, 'cpu_times', side_effect=[(0, 0), (40, 100), (0, 0), (90, 100)])):
            with self.assertRaisesRegex(probe.Refused, 'cpu_busy'):
                probe.host_guard({})
            stats = {}
            check = probe.host_guard(stats)
            with self.assertRaisesRegex(probe.Refused, 'memory_pressure'):
                check()
        self.assertEqual(stats['minimum_available_bytes'], 6 * gib)
        self.assertEqual(stats['peak_cpu_percent'], 10)
