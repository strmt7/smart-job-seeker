"""Exercise the native package transaction with small fictional HTTP responses."""
from email.message import Message
import hashlib
import io
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
WORKER = runpy.run_path(str(ROOT / 'apps/web_app/src/native_model_download.py'))


class Response(io.BytesIO):
    def __init__(self, data, declared, status, byte_range=None):
        super().__init__(data)
        self.url = 'https://us.aws.cdn.hf.co/fixture'
        self.status = status
        self.headers = Message()
        self.headers['Content-Length'] = str(declared)
        if byte_range:
            self.headers['Content-Range'] = byte_range


class FixtureSource:
    def __init__(self, responses):
        self.responses = list(responses)
        self.requests = []

    def open(self, request, timeout):
        self.requests.append((request.full_url, request.get_header('Range'), timeout))
        return self.responses.pop(0)


class NativeDownloadTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix='native-install-test-', dir=ROOT / 'target')
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        self.weights = b'GGUF-fictitious-weights'
        self.projector = b'GGUF-fictitious-vision'

        def part(name, data):
            return {'name': name, 'size': len(data), 'sha256': hashlib.sha256(data).hexdigest()}

        self.catalogue = {'schema': 1, 'repository': 'unsloth/Qwen3.8-27B-GGUF', 'revision': 'a' * 40,
                          'license': 'Apache-2.0', 'weights': part('weights.gguf', self.weights),
                          'projector': part('vision.gguf', self.projector)}
        self.active = self.root / self.catalogue['revision']
        self.progress = []

    def install(self, source):
        return WORKER['install'](self.catalogue, self.root, lambda *parts: self.progress.append(parts), source)

    def stage(self):
        return WORKER['prepare_stage'](self.root, self.catalogue)

    def source(self):
        return FixtureSource([Response(self.weights, len(self.weights), 200),
                              Response(self.projector, len(self.projector), 200)])

    def test_complete_pair_publishes_and_readback_uses_no_network(self):
        self.assertFalse(self.install(self.source()))
        self.assertEqual((self.active / 'weights.gguf').read_bytes(), self.weights)
        self.assertEqual((self.active / 'vision.gguf').read_bytes(), self.projector)
        self.assertEqual(json.loads((self.active / 'catalogue.json').read_bytes()), self.catalogue)
        self.assertEqual(self.progress[-1], ('verifying', len(self.weights + self.projector), len(self.weights + self.projector)))
        self.assertTrue(self.install(FixtureSource([])))

    def test_interrupted_resume_uses_the_actual_saved_offset(self):
        expected = len(self.weights)
        (self.stage() / 'weights.gguf.partial').write_bytes(self.weights[:5])
        source = FixtureSource([
            Response(self.weights[5:9], expected - 5, 206, f'bytes 5-{expected - 1}/{expected}'),
            Response(self.weights[9:], expected - 9, 206, f'bytes 9-{expected - 1}/{expected}'),
            Response(self.projector, len(self.projector), 200),
        ])
        with patch('time.sleep'):
            self.assertFalse(self.install(source))
        self.assertEqual([row[1] for row in source.requests], ['bytes=5-', 'bytes=9-', None])
        self.assertEqual((self.active / 'weights.gguf').read_bytes(), self.weights)

    def test_resume_refuses_a_full_or_misaligned_response_before_appending(self):
        partial = self.stage() / 'weights.gguf.partial'
        partial.write_bytes(self.weights[:5])
        expected = len(self.weights)
        for response in [Response(self.weights, expected, 200),
                         Response(self.weights[5:], expected - 5, 206, f'bytes 6-{expected - 1}/{expected}')]:
            with self.assertRaisesRegex(ValueError, 'transfer size|wrong byte range'):
                self.install(FixtureSource([response]))
            self.assertEqual(partial.read_bytes(), self.weights[:5])
            self.assertFalse(self.active.exists())

    def test_digest_failure_discards_only_the_owned_partial_and_allows_retry(self):
        source = FixtureSource([Response(b'x' * len(self.weights), len(self.weights), 200)])
        with self.assertRaisesRegex(ValueError, 'failed SHA-256'):
            self.install(source)
        self.assertFalse(self.active.exists())
        self.assertEqual((self.stage() / 'weights.gguf.partial').stat().st_size, 0)
        self.assertFalse(self.install(self.source()))

    def test_unrecognized_staging_file_and_corrupt_installed_pair_are_preserved(self):
        extra = self.stage() / 'unrelated.txt'
        extra.write_text('fixture', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'unexpected'):
            self.install(FixtureSource([]))
        self.assertEqual(extra.read_text('utf-8'), 'fixture')
        extra.unlink()
        self.assertFalse(self.install(self.source()))
        changed = self.active / 'vision.gguf'
        bad = b'x' * len(self.projector)
        changed.write_bytes(bad)
        with self.assertRaisesRegex(ValueError, 'failed verification and was preserved'):
            self.install(FixtureSource([]))
        self.assertEqual(changed.read_bytes(), bad)

    def test_free_space_gate_refuses_network_when_the_pair_cannot_fit(self):
        source = FixtureSource([])
        with patch('shutil.disk_usage', return_value=type('Usage', (), {'free': 0})()):
            with self.assertRaisesRegex(ValueError, 'free space'):
                self.install(source)
        self.assertFalse(source.requests)
        self.assertFalse(self.active.exists())


if __name__ == '__main__':
    unittest.main()
