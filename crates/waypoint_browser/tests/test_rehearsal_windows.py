"""Explicit headless qualification of worker shutdown and failure behavior.

Requires the same checksum-bound fictional configuration as rehearsal_live.rs.
No external host is contacted. Hard-kill tests retain the exact owned process
handle and remove only the profile returned by that worker.
"""
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import threading
import unittest
import uuid

WORKER = Path(__file__).resolve().parents[1] / 'src/rehearsal_worker.py'
spec = importlib.util.spec_from_file_location('rehearsal_worker', WORKER)
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)
OBSERVATIONS = []
OUTPUT = None


BOOTSTRAP = '''import json,runpy,sys,time
ns=runpy.run_path(sys.argv[1],run_name='fictional_recovery_fixture')
if sys.argv[2]=='canary_receiver_contact':
    import socket
    from urllib.parse import urlsplit
    original=ns['send_cdp']
    witness={}
    def send(owner, command):
        if command['method']!='Page.navigate':
            return original(owner,command)
        url=urlsplit(command['params']['url'])
        assert url.hostname=='127.0.0.1'
        witness['profile_name']=owner.name
        witness['candidate_content_mounted']=any(
            (owner.folder/name).exists() for name in ('content','attachments'))
        # Deliberately contact only the test-owned canary from the fixture
        # controller. The actual AppContainer receives no navigation command.
        with socket.create_connection((url.hostname,url.port),timeout=1):
            pass
    ns['run'].__globals__['send_cdp']=send
    try:
        ns['run']()
    except ns['WorkerError'] as error:
        ns['emit']({'type':'probe_refused','code':str(error),**witness})
        sys.exit(1)
    raise RuntimeError('The worker accepted a connected canary')
if sys.argv[2]=='runtime_loopback_policy_lost':
    original_query=ns['Windows'].require_no_loopback_exemption
    original_validate=ns['validate_command']
    original_send=ns['send_cdp']
    witness={'host_command_received':False,'host_command_reached_pipe':False}
    def validate(value):
        accepted=original_validate(value)
        if accepted and value['method']=='Browser.getVersion':
            witness['host_command_received']=True
        return accepted
    def query(api, sid):
        original_query(api, sid)
        if witness['host_command_received']:
            # Inject a lost policy check without changing the host firewall.
            raise ns['WorkerError']('appcontainer_loopback_exemption_present')
    def send(owner, command):
        if command['method']=='Browser.getVersion':
            witness['host_command_reached_pipe']=True
        original_send(owner, command)
    ns['Windows'].require_no_loopback_exemption=query
    ns['run'].__globals__.update(validate_command=validate,send_cdp=send)
    try:
        ns['run']()
    except ns['WorkerError'] as error:
        ns['emit']({'type':'runtime_policy_refused','code':str(error),**witness})
        sys.exit(1)
    raise RuntimeError('The worker accepted the changed policy')
config=ns['validate_config'](ns['parse_json'](sys.stdin.buffer.readline(ns['MAX_CONFIG']+1),ns['MAX_CONFIG']))
api=ns['Windows'](); owner=ns['Container'](api); checkpoint=sys.argv[2]
def pause():
    if owner.process.pid:
        owned=ns['wt'].BOOL()
        api.check(api.IsProcessInJob(owner.process.process,owner.job,ns['ct'].byref(owned)),'test_job_inspection_failed')
        assert owned.value
        api.token(owner.process.process,owner.sid)
    ns['emit']({'type':'checkpoint','profile_name':owner.name,'pid':owner.process.pid,'checkpoint':checkpoint})
    while True: time.sleep(.02)
if checkpoint=='before_profile':
    api.CreateAppContainerProfile=lambda *args: pause()
elif checkpoint=='after_profile':
    create=api.CreateAppContainerProfile
    def interrupted(*args):
        result=create(*args)
        if result<0: raise RuntimeError('test profile creation failed')
        pause()
    api.CreateAppContainerProfile=interrupted
elif checkpoint=='after_atomic_create':
    create=api.CreateProcessW
    def interrupted(*args):
        result=create(*args)
        api.check(result,'test process creation failed')
        pause()
    api.CreateProcessW=interrupted
else: raise RuntimeError('unknown test checkpoint')
try:
    binary,sid=owner.prepare(config)
    owner.launch(binary,sid)
finally: owner.close()
'''


