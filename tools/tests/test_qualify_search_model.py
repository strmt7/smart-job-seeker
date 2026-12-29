"""Native search comparisons must retain failed cases and every artifact identity."""
import base64
import contextlib
import hashlib
import io
import json
import os
import re
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import threading
import time
from types import SimpleNamespace
import unittest
from unittest.mock import patch

with patch.object(sys, 'path', [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_search_model as search
    import qualify_fit_workflow as fit
    import qualify_history_drafts as drafts
    import train_search_preferences as training

with patch.object(sys, 'path', [str(search.REPO / 'apps/web_app/src'), *sys.path]):
    import strata_runtime as strata
    import installed_strata as control


class InstalledControlTests(unittest.TestCase):
    def test_control_builds_require_an_exact_windows_hip_component(self):
        builds = json.loads((search.REPO / 'apps/web_app/data/muse-builds.json').read_bytes())
        self.assertEqual(len(builds), len({build['server_sha256'] for build in builds}))
        latest = builds[0]
        self.assertEqual(latest['engine_sha256'], search.strata_assets()['engine_sha256'])
        for key in ('version', 'control_version'):
            self.assertEqual(latest[key], search.STRATA_PROFILE[key])
        for build in builds:
            component = dict(version=build['version'], platform='windows-x86_64', backend='hip',
                             files=[dict(path='strata-glimmer.exe', sha256=build['engine_sha256'])])
            control.verify_muse_component(component, build)
            for change in (dict(version='unknown'), dict(backend='cuda'), dict(platform='linux-x86_64'),
                           dict(files=[]), dict(files=component['files'] * 2),
                           dict(files=[dict(path='strata-glimmer.exe', sha256='0' * 64)])):
                with self.assertRaisesRegex(ValueError, 'does not match'):
                    control.verify_muse_component({**component, **change}, build)

    @staticmethod
    def owner(peer=('127.0.0.1', 42)):
        return SimpleNamespace(is_running=lambda: True, net_connections=lambda _: [
            SimpleNamespace(status='LISTEN', laddr=(control.LOOPBACK, 9)),
            SimpleNamespace(status='ESTABLISHED', laddr=(control.LOOPBACK, 9), raddr=peer)])

    def test_long_multilingual_prompt_reaches_first_and_resident_turns_intact(self):
        prompt = 'Ελληνικά • 工作 expérience\n' * 12000
        requests = [{'prompt': prompt, 'sequence': n} for n in (1, 2)]
        raw = b''.join(json.dumps(r, ensure_ascii=False).encode() + b'\n'
                       for r in [*requests, {'finish': True}])
        self.assertGreater(raw.index(b'\n'), 256 * 1024)

        def fake_control(api, config, first):
            self.assertEqual(first, requests[0])

            def infer(text, image, marker):
                self.assertEqual(text.split('\nAfter reasoning,')[0], prompt)
                timing = dict(tokens=3, reasoning_tokens=1, elapsed_ms=2, prefill_ms=1)
                return lambda: {}, timing, None, 10, 'a' * 64

            return api.serve_workflow(config['task'], first, None, infer)

        with (patch.object(sys, 'stdin') as stdin, patch.dict(sys.modules, installed_strata=control),
              patch.object(control, 'run', side_effect=fake_control), patch.object(strata, 'send') as send):
            stdin.buffer = io.BytesIO(raw)
            evidence = strata.execute(dict(installed='fixture', task='workspace_text'))
            self.assertEqual(evidence['verified_completions'], 2)
            self.assertEqual([item.args[0]['sequence'] for item in send.call_args_list], [1, 2])

    def test_turn_size_includes_one_newline(self):
        self.assertEqual(strata.TURN_FRAME_BYTES, 8 * control.PROFILE_CONTEXT)
        with patch.object(sys, 'stdin') as stdin:
            for extra in (0, 1):
                maximum = strata.TURN_FRAME_BYTES
                data = b'{"prompt":"' + b'a' * (maximum - len(b'{"prompt":""}\n') + extra) + b'"}\n'
                stdin.buffer = io.BytesIO(data)
                if extra:
                    with self.assertRaisesRegex(ValueError, 'incomplete'):
                        strata.receive(turn=True)
                else:
                    self.assertEqual(len(strata.receive(turn=True)['prompt']), maximum - len(b'{"prompt":""}\n'))

    def test_only_tokenization_can_return_a_context_sized_list_of_ids(self):
        count = control.PROFILE_CONTEXT - strata.OUTPUT
        data = json.dumps(dict(tokens=[123456] * count, count=count,
                               max_model_len=control.PROFILE_CONTEXT, token_strs=None)).encode()
        self.assertGreater(len(data), 2**20)
        owner = self.owner()
        with patch.object(control.http.client, 'HTTPConnection') as connect:
            client = connect.return_value
            client.sock.getsockname.return_value = ('127.0.0.1', 42)
            response = client.getresponse.return_value
            response.status = 200
            response.length = len(data)
            response.read.side_effect = lambda limit: data[:limit]
            args = (strata, owner, 9)
            result = control.post(*args, '/tokenize', {'prompt': 'Αθήνα'})
            self.assertEqual(client.request.call_args.kwargs['body'], '{"prompt":"Αθήνα"}'.encode())
            self.assertEqual(control.prompt_evidence(strata, result, False, control.MUSE)[:2], (count, 0))
            self.assertEqual(strata.generation_budget(count, False, control.PROFILE_CONTEXT), strata.OUTPUT)
            with self.assertRaisesRegex(ValueError, 'frame budget'):
                control.post(*args, '/v1/chat/completions', {})
            response.read.assert_called_once()
            response.length = None
            data = b' ' * (8 * control.PROFILE_CONTEXT + 2048)
            with self.assertRaisesRegex(ValueError, 'frame budget'):
                control.post(*args, '/tokenize', {})
            data = b'{"ok":true}'
            response.length = len(data) + 1
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                control.post(*args, '/v1/status')
            self.assertEqual(client.close.call_count, 4)

    def test_shared_commit_pressure_interrupts_the_current_read_without_retry(self):
        owner = self.owner()
        waiting, interrupted = threading.Event(), threading.Event()
        work = dict(slots_effective=1, max_queue=2, admission_limit=3, admission_reserved=2)
        replies = iter([dict(work=work), dict(model=control.MUSE, cache_max_tokens=control.PROFILE_CONTEXT,
                                             loaded=True),
                        dict(tokens=[123], count=1, max_model_len=control.PROFILE_CONTEXT), dict(work=work)])

        def available():
            return (12 * strata.GIB, (7 if waiting.is_set() else 32) * strata.GIB, 64 * strata.GIB)

        def read(limit):
            reply = next(replies, None)
            if reply is not None:
                return json.dumps(reply).encode()
            client.sock = None  # The response now owns the read.
            waiting.set()
            self.assertTrue(interrupted.wait(5))
            return b'{}'

        with (patch.dict(sys.modules, psutil=SimpleNamespace()),
              patch.object(control, 'prepare', return_value=(dict(model_name=control.MUSE), 9, owner)),
              patch.object(control, 'shared_owner', return_value=owner),
              patch.object(control, 'verify_engine_process'),
              patch.object(control, 'muse_renderer'), patch.object(control, 'verify_rendering'),
              patch.object(control, 'verify_defaults'),
              patch.object(subprocess, 'Popen') as launch,
              patch.object(strata, 'available', side_effect=available),
              patch.object(strata, 'send') as send,
              patch.object(control.http.client, 'HTTPConnection') as connect):
            client = connect.return_value
            active = client.sock
            active.getsockname.return_value = ('127.0.0.1', 42)
            active.shutdown.side_effect = lambda _: interrupted.set()
            response = client.getresponse.return_value
            response.status, response.length, response.read.side_effect = 200, None, read
            with self.assertRaisesRegex(ValueError, 'under 8 GiB available system commit'):
                control.run(strata, dict(task='fit', ram_budget_gib=22, installed='profile.json'),
                            dict(prompt='fixture', sequence=1))
            self.assertEqual([call.args[1] for call in client.request.call_args_list],
                             ['/v1/telemetry', '/v1/status', '/tokenize', '/v1/telemetry', '/v1/chat/completions'])
            active.shutdown.assert_called_once_with(control.socket.SHUT_RDWR)
            self.assertEqual(client.close.call_count, 5)
            send.assert_not_called()
            launch.assert_not_called()

    def test_shared_socket_reads_stop_on_pressure_and_keep_the_normal_timeout(self):
        headers = b'HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 2\r\n\r\n'
        for stage in ('headers', 'body', 'stale', 'delayed', 'timeout'):
            local, remote = socket.socketpair()
            with self.subTest(stage=stage), local, remote:
                local.settimeout(.35 if stage == 'timeout' else 4)
                remote.settimeout(1)
                if stage in ('body', 'delayed'):
                    remote.sendall(headers + b'{')
                owner = self.owner(local.getsockname())
                guard = control.SharedRequestGuard()
                client = control.http.client.HTTPConnection(control.LOOPBACK, 9)
                client.sock = local
                observed = []

                def wake():
                    observed.append((client.sock is None, guard.active is local, time.monotonic()))
                    if stage == 'delayed':
                        remote.sendall(b'}')
                    else:
                        guard.stop('memory pressure')

                timer = threading.Timer(1.5 if stage == 'timeout' else .5, wake)
                args = (strata, owner, 9, '/synthetic')
                readiness = (patch('select.select', return_value=([local], [], []))
                             if stage == 'stale' else contextlib.nullcontext())
                with (readiness, patch.object(control.http.client, 'HTTPConnection', return_value=client),
                      patch.object(client, 'connect')):
                    timer.start()
                    try:
                        if stage == 'delayed':
                            self.assertEqual(control.post(*args, guard=guard), {})
                        elif stage == 'timeout':
                            with self.assertRaises(TimeoutError):
                                control.post(*args, guard=guard)
                        else:
                            with self.assertRaisesRegex(ValueError, 'memory pressure'):
                                control.post(*args, guard=guard)
                            detached, tracked, stopped = observed[0]
                            self.assertEqual(detached, stage == 'body')
                            self.assertTrue(tracked)
                            self.assertLess(time.monotonic() - stopped, 2)
                    finally:
                        timer.cancel()
                        timer.join(2)
                self.assertFalse(timer.is_alive())
                self.assertIsNone(guard.active)
                self.assertEqual(local.fileno(), -1)

    def test_shared_pressure_between_connections_never_sends_or_reuses_a_completed_call(self):
        guard = control.SharedRequestGuard()
        args = (strata, self.owner(), 9, '/v1/status')
        with patch.object(control.http.client, 'HTTPConnection') as connect:
            client = connect.return_value
            client.sock.getsockname.return_value = ('127.0.0.1', 42)
            response = client.getresponse.return_value
            response.status, response.length, response.read.return_value = 200, 2, b'{}'
            self.assertEqual(control.post(*args, guard=guard), {})
            client.connect.side_effect = lambda: guard.stop('memory pressure')
            for _ in range(2):
                with self.assertRaisesRegex(ValueError, 'memory pressure'):
                    control.post(*args, guard=guard)
            self.assertEqual(connect.call_count, 2)
            client.request.assert_called_once()
            self.assertEqual(client.close.call_count, 2)
            client.sock.shutdown.assert_not_called()

    def test_shared_pressure_survives_a_concurrent_peer_disconnect(self):
        guard = control.SharedRequestGuard()
        with patch.object(control.socket, 'socket') as peer:
            peer.shutdown.side_effect = OSError('already closed')
            guard.check(peer)
            guard.stop('memory pressure')
            peer.shutdown.assert_called_once_with(control.socket.SHUT_RDWR)
            with self.assertRaisesRegex(ValueError, 'memory pressure'):
                guard.check()

    def test_counts_are_exact_and_fit_the_selected_context(self):
        for ids, count in [([1], True), ([1], 1.0), ([1] * (control.PROFILE_CONTEXT + 1), control.PROFILE_CONTEXT + 1)]:
            with self.subTest(count=count), self.assertRaisesRegex(ValueError, 'rendered context'):
                control.prompt_evidence(strata, dict(tokens=ids, count=count, max_model_len=control.PROFILE_CONTEXT),
                                        False, control.MUSE)

    def test_muse_image_continuation_matches_only_the_verified_channel_boundary(self):
        markers = dict(tokens=[328, 19669, 200023, 200007, 328, 76976, 200023], count=7, max_model_len=262_144)

        def verify(limit, reasoning, count, generated, pixels=988, model=control.MUSE):
            def send(route, data):
                self.assertEqual(route, '/tokenize')
                self.assertEqual(data, dict(prompt=' to=self<|message|><|eom|> to=user<|message|>', parse_special=True))
                return markers

            body = dict(model=model, choices=[dict(finish_reason='stop',
                        message=dict(role='assistant', reasoning_content='fictional', content='{}'))],
                        usage=dict(prompt_tokens=count, completion_tokens=generated, total_tokens=count + generated,
                                   completion_tokens_details=dict(reasoning_tokens=reasoning)),
                        timings=dict(predicted_n=generated, predicted_ms=2300, prompt_ms=120))
            return control.answer(body, 1635, pixels, limit, model, send=send)[1]

        for args in [(1024, 512, 2153, 549), (1536, 1024, 2665, 1082), (8192, 6144, 7785, 6181)]:
            self.assertEqual(verify(*args)['continued_prompt_tokens'], args[2])
        self.assertNotIn('continued_prompt_tokens', verify(8192, 538, 1635, 590))
        for args in [(1024, 512, 2152, 549), (1024, 513, 2154, 549), (1024, 512, 2153, 520),
                     (1024, 512, 2153, 549, 0), (1024, 512, 2153, 549, 988, control.MODEL)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                verify(*args)
        for change in (dict(tokens=[10]*7), dict(count=6), dict(max_model_len=65536)):
            with patch.dict(markers, change), self.assertRaises(ValueError):
                verify(1024, 512, 2153, 549)

    def test_context_comes_from_one_native_setting_on_each_registration(self):
        for model, flag in [(control.MUSE, '--ctx'), (control.MODEL, '--max-context')]:
            valid = [flag, '262144']
            self.assertEqual(control.saved_context(dict(model_name=model, args=['--other', *valid])), '262144')
            for invalid in [None, [], [flag], [flag, 262144], [flag, '524288'], [flag, '65536'],
                            valid + valid, ['--context', '262144'], valid + ['--max-ctx=8192']]:
                with self.subTest(model=model, args=invalid), self.assertRaisesRegex(ValueError, '262,144'):
                    control.saved_context(dict(model_name=model, args=invalid))

    def test_installed_mtp_modes_respect_explicit_selection(self):
        auto = dict(qwen4_mtp_mode='auto', drafting='auto')
        on = dict(qwen4_mtp_mode='on', drafting='mtp', mtp=True)
        self.assertEqual(control.draft_settings(auto), auto)
        for cfg in [on, dict(auto, mtp=True), dict(auto, drafting='mtp'), dict(qwen4_mtp_mode='on')]:
            with self.subTest(cfg=cfg):
                self.assertEqual(control.draft_settings(cfg), on)
        for bad in [dict(mtp=False), dict(mtp='true'), dict(qwen4_loop='adapter'),
                    dict(qwen4_mtp_mode='off'), dict(drafting='dflash2'), dict(drafting='off')]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                control.draft_settings({**on, **bad})

    def test_receipt_requires_one_complete_answer_and_matching_counters(self):
        body = dict(model=control.MODEL, choices=[dict(finish_reason='stop', message=dict(
            role='assistant', reasoning_content='fictional', content='{"value":"Αθήνα"}'))],
            usage=dict(prompt_tokens=30, completion_tokens=12, total_tokens=42,
                       completion_tokens_details=dict(reasoning_tokens=5)),
            timings=dict(predicted_n=12, predicted_ms=93, prompt_ms=120))
        content, timing = control.answer(body, 30, 7, 16)
        self.assertEqual(strata.parse_final(content, 'workspace'), {'value': 'Αθήνα'})
        self.assertEqual(timing['image_tokens'], 7)
        choice = body['choices'][0]
        for field, key, wrong in [
                (body, 'model', 'different'), (choice, 'finish_reason', 'length'),
                (choice['message'], 'reasoning_content', ' '), (choice['message'], 'tool_calls', [{}]),
                (body['usage'], 'total_tokens', 41), (body['usage'], 'prompt_tokens', 31),
                (body['usage']['completion_tokens_details'], 'reasoning_tokens', 0),
                (body['timings'], 'predicted_n', 10), (body['timings'], 'predicted_ms', float('nan'))]:
            with self.subTest(key=key), patch.dict(field, {key: wrong}), self.assertRaises(ValueError):
                control.answer(body, 30, 7, 16)

    def test_image_tokens_are_ordered_and_bound_to_the_actual_context(self):
        def verify(ids, image=True, context=control.PROFILE_CONTEXT):
            return control.prompt_evidence(strata, dict(tokens=ids, count=len(ids), max_model_len=context), image)
        valid = [1, 248053, 248056, 248056, 248054, 8]
        self.assertEqual(verify(valid)[:2], (6, 2))
        self.assertEqual(verify([10, 11], False)[:2], (2, 0))
        for args in [(valid, False), (valid, True, 524_288), (valid, True, 32768), ([1],), (valid + valid,),
                     ([248053, 248056, 248054, 248056],), ([248053] + [248056]*1025 + [248054],)]:
            with self.assertRaises(ValueError):
                verify(*args)

    def test_changed_profile_and_invalid_listener_fail_before_transmission(self):
        data = b'{"a":1,"a":2}'
        for digest in ['a'*64, hashlib.sha256(data).hexdigest()]:
            with self.assertRaises(ValueError):
                control.checked_json(data, digest, strata)
        with patch.object(control.http.client, 'HTTPConnection') as connect, self.assertRaises(ValueError):
            control.post(strata, SimpleNamespace(is_running=lambda: False), 9, '/tokenize', {})
        connect.assert_not_called()

    def test_admission_preserves_physical_and_commit_headroom(self):
        gib = 1024**3
        strata.check_headroom((30*gib, 30*gib, 80*gib), 22)
        for sample in [(30*gib-1, 30*gib), (30*gib, 30*gib-1)]:
            with self.assertRaises(ValueError):
                strata.check_headroom((*sample, 80*gib), 22)

    def test_capacity_is_checked_before_reading_any_engine_or_model_files(self):
        config = json.dumps(dict(model_name=control.MUSE, backend='hip', cwd='control', port=9001)).encode()
        request = dict(task='vision', installed='profile.json', registration=control.MUSE, ram_budget_gib=22,
                       config_sha256=hashlib.sha256(config).hexdigest())
        full = dict(work=dict(slots_effective=1, max_queue=2, admission_limit=3, admission_reserved=3))
        with (patch.dict(sys.modules, psutil=SimpleNamespace()),
              patch.object(control, 'local_file', return_value=Path('profile.json')),
              patch.object(control, 'root'), patch.object(control, 'under', return_value=sys.executable),
              patch.object(control, 'reader', side_effect=lambda _: io.BytesIO(config)),
              patch.object(control, 'prepare_muse') as assets,
              patch.object(control, 'post', return_value=full) as post,
              patch.object(control, 'shared_owner', side_effect=[object(), None]),
              patch.object(strata, 'available', return_value=(15*strata.GIB, 40*strata.GIB, 64*strata.GIB))):
            with self.assertRaisesRegex(ValueError, 'busy'):
                control.run(strata, request, None)
            with self.assertRaisesRegex(ValueError, 'registered shared'):
                control.run(strata, request, None)
            self.assertEqual([call.args[-1] for call in post.call_args_list], ['/v1/telemetry'])
            assets.assert_not_called()

    def test_shared_only_cannot_start_a_private_worker_if_listener_disappears(self):
        request = dict(installed='profile.json', ram_budget_gib=22)
        with (patch.object(control, 'shared_owner', return_value=None),
              patch.object(subprocess, 'Popen') as startup,
              patch.object(strata, 'available') as memory):
            with self.assertRaisesRegex(ValueError, 'requires the registered shared'):
                control.preflight(strata, None, request, 9001, True)
            startup.assert_not_called()
            memory.assert_not_called()

    def test_warm_capacity_needs_real_headroom_and_is_rechecked_before_generation(self):
        work = dict(slots_effective=1, max_queue=2, admission_limit=3, admission_reserved=2)
        status = dict(model=control.MUSE, cache_max_tokens=262_144, vision=dict(available=True), loaded=True, auto_load=True)
        send = {'/v1/status': status, '/v1/telemetry': dict(work=work)}.__getitem__

        def check(free=12, commit=32):
            with patch.object(strata, 'available', return_value=(free*strata.GIB, commit*strata.GIB, 64*strata.GIB)):
                return control.check_capacity(strata, send, control.MUSE, True, 22,
                                              psutil=SimpleNamespace(process_iter=lambda _: []))

        self.assertTrue(check())
        for change in (dict(loaded=1), dict(loaded=False), dict(model='other'), dict(vision=dict(available=False))):
            with patch.dict(status, change), self.assertRaises(ValueError):
                check()
        with patch.dict(status, loaded=False):
            self.assertFalse(check(free=32))
            with patch.dict(status, auto_load=False), self.assertRaises(ValueError):
                check(free=32)
        with self.assertRaisesRegex(ValueError, '90%'):
            check(free=6)
        with self.assertRaisesRegex(ValueError, 'system commit'):
            check(commit=7)
        with patch.dict(work, admission_reserved=3), self.assertRaisesRegex(ValueError, 'busy'):
            check()

    def test_lost_or_replaced_listener_never_turns_into_a_private_start(self):
        prior = object()
        with (patch.dict(sys.modules, psutil=SimpleNamespace()),
              patch.object(control, 'prepare', return_value=({}, 9001, prior)),
              patch.object(control, 'shared_owner', side_effect=[None, object()]),
              patch.object(subprocess, 'Popen') as launch):
            for _ in range(2):
                with self.assertRaisesRegex(ValueError, 'listener changed'):
                    control.run(strata, dict(task='fit', ram_budget_gib=22, installed='profile.json'), None)
            launch.assert_not_called()

    def test_running_engine_on_another_port_blocks_cold_reload(self):
        processes = [SimpleNamespace(info=dict(name=name)) for name in (None, 'strata-desktop.exe')]
        psutil = SimpleNamespace(process_iter=lambda _: processes)
        control.check_cold_load(psutil)
        processes.append(SimpleNamespace(info=dict(name='STRATA-GLIMMER.EXE')))
        with self.assertRaisesRegex(ValueError, 'engine is active'):
            control.check_cold_load(psutil)

    def test_saved_sampling_and_drafting_are_checked_without_mutating_the_registration(self):
        args = ['--ctx', '262144', '--draft', 'df', '--mmproj', 'projection', '--parallel', '1',
                '--kv', 'q8_0', '--vision-mode', 'cpu', '--elastic', '1', '--kv-init', '4096', '--draft-k', '15']
        cfg = dict(args=args, args_written=args.copy(), exe='component:strata-glimmer', family='glimmer',
                   reasoning_effort='xhigh', model_name=control.MUSE, glimmer_mmproj='projection',
                   arch='muse-glimmer', glimmer_draft='df', glimmer_vision_device='cpu', max_queue=2,
                   idle_unload_s=900, sampling={'temperature': 1, 'top_k': 64, 'top_p': 0.95})
        snapshot = json.dumps(cfg)
        control.saved_muse_settings(cfg)
        self.assertEqual(json.dumps(cfg), snapshot)
        for change in (dict(args_written=[]), dict(glimmer_draft='wrong'), dict(glimmer_vision_device='gpu'),
                       dict(sampling=dict(cfg['sampling'], temperature=0)), dict(reasoning_effort='low'),
                       dict(sampling=dict(cfg['sampling'], temperature=True)), dict(max_queue=3)):
            with self.subTest(change=change), patch.dict(cfg, change), self.assertRaises(ValueError):
                control.saved_muse_settings(cfg)
        for extra in (['--draft-k=7'], ['--draft-k', '7'], ['--ctx=524288'], ['--mmproj=other']):
            with patch.dict(cfg, args=args + extra, args_written=args + extra), self.assertRaises(ValueError):
                control.saved_muse_settings(cfg)

    def test_shared_props_and_chat_preferences_must_agree_with_the_registered_defaults(self):
        profile = dict(model_name=control.MUSE, sampling=dict(temperature=1, top_p=0.95, top_k=64),
                       reasoning_effort='xhigh')
        settings = dict(n_ctx=262144, params=dict(profile['sampling'], n_predict=-1))
        props = dict(model_alias=control.MUSE, total_slots=1, modalities=dict(vision=True),
                     default_generation_settings=settings)
        chat = dict(defaults={})
        serve = {'/props': props, '/settings': chat}.__getitem__
        control.verify_defaults(serve, profile)
        with patch.dict(chat, defaults=dict(reasoning_effort='xhigh')):
            control.verify_defaults(serve, profile)
        for target, change in [(props, dict(total_slots=2)), (settings, dict(n_ctx=65536)),
                               (chat, dict(defaults=dict(enable_thinking=False))),
                               (chat, dict(defaults=dict(reasoning_effort='high'))),
                               (settings['params'], dict(temperature=0)), (settings['params'], dict(n_predict=4096)),
                               (settings['params'], dict(top_k=20)), (settings['params'], dict(seed=137))]:
            with self.subTest(change=change), patch.dict(target, change), self.assertRaises(ValueError):
                control.verify_defaults(serve, profile)

    def test_effective_reasoning_compares_native_tokens_and_keeps_chat_input_clean(self):
        for drift in (False, True):
            def send(route, data):
                self.assertEqual(route, '/tokenize')
                self.assertNotIn('reasoning_effort', data)
                return dict(tokens=[123 if drift and 'prompt' in data else 127], max_model_len=262144)
            check = lambda: control.verify_rendering(send, {'model_name': control.MUSE}, lambda _: 'rendered')
            if drift:
                with self.assertRaisesRegex(ValueError, 'reasoning level'):
                    check()
            else:
                check()

    def test_turn_inherits_strata_sampler_output_window_and_queue(self):
        request = []
        work = dict(slots_effective=1, max_queue=2, admission_limit=3, admission_reserved=2)

        def send(route, data=None):
            request.append(route)
            if route == '/v1/telemetry':
                return dict(work=work)
            self.assertEqual(set(data), {'model', 'messages', 'stream', 'response_format'})
            if route == '/tokenize':
                return dict(tokens=[20, 72], count=2, max_model_len=control.PROFILE_CONTEXT)
            return {}

        with patch.object(control, 'answer', return_value=('{}', {})) as answer:
            control.turn(strata, 'fit', None, send, 'Question', None, None, control.MUSE)
            self.assertEqual(request, ['/tokenize', '/v1/telemetry', '/v1/chat/completions'])
            self.assertEqual(answer.call_args.args[3], 262144 - 2 - 8)
            request.clear()
            work['admission_reserved'] = 3
            with self.assertRaisesRegex(ValueError, 'busy'):
                control.turn(strata, 'fit', None, send, 'Question', None, None, control.MUSE)
            self.assertEqual(request, ['/tokenize', '/v1/telemetry'])


class StrataProtocolTests(unittest.TestCase):
    def test_document_grade_requires_both_languages_and_exact_replay(self):
        source = 'Implemented PostgreSQL backups for customer records.\nΣχεδίασα αναφορές πωλήσεων με SQL.'
        admitted = {'document_id': 'doc', 'task_id': 'task',
                    'document_sha256': hashlib.sha256(source.encode()).hexdigest()}
        review = dict(admitted, status='complete', truncated=False, failed_sections=0, rejected_excerpts=0,
                      excerpts=source.splitlines(), inference=dict(
                          engine='Strata', model='Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS', context_tokens=262_144,
                          reasoning_effort='xhigh', reasoning_present=True, stopped=True,
                          verified_completions=1, frames=[{'task': 'document_excerpts'}]))

        def run(result, replay=None):
            report = {}
            request = unittest.mock.Mock(side_effect=[{'id': 'doc'}, admitted, result, admitted,
                                                      replay if replay is not None else result])
            search.check_document(request, report)
            self.assertEqual(request.call_args_list[0].args[1], source.encode())
            return report['grade']['passed']

        self.assertTrue(run(review))
        self.assertFalse(run(dict(review, excerpts=review['excerpts'][:1])))
        self.assertFalse(run(dict(review, excerpts=[*review['excerpts'], 'Unsupported claim'])))
        with self.assertRaises(RuntimeError):
            run(review, dict(review, document_id='changed'))
        with self.assertRaises(ValueError):
            run(dict(review, inference=dict(review['inference'], vision_sha256='0' * 64)))

    def test_workspace_grade_binds_both_frames_and_rejects_lost_exit(self):
        image = search.digest(search.REPO / 'apps/web_app/tests/fictional-form.png')
        status = {'engine': 'Strata', 'model': 'Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS',
                  'requested_context_tokens': 262_144, 'last_check': None, 'checking': False}
        result = dict(engine='Strata', model=status['model'], context_tokens=262_144, backend='HIP',
                      reasoning_effort='xhigh', reasoning_present=True, stopped=True,
                      vision_verified=True, verified_completions=2, invalid_completions=0,
                      image_tokens=16, frames=[{'sequence': 1, 'task': 'workspace_probe'},
                                               {'sequence': 2, 'png_sha256': image, 'image_tokens': 16}])

        def run(terminal, unconfigured=False):
            report = {}
            request = unittest.mock.Mock(side_effect=[status, {'task_id': 'a'}, status])
            with patch.object(search, 'wait_for_report', return_value=terminal):
                search.check_profile(request, report, unconfigured=unconfigured)
            self.assertEqual(request.call_args_list[1].args, ('/api/runtime-start/start', {'engine': 'Strata'}))
            return report['grade']

        self.assertEqual(run({'status': 'complete', 'result': result}), {'passed': True, 'model_checked': True})
        bad_image = dict(result['frames'][1], png_sha256='0' * 64)
        for change in (dict(stopped=False), dict(invalid_completions=1), dict(image_tokens=15),
                       dict(frames=[result['frames'][0], bad_image])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                run({'status': 'complete', 'result': {**result, **change}})
        missing = {'status': 'failed', 'error': 'Cannot open the selected Strata profile'}
        self.assertEqual(run(missing, True), {'passed': True, 'model_checked': False})
        with self.assertRaises(ValueError):
            run({**missing, 'result': result}, True)

    def test_idle_rehearsal_never_opens_assets_or_claims_model_evidence(self):
        with (patch.object(strata, 'receive', return_value={'finish': True}),
              patch.object(strata, 'verify') as verify,
              patch.object(strata, 'generate') as generate):
            for task in ('rehearsal', 'workspace', 'workspace_text'):
                self.assertEqual(strata.execute({'task': task}), {'unused': True})
            verify.assert_not_called()
            generate.assert_not_called()
        for invalid in ({'finish': 1}, {'finish': True, 'sequence': 1}, {'sequence': 2, 'prompt': 'late'}):
            with patch.object(strata, 'receive', return_value=invalid), self.assertRaises(ValueError):
                strata.execute({'task': 'rehearsal'})

    def test_runtime_diagnostic_omits_private_exception_values(self):
        try:
            raise OSError(13, 'private prompt', 'private path')
        except OSError as error:
            message = strata.failure_summary(error)
        self.assertIn('OS 13', message)
        self.assertNotIn('private', message)
        self.assertNotIn(__file__, message)

    def test_independent_heading_grades_require_unique_selectors_and_exact_frame_bytes(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            fixtures = root / 'vision-fixtures'
            fixtures.mkdir()
            rows, frames = [], [{}]
            for i, (selector, label) in enumerate([('#v3', 'Candidate'), ('#v1', 'Emergency contact')]):
                image = bytes([i])
                source = b'section' + image
                (fixtures / f'heading-source-{i}.png').write_bytes(source)
                (fixtures / f'heading-{i}.png').write_bytes(image)
                encoded = hashlib.sha256(base64.b64encode(image)).hexdigest()
                rows.append(dict(selector='waypoint-captured:scope:' + selector, expected=label,
                                 source_sha256=hashlib.sha256(base64.b64encode(source)).hexdigest(),
                                 observed=label, index=0, matched=True, image_base64_sha256=encoded))
                frames.append(dict(image_base64_sha256=encoded, png_sha256=hashlib.sha256(image).hexdigest()))
            result = {'mapping': {'headings': rows, 'heading_scale': 1, 'child_scope': {'id': 'scope'}},
                      'runtime': {'frames': frames}}

            def grade():
                return drafts.verify_heading_probe(result, root, 'contact-regions')

            self.assertEqual(grade(), {'matched': 2, 'total': 2})
            with patch.dict(result['mapping'], heading_scale=2):
                with self.assertRaises(RuntimeError):
                    grade()
                self.assertEqual(drafts.verify_heading_probe(
                    result, root, 'contact-regions', 2), {'matched': 2, 'total': 2})
            with patch.dict(rows[0], observed='Candide', matched=False):
                self.assertEqual(grade(), {'matched': 1, 'total': 2})
            for change in (dict(selector=rows[1]['selector']), dict(expected='Other', observed='Other'),
                           dict(observed='Candide'), dict(index=1), dict(source_sha256=rows[1]['source_sha256'])):
                with patch.dict(rows[0], change), self.assertRaises(RuntimeError):
                    grade()
            (fixtures / 'heading-0.png').write_bytes(b'changed')
            with self.assertRaises(RuntimeError):
                grade()

    def test_dense_capture_requires_the_input_digest_and_both_dimensions(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixtures = root / 'vision-fixtures'
            fixtures.mkdir()
            path = fixtures / 'example.png'
            frame = {}
            result = {'runtime': {'frames': [frame]}}
            for width, height in [(1125, 775), (900, 620), (1125, 774), (1124, 775)]:
                header = b'\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR'
                image = header + width.to_bytes(4, 'big') + height.to_bytes(4, 'big')
                path.write_bytes(image)
                frame['png_sha256'] = hashlib.sha256(image).hexdigest()
                if (width, height) == (1125, 775):
                    drafts.verify_dense_capture(result, root, 'example')
                    path.write_bytes(image + b'changed')
                with self.assertRaises(RuntimeError):
                    drafts.verify_dense_capture(result, root, 'example')

    def test_structured_overview_requires_both_sections_and_blank_controls(self):
        rows = [{'sections': [section], 'label': label, 'visible_value': value if section == 'Candidate' else ''}
                for section in ('Candidate', 'Emergency contact')
                for label, value in [('Full name', 'Elena Example'), ('Email address', 'elena+careers@example.invalid')]]

        def score(items):
            data = {'cases': [{'raw': {'Ok': {'structured_observations': items}}}]}
            return drafts.grade_structured_overview(data, 'contact-regions')

        self.assertEqual(score(rows[::-1]), {'matched': 4, 'total': 4, 'observed': 4})
        self.assertEqual(score(rows + [rows[0]])['matched'], 3)
        self.assertEqual(score(rows[:-1])['matched'], 3)
        for changed in [{'sections': [], 'label': 'Candidate — Full name'},
                        {'sections': ['Emergency contact']}, {'visible_value': ''}]:
            with patch.dict(rows[0], changed):
                self.assertLess(score(rows)['matched'], 4)

    def test_failed_overview_still_requires_exactly_one_unchanged_form(self):
        case = {'id': 'example', 'focused': [], 'frame_unchanged': True,
                'criterion_passed': False, 'image_base64_sha256': 'a' * 64}
        frame = {'image_base64_sha256': 'a' * 64}
        negative = {'id': 'counterfactual_reviewed_answer', 'reuses_image_and_transcription': 'example'}
        result = {'cases': [case, negative], 'runtime': {'frames': [frame]}, 'mapping': {}}
        self.assertEqual(drafts.verify_overview_only(result, 'example'), 'a' * 64)
        for obj, change in [(case, {'focused': [{}]}), (case, {'id': 'other'}),
                            (case, {'frame_unchanged': False}), (result, {'cases': []}),
                            (negative, {'reuses_image_and_transcription': 'other'}),
                            (frame, {'image_base64_sha256': 'b' * 64}),
                            (result['mapping'], {'headings': []}),
                            (result['runtime'], {'frames': [frame, frame]})]:
            with patch.dict(obj, change), self.assertRaises(RuntimeError):
                drafts.verify_overview_only(result, 'example')

    def test_vision_trial_cannot_change_planner_or_miscount_reasoning(self):
        frame = {'reasoning_tokens': 9, 'usage': {'completion_tokens': 12}}
        runtime = {**drafts.STRATA_PROFILE, 'frames': [frame],
                   'verified_completions': 1, 'decode_timing': {'reasoning_tokens': 9}}
        planner = dict(drafts.STRATA_PROFILE)
        result = {'runtime': runtime, 'mapping': {'runtime': planner}}
        drafts.verify_cross_site_decoding(result)
        for obj, change in [(planner, {'sampling': {'temperature': 0}}), (planner, {'draft_k': 7}),
                            (runtime, {'frames': []}), (runtime, {'verified_completions': 2}),
                            (runtime, {'sampling': {'temperature': 0}}),
                            (frame, {'reasoning_tokens': 8}), (frame, {'reasoning_tokens': True}),
                            (frame, {'usage': {'completion_tokens': 11}})]:
            with patch.dict(obj, change), self.assertRaises(RuntimeError):
                drafts.verify_cross_site_decoding(result)

    def test_upstream_sampling_requires_a_reproducible_vision_seed(self):
        for task in ('search', 'vision', 'mapping', 'history', 'fit', 'rehearsal'):
            self.assertEqual(strata.sampling_profile(task, None), {'temperature': 0})
            if task in ('vision', 'rehearsal'):
                self.assertEqual(strata.sampling_profile(task, 42), strata.sampling_profile('vision', 42))
            else:
                with self.assertRaises(ValueError):
                    strata.sampling_profile(task, 42)
        for seed in (0, -1, True, 2**32, '42', 1.5):
            with self.assertRaises(ValueError):
                strata.sampling_profile('vision', seed)
        self.assertEqual(strata.sampling_profile('vision', 42), {
            'temperature': 1, 'top_k': 20, 'top_p': 0.95, 'min_p': 0,
            'penalty_repeat': 1, 'penalty_present': 0, 'seed': 42})

    def test_native_reasoning_count_requires_a_single_complete_boundary(self):
        self.assertEqual(strata.reasoning_tokens([11, 12, 248069, 13]), 2)
        for invalid in ([], [11, 13], [248069, 13], [11, 248069], [11, 248069, 248069, 13]):
            with self.subTest(tokens=invalid), self.assertRaises(ValueError):
                strata.reasoning_tokens(invalid)

    def test_rehearsal_selects_the_modality_per_turn_and_does_not_relax_other_tasks(self):
        plain = {'prompt': 'Read the field', 'sequence': 1}
        image = dict(plain, png_sha256='0' * 64, png_bytes=123)
        self.assertFalse(strata.image_request('rehearsal', plain, 1))
        self.assertTrue(strata.image_request('rehearsal', dict(image, sequence=2), 2))
        self.assertFalse(strata.image_request('rehearsal', dict(plain, sequence=3), 3))
        self.assertTrue(strata.image_request('vision', image, 1))
        self.assertTrue(strata.image_request('workspace', image, 1))
        self.assertFalse(strata.image_request('workspace', dict(plain, sequence=2), 2))
        self.assertFalse(strata.image_request('workspace_text', plain, 1))
        with self.assertRaises(ValueError):
            strata.image_request('workspace_text', image, 1)
        for task, row in [('vision', plain), ('mapping', image), ('history', image),
                          ('rehearsal', dict(plain, png_bytes=123)),
                          ('rehearsal', dict(plain, sequence=True)),
                          ('rehearsal', dict(image, sequence=2)),
                          ('rehearsal', dict(image, path='other.png'))]:
            with self.subTest(task=task, fields=list(row)), self.assertRaises(ValueError):
                strata.image_request(task, row, 1)

    def test_vision_generation_reserves_image_expansion_and_preserves_text_limits(self):
        self.assertEqual(strata.generation_budget(11, False), 4096)
        self.assertEqual(strata.generation_budget(11, True), 8192)
        self.assertEqual(strata.generation_budget(58768, True), 5745)
        self.assertEqual(strata.generation_budget(60417, True), 4096)
        with self.assertRaises(ValueError):
            strata.generation_budget(60418, True)

    def test_repeated_reasoning_is_discarded_before_one_same_image_retry(self):
        stop = b'IMG 1 32\n' + b'T 17\nT 18\n' * 4096 + b'DONE 8192 34 3 2 length 0 0 0 0 0\n'
        good = b'IMG 1 32\nT 19\nT 248069\nT 42\nT 248046\nDONE 4 34 3 2 stop 0 0 0 0 0\n'
        child = unittest.mock.Mock()

        def run(output, recover=True, seed=None):
            child.stdout = io.BytesIO(output)
            child.stdin = io.BytesIO()
            return strata.generate_turn(child, [1, 2, 3], 'image=frame-6.png ',
                                        strata.sampling_profile('rehearsal', seed), None, recover)

        ids, timing, recovery = run(stop + good)
        self.assertEqual(ids, [19, 248069, 42])
        self.assertEqual(timing['tokens'], 4)
        self.assertEqual((recovery['tokens'], recovery['period'], recovery['repeated_tail']), (8192, 2, 8192))
        commands = child.stdin.getvalue().splitlines()
        self.assertEqual(len(commands), 2)
        for command in commands:
            self.assertTrue(command.endswith(b'image=frame-6.png 1,2,3'))
        self.assertIn(b'temperature=0 ', commands[0])
        self.assertIn(b'seed=137 ', commands[1])
        for bad in (stop, good.replace(b'1 32', b'1 33').replace(b'4 34', b'4 35')):
            with self.assertRaises(ValueError):
                run(stop + bad + good)
            self.assertEqual(len(child.stdin.getvalue().splitlines()), 2)
        for data, recover, seed in [
                (stop, False, None), (stop, True, 137), (stop.replace(b'length', b'cancel'), True, None),
                (stop.replace(b'3 2 length', b'nan 2 length'), True, None),
                (stop.replace(b'T 17', b'T 248069', 1), True, None),
                (stop.replace(b'T 17', b'T 248046', 1), True, None),
                (stop.replace(b'8192 34', b'8191 34'), True, None)]:
            with self.assertRaises(ValueError):
                run(data + good, recover, seed)
            self.assertEqual(len(child.stdin.getvalue().splitlines()), 1)

    def test_one_worker_alternates_text_image_text_without_leaking_a_frame(self):
        self.check_mixed_worker(recover=False)

    def test_workspace_preserves_mixed_request_order_in_a_single_worker(self):
        self.check_mixed_worker(recover=False, task='workspace')

    def test_recovered_image_retains_the_original_request_and_resets_the_sampler(self):
        self.check_mixed_worker(recover=True)

    def check_mixed_worker(self, recover, task='rehearsal'):
        requests = [{'prompt': 'Plan', 'sequence': 1},
                    {'prompt': 'Read', 'sequence': 2, 'png_bytes': 120, 'png_sha256': 'a' * 64},
                    {'prompt': 'Plan again', 'sequence': 3}, {'finish': True}]
        output = b'INFO engine=strata-q4-lite-serve-0 arch=qwen4exp_q4_lite images=1\nREADY 65536 stop\n'
        for size in (3, 18, 3):
            if size == 18:
                if recover:
                    output += b'IMG 1 16\n' + b'T 17\nT 18\n' * 4096 + b'DONE 8192 18 3 2 length 0 0 0 0 0\n'
                output += b'IMG 1 16\n'
            output += b'T 17\nT 248069\nT 42\nT 248046\nDONE 4 %d 3 2 stop 0 0 0 0 0\n' % size
        with (patch.object(os, 'environ', {**os.environ, 'SystemRoot': 'system'}),
              patch.dict(sys.modules, tokenizers=unittest.mock.MagicMock()),
              patch.object(strata.subprocess, 'CREATE_NO_WINDOW', 0, create=True),
              patch.object(strata.subprocess, 'Popen') as launch,
              patch.object(strata, 'receive', side_effect=requests[1:]),
              patch.object(strata, 'send') as send,
              patch.object(strata, 'hold') as hold,
              patch.object(strata, 'available', return_value=(32 * strata.GIB, 48 * strata.GIB, 64 * strata.GIB))):
            tokenizer = sys.modules['tokenizers'].Tokenizer.from_file.return_value
            tokenizer.encode.return_value.ids = [1, 2, 3]
            tokenizer.decode.return_value = 'reason</think>{"ok":true}'
            child = launch.return_value.__enter__.return_value
            child.stdout = io.BytesIO(output)
            child.stdin = io.BytesIO()
            child.wait.return_value = child.poll.return_value = 0
            receipt = strata.generate(Path('engine'), ('w', 'p', 't'), ('version', 'digest'),
                                      task, 2304, 16, vision='projector', first=requests[0])['inference']
            launch.assert_called_once()
            hold.assert_called_once()
            self.assertEqual(hold.call_args.args[2], 'frame-2.png')
            commands = child.stdin.getvalue().splitlines()
            if recover:
                self.assertEqual(commands.pop(2), b'GEN 8192 temperature=1 top_k=20 top_p=0.95 min_p=0 '
                                 b'penalty_repeat=1 penalty_present=0 seed=137 image=frame-2.png 1,2,3')
                reply = send.call_args_list[1].args[0]
                discarded = reply['recovery']
                self.assertEqual(receipt['recoveries'], [discarded])
                for key in ('png_sha256', 'rendered_sha256', 'sequence', 'prompt_tokens'):
                    self.assertEqual(discarded[key], reply[key])
                self.assertEqual(discarded['tokens'], 8192)
                self.assertEqual(receipt['decode_timing']['tokens'], 12)
                self.assertEqual(tokenizer.decode.call_count, 3)
            else:
                self.assertNotIn('recoveries', receipt)
            self.assertEqual(commands, [
                b'GEN 4096 temperature=0 1,2,3', b'GEN 8192 temperature=0 image=frame-2.png 1,2,3',
                b'GEN 4096 temperature=0 1,2,3', b'QUIT'])
            self.assertEqual(['<|image_pad|>' in c.args[0] for c in tokenizer.encode.call_args_list],
                             [False, True, False])
            self.assertEqual([c.args[0]['prompt_tokens'] for c in send.call_args_list], [3, 18, 3])
            self.assertEqual((receipt['verified_completions'], receipt['image_tokens'],
                              receipt['prompt_tokens'], receipt['stopped']), (3, 16, 24, True))
        ack = b'IMG 1 32\n'
        output = b'T 17\n' * 4096 + b'T 248046\nDONE 4097 42 3 2 stop 0 0 0 0 0\n'
        _, timing = strata.read_reply(io.BytesIO(ack + output), 11, image=True)
        self.assertEqual(timing['tokens'], 4097)
        with self.assertRaisesRegex(ValueError, 'Invalid generated token'):
            strata.read_reply(io.BytesIO(output), 42)
        with self.assertRaisesRegex(ValueError, 'length, 4097/8192'):
            strata.read_reply(io.BytesIO(ack + output.replace(b'stop', b'length')), 11, image=True)
        with self.assertRaisesRegex(ValueError, 'accounting'):
            strata.read_reply(io.BytesIO(ack + output), 12, image=True)

    def test_career_refusal_requires_both_browser_images_and_the_correct_phase(self):
        image = b'fictional screenshot'
        ui = {'captures': [], 'career_refused': True,
              'career_viewport_hash': hashlib.sha256(base64.b64encode(image)).hexdigest(),
              'rendered': {'careerStop': True, 'conflict': 'form_changed', 'filled': 1}}
        result = {'ui': ui, 'non_read_requests': {'Ok': 0}, 'browser_close': {'Ok': None}}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'ui').mkdir()
            files = [root / 'ui' / f'{phase}-swap.png' for phase in ('before', 'after')]
            for path in files:
                path.write_bytes(image)
            drafts.verify_career_refusal(root, result)
            with self.assertRaises(RuntimeError):
                drafts.verify_career_refusal(root, result, during=True)
            ui['during_generation'] = True
            ui['rendered'] = {'careerStop': True, 'filled': 0, 'preservedEdit': True}
            drafts.verify_career_refusal(root, result, during=True)
            for path in files:
                path.write_bytes(image + b'changed')
                with self.assertRaisesRegex(RuntimeError, 'image mismatch'):
                    drafts.verify_career_refusal(root, result, during=True)
                path.write_bytes(image)

    def test_reinspection_requires_one_new_group_and_an_independent_session(self):
        def schema(first, second):
            return [{'selector': selector, 'context': {'sections': [{'id': group, 'label': 'Work'}]}}
                    for selector, group in [('#c1', first), ('#c5', second), ('#c8', 'contact')]]

        renewed = {'runtime': {'task': 'fresh'}, 'applicant_matches': True, 'referee_held': True,
                   'fields': schema('new', 'new')}
        ui = {'rendered': {'reinspected': True, 'rescans': 1}, 'wrong_stop_refused': True,
              'implicit_selection_refused': True,
              'rescan': 'new-task', 'inspection': 'original-task', 'expanded_session': 'new',
              'session': 'original', 'expanded_mapping': renewed}
        result = {'mapping': {'fields': schema('old', 'old')}, 'ui': ui}
        with patch.object(drafts, 'verify_planner') as verify:
            drafts.verify_career_reinspection(None, result)
            verify.assert_called_once_with(None, renewed['runtime'])
            for first, second in [('old', 'old'), ('new', 'old'), ('new', 'unrelated')]:
                renewed['fields'] = schema(first, second)
                with self.assertRaises(RuntimeError):
                    drafts.verify_career_reinspection(None, result)
            renewed['fields'] = schema('new', 'new')
            renewed['fields'][0]['label'] = 'Different'
            with self.assertRaisesRegex(RuntimeError, 'schema change'):
                drafts.verify_career_reinspection(None, result)
            renewed['fields'] = schema('new', 'new')
            ui['expanded_session'] = ui['session']
            with self.assertRaisesRegex(RuntimeError, 'fresh career'):
                drafts.verify_career_reinspection(None, result)

    def test_career_answers_bind_the_record_even_if_two_companies_have_the_same_name(self):
        expected = {'engine': 'Strata', 'backend': 'HIP', 'context_tokens': 65536,
                    'stopped': True, 'reasoning_effort': 'xhigh'}
        profile = drafts.NativeQualificationProfile({}, expected, None)
        runtime = {**expected, 'invalid_completions': 0, 'verified_completions': 2,
                   'requests': [{'schema': 'history_form_mapping'}, {'schema': 'history_form_answer_check'}]}
        key = {'sources': {'#recent': ['b'*32, 'employer'], '#prior': ['a'*32, 'employer']},
               'counterexample': ['Year', '2018']}
        ui = {'rendered': {'historyReviewed': True}, 'history_rechecked': True,
              'history': {'inference': runtime, 'proposals': [], 'manual_review': [],
                          'complete': True, 'cancelled': False}, 'history_answers': [],
              'wrong_start_year': {'comparisons': [{'status': 'differs_from_transcription',
                                                    'label': 'Year', 'expected': '2018'}]}}
        for selector, (entry, component) in key['sources'].items():
            link = {'entry_id': entry, 'component': component, 'source_sha256': entry*2,
                    'review_sha256': 'e'*64}
            ui['history']['proposals'].append({**link, 'selector': selector, 'value': {'text': 'Fictional'},
                                                'semantic_check': {'status': 'supported'}})
            ui['history_answers'].append({'history_source': link, 'selector': selector, 'value': 'Fictional'})
        drafts.verify_career(profile, ui, key)
        first, second = ui['history_answers']
        first['history_source'], second['history_source'] = second['history_source'], first['history_source']
        with self.assertRaisesRegex(RuntimeError, 'component changed'):
            drafts.verify_career(profile, ui, key)

    def test_guard_probes_require_the_same_pixels_and_one_refusal_per_task(self):
        image = b'\x89PNG\r\n\x1a\nsample'
        guards = {}
        ui = {'rescan_guards': guards}
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            for phase in ('before', 'after'):
                (folder / f'{phase}-remount.png').write_bytes(image)
            for scenario, reason, task in [('remount', 'navigation_invalidated', 'a' * 32),
                                           ('earlier-answer', 'rescan_invalidated', 'b' * 32)]:
                guards[scenario] = {'event': reason, 'task': task}
                journal = folder / scenario / 'application-records' / 'case' / 'events.jsonl'
                journal.parent.mkdir(parents=True)
                rows = [{'type': 'fields_requested'},
                        {'type': 'fill_incomplete', 'completed_commands': [{'selector': '#p8', 'verified': True}]},
                        {'type': reason, 'task_id': task}]
                journal.write_text(''.join(json.dumps(row) + '\n' for row in rows), encoding='utf-8')
            drafts.verify_rescan_guards(folder, ui)
            with patch.dict(guards['remount'], {'task': 'b' * 32}), self.assertRaises(RuntimeError):
                drafts.verify_rescan_guards(folder, ui)
            journal_bytes = journal.read_bytes()
            for extra in ('fields_requested', 'navigation_mapping', 'fields_filled', 'rescan_invalidated'):
                journal.write_bytes(journal_bytes + json.dumps({'type': extra}).encode())
                with self.subTest(extra=extra), self.assertRaises(RuntimeError):
                    drafts.verify_rescan_guards(folder, ui)
            journal.write_bytes(journal_bytes)
            (folder / 'after-remount.png').write_bytes(image + b'changed')
            with self.assertRaisesRegex(RuntimeError, 'pixels'):
                drafts.verify_rescan_guards(folder, ui)

    def test_residence_evidence_requires_held_fields_and_an_independent_postal_code(self):
        path = search.REPO / 'apps/web_app/tests/fictional-form-vision/residence-truth.json'
        for key in json.loads(path.read_bytes()).values():
            target, wrong = key['counterexample']
            rejected = dict(label=target, expected=wrong, status='differs_from_transcription')
            ui = {'wrong_postal_code': {'comparisons': [rejected]}}
            plan = {'review_selectors': key['untouched'][::-1]}
            drafts.verify_residence(plan, ui, key)
            for record, changes in [
                    (plan, {'review_selectors': key['untouched'][:1]}),
                    (plan, {'review_selectors': key['untouched'] + [key['applicant'][0][0]]}),
                    (rejected, {'status': 'matches_transcription'}),
                    (rejected, {'label': 'Other address'}),
                    (rejected, {'expected': key['profile']['postal_code']})]:
                with self.subTest(changes=changes), patch.dict(record, changes), self.assertRaises(RuntimeError):
                    drafts.verify_residence(plan, ui, key)

    def test_middle_approval_requires_its_own_image_task_answers_and_commands(self):
        truth = drafts.read_rescan_key(search.REPO / 'apps/web_app/tests/fictional-form-vision/progressive-address-truth.json')
        ui = {'captures': [{}]}
        events = []
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            (folder / 'answers').mkdir()
            for index, stage in enumerate(truth['reviews']):
                image = b'\x89PNG\r\n\x1a\n' + bytes([index])
                (folder / f'{index}.png').write_bytes(image)
                scope = ['inspection', 'middle', 'expanded'][index]
                ui[scope + '_image'] = hashlib.sha256(base64.b64encode(image)).hexdigest()
                fields = dict(type='fields_inspected', answer_file=f'answers/{index}-fields.json',
                              fields=[dict(selector=s, question=truth['labels'][s]) for s in stage['visible']])
                events.extend([fields, dict(type='page_inspected', screenshot=f'{index}.png')])
                if index:
                    runtime = {'sequence': index}
                    ui['middle_rescan' if index == 1 else 'rescan'] = str(index)
                    ui[scope + '_mapping'] = {'runtime': runtime}
                    events.append(dict(type='navigation_mapping', task_id=str(index), inference=runtime))
                final = not stage['hidden_required']
                selectors = (stage['retain'] if final else []) + stage['enter']
                request = dict(type='fields_requested', answer_file=f'answers/{index}-request.json',
                               answers=[dict(field_selector=s, value=dict(text=truth['profile'][truth['profile_keys'][s]]))
                                        for s in selectors])
                outcome = dict(type='fill_commands_verified' if final else 'fill_incomplete',
                               answer_file=request['answer_file'], outcome_file=f'answers/{index}-outcome.json',
                               completed_commands=[dict(selector=s, label=truth['labels'][s], verified=True,
                                                        already_matching=s in stage['retain']) for s in selectors])
                events.extend([request, outcome])
                for item in (fields, request, outcome):
                    (folder / (item.get('outcome_file') or item['answer_file'])).write_text(json.dumps(item))
            events.extend([dict(type='fields_filled', already_matching_count=2, entered_count=1),
                           dict(type='visual_capture')])

            def verify():
                drafts.verify_rescan_archive(lambda path: (folder / path).read_bytes(), folder, events, ui, truth)

            verify()
            for item, change in [(events[5], {'screenshot': '0.png'}), (events[6], {'task_id': '2'}),
                                 (events[6], {'inference': {'sequence': 2}}),
                                 (events[7], {'answer_file': events[2]['answer_file']}),
                                 (events[8], {'completed_commands': events[3]['completed_commands']}),
                                 (events[-2], {'already_matching_count': 1})]:
                with self.subTest(change=change), patch.dict(item, change), self.assertRaises(RuntimeError):
                    verify()

            # Insert the retired observation before a fresh city-only review.
            stale = dict(events[4], answer_file='answers/stale.json')
            record = folder / stale['answer_file']
            record.write_text(json.dumps(stale))
            events[4:4] = [stale, events[5], dict(type='navigation_invalidated', task_id='retired')]
            with patch.dict(ui, recovery=dict(task='retired', image=ui['middle_image'])):
                verify()
                with patch.dict(events[6], task_id='1'), self.assertRaises(RuntimeError):
                    verify()
                with patch.dict(events[6], type='navigation_mapping'), self.assertRaises(RuntimeError):
                    verify()
                with patch.dict(events[4], answer_file=events[7]['answer_file']), self.assertRaises(RuntimeError):
                    verify()
            del events[4:7]
            record.unlink()

            # Truncate the same frozen journey at each publication boundary.
            # A newly inspected page is evidence only. Another request, even
            # with valid prior answers, must never appear after invalidation.
            for step, end in [(2, 11), (1, 6)]:
                for file in (folder / 'answers').iterdir():
                    index = int(file.name[0])
                    if index > step or (index == step and 'fields' not in file.name):
                        file.unlink()
                events[end:] = [dict(type='navigation_invalidated', task_id=str(step))]
                ui.update(invalidated={'step': step}, rescan=str(step), captures=[],
                          expanded_image=ui['expanded_image' if step == 2 else 'middle_image'])
                verify()
                with patch.dict(events[-1], task_id='wrong'), self.assertRaises(RuntimeError):
                    verify()
                with patch.dict(ui, expanded_image='stale'), self.assertRaises(RuntimeError):
                    verify()
                for kind in ['fields_requested', 'visual_capture', 'navigation_mapping']:
                    events.append(dict(type=kind))
                    with self.assertRaises(RuntimeError):
                        verify()
                    events.pop()

    def test_interrupted_rescan_rejects_changed_answers_and_extra_edits(self):
        image = b'\x89PNG\r\n\x1a\nsample'
        key = search.REPO / 'apps/web_app/tests/fictional-form-vision/conditional-contact-truth.json'
        truth = json.loads(key.read_bytes())
        observed = {'type': 'fields_inspected', 'answer_file': 'answers/start.json',
                    'fields': [{'selector': selector, 'question': truth['labels'][selector]}
                               for selector in truth['initial_visible']]}
        request = {'type': 'fields_requested', 'answer_file': 'answers/planned.json',
                   'answers': [{'field_selector': selector,
                                'value': {'text': truth['profile'][truth['profile_keys'][selector]]}}
                               for selector in truth['initial_proposals']]}
        command = {'verified': True, 'selector': '#p8', 'label': truth['labels']['#p8']}
        outcome = {'type': 'fill_incomplete', 'answer_file': request['answer_file'],
                   'outcome_file': 'answers/partial.json', 'completed_commands': [command]}
        stop = {'type': 'review_interrupted', 'browser_closed': True}
        events = [observed, {'type': 'page_inspected', 'screenshot': 'page.png'}, request, outcome, stop]
        ui = {'stop_verified': True, 'captures': [], 'interruption': stop,
              'inspection_image': hashlib.sha256(base64.b64encode(image)).hexdigest()}
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            (folder / 'answers').mkdir()
            (folder / 'page.png').write_bytes(image)

            def verify():
                for item in (observed, request, outcome):
                    path = folder / (item.get('outcome_file') or item['answer_file'])
                    path.write_text(json.dumps(item), encoding='utf-8')
                drafts.verify_rescan_archive(lambda path: (folder / path).read_bytes(),
                                             folder, events, ui, truth)

            verify()
            for item, key, value in [(request['answers'][1], 'value', {'text': 'incorrect'}),
                                     (command, 'verified', False), (command, 'already_matching', True),
                                     (outcome, 'completed_commands', [command, command]),
                                     (stop, 'browser_closed', False), (ui, 'inspection_image', 'wrong')]:
                with self.subTest(key=key), patch.dict(item, {key: value}), self.assertRaises(RuntimeError):
                    verify()
            (folder / 'answers/unexpected.json').write_text('{}', encoding='utf-8')
            with self.assertRaisesRegex(RuntimeError, 'Unexpected files'):
                verify()

    def test_selected_job_rejects_mixed_inspection_answers_and_origin(self):
        image = b'\x89PNG\r\n\x1a\nsample'
        listing = b'Fictional description'
        url = 'https://fixture.invalid/repeated-contacts.html'
        folder = Path('folder-' + 'b' * 32)
        attempt = dict(job_id='grouped-ui', job_url=url, attempt_id='b' * 32)
        source = dict(job_id='grouped-ui', source_url=url, description=listing.decode(),
                      description_sha256=hashlib.sha256(listing).hexdigest())
        key = dict(applicant=[['#a', 'Name', 'Example']], untouched=['#b'])
        ui = dict(attempt=folder.name, context_checked=True, rendered=dict(inspected=1),
                  inspection_image=hashlib.sha256(base64.b64encode(image)).hexdigest())
        events = [dict(type='fields_inspected', answer_file='questions'),
                  dict(type='page_inspected', screenshot='picture'),
                  dict(type='fields_requested', answer_file='answers'),
                  dict(type='fill_commands_verified', outcome_file='outcome', answer_file='answers'),
                  dict(type='fields_filled', entered_count=1), dict(type='visual_capture')]
        answer = dict(field_selector='#a', value=dict(text='Example'))
        completed = dict(selector='#a', label='Name', verified=True)
        files = {'original-job.txt': listing, 'picture': image}

        def read(name):
            if name in files:
                return files[name]
            return json.dumps({
                'original-job.json': source,
                'questions': dict(fields=[dict(selector='#a', question='Name'), dict(selector='#b')]),
                'answers': dict(answers=[answer]),
                'outcome': dict(answer_file='answers', completed_commands=[completed]),
            }[name]).encode()

        def verify():
            drafts.verify_inspected_job(read, folder, attempt, events, ui, key)

        verify()
        for target, change in [(source, dict(source_url=url + '?other')), (attempt, dict(job_id='other')),
                               (ui, dict(attempt='other')), (events[3], dict(answer_file='other')),
                               (files, {'original-job.txt': b'changed'}), (files, dict(picture=image + b'x')),
                               (answer, dict(field_selector='#b')), (answer, dict(value=dict(text='Other'))),
                               (completed, dict(verified=False)), (completed, dict(selector='#b'))]:
            with self.subTest(change=change), patch.dict(target, change), self.assertRaises(RuntimeError):
                verify()
        events.insert(3, events[2])
        with self.assertRaises(RuntimeError):
            verify()

    @staticmethod
    def _workspace_archive(root):
        task = 'form-visual-review-b-' + 'a' * 32
        picture = b'fictional image bytes'
        capture = dict(type='visual_capture', task_id=task, screenshot='screenshots/0001.png',
                       result_file=f'visual-result-{task}.json', target_selector=None, page_signature='page')
        initial = dict(label='Name', status='matches_transcription')
        checked = dict(initial, dom_status='matches')
        check = dict(type='visual_freshness_checked', task_id=task, status='same', form_identity_status='same',
                     final_signature_status='same', comparisons=[checked])
        report = dict(task_id=task, status='complete', visual_review=dict(comparisons=[initial], observations=[]))
        rows = [dict(target_selector=None, page_signature='page', visual_freshness='same', form_identity_status='same',
                     screenshot_hash=hashlib.sha256(base64.b64encode(picture)).hexdigest(),
                     visual_review=dict(comparisons=[checked], observations=[]))]
        folder = root / 'workspace/application-records/fictional'
        (folder / 'screenshots').mkdir(parents=True)
        files = {'attempt.json': json.dumps(dict(status='manual_review', submitted=None,
                                                 submitted_by_waypoint=False)).encode(),
                 capture['screenshot']: picture, capture['result_file']: json.dumps(report).encode(),
                 'events.jsonl': (json.dumps(capture) + '\n' + json.dumps(check)).encode()}
        for name, data in files.items():
            (folder / name).write_bytes(data)
        return folder, capture, check, rows, files

    def test_interrupted_archive_requires_original_image_and_failure_receipt(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder, capture, check, rows, files = self._workspace_archive(root)
            picture = files[capture['screenshot']]
            interrupted = 'form-visual-review-b-' + 'b' * 32
            detail = dict(capture, task_id=interrupted, target_selector='#email', presence_assisted=True,
                          result_file=f'visual-result-{interrupted}.json', screenshot='screenshots/0002.png')
            failure = dict(status='failed', task_id=interrupted, error='Strata response missing or incomplete')
            failed_rows = rows + [dict(failure, target_selector='#email', screenshot_hash=rows[0]['screenshot_hash'])]
            inspection = (dict(worker_exit_verified=True, admitted_detail=interrupted), {})
            events = [capture, check, dict(type='visual_focus_capture'), detail]
            journal = folder / 'events.jsonl'
            journal.write_text('\n'.join(map(json.dumps, events)), encoding='utf-8')
            (folder / detail['screenshot']).write_bytes(picture)
            result_file = folder / detail['result_file']
            with patch.object(drafts, 'verify_inspected_job'):
                result_file.write_text(json.dumps(failure), encoding='utf-8')
                drafts.verify_workspace_archive(root, failed_rows, inspection=inspection)
                for change in (dict(status='complete'), dict(visual_review={}), dict(task_id=capture["task_id"]), dict(error='')):
                    result_file.write_text(json.dumps(dict(failure, **change)), encoding='utf-8')
                    with self.subTest(change=change), self.assertRaises(RuntimeError):
                        drafts.verify_workspace_archive(root, failed_rows, inspection=inspection)
                result_file.write_text(json.dumps(failure), encoding='utf-8')
                (folder / detail['screenshot']).write_bytes(b'replaced')
                with self.assertRaises(RuntimeError):
                    drafts.verify_workspace_archive(root, failed_rows, inspection=inspection)

    def test_workspace_archive_rejects_replaced_images_readings_and_stale_checks(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder, capture, check, rows, files = self._workspace_archive(root)
            picture = files[capture['screenshot']]
            checked = check['comparisons'][0]
            drafts.verify_workspace_archive(root, rows)
            for name, replacement in [
                (capture['screenshot'], b'replaced'),
                (capture['result_file'], files[capture['result_file']].replace(b'Name', b'Phone')),
                ('events.jsonl', files['events.jsonl'].replace(b'same', b'changed')),
                ('events.jsonl', files['events.jsonl'].replace(b'screenshots/', b'../')),
                ('attempt.json', files['attempt.json'].replace(b'false', b'true')),
            ]:
                with self.subTest(name=name), self.assertRaises(RuntimeError):
                    (folder / name).write_bytes(replacement)
                    drafts.verify_workspace_archive(root, rows)
                (folder / name).write_bytes(files[name])

            # A reassigned section can leave every pixel unchanged. Both
            # observations must survive with the stale answer unconfirmed.
            checked['dom_status'] = 'unconfirmed'
            rows[0].update(visual_freshness='changed', form_identity_status='changed')
            check.update(status='changed', form_identity_status='changed', viewport_fallback=False,
                         screenshot='screenshots/0002.png', live_values_verified=0, live_values_unconfirmed=1)
            final = folder / check['screenshot']
            final.write_bytes(picture)
            journal = folder / 'events.jsonl'
            journal.write_text(json.dumps(capture) + '\n' + json.dumps(check))
            viewport = rows[0]['screenshot_hash']
            drafts.verify_workspace_archive(root, rows, viewport)
            with self.assertRaises(RuntimeError):
                drafts.verify_workspace_archive(root, rows)
            final.write_bytes(b'changed')
            with self.assertRaises(RuntimeError):
                drafts.verify_workspace_archive(root, rows, viewport)
            final.write_bytes(picture)
            for change in (dict(live_values_verified=1), dict(screenshot=capture['screenshot']),
                           dict(form_identity_status='same'), dict(viewport_fallback=True)):
                journal.write_text(json.dumps(capture) + '\n' + json.dumps(dict(check, **change)))
                with self.subTest(change=change), self.assertRaises(RuntimeError):
                    drafts.verify_workspace_archive(root, rows, viewport)

    def test_live_workspace_requires_each_target_once_and_all_rendered_matches(self):
        ui = dict(captures=[dict(target_selector=target, visual_review=dict(presence_assisted=bool(target)))
                            for target in (None, '#email', '#name')],
                  completed_selectors=['#email', '#name'],
                  rendered=dict(settled=True, filled=1, followups=2, matches=2, pageMatches=0))
        result = dict(ui=ui, non_read_requests={'Ok': 0}, browser_close={'Ok': None}, mapping=dict(runtime={}))
        key = dict(applicant=[['#email'], ['#name']])
        with patch.object(drafts, 'verify_visual_chain'):
            drafts.verify_live_workspace(None, result, key)
            with self.assertRaises(RuntimeError):
                ui['rendered']['pageMatches'] = 1
                drafts.verify_live_workspace(None, result, key)
            ui['rendered']['pageMatches'] = 0
            with self.assertRaises(RuntimeError):
                ui['captures'][2]['target_selector'] = '#email'
                drafts.verify_live_workspace(None, result, key)

    def test_worker_exit_cannot_hide_a_retry_or_claim_an_interrupted_result(self):
        failed = dict(target_selector='#email', status='failed', record_saved=True,
                      error='Strata response missing or incomplete')
        rendered = dict(settled=True, filled=1, followups=1, matches=0, pageMatches=0,
                        workerExitReopened=True, visualStarts=2, stops=0)
        page = dict(target_selector=None, visual_review=dict(inference={}))
        ui = dict(captures=[page, failed], completed_selectors=['#email', '#name'],
                  rendered=rendered, worker_exit_verified=True, running_detail='first', admitted_detail='first')
        result = dict(ui=ui, non_read_requests={'Ok': 0}, browser_close={'Ok': None}, mapping=dict(runtime={}))
        key = dict(applicant=[['#email'], ['#name']])

        def verify():
            drafts.verify_live_workspace(None, result, key, worker_exit=True)

        with patch.object(drafts, 'verify_visual_chain') as chain:
            verify()
            chain.assert_called_once_with(None, {}, [page['visual_review']])
            for target, change in [(rendered, dict(visualStarts=3)), (rendered, dict(stops=1)),
                                   (rendered, dict(matches=1)), (rendered, dict(pageMatches=1)),
                                   (rendered, dict(workerExitReopened=False)), (ui, dict(running_detail='other')),
                                   (ui, dict(worker_exit_verified=False)), (failed, dict(visual_review={})),
                                   (failed, dict(status='complete')), (failed, dict(record_saved=False)),
                                   (failed, dict(error='unknown')), (failed, dict(target_selector='#name'))]:
                with self.subTest(change=change), patch.dict(target, change), self.assertRaises(RuntimeError):
                    verify()

    def test_control_replacement_must_stop_even_with_an_identical_image(self):
        rendered = dict(settled=True, filled=1, followups=0, matches=0, pageMatches=0, identityStop=True)
        row = dict(target_selector=None, form_identity_status='changed', visual_review={})
        ui = dict(swapped=True, control_replaced=True, viewport_hash='a' * 64, rendered=rendered,
                  completed_selectors=['#email', '#name'], captures=[row])
        result = dict(ui=ui, non_read_requests={'Ok': 0}, browser_close={'Ok': None}, mapping=dict(runtime={}))
        key = dict(applicant=[['#email'], ['#name']])
        with patch.object(drafts, 'verify_visual_chain'):
            drafts.verify_live_workspace(None, result, key, 'control')
            for other in (None, 'contact-sections'):
                with self.assertRaises(RuntimeError):
                    drafts.verify_live_workspace(None, result, key, other)
            for target, name, value in ((ui, 'control_replaced', False), (rendered, 'pageMatches', 1),
                                        (rendered, 'identityStop', False), (row, 'form_identity_status', 'same')):
                with patch.dict(target, {name: value}), self.assertRaises(RuntimeError):
                    drafts.verify_live_workspace(None, result, key, 'control')

    def test_workspace_closeups_require_two_visual_receipts_and_the_planners_pack(self):
        profile = drafts.NativeQualificationProfile({}, {'engine': 'Strata', 'vision_device': 'cpu'}, None)
        planner = {'engine': 'Strata', 'verified_completions': 1, 'requests': [{'task': 'form_mapping'}],
                   'engine_sha256': 'a', 'weights_sha256': 'b', 'draft_sha256': 'c', 'tokenizer_sha256': 'd'}
        visual = dict(planner, vision_device='cpu', image_tokens=405)

        def row(receipt):
            return {'reply': {'visual_review': {'inference': receipt, 'presence_assisted': True}}}

        rows = [row(visual), row(dict(visual, image_tokens=675))]
        drafts.verify_closeup_runtimes(profile, planner, rows)
        for invalid in [planner, dict(visual, image_tokens=0), dict(visual, weights_sha256='different'),
                        dict(visual, verified_completions=2)]:
            with self.assertRaises(RuntimeError):
                drafts.verify_closeup_runtimes(profile, planner, [rows[0], row(invalid)])
        with self.assertRaises(RuntimeError):
            drafts.verify_closeup_runtimes(profile, dict(planner, requests=[]), rows)

    def test_strata_reserves_physical_and_commit_headroom_for_each_job_size(self):
        for budget in (10, 12, 16):
            floor = (budget + 8) * 1024**3
            commit = 24 * 1024**3
            strata.check_headroom((floor, commit, 80*1024**3), budget)
            for sample in ((floor - 1, commit), (floor, commit - 1)):
                with self.assertRaises(ValueError):
                    strata.check_headroom((*sample, 80*1024**3), budget)
        for invalid in (False, 12.0, 0, 8, 17):
            with self.assertRaises(ValueError):
                strata.check_headroom((64 * 1024**3,) * 2, invalid)

    def test_rendered_jobs_preserve_worker_limits_and_host_reserve(self):
        gib = 1024**3
        reserve = 8*gib
        for free, expected in [(12*gib, (22, 4)), (32*gib-1, (22, 23)), (32*gib, (22, 24)),
                               (33*gib, (22, 25)), (34*gib, (22, 26)), (64*gib, (22, 26))]:
            worker, job = drafts.rendered_job_limits(free, reserve)
            self.assertEqual((worker, job), expected)
            self.assertLessEqual(job*gib + reserve, free)
        with self.assertRaises(RuntimeError):
            drafts.rendered_job_limits(12*gib - 1, reserve)

    def test_private_monitor_survives_large_host_change_but_stops_at_reserve(self):
        gib = strata.GIB
        total = 64 * gib
        floor = strata.ram_reserve(total)
        start = (30 * gib, 40 * gib, total)
        killed = threading.Event()
        child = SimpleNamespace(kill=killed.set, poll=lambda: 1 if killed.is_set() else None)
        samples = [(12 * gib, 40 * gib, total), (floor, 40 * gib, total),
                   (floor - 1, 40 * gib, total)]
        with patch.object(strata, 'available', side_effect=samples) as read:
            with self.assertRaisesRegex(ValueError, '90%'):
                with strata.supervise(child, start, 16) as minima:
                    self.assertTrue(killed.wait(4))
            self.assertEqual(read.call_count, 3)
            self.assertEqual(minima[0], floor - 1)

    def test_strata_keeps_commit_guard_independent_of_physical_job_limit(self):
        gib = 1024**3
        start = (24 * gib, 40 * gib, 64 * gib)
        self.assertIsNone(strata.memory_stop(start, (12 * gib, 24 * gib, 64 * gib), 12))
        # A global decline past the process budget is not an owned allocation.
        self.assertIsNone(strata.memory_stop(start, (12 * gib - 1, 40 * gib, 64 * gib), 12))
        self.assertIn('physical RAM', strata.memory_stop(start, (6 * gib, 40 * gib, 64 * gib), 12))
        self.assertIn('change in total', strata.memory_stop(start, (12 * gib, 40 * gib, 65 * gib), 12))
        with self.assertRaises(ValueError):
            strata.memory_stop(start, start, 0)
        self.assertIn('system commit', strata.memory_stop(start, (20 * gib, 24 * gib - 1, 64 * gib), 12))
        self.assertIn('under 8 GiB', strata.memory_stop(start, (20 * gib, 7 * gib, 64 * gib), 12))

    def test_dynamic_physical_reserve_rounds_up_and_refuses_a_one_byte_shortfall(self):
        for total in (32 * strata.GIB, 64 * strata.GIB + 3, 128 * strata.GIB):
            reserve = (total + 9) // 10
            floor = 10 * strata.GIB + reserve
            sample = (floor, 40 * strata.GIB, total)
            strata.check_headroom(sample, 10)
            self.assertEqual(strata.memory_receipt(sample)['ram_reserve_bytes'], reserve)
            with self.assertRaises(ValueError):
                strata.check_headroom((floor - 1, *sample[1:]), 10)
            low = (reserve, *sample[1:])
            self.assertIsNone(strata.memory_stop(low, low, 10))
            self.assertIn('90%', strata.memory_stop(low, (reserve - 1, *low[1:]), 10))
        for bad in (0, -1, True):
            with self.assertRaises(ValueError):
                strata.ram_reserve(bad)

    def test_shared_runtime_client_does_not_require_a_second_model_allocation(self):
        for total, free, admitted in ((64, 32, 23), (64, 20, 13), (128, 16, 3)):
            reserve = (total * search.GIB + 9) // 10
            budget = search.qualification_budget(free * search.GIB, reserve)
            self.assertEqual(budget, admitted * search.GIB)
            self.assertLessEqual(budget + reserve, free * search.GIB)
        with self.assertRaises(RuntimeError):
            search.qualification_budget(2 * search.GIB - 1, search.GIB)

    def test_global_admission_includes_other_projects_and_declines_unknown_limits(self):
        work = dict(slots_effective=1, max_queue=2, admission_limit=3, admission_reserved=0)
        for reserved in range(4):
            self.assertEqual(control.queue_room(dict(work, admission_reserved=reserved)), 3 - reserved)
        for change in (dict(slots_effective=2), dict(max_queue=3), dict(admission_limit=None),
                       dict(admission_reserved=True), dict(admission_reserved=-1), dict(admission_reserved=4)):
            with self.assertRaises(ValueError):
                control.queue_room({**work, **change})

    def test_muse_prompt_binds_the_projector_grid_and_one_image_placeholder(self):
        png = (search.REPO / 'apps/web_app/tests/fictional-form.png').read_bytes()
        self.assertEqual(control.muse_grid(png), 660)
        reply = dict(count=3, tokens=[15, 200092, 34], max_model_len=262_144)
        self.assertEqual(control.prompt_evidence(strata, reply, True, control.MUSE, 660)[:2], (664, 660))
        for update in (dict(tokens=[1, 2, 3]), dict(tokens=[200092, 200092, 3]),
                       dict(max_model_len=524_288), dict(max_model_len=65536)):
            with self.assertRaises(ValueError):
                control.prompt_evidence(strata, {**reply, **update}, True, control.MUSE, 660)

    def test_progressive_archive_rejects_replayed_review_wrong_address_and_lost_zeros(self):
        def batch(*entries, final=False):
            return {
                'type': 'fill_commands_verified' if final else 'fill_incomplete',
                'requested': [{'field_selector': s, 'value': {'text': value}} for s, value in entries],
                'completed': [{'selector': s, 'verified': True, 'already_matching': final and i < 2}
                              for i, (s, _) in enumerate(entries)],
            }

        country, city, code = ('#r4', 'Finland'), ('#r9', 'Helsinki'), ('#r6', '00100')
        archive = [batch(country), batch(city), batch(country, city, code, final=True)]
        stages = [{'inspection': str(i), 'runtime': {}} for i in range(3)]
        negative = {'status': 'differs_from_transcription'}
        result = {'mapping': {'archive': archive, 'stages': stages, 'visual': {'visual_review': {}},
                              'negative': {'comparisons': [negative]}}}
        changes = {'drop': {'rejected': True, 'remaining': 0}, 'remount': {'rejected': True, 'remaining': 1}}
        result['mapping']['hidden_changes'] = changes
        with tempfile.TemporaryDirectory() as folder, patch.object(drafts, 'verify_visual_chain') as chain, \
                patch.object(drafts, 'verify_workspace_archive'):
            native = Path(folder)
            for name in changes:
                for side in ['before', 'after']:
                    (native / f'{name}-{side}.png').write_bytes(b'\x89PNG\r\n\x1a\nsample')
            drafts.verify_progressive(None, native, result)
            self.assertEqual(chain.call_count, 3)
            for record, mutation in [
                    (changes['remount'], {'rejected': False}),
                    (changes['drop'], {'remaining': 1}),
                    (stages[2], {'inspection': '0'}),
                    (archive[1], batch(country, city)),
                    (archive[1]['completed'][0], {'selector': '#r7'}),
                    (archive[2]['requested'][2], {'value': {'text': '100'}}),
                    (archive[2]['completed'][0], {'already_matching': False}),
                    (archive[2]['completed'][1], {'verified': False}),
                    (negative, {'status': 'matches_transcription'})]:
                with self.subTest(changes=mutation), patch.dict(record, mutation), self.assertRaises(RuntimeError):
                    drafts.verify_progressive(None, native, result)
            (native / 'drop-after.png').write_bytes(b'changed')
            with self.assertRaisesRegex(RuntimeError, 'identical-pixel'):
                drafts.verify_progressive(None, native, result)

    def test_isolated_entry_scenarios_require_strata_and_do_not_mix(self):
        for flags, message in [
                (['--recover-rescan'], 'requires --pending-change replace'),
                (['--career-date-change'], 'requires --grouped-contacts career-order'),
                (['--grouped-contacts', 'career-order'], 'requires --workspace-ui'),
                (['--pending-change', 'replace'], 'requires --grouped-contacts progressive-address'),
                (['--grouped-contacts', 'progressive-address', '--pending-change', 'earlier'],
                 'requires --grouped-contacts progressive-address'),
                (['--conditional-entry'], 'require --strata'),
                (['--progressive-address'], 'require --strata'),
                (['--strata', '--grouped-contacts', 'residence-es'], 'require --workspace-ui'),
                (['--strata', '--grouped-contacts', 'residence-fr', '--workspace-ui', '--swap-sections'],
                 'without mutations'),
                (['--strata', '--progressive-address', '--conditional-entry'], 'not allowed with'),
                (['--cancel-rescan'], 'require --strata'),
                (['--strata', '--conditional-entry', '--cancel-rescan'], 'not allowed with'),
                (['--map-contacts'], 'require --strata'),
                (['--grouped-contacts', 'contact-sections'], 'require --strata'),
                (['--strata', '--grouped-contacts', 'contact-regions'], 'require --suite'),
                (['--strata', '--grouped-contacts', 'contact-regions', '--map-contacts'], 'not allowed with'),
                (['--strata', '--conditional-entry', '--map-contacts'], 'not allowed with')]:
            with self.subTest(flags=flags), patch.object(sys, 'argv', ['runner', *flags]), \
                    patch.object(sys, 'stderr', io.StringIO()) as errors, \
                    self.assertRaises(SystemExit) as failure:
                drafts.main()
            self.assertEqual(failure.exception.code, 2)
            self.assertIn(message, errors.getvalue())

    def test_mapping_preserves_decisions_for_the_application_validator(self):
        body = '{"decisions":[{"selector":"s1","decision":"email"},{"selector":"s2","decision":"uncertain"}]}'
        output = strata.parse_completion('examined fields</think>' + body, 'mapping')
        self.assertEqual(output['decisions'], [{'selector': 's1', 'decision': 'email'},
                                               {'selector': 's2', 'decision': 'uncertain'}])
        for invalid in (body + body, '[]', '{"decisions":[],"decisions":[]}', body[:-1]):
            with self.subTest(invalid=invalid), self.assertRaises(strata.InvalidAnswer):
                strata.parse_completion('examined fields</think>' + invalid, 'mapping')
        with self.assertRaises(ValueError):
            strata.parse_completion(body, 'mapping')

    def test_history_rejects_broken_or_ambiguous_decisions_before_publication(self):
        body = '{"decisions":[{"field":"f1","component":"title","reason":"matched"}]}'
        self.assertEqual(strata.parse_completion('checked</think>' + body, 'history'), json.loads(body))
        for invalid in (body + body, '[]', '{"decisions":[{"field":"f1","field":"f2"}]}', body[:-1]):
            with self.subTest(invalid=invalid), self.assertRaises(strata.InvalidAnswer):
                strata.parse_completion('checked</think>' + invalid, 'history')
        with self.assertRaises(ValueError):
            strata.parse_completion(body, 'history')

    def test_isolated_vision_uses_only_the_requested_backend_and_task(self):
        options = dict(suite='rendered-form-vision', rocm_candidate=None, vulkan_device_local=False,
                       embedded_mtp=False, cancel_rescan=False)
        paths = {'SJS_STRATA_INSTALL': str(search.REPO)}

        def reject(message):
            raise ValueError(message)

        def profile(**override):
            return drafts.strata_profile(SimpleNamespace(**{**options, **override}), SimpleNamespace(error=reject))

        # Clearing the real Windows environment can lose empty inherited
        # variables on restore, including Git command configuration.
        with patch.object(os, 'environ', {**paths, 'SJS_STRATA_SEARCH': '1'}):
            selected = profile()
            self.assertEqual(selected.environment, {**paths, 'SJS_STRATA_VISION': '1',
                                                    'WAYPOINT_PDF_PYTHON': sys.executable})
            selected.verify_runtime(selected.expected)
            history = profile(suite='history-advice')
            self.assertEqual(history.environment, {**paths, 'SJS_STRATA_HISTORY': '1',
                                                   'WAYPOINT_PDF_PYTHON': sys.executable})
            self.assertNotIn('vision_device', history.expected)
            history.verify_runtime(history.expected)
            cancelled = profile(cancel_rescan=True)
            self.assertEqual(cancelled.expected, {k: v for k, v in selected.expected.items() if k != 'vision_device'})
            for key, value in [('backend', 'Vulkan'), ('stopped', False), ('context_tokens', 0),
                               ('vision_device', None), ('reasoning_effort', 'unknown')]:
                with self.subTest(key=key), self.assertRaises(RuntimeError):
                    selected.verify_runtime({**selected.expected, key: value})
            for option in ({'suite': 'history-drafts'}, {'embedded_mtp': True},
                           {'rocm_candidate': 'candidate'}, {'vulkan_device_local': True}):
                with self.subTest(option=option), self.assertRaises(ValueError):
                    profile(**option)
            for key in (*paths, 'SJS_STRATA_VISION_DIR'):
                with (self.subTest(key=key), patch.object(os, 'environ', {**os.environ, key: 'relative'}),
                      self.assertRaises(ValueError)):
                    profile()

    def test_fit_allows_only_a_single_structured_answer_after_reasoning(self):
        body = '{"criteria":[{"status":"unknown"}]}'
        prefix = 'fixture</think>'
        fenced = '```json\n' + body + '\n```'
        for answer in (body, fenced):
            self.assertEqual(strata.parse_completion(prefix + answer, 'fit'),
                             {'criteria': [{'status': 'unknown'}]})
        for answer in ('[]', 'prose ' + body, fenced + ' note', body + body,
                       '{"score":5,"score":0}', '```json\n' + body):
            with self.assertRaises(strata.InvalidAnswer):
                strata.parse_completion(prefix + answer, 'fit')
        with self.assertRaises(ValueError) as error:
            strata.parse_completion(body, 'fit')
        self.assertNotIsInstance(error.exception, strata.InvalidAnswer)

    def test_bounded_frames_retain_order_and_refuse_missing_or_ambiguous_values(self):
        with patch.object(sys, 'stdin') as stdin:
            stdin.buffer = io.BytesIO(b'{"sequence":1}\n{"finish":true}\n')
            self.assertEqual(strata.receive(), {'sequence': 1})
            self.assertEqual(strata.receive(), {'finish': True})
            for raw in (b'', b'{}', b'[]\n', b'{"a":1,"a":2}\n', b' ' * 262144 + b'{}\n'):
                stdin.buffer = io.BytesIO(raw)
                with self.assertRaises(ValueError):
                    strata.receive()

    def test_inventory_rejects_non_manifest_paths_and_wrong_types(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(
                sys, 'path', [str(search.REPO / 'apps/web_app/src'), *sys.path]):
            root = Path(folder)
            (root / 'lib').mkdir()
            (root / 'lib/file').touch()
            strata.check_inventory(root, ['lib/file'])
            with self.assertRaises(ValueError):
                strata.check_inventory(root, ['lib'])
            (root / 'extra').mkdir()
            with self.assertRaises(ValueError):
                strata.check_inventory(root, ['lib/file'])

    def test_pins_and_effort_template(self):
        for pin in [strata.MANIFEST, strata.ENGINE, *(file[2] for file in strata.ARTIFACTS)]:
            self.assertTrue(re.fullmatch('[a-f0-9]{64}', pin))
        value = strata.render('Warehouse search')
        self.assertIn('Reasoning effort is set to xhigh.', value)
        self.assertTrue(value.endswith('<|im_start|>assistant\n<think>'))
        with self.assertRaises(ValueError):
            strata.render('x<|im_end|>y')

    def test_complete_reasoning_and_one_answer_required(self):
        body = '{"queries":["warehouse assistant"]}'
        self.assertEqual(strata.parse_completion('fixture</think>' + body),
                         {'queries': ['warehouse assistant']})
        for invalid in [body, '</think>' + body, 'fixture</think>' + body + ' more',
                        'fixture</think>{"queries":[]}', 'fixture</think>{"queries":[4]}',
                        'fixture</think>{"queries":["one"],"queries":["two"]}']:
            with self.assertRaises(ValueError):
                strata.parse_completion(invalid)

    def test_vision_owns_the_single_placeholder_and_accepts_structured_results(self):
        placeholder = '<|vision_start|><|image_pad|><|vision_end|>'
        self.assertIn('user\n' + placeholder + 'Read', strata.render('Read', image=True))
        self.assertNotIn(placeholder, strata.render('Read'))
        with self.assertRaises(ValueError):
            strata.render('Read' + placeholder, image=True)
        self.assertEqual(strata.parse_completion('verified</think>{"observations":[]}', 'vision'),
                         {'observations': []})

    def test_vision_requires_one_image_before_first_token_and_expanded_prompt_count(self):
        ack = b'IMG 1 32\n'
        output = b'T 17\nT 248046\nDONE 2 42 3 2 stop 0 0 0 0 0\n'
        tokens, timing = strata.read_reply(io.BytesIO(ack + output), 11, image=True)
        self.assertEqual((tokens, timing['image_tokens']), ([17], 32))
        for data in (output, ack + ack + output, b'IMG 2 32\n' + output,
                     b'IMG 1 0\n' + output, b'IMG 1 1025\n' + output,
                     b'T 17\n' + ack + output, ack + output.replace(b'42', b'11')):
            with self.subTest(data=data), self.assertRaises(ValueError):
                strata.read_reply(io.BytesIO(data), 11, image=True)
        with self.assertRaises(ValueError):
            strata.read_reply(io.BytesIO(ack + output), 11)

    def test_failure_tail_matches_exhaustive_suffix_search(self):
        from itertools import product
        for size in range(10):
            for ids in product(range(2), repeat=size):
                expected = next(((span, width)
                                 for span in range(size, 1, -1)
                                 for width in range(1, span // 2 + 1)
                                 if ids[-span:-width] == ids[width - span:]), (0, 0))
                self.assertEqual(strata.repeated_tail(ids), expected, ids)

    def test_length_diagnostic_does_not_disclose_or_accept_partial_generation(self):
        for ids, phase in [
                ([237845, 237846] * 4096, 'no_closing_think, repeated_tail=8192, period=2'),
                ([237845, 248069, 237846], 'after_closing_think=1'),
                ([237845, 248069, 248069], 'invalid_think_boundary')]:
            stream = b'IMG 1 32\n' + b''.join(f'T {i}\n'.encode() for i in ids)
            stream += f'DONE {len(ids)} 42 3 2 length 0 0 0 0 0\n'.encode()
            with self.assertRaises(ValueError) as failure:
                strata.read_reply(io.BytesIO(stream), 11, image=True)
            message = str(failure.exception)
            self.assertIn(f'length, {len(ids)}/8192 tokens, prompt=42, image=32, context=65536', message)
            self.assertIn(phase, message)
            self.assertLess(len(message), 260)
            for token in ids:
                self.assertNotIn(str(token), message)

    def test_native_terminal_count_and_eos_must_match(self):
        valid = b'PP 11 11 30 4\nT 17\nT 248046\nSTAT decode_tps=5\nDONE 2 11 3 2 stop 0 0 0 0 0\n'
        signals = []
        tokens, timing = strata.read_reply(io.BytesIO(valid), 11, on_first_token=lambda: signals.append(True))
        self.assertEqual(signals, [True])
        with self.assertRaises(ValueError):
            strata.read_reply(io.BytesIO(b'T 248320\n'), 11, on_first_token=lambda: signals.append(True))
        self.assertEqual(signals, [True])
        self.assertEqual(tokens, [17])
        self.assertEqual(timing['tokens'], 2)
        for old, new in [(b'stop', b'length'), (b'stop', b'cancel'), (b'stop', b'nonfinite'),
                         (b'2 11', b'1 11'), (b'2 11', b'2 12'), (b'248046', b'7'),
                         (b'T 17', b'T 248046'), (b'T 17', b'T 248320'), (b'3 2', b'3 nan')]:
            with self.subTest(change=new), self.assertRaises(ValueError):
                strata.read_reply(io.BytesIO(valid.replace(old, new)), 11)
        with self.assertRaises(ValueError):
            strata.read_reply(io.BytesIO(valid[:-1]), 11)


class SearchModelTests(unittest.TestCase):
    def test_setup_only_reuses_successful_probed_environments(self):
        def fake_step(command, _env, _log, receipt, *args):
            receipt['run'] = {'exit_code': 0}
            if '--without-pip' in command:
                scripts = Path(command[-1]) / 'Scripts'
                scripts.mkdir()
                (scripts / 'python.exe').touch()
            if 'install' in command:
                self.assertIn('--require-hashes', command)
                self.assertIn('--only-binary=:all:', command)
                self.assertIn('--isolated', command)

        with tempfile.TemporaryDirectory() as directory, patch.object(sys, 'version_info', (3, 13)), \
                patch.object(search, 'physical_reserve_bytes', return_value=6 * search.GIB), \
                patch.object(search, 'run_with_private_scratch', side_effect=fake_step) as run:
            root = Path(directory).resolve()
            folder = root / 'evidence'
            folder.mkdir()
            first = search.prepare_python(folder)
            self.assertEqual(run.call_count, 3)
            self.assertEqual(first, search.prepare_python(folder))
            self.assertEqual(run.call_count, 4)
            (first.parent.parent / 'ready.txt').unlink()
            self.assertNotEqual(first, search.prepare_python(folder))

    def test_preference_fitting_is_deterministic_and_does_not_drop_queries(self):
        examples = list(training.examples(training.TRAIN[:2], ('', 'in Lyon')))
        weights = training.fit(examples)
        self.assertEqual(weights, training.fit(examples))
        example = examples[0]
        queries = [example['rejected'], example['chosen'], example['chosen']]
        self.assertEqual(training.rank(weights, example['facts'], example['instructions'], queries),
                         [1, 2, 0])
        self.assertTrue(set(training.TRAIN).isdisjoint(training.TEST))
        with self.assertRaises(ValueError):
            training.fit([])

    def test_phrase_checks_are_per_query_and_per_case(self):
        for case, valid in {
                'backend': ['Rust backend developer', 'Remote backend jobs'],
                'lab': ['Laboratory assistant Dublin', 'Lab assistant jobs'],
                'logistics': ['Rotterdam warehouse coordinator', 'Dispatch coordinator'],
                'print': ['Print operator Bristol'],
                'travel': ['Travel reservations in Perth']}.items():
            with self.subTest(case=case):
                self.assertTrue(search.grade(case, valid)['passed'])
                for issue in ('Senior engineer', 'testperson jobs', 'jobs@example.org', valid[0].upper()):
                    self.assertFalse(search.grade(case, [*valid, issue])['passed'])
                self.assertFalse(search.grade(case, ['unrelated result'])['passed'])
        with self.assertRaises(ValueError):
            search.grade('lab', [])

    def test_no_external_action_or_search_execution_route(self):
        self.assertEqual(fit.ROUTES, {
            '/api/facts', '/api/jobs/add', '/api/fit/start', '/api/fit/status',
            '/api/fit/read', '/api/fit/pending',
        })
        self.assertEqual(search.ROUTES, {
            '/api/profile', '/api/facts',
            '/api/search-plan/start',
            '/api/search-plan/status', '/api/search-plan/current', '/api/search-plan/cancel',
        })

    def test_other_qualifications_do_not_inherit_the_model_override(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(
                os, 'environ', {**os.environ, 'SJS_STRATA_FIT': '1', 'SJS_STRATA_PACK': 'example'}):
            folder = Path(directory)
            env = search.private_environment(folder, folder / 'workspace')
            self.assertFalse(any(key.upper().startswith('SJS_STRATA_') for key in env))
