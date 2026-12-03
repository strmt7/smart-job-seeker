import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import MagicMock, call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import qualify_headless


class HeadlessWorkspaceTeardownTests(unittest.TestCase):
    def test_records_forced_exit_and_listener_after_graceful_timeout(self):
        child = MagicMock()
        child.returncode = None
        deadline = subprocess.TimeoutExpired('fixture', 30)

        def wait(*, timeout):
            if timeout == 30:
                raise deadline
            child.returncode = 9
            return child.returncode

        child.wait.side_effect = wait
        process = MagicMock()
        process.__enter__.return_value = child
        socket_context = MagicMock()
        socket_context.__enter__.return_value.connect_ex.return_value = 10061
        receipts = {}
        with (
            tempfile.TemporaryDirectory() as root,
            patch.object(qualify_headless.subprocess, 'Popen', return_value=process),
            patch.object(qualify_headless.socket, 'socket', return_value=socket_context),
            patch.object(qualify_headless, 'ready_address', return_value=(42424, 'fixture')),
            self.assertRaises(subprocess.TimeoutExpired) as caught,
        ):
            with qualify_headless.headless_workspace('fixture', Path(root), {}, 'run', receipts, set()):
                pass
        self.assertIs(caught.exception, deadline)
        child.stdin.close.assert_called_once_with()
        child.kill.assert_called_once_with()
        self.assertEqual(child.wait.call_args_list, [call(timeout=30), call(timeout=5)])
        socket_context.__enter__.return_value.connect_ex.assert_called_once_with(('127.0.0.1', 42424))
        self.assertEqual(receipts['run'], {
            'app_exit_code': 9, 'workspace_listener_closed': True, 'forced_stop': True,
        })