def recover(scope=None):
    args = [os.environ['WAYPOINT_REHEARSAL_PYTHON'], '-I', '-B', '-u', str(WORKER), '--recover']
    if scope is not None:
        args.append(scope)
    result = subprocess.run(
        args,
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        timeout=20, check=False, creationflags=subprocess.CREATE_NO_WINDOW)
    assert len(result.stdout) <= 8192
    return result.returncode, json.loads(result.stdout)


class Session:
    def __init__(self, config, checkpoint=None, scope=None):
        args = [os.environ['WAYPOINT_REHEARSAL_PYTHON'], '-I', '-B', '-u']
        args += ['-c', BOOTSTRAP, str(WORKER), checkpoint] if checkpoint else [str(WORKER)]
        environment = dict(os.environ)
        if scope is not None:
            environment['WAYPOINT_REHEARSAL_CAPTURE_ID'] = scope
        self.process = subprocess.Popen(
            args,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW, env=environment)
        self.messages = queue.Queue(16)
        self.profile = None
        self.root_handle = None
        self.api = worker.Windows()

        def read():
            try:
                while raw := self.process.stdout.readline(worker.MAX_FRAME + 2):
                    if len(raw) > worker.MAX_FRAME + 1:
                        raise ValueError('response frame too large')
                    self.messages.put(json.loads(raw), timeout=2)
            except (OSError, ValueError, queue.Full):
                self.messages.put({'type': 'test_reader_error'}, timeout=2)
            finally:
                self.messages.put({'type': 'eof'}, timeout=2)

        self.reader = threading.Thread(target=read, daemon=True)
        self.reader.start()
        self.send(config)

    def send(self, value):
        self.process.stdin.write(json.dumps(value).encode('utf-8') + b'\n')
        self.process.stdin.flush()

    def receive(self, timeout=15):
        value = self.messages.get(timeout=timeout)
        if value.get('type') == 'closed':
            peak = value.get('peak_job_commit_bytes')
            minimum = value.get('minimum_sampled_available_ram_bytes')
            storage = value.get('maximum_sampled_profile_bytes')
            assert type(peak) is int and 0 < peak <= 2 * 1024**3
            assert type(minimum) is int and minimum > 0
            assert type(storage) is int and 0 < storage <= 1024**3
            OBSERVATIONS.append({'peak_job_commit_bytes': peak,
                'minimum_sampled_available_ram_bytes': minimum,
                'maximum_sampled_profile_bytes': storage,
                'audited_processes': value['audited_processes']})
        return value

    def ready(self, expected='ready'):
        # Engine verification, copying and isolation checks share the
        # application's READINESS_TIMEOUT. Ordinary replies still use 15s.
        value = self.receive(timeout=60)
        if value.get('type') != expected:
            raise AssertionError('worker did not become ready: ' + str(value.get('code', value.get('type'))))
        name = value['profile_name']
        if not re.fullmatch(re.escape(worker.PREFIX) + '[a-f0-9]{32}', name):
            raise AssertionError('invalid worker profile identity')
        self.profile = name
        if value['pid']:
            self.root_handle = self.api.OpenProcess(0x100000 | 0x1000, False, value['pid'])
            self.api.check(self.root_handle, 'test_root_handle_unavailable')
        if expected == 'ready':
            assert value['appcontainer'] and value['capabilities'] == 0
            isolation = value['network_isolation']
            assert isolation['loopback_exempt'] is False
            assert isolation['ipv4'] in ('access_denied', 'connection_timed_out')
            assert isolation['ipv6'] in ('access_denied', 'connection_timed_out', 'loopback_unavailable')
        return value

    def finish(self):
        # The handle pins process identity even if Windows reuses the PID.
        if self.process.poll() is None:
            self.process.kill()
        # Wait for the owned handle before the next test can take admission.
        self.process.wait(timeout=30)
        if self.root_handle:
            if self.api.WaitForSingleObject(self.root_handle, 5000) != 0:
                raise AssertionError('owned browser survived worker death')
            self.api.CloseHandle(self.root_handle)
            self.root_handle = None
        self.process.stdin.close()
        self.process.stdout.close()
        self.reader.join(timeout=3)
        if self.reader.is_alive():
            raise AssertionError('reader did not stop')
        if self.profile:
            folder = self.api.local_appdata() / 'Packages' / self.profile / 'AC'
            if folder.exists():
                code, report = recover()
                if code or report.get('type') != 'recovery' or folder.exists():
                    raise AssertionError('automatic owned-profile recovery failed')


