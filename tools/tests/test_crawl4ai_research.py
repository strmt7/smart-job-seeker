import asyncio
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import AsyncMock, patch

from tools import crawl4ai_research as research


class CaptureTests(unittest.TestCase):
    def test_ordinary_launch_removes_upstream_automation_mask(self):
        masking = '--disable-blink-features=AutomationControlled'
        options = {'headless': True, 'args': ['--disable-gpu', masking]}
        filtered = research.ordinary_launch_args(options)
        self.assertEqual(filtered['args'], ['--disable-gpu'])
        self.assertEqual(options['args'], ['--disable-gpu', masking])
        with self.assertRaisesRegex(ValueError, 'review the provider'):
            research.ordinary_launch_args({'args': ['--disable-gpu']})

    def test_crawler_uses_identified_nonstealth_configuration(self):
        class Config:
            def __init__(self, **kwargs):
                self.options = kwargs
                self.headers = {'sec-ch-ua': 'fictional old browser'}

        class Crawler:
            def __init__(self, config):
                self.config = config
                manager = SimpleNamespace(_build_browser_args=lambda: {
                    'args': ['--disable-blink-features=AutomationControlled']
                })
                self.crawler_strategy = SimpleNamespace(browser_manager=manager)

        module = SimpleNamespace(AsyncWebCrawler=Crawler, BrowserConfig=Config)
        with patch.dict(sys.modules, {'crawl4ai': module}), \
                patch.object(research.importlib.metadata, 'version', return_value=research.VERSION):
            instance = research.crawler()
        self.assertFalse(instance.config.options['enable_stealth'])
        self.assertEqual(instance.config.user_agent, 'WaypointResearch/1.0')
        self.assertNotIn('sec-ch-ua', instance.config.headers)
        self.assertEqual(instance.crawler_strategy.browser_manager._build_browser_args()['args'], [])

    def test_native_result_and_robots_configuration_are_retained(self):
        text = 'Fictional public page. ' * 15
        result = SimpleNamespace(
            markdown=SimpleNamespace(raw_markdown=text), status_code=200,
            redirected_status_code=None, response_headers={}, error_message='', success=True,
            model_dump=lambda **_: {'url': 'https://example.org/', 'markdown': text},
        )
        owner = SimpleNamespace(arun=AsyncMock(return_value=result))
        module = SimpleNamespace(CacheMode=SimpleNamespace(BYPASS='bypass'),
                                 CrawlerRunConfig=lambda **kwargs: kwargs)
        with tempfile.TemporaryDirectory() as temporary, \
                patch.dict(sys.modules, {'crawl4ai': module}), \
                patch.object(research.importlib.metadata, 'version', return_value='fixture'):
            path = Path(temporary) / 'capture.json'
            row, native = asyncio.run(research.fetch(owner, 'https://example.org/', 'public page'))
            research.retain_capture(path, 'https://example.org/', native, row)
            self.assertTrue(row['success'])
            self.assertTrue(owner.arun.call_args.kwargs['config']['check_robots_txt'])
            self.assertEqual(owner.arun.call_args.kwargs['config']['page_timeout'], 30000)
            self.assertEqual(owner.arun.call_args.kwargs['config']['delay_before_return_html'], 0.1)
            capture = json.loads(path.read_text(encoding='utf-8'))
            self.assertEqual(capture['provider_version'], 'fixture')
            self.assertEqual(capture['native_result']['markdown'], text)
            with self.assertRaises(FileExistsError):
                research.retain_capture(path, 'https://example.org/', result, row)

    def test_provider_failure_is_written_and_private_url_is_refused(self):
        with tempfile.TemporaryDirectory() as temporary, \
                patch.object(research, 'crawler', side_effect=RuntimeError('fixture failure')), \
                patch.object(research.importlib.metadata, 'version', return_value='fixture'):
            path = Path(temporary) / 'failure.json'
            args = SimpleNamespace(command='capture', url='https://example.org/', marker='', capture=path, settle_seconds=0.1)
            self.assertEqual(asyncio.run(research.execute(args)), 1)
            self.assertEqual(json.loads(path.read_text(encoding='utf-8'))['diagnosis']['failure_category'], 'provider_error')
            args.url = 'https://127.0.0.1/private'
            with self.assertRaisesRegex(ValueError, 'nonpublic'):
                asyncio.run(research.execute(args))
            args.url = 'https://example.org/'
            args.settle_seconds = 11
            with self.assertRaisesRegex(ValueError, 'limit'):
                asyncio.run(research.execute(args))

    def test_capture_records_missing_provider_and_does_not_repeat_existing_request(self):
        missing = research.importlib.metadata.PackageNotFoundError('crawl4ai')
        with tempfile.TemporaryDirectory() as temporary, \
                patch.object(research.importlib.metadata, 'version', side_effect=missing) as version:
            path = Path(temporary) / 'failure.json'
            args = SimpleNamespace(command='capture', url='https://example.invalid/', marker='', capture=path,
                                   settle_seconds=0.1)
            self.assertEqual(asyncio.run(research.execute(args)), 1)
            original = path.read_bytes()
            capture = json.loads(original)
            self.assertIsNone(capture['provider_version'])
            self.assertIsNone(capture['native_result'])
            self.assertIn('PackageNotFoundError', capture['diagnosis']['error'])
            version.reset_mock()
            with self.assertRaisesRegex(FileExistsError, 'already exists'):
                asyncio.run(research.execute(args))
            self.assertEqual(path.read_bytes(), original)
            version.assert_not_called()

    def test_capture_keeps_native_result_when_provider_cleanup_fails(self):
        class Owner:
            async def __aenter__(self):
                return self

            async def __aexit__(self, *_):
                raise RuntimeError('Fictional provider teardown error')

        native = SimpleNamespace(model_dump=lambda **_: {'success': True, 'status_code': 200})
        row = {'success': True, 'native_success': True, 'url': 'https://example.invalid/'}
        with tempfile.TemporaryDirectory() as temporary, patch.object(research, 'crawler', return_value=Owner()), \
                patch.object(research, 'fetch', return_value=(row, native)), \
                patch.object(research.importlib.metadata, 'version', return_value='fixture'):
            path = Path(temporary) / 'failure.json'
            args = SimpleNamespace(command='capture', url=row['url'], marker='', capture=path, settle_seconds=0.1)
            self.assertEqual(asyncio.run(research.execute(args)), 1)
            capture = json.loads(path.read_bytes())
            self.assertEqual(capture['native_result'], {'success': True, 'status_code': 200})
            self.assertFalse(capture['diagnosis']['success'])
            self.assertIn('provider teardown', capture['diagnosis']['error'])

    def test_capture_records_when_native_result_exceeds_evidence_budget(self):
        native = SimpleNamespace(model_dump=lambda **_: {'html': 'x' * 2000})
        row = {'success': True, 'native_success': True, 'url': 'https://example.invalid/'}
        with tempfile.TemporaryDirectory() as temporary, \
                patch.object(research, 'crawler', return_value=AsyncMock()), \
                patch.object(research, 'fetch', return_value=(row, native)), \
                patch.object(research, 'MAX_CAPTURE_BYTES', 1000), \
                patch.object(research.importlib.metadata, 'version', return_value='fixture'):
            path = Path(temporary) / 'failure.json'
            args = SimpleNamespace(command='capture', url=row['url'], marker='', capture=path, settle_seconds=0.1)
            self.assertEqual(asyncio.run(research.execute(args)), 1)
            capture = json.loads(path.read_bytes())
            self.assertIsNone(capture['native_result'])
            self.assertEqual(capture['diagnosis']['failure_category'], 'capture_error')


if __name__ == '__main__':
    unittest.main()