@unittest.skipUnless(os.name == 'nt' and os.environ.get('WAYPOINT_REHEARSAL_CONFIG'),
                     'explicit Windows headless qualification only')
class RehearsalLifecycleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        global OUTPUT
        path = Path(os.environ['WAYPOINT_REHEARSAL_CONFIG']).resolve(strict=True)
        target = WORKER.parents[3] / 'target'
        assert path.is_relative_to(target.resolve(strict=True))
        raw = path.read_bytes()
        assert len(raw) <= worker.MAX_CONFIG
        assert hashlib.sha256(raw).hexdigest() == os.environ['WAYPOINT_REHEARSAL_CONFIG_SHA256']
        cls.config = worker.parse_json(raw, worker.MAX_CONFIG)
        OUTPUT = path.parent / 'worker-resources.private.json'

    def launch(self):
        session = Session(self.config)
        self.addCleanup(session.finish)
        session.ready()
        return session

    def assert_clean(self, session, expected_exit):
        self.assertEqual(session.process.wait(timeout=8), expected_exit)
        folder = session.api.local_appdata() / 'Packages' / session.profile / 'AC'
        self.assertFalse(folder.exists(), 'worker retained its profile')

    def test_stdin_eof_cleans_browser_and_profile(self):
        session = self.launch()
        session.process.stdin.close()
        self.assertEqual(session.receive()['type'], 'closed')
        self.assert_clean(session, 0)

    def test_malformed_command_fails_and_cleans_profile(self):
        session = self.launch()
        session.process.stdin.write(b'{"id":1,"id":2}\n')
        session.process.stdin.flush()
        self.assertEqual(session.receive()['code'], 'invalid_protocol_json')
        self.assert_clean(session, 1)

    def test_canary_contact_refuses_readiness_before_candidate_content_is_mounted(self):
        session = Session(self.config, 'canary_receiver_contact')
        self.addCleanup(session.finish)
        result = session.receive()
        self.assertEqual(result['type'], 'probe_refused')
        self.assertEqual(result['code'], 'appcontainer_loopback_connection_observed')
        self.assertIs(result['candidate_content_mounted'], False)
        session.profile = result['profile_name']
        self.assertRegex(session.profile, re.escape(worker.PREFIX) + '[a-f0-9]{32}')
        self.assert_clean(session, 1)

    def test_runtime_policy_loss_refuses_the_command_before_dispatch(self):
        session = Session(self.config, 'runtime_loopback_policy_lost')
        self.addCleanup(session.finish)
        session.ready()
        session.send({'id': 1, 'method': 'Browser.getVersion', 'params': {}})
        self.assertEqual(session.receive(), {'type': 'runtime_policy_refused',
            'code': 'appcontainer_loopback_exemption_present',
            'host_command_received': True, 'host_command_reached_pipe': False})
        self.assertEqual(session.api.WaitForSingleObject(session.root_handle, 5000), 0)
        self.assert_clean(session, 1)

    def test_second_instance_is_refused_without_disturbing_first(self):
        first = self.launch()
        second = Session(self.config)
        self.addCleanup(second.finish)
        self.assertEqual(second.receive()['code'], 'another_rehearsal_is_active')
        self.assertEqual(second.process.wait(timeout=8), 1)
        first.send({'op': 'close'})
        self.assertEqual(first.receive()['type'], 'closed')
        self.assert_clean(first, 0)

    def test_worker_hard_kill_terminates_owned_browser(self):
        session = self.launch()
        # Keep a non-owning handle open so the kernel must return
        # WAIT_ABANDONED on the next acquisition, rather than destroy/recreate
        # the named mutex when the worker dies.
        holding = session.api.CreateMutexW(None, False,
            'Global\\SmartJobseeker.RehearsalAdmission.' + session.api.user_sid)
        session.api.check(holding, 'test_admission_handle_unavailable')
        self.addCleanup(session.api.CloseHandle, holding)
        session.process.kill()
        session.process.wait(timeout=5)
        self.assertEqual(session.api.WaitForSingleObject(session.root_handle, 5000), 0)
        folder = session.api.local_appdata() / 'Packages' / session.profile / 'AC'
        self.assertTrue(folder.exists(), 'hard-kill recovery baseline is missing')
        next_session = self.launch()
        self.assertFalse(folder.exists(), 'next-session recovery retained the old profile')
        next_session.send({'op': 'close'})
        self.assertEqual(next_session.receive()['type'], 'closed')
        self.assert_clean(next_session, 0)

    def test_recovery_does_not_interrupt_an_active_session(self):
        session = self.launch()
        code, report = recover()
        self.assertEqual(code, 1)
        self.assertEqual(report.get('code'), 'another_rehearsal_is_active')
        other = uuid.uuid4().hex
        code, report = recover(other)
        self.assertEqual(code, 0)
        self.assertEqual(report.get('capture_scope'), other)
        self.assertEqual(report.get('recovered'), 0)
        self.assertEqual(session.api.WaitForSingleObject(session.root_handle, 0), 258)
        session.send({'op': 'close'})
        self.assertEqual(session.receive()['type'], 'closed')
        self.assert_clean(session, 0)

    def test_interrupted_startup_intent_profile_and_atomic_process_are_recovered(self):
        checkpoints = [(name, None) for name in ['before_profile', 'after_profile', 'after_atomic_create']]
        checkpoints.append(('after_atomic_create', uuid.uuid4().hex))
        for checkpoint, scope in checkpoints:
            with self.subTest(checkpoint=checkpoint, scoped=scope is not None):
                session = Session(self.config, checkpoint, scope)
                self.addCleanup(session.finish)
                evidence = session.ready('checkpoint')
                prefix = (scope + '-') if scope is not None else ''
                local = session.api.local_appdata()
                record = local / 'SmartJobseeker/rehearsal-state-v1' / (prefix + worker.profile_id(session.profile) + '.json')
                receipt = worker.validate_receipt(json.loads(record.read_text(encoding='utf-8')), session.api.user_sid)
                self.assertEqual(receipt.get('capture_scope'), scope)
                self.assertEqual(receipt['worker']['pid'], session.process.pid)
                self.assertIsNone(receipt['browser'], 'checkpoint must precede saving the browser stamp')
                self.assertEqual(bool(evidence['pid']), checkpoint == 'after_atomic_create')
                session.process.kill()
                session.process.wait(timeout=5)
                if session.root_handle:
                    self.assertEqual(session.api.WaitForSingleObject(session.root_handle, 5000), 0)
                if scope is not None:
                    wrong_scope = uuid.uuid4().hex
                    code, report = recover(wrong_scope)
                    self.assertEqual(code, 0)
                    self.assertEqual(report.get('capture_scope'), wrong_scope)
                    self.assertEqual(report.get('recovered'), 0)
                    self.assertTrue(record.exists())
                code, report = recover(scope)
                self.assertEqual(code, 0)
                self.assertEqual(report.get('capture_scope'), scope)
                self.assertGreaterEqual(report.get('recovered', 0), 1)
                self.assertFalse(record.exists())
                self.assertFalse((local / 'Packages' / session.profile / 'AC').exists())


if __name__ == '__main__':
    try:
        unittest.main()
    finally:
        if OUTPUT is not None:
            OUTPUT.write_text(json.dumps({'schema': 1,
                'scope': 'normal worker closes only; interrupted processes are not measured',
                'closed_sessions': OBSERVATIONS}, indent=2), encoding='utf-8')
