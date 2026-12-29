"""Run installed Strata Control under the workspace's private Windows Job.

Prefer a verified shared Strata runtime. Only a private fallback server
belongs to the workspace. Both rely on Strata's native request admission.
"""
import base64
import contextlib
from functools import partial
import hashlib
import http.client
import io
import json
import math
import os
from pathlib import Path
import secrets
import socket
import struct
import subprocess
import sys
import threading
import time

from local_model_worker import reader, root, under

MODEL = 'qwen4-35b-a3b-compact'
# The two installed profiles have the same maximum. The standalone
# historical Lite pipe in strata_runtime.py has a different protocol.
PROFILE_CONTEXT = 262_144
# Control returns numeric token IDs in a JSON array. Allow six decimal
# digits and a comma and space per ID, with room for the response metadata.
TOKEN_FRAME_BYTES = 8 * PROFILE_CONTEXT + 1024
MUSE = 'glimmer-gsq-rco-iq3_xxs'
MUSE_WEIGHTS = ('Muse-Glimmer-1.5-30B-GSQ-RCO-IQ3_XXS.gguf', 12627774976,
                '744d7b43e7b256047920671588dc3e6ad6fb23b99f5cc68e512cfc856c620762')
DFLASH = ('dflash-Muse-Glimmer-1.5-30B-Q4_K.gguf', 1645665280,
          'c3e5501f312c505bd77debe4094e45a192aa7b06ec0d7e3a7a3ce0492b15d076')
MUSE_PROJECTOR = ('mmproj-Muse-Glimmer-1.5-30B-Q8_0.gguf', 2055298080,
                  '8934867026bc5c3a34ae42a2fc56b122c30c4e3e8c6724c3ec5ab598371dc107')
MUSE_PACK = (
    ('chat_template.jinja', 17034, 'ea996e9c9830d740c1527fbd51a3dd88ef2633bbfce9a6e969b2d617af5f5be3'),
    ('tokenizer.json', 194, '97e9cf4e8fb2b90cde3973cb44abbf21ec9830294710f2b431df422b116e7b80'),
    ('merges.txt', 5431038, 'e935595488cc6907d88cc4498cd6dc6f3c4bdafb873d0391640b44327f5fddda'),
    ('token_type.json', 404097, 'dd3c620b0fbaa9a04ecd67d26ed2f9796983990b05266748ae714c6266f49ebf'),
    ('vocab.json', 4038325, 'be0aca617431b2c46733e65d0482d24f4f9bd0c3671f20bdce26371caad916d5'),
)
LOOPBACK = '127.0.0.1'
# A private engine occupies the same GPU across Windows accounts and
# workspaces, including qualifiers with separate temporary APPDATA roots.
PRIVATE_SESSION = r'Global\SmartJobseeker.Strata.PrivateSession'
MANIFEST = '8c643c72028927258e6e57493637c8ebdec4701c9ba5494ddba5ab8139fee047'
ENGINE = 'b8ccf0ce0fa76358beba5b15cde29f7df6592af23dae57aa03fadc81836e7016'
MTP = ('Qwen4-35B-A3B-Unbound-MTP.strata', 375226368,
       '21951a1a98dd5e00d15e46862367071a865c236e9dcc92df02184c55c765d8ac')
PROJECTOR = ('vision/mmproj-Qwen4-35B-A3B-Vision.gguf', 902821984,
             '173c8a94123f999b01040b25e2826265407b40fa36f8b8fff67dd7e8926f6400')
TEMPLATE = ('pack/tokenizer/chat_template.jinja', 11670,
            'fa5c7fb06ab489f810663114f507c0473460162d89721c3b6b85081a1b65da4f')
PACK = (
    TEMPLATE,
    ('pack/tokenizer/tokenizer.json', 536, '3fb7a67360ce4d41c7092eb6411f8f4925bed65ea99cbe57ed19f2ffe4ae7ea5'),
    ('pack/tokenizer/merges.txt', 3600844, '080cf95432173729d160346b7882bd2a644b07f7a3813a3eb73f4e66787bfde9'),
    ('pack/tokenizer/token_type.json', 744960, '4b6efcb1612066847b5ad7522d44908d311484f022bd521f470daa621c29db36'),
    ('pack/tokenizer/vocab.json', 5737005, '4ba64f0332abcfb0b600b7df1537d1e836e68009d5fb7cdb77339738dc6365c4'),
    ('pack/dense.bin', 1826836992, 'a0e011895e6eb0ecfbede055cd8bb6e6eff76da2a4ad179bb72dfcb34e21bbc9'),
    ('pack/index.txt', 77173, '50bf96273f95f7a6076e6909e9509a8622d676aa0995b8d3754bbc9a2edf41ae'),
    ('pack/native_experts.txt', 301706, 'ee035e784ffd690d60d766a8f1fc488365fe67eff72a2de5260a6fbf682c1be8'),
    ('mtp/rt/dense.bin', 69106688, 'd9144bbf79954373aee6f9df45828e9aa6243e9beb0b548a5c8c57d3e20a865a'),
    ('mtp/rt/dense.txt', 1826, '6d7f0f4a1a326a4b710fc9cd8e5d334c33f093b53d4b9813de415202e4b52afe'),
)


def compact_source(stream):
    """Verify the prepared GGUF, allowing only its host-specific source path and alignment padding to vary."""
    # Pinned Control conversion of Compact. The last two metadata fields
    # are qwen4exp.strata_experts (path) and qwen4exp.strata_tier.
    prefix = stream.read(10_947_900)
    size = int.from_bytes(stream.read(8), 'little')
    if not 1 <= size <= 32768:
        raise ValueError('Invalid Compact expert reference')
    path = stream.read(size)
    directory = stream.read(64_797)
    padding = stream.read(-stream.tell() % 16384)
    if (hashlib.sha256(prefix + directory).hexdigest() !=
            'ee8b6f8019813f83095e5be58567caeae97241c66d0548a46d8c547d6ebb3848'
            or any(padding) or os.fstat(stream.fileno()).st_size - stream.tell() != 3_575_447_552
            or hashlib.file_digest(stream, 'sha256').hexdigest() !=
            'c1e887359497c980b0e37f6a684876a7a7aa804735334291b0d2b6e201c21221'):
        raise ValueError('The prepared Compact model differs from its pinned conversion')
    return Path(path.decode('utf-8'))


def local_file(value):
    """Resolve a profile file through the same local-only rules as Lite."""
    path = Path(value)
    return under(root(path.parent), path.name)


def checked_json(raw, digest, api):
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError('The Strata profile or runtime changed')
    return json.loads(raw, object_pairs_hook=api.unique)


def plain(path):
    return str(path).removeprefix('\\\\?\\')


def verify_engine(api, stack, engine, digest):
    manifest = stack.enter_context(reader(under(engine, 'engine-component.json')))
    component = checked_json(manifest.read(1024**2), digest, api)
    inventory = component['files']
    api.check_inventory(engine, {entry['path']: entry for entry in inventory})
    for entry in inventory:
        api.hold(stack, engine, entry['path'], entry['bytes'], entry['sha256'])
    return component


def verify_muse_component(component, build):
    """Match the held engine inventory to the exact Control release selected by Rust."""
    engines = [item['sha256'] for item in component['files'] if item['path'] == 'strata-glimmer.exe']
    if (component.get('version') != build['version'] or component.get('backend') != 'hip'
            or component.get('platform') != 'windows-x86_64' or engines != [build['engine_sha256']]):
        raise ValueError('The installed Glimmer engine does not match Strata Control')


def saved_context(cfg):
    """Use only the model's native context argument, without a client override."""
    flag = '--ctx' if cfg['model_name'] == MUSE else '--max-context'
    args = cfg.get('args')
    switches = {'--ctx', '--max-ctx', '--context', '--max-context', '--capacity'}
    if (isinstance(args, list) and all(isinstance(item, str) for item in args)
            and [arg for arg in args if arg.partition('=')[0] in switches] == [flag]
            and args[-1] != flag and (value := argument(args, flag)) == str(PROFILE_CONTEXT)):
        return value
    raise ValueError(f'Set the saved Strata context to {PROFILE_CONTEXT:,} tokens and reload the model')


def prepare_muse(api, stack, cfg, directory, control, images, build):
    """Resolve the registered HIP shape and hold the original GGUF, drafter and optional projector."""
    if cfg.get('arch') != 'muse-glimmer' or cfg.get('exe') != 'component:strata-glimmer':
        raise ValueError('Expected the Muse Glimmer HIP component')
    if not build:
        raise ValueError('Missing verified Muse build')
    context = saved_context(cfg)
    engine = root(directory.parent / 'components/shapes/glimmer/engine'
                  / (build['version'] + '-windows-x86_64-hip'))
    component = verify_engine(api, stack, engine, build['manifest_sha256'])
    verify_muse_component(component, build)
    tokenizer = root(cfg['tokenizer'])
    for artifact in MUSE_PACK:
        api.hold(stack, tokenizer, *artifact)

    def checked_file(flag, artifact):
        args = cfg['args']
        if args.count(flag) != 1 or args[-1] == flag:
            raise ValueError('Incomplete Muse Glimmer model configuration')
        path = local_file(args[args.index(flag) + 1])
        if path.name != artifact[0]:
            raise ValueError('Unexpected Muse Glimmer artifact')
        return plain(api.hold(stack, path.parent, *artifact))

    draft = checked_file('--draft', DFLASH)
    args = ['--model', checked_file('--model', MUSE_WEIGHTS), '--ctx', context,
            '--parallel', '1', '--kv', 'q8_0', '--draft', draft, '--elastic', '1', '--kv-init', '4096']
    profile = dict(exe=plain(engine / 'strata-glimmer.exe'), cwd=plain(control), model_name=MUSE,
                   family='glimmer', arch='muse-glimmer', backend='hip', tokenizer=plain(tokenizer),
                   reasoning_effort='xhigh', glimmer_draft=draft, drafting='off', lib_dirs=[],
                   args=args, open_browser=False)
    if images:
        projector = checked_file('--mmproj', MUSE_PROJECTOR)
        args.extend(['--mmproj', projector, '--vision-mode', 'cpu'])
        profile.update(glimmer_mmproj=projector, glimmer_vision_device='cpu')
        api.hold(stack, control, 'serve/frontend.py', *build['frontend'])
        api.hold(stack, control, 'serve/structured.py', *build['structured'])
    return profile


def draft_settings(cfg):
    """Preserve the installed MTP choice without forwarding arbitrary options."""
    mode = cfg.get('qwen4_mtp_mode')
    enabled = cfg.get('mtp')
    if (mode not in ('auto', 'on') or (enabled is not None and enabled is not True)
            or cfg.get('drafting', 'auto') not in ('auto', 'mtp') or cfg.get('qwen4_loop')):
        raise ValueError('Select Qwen4 MTP On or Auto with Loop off')
    if mode == 'on' or enabled or cfg.get('drafting') == 'mtp':
        return dict(mtp=True, qwen4_mtp_mode='on', drafting='mtp')
    return dict(qwen4_mtp_mode='auto', drafting='auto')


def prepare(api, request, stack, images, psutil):
    """Bind the installed paths and build an offline invocation without inheriting user commands."""
    path = local_file(request['installed'])
    profile = stack.enter_context(reader(path))
    cfg = checked_json(profile.read(65537), request['config_sha256'], api)
    if (cfg.get('model_name') != request['registration'] or cfg.get('backend') != 'hip'
            or cfg.get('before_load') or cfg.get('mcp_servers')):
        raise ValueError('Expected the selected offline Strata HIP profile')
    control = root(cfg['cwd'])
    if not os.path.samefile(sys.executable, under(control, 'python/python.exe')):
        raise ValueError('Strata Control interpreter changed')
    port = cfg.get('port')
    shared = preflight(api, psutil, request, port, images)
    if shared is None:
        stack.enter_context(private_session())
    if request['registration'] == MUSE:
        result = prepare_muse(api, stack, cfg, path.parent, control, images, request.get('build'))
        return result, port, shared
    if (cfg.get('model_name') != MODEL or cfg.get('arch') != 'qwen4exp_q4_lite'
            or cfg.get('exe') != 'component:strata-q4-lite'):
        raise ValueError('Select the Strata Qwen4 Compact HIP profile with automatic MTP and Loop off')
    context = saved_context(cfg)
    vision = cfg['vision']
    engine = local_file(vision['exe']).parent
    verify_engine(api, stack, engine, MANIFEST)

    base = local_file(vision['model']).parent
    native = under(base, 'Compact.gguf')
    weights = local_file(compact_source(stack.enter_context(reader(native))))
    ple = local_file(cfg['args'][cfg['args'].index('--ple-gguf') + 1])
    for path, artifact in zip((weights, ple), api.ARTIFACTS[:2], strict=True):
        if path.name != artifact[0]:
            raise ValueError('Unexpected installed model source')
        api.hold(stack, path.parent, *artifact)
    for artifact in PACK:
        api.hold(stack, base, *artifact)
    mtp = local_file(cfg['qwen4_mtp_sidecar'])
    if mtp.name != MTP[0]:
        raise ValueError('Unexpected Qwen4 MTP file')
    api.hold(stack, mtp.parent, *MTP)
    routing = stack.enter_context(reader(under(base, 'mtp/rt/experts.txt'))).read(65536)
    expected = 'format q4s\nn_expert 256\nn_embd 2048\nn_ff 512\nstrata_file ' + cfg['qwen4_mtp_sidecar'] + '\n'
    if routing != expected.encode('utf-8'):
        raise ValueError('MTP source disagrees with the prepared model')
    # profile.bin contains expert placement information. Its contents can
    # change after tuning and do not identify the model.
    placement = under(base, 'profile.bin')
    placement_file = stack.enter_context(reader(placement))
    if os.fstat(placement_file.fileno()).st_size != 81944:
        raise ValueError('Unexpected Qwen4 placement profile')
    args = ['--pack', plain(base / 'pack'), '--native', plain(native),
            '--native-dense-gguf', plain(native), '--ple-gguf', plain(ple),
            '--expert-profile', plain(placement), '--ple-io', 'direct', '--expert-cache', 'auto',
            '--kv-grow', '--prefill', '4096', '--kv', 'int8']
    result = dict(exe=plain(engine / 'strata.exe'), cwd=plain(control), arch=cfg['arch'],
                  backend='hip', model_name=MODEL, tokenizer=plain(base / 'pack/tokenizer'),
                  qwen4_mtp=plain(base / 'mtp/rt'), **draft_settings(cfg),
                  qwen4_mtp_sidecar=plain(mtp), qwen4_mtp_spec=2, effort='xhigh', thinking='on',
                  env={'STRATA_PREFILL_CPU_SHARE': 'auto'}, lib_dirs=[], open_browser=False)
    if images:
        api.hold(stack, base, *PROJECTOR)
        args.append('--vision')
        result['vision'] = dict(exe=plain(engine / 'strata-vision.exe'),
                                mmproj=plain(base / PROJECTOR[0]), model=plain(native),
                                gpu=False, max_tokens=api.MAX_IMAGE_TOKENS)
    result['args'] = args + ['--spec', '2', '--max-context', context,
                             '--vram-reserve-mib', str(request['reserve_mib'])]
    return result, port, shared


def check_listener(owner, port):
    if not owner.is_running() or not any(
            row.status == 'LISTEN' and row.laddr == (LOOPBACK, port)
            for row in owner.net_connections('tcp')):
        raise ValueError('The private Strata listener changed owner')


class SharedRequestGuard:
    """Interrupt only this session's active client socket on host pressure."""

    def __init__(self):
        self.lock = threading.Lock()
        self.active = None
        self.failure = None

    def stop(self, reason):
        with self.lock:
            self.failure = reason
            if self.active is not None:
                with contextlib.suppress(OSError):
                    self.active.shutdown(socket.SHUT_RDWR)

    def check(self, active=None):
        """Track the socket while in use and reject later work even if RAM recovers."""
        with self.lock:
            self.active = active
            if self.failure:
                raise ValueError(self.failure)


class SharedReader(io.RawIOBase):
    """Wait in bounded slices before each raw read without timing out the buffered stream."""

    def __init__(self, raw, sock, guard):
        self.raw = raw
        self.sock = sock
        self.timeout = sock.gettimeout()
        self.guard = guard

    def readable(self):
        return True

    def readinto(self, buffer):
        # Windows shutdown alone need not wake a synchronous socket read.
        deadline = time.monotonic() + self.timeout
        while True:
            self.guard.check(self.sock)
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError('timed out')
            # Bound recv itself. A separate readiness check can go stale,
            # and SocketIO cannot resume once it has observed a timeout.
            self.sock.settimeout(min(.2, remaining))
            try:
                return self.sock.recv_into(buffer)
            except TimeoutError:
                continue

    def close(self):
        self.raw.close()
        super().close()


class SharedResponse(http.client.HTTPResponse):
    def __init__(self, sock, *args, guard, **kwargs):
        super().__init__(sock, *args, **kwargs)
        # Keep the original file's socket reference for Connection: close bodies.
        self.fp = io.BufferedReader(SharedReader(self.fp.detach(), sock, guard))


def post(api, owner, port, key, route, payload=None, *, guard=None):
    """Use a fresh direct connection. Confirm the accepted socket before sending any data."""
    if guard is not None:
        guard.check()
    check_listener(owner, port)
    client = http.client.HTTPConnection(LOOPBACK, port, timeout=300)
    response = None
    try:
        client.connect()
        peer = client.sock.getsockname()
        if not owner.is_running() or not any(
                row.status == 'ESTABLISHED' and row.laddr == (LOOPBACK, port) and row.raddr == peer
                for row in owner.net_connections('tcp')):
            raise ValueError('The private Strata connection changed owner')
        if guard is not None:
            # HTTPConnection can detach its socket when the response owns the read.
            guard.check(client.sock)
            client.response_class = partial(SharedResponse, guard=guard)
        headers = {'Content-Type': 'application/json'}
        if key:
            headers['Authorization'] = 'Bearer ' + key
        if payload is None:
            client.request('GET', route, headers=headers)
        else:
            client.request('POST', route, headers=headers,
                           body=json.dumps(payload, allow_nan=False, ensure_ascii=False, separators=(',', ':')).encode())
        response = client.getresponse()
        if response.status != 200:
            raise ValueError(f'Strata rejected {route} (HTTP {response.status})')
        limit = TOKEN_FRAME_BYTES if route == '/tokenize' else 2**20
        # HTTPResponse.read(amt) can return a short, still parseable prefix.
        # Snapshot length before read() consumes it.
        declared = response.length
        if declared is not None and declared > limit:
            raise ValueError('Strata response exceeded the local frame budget')
        raw = response.read(limit + 1)
        if len(raw) > limit:
            raise ValueError('Strata response exceeded the local frame budget')
        if declared is not None and len(raw) != declared:
            raise ValueError('Incomplete Strata response')
        check_listener(owner, port)
        try:
            return json.loads(raw, object_pairs_hook=api.unique)
        except ValueError:
            raise ValueError('Malformed Strata response') from None
    finally:
        client.close()
        if response is not None:
            response.close()
        if guard is not None:
            guard.check()


def muse_grid(png):
    """Count merged image patches for the pinned 896px Glimmer projector."""
    if len(png) < 24 or png[:8] != b'\x89PNG\r\n\x1a\n' or png[12:16] != b'IHDR':
        raise ValueError('Missing PNG image dimensions')
    width, height = struct.unpack_from('>II', png, 16)
    if not width or not height:
        raise ValueError('Invalid PNG dimensions')
    if width == height:
        return min(32, max(8, math.ceil(width / 28))) ** 2
    x, y = width / 28, height / 28
    scale = math.sqrt(min(1024, max(64, x * y)) / (x * y))

    def neighbors(side):
        return (max(1, math.floor(side * scale)), max(1, math.ceil(side * scale)))

    # The engine rounds the rectangular grid to preserve aspect ratio.
    # Prefer the larger grid on a tie. A very thin strip saturates one axis.
    error, area = math.inf, 0
    for columns in neighbors(x):
        for rows in neighbors(y):
            if columns * rows > 1024:
                continue
            delta = abs(math.log((columns / rows) / (width / height)))
            if delta < error - 1e-12 or (abs(delta - error) <= 1e-12 and columns * rows > area):
                error, area = delta, columns * rows
    return area or 1024


def muse_renderer(profile):
    """Use the installed Control template before the integrated projector expands the patch."""
    control = Path(profile['cwd'])
    sys.path[:0] = [str(control / 'tools'), str(control)]
    try:
        from serve.frontend import ChatTemplate, openai_to_messages
        from serve.structured import prepare_format
        template = ChatTemplate(Path(profile['tokenizer']) / 'chat_template.jinja')
    finally:
        del sys.path[:2]

    def render(payload):
        messages, tools, options = openai_to_messages(payload)
        messages, _ = prepare_format(payload['response_format'], messages, with_tools=False)
        return template.render(messages, tools=tools, **options)

    return render


def prompt_evidence(api, result, image, model=MODEL, patches=0):
    """Verify the actual rendered context and one ordered image expansion."""
    ids = result['tokens']
    if (result.get('max_model_len') != PROFILE_CONTEXT or not isinstance(ids, list)
            or not 1 <= len(ids) <= PROFILE_CONTEXT or type(result.get('count')) is not int or result['count'] != len(ids)
            or any(type(i) is not int or not 0 <= i < (202048 if model == MUSE else 248320) for i in ids)):
        raise ValueError('Strata did not confirm the rendered context')
    digest = hashlib.sha256(json.dumps(ids, separators=(',', ':')).encode()).hexdigest()
    if model == MUSE:
        if (ids.count(200092) != int(image) or any(t in ids for t in (200080, 200081, 200090))
                or not int(image) <= patches <= (api.MAX_IMAGE_TOKENS if image else 0)):
            raise ValueError('Unexpected Glimmer image placeholder')
        # Native generation replaces one placeholder with two boundaries and the grid.
        return len(ids) + patches + int(image), patches, digest
    count = ids.count(248056)
    if (not int(image) <= count <= (api.MAX_IMAGE_TOKENS if image else 0)
            or ids.count(248053) != int(image) or ids.count(248054) != int(image)):
        raise ValueError('Unexpected Strata image expansion')
    if image:
        start = ids.index(248053)
        if ids[start+1:start+2+count] != [248056] * count + [248054]:
            raise ValueError('The image tokens are out of sequence')
    return len(ids), count, digest


def muse_continuation(send, size, limit, reasoning, generated, reported):
    """Reconcile the integrated vision engine's second prefill at Control's answer boundary."""
    # Control reserves at least 512 tokens, at most half the output window.
    # On a forced channel transition the engine counts the generated prefix
    # in its last prefill. The rest of the application counts that prefix once.
    reserve = min(max(512, limit // 4), limit // 2)
    if send is None or limit < 1024 or reasoning != limit - reserve:
        return False
    # Verify the pinned dialect with the live tokenizer. This input is
    # constant and never contains the model's private reasoning or user data.
    markers = send('/tokenize', {'prompt': ' to=self<|message|><|eom|> to=user<|message|>',
                                 'parse_special': True})
    ids = markers.get('tokens')
    if (markers.get('max_model_len') != PROFILE_CONTEXT or markers.get('count') != 7
            or ids != [328, 19669, 200023, 200007, 328, 76976, 200023]):
        return False
    # The first closing token is already part of Control's reasoning count.
    prefix = reasoning + len(ids) - 1
    return reported == size + prefix and prefix + 3 <= generated and size + generated <= PROFILE_CONTEXT


def answer(body, size, pixels, limit, model=MODEL, *, send=None):
    """Require one natural stop, nonempty reasoning and matching native token counters."""
    if body.get('model') != model or len(body.get('choices', [])) != 1:
        raise ValueError('Unexpected Strata response identity')
    choice = body['choices'][0]
    message = choice['message']
    usage = body['usage']
    detail = body['timings']
    n = usage['completion_tokens']
    reasoning = usage['completion_tokens_details']['reasoning_tokens']
    if choice.get('finish_reason') != 'stop' or message.get('tool_calls'):
        if choice.get('finish_reason') == 'length':
            raise ValueError('Strata reached the generation budget without a natural stop')
        raise ValueError('Strata did not return one naturally stopped answer')
    if (message.get('role') != 'assistant' or not isinstance(message.get('content'), str)
            or '<|' in message['content'] or '<think>' in message['content'] or '</think>' in message['content']):
        raise ValueError('Unexpected role or control tokens in the final answer')
    if (not isinstance(message.get('reasoning_content'), str) or not message['reasoning_content'].strip()
            or type(n) is not int or type(reasoning) is not int or not 1 <= reasoning <= n - 3 or n > limit):
        raise ValueError('Missing or inconsistent reasoning channel')
    reported = usage['prompt_tokens']
    if (any(type(value) is not int for value in (reported, usage['total_tokens'], detail['predicted_n']))
            or usage['total_tokens'] != reported + n or detail['predicted_n'] != n):
        raise ValueError('Strata decoded token counts disagree')
    if reported != size and not (model == MUSE and pixels
                                 and muse_continuation(send, size, limit, reasoning, n, reported)):
        raise ValueError('Strata prompt count differs from the native tokenizer')
    if any(type(t) not in (int, float) or not math.isfinite(t) or t < 0
           for t in (detail['predicted_ms'], detail['prompt_ms'])) or not detail['predicted_ms']:
        raise ValueError('Invalid native prefill or decode duration')
    timing = dict(tokens=n, reasoning_tokens=reasoning, elapsed_ms=detail['predicted_ms'],
                  prefill_ms=detail['prompt_ms'])
    if pixels:
        timing['image_tokens'] = pixels
    if reported != size:
        timing['continued_prompt_tokens'] = reported
    return message['content'], timing


def turn(api, task, directory, send, prompt, name, marker, model=MODEL, render=None):
    if marker:
        raise ValueError('First-token tests require a streaming observer')
    if not prompt.strip() or '<|' in prompt or '|>' in prompt:
        raise ValueError('Unsupported token delimiter in the model input')
    parts = []
    patches = 0
    if name:
        png = (directory / name).read_bytes()
        if model == MUSE:
            patches = muse_grid(png)
        url = 'data:image/png;base64,' + base64.b64encode(png).decode('ascii')
        parts.append({'type': 'image_url', 'image_url': {'url': url}})
        del png
    parts.append({'type': 'text', 'text': prompt})
    payload = dict(model=model, messages=[dict(role='user', content=parts)], stream=False,
                   reasoning_effort='xhigh', temperature=0, response_format={'type': 'json_object'})
    token_input = {'prompt': render(payload), 'parse_special': True} if patches else payload
    size, pixels, digest = prompt_evidence(api, send('/tokenize', token_input), bool(name), model, patches)
    del token_input
    limit = api.generation_budget(size - pixels + int(bool(name)), bool(name), PROFILE_CONTEXT)
    payload['max_tokens'] = limit
    content, timing = answer(send('/v1/chat/completions', payload), size, pixels, limit, model, send=send)
    return lambda: api.parse_final(content, task), timing, None, size, digest


def wait_ready(child, owner, ready, profile):
    deadline = time.monotonic() + 300
    while not ready.exists():
        if child.poll() is not None or time.monotonic() > deadline:
            raise ValueError('Strata Control did not reach ready state')
        time.sleep(.2)
    record = json.loads(ready.read_bytes())
    port = record.get('bound_port')
    if (type(port) is not int or not 1 <= port <= 65535 or record.get('pid') != child.pid
            or record.get('model_id') != profile['model_name'] or record.get('bound_host') != LOOPBACK
            or record.get('model_state') != 'ready' or record.get('api_state') != 'ready'):
        raise ValueError('Unexpected Strata readiness record')
    check_listener(owner, port)
    verify_engine_process(owner, profile)
    return port


def verify_engine_process(owner, profile):
    engines = [p for p in owner.children(recursive=True)
               if p.name().lower() in ('strata.exe', 'strata-glimmer.exe')]
    if len(engines) != 1 or not os.path.samefile(engines[0].exe(), profile['exe']):
        raise ValueError('Expected exactly one installed HIP engine')
    args = engines[0].cmdline()
    draft = '--draft' if profile['model_name'] == MUSE else '--mtp'
    if '--serve' not in args or draft not in args or '--loop-adapter' in args:
        raise ValueError('The installed engine did not enable the expected drafter')
    if profile['model_name'] == MUSE:
        for option in ('--model', '--ctx', '--parallel', '--draft', '--kv', '--mmproj', '--vision-mode'):
            if option in profile['args'] and argument(args, option) != argument(profile['args'], option):
                raise ValueError('The running Glimmer model differs from its verified assets')


def argument(args, key):
    if args.count(key) != 1 or args[-1] == key:
        raise ValueError('Invalid Strata launch parameters')
    return args[args.index(key) + 1]


def queue_room(work):
    """One generating plus two waiting. Strata handles competing reservations atomically."""
    reserved = work.get('admission_reserved')
    if (any(type(work.get(k)) is not int or work[k] != expected for k, expected in
            (('slots_effective', 1), ('max_queue', 2), ('admission_limit', 3)))
            or type(reserved) is not int or not 0 <= reserved <= 3):
        raise ValueError('Expected Strata admission for one active task and two waiting tasks')
    return 3 - reserved


def shared_owner(psutil, port, installed):
    """Accept only the local user's official offline profile and its exact Control binary."""
    if type(port) is not int or not 1 <= port <= 65535:
        raise ValueError('Invalid registered Strata port')
    listeners = [row for row in psutil.net_connections('tcp') if row.status == 'LISTEN'
                 and row.laddr.port == port and row.laddr.ip in (LOOPBACK, '0.0.0.0', '::')]
    if not listeners:
        return None
    if len(listeners) != 1 or listeners[0].laddr.ip != LOOPBACK or not listeners[0].pid:
        raise ValueError('The Strata port does not belong to one loopback server')
    owner = psutil.Process(listeners[0].pid)
    args = owner.cmdline()
    if (not os.path.samefile(owner.exe(), sys.executable) or owner.username() != psutil.Process().username()
            or args[1:3] != ['-m', 'serve.server'] or '--offline' not in args
            or not os.path.samefile(argument(args, '--config'), installed)
            or argument(args, '--host') != LOOPBACK or argument(args, '--port') != str(port)
            or argument(args, '--max-queue') != '2' or argument(args, '--engine') != 'strata'):
        raise ValueError('The registered port is busy. Start the verified offline Strata profile')
    check_listener(owner, port)
    return owner


def check_capacity(api, send, model, images, budget):
    """Inspect an attested listener without reserving a request or loading weights."""
    if not queue_room(send('/v1/telemetry')['work']):
        raise ValueError('Strata is busy with three tasks. Try again when a task finishes')
    status = send('/v1/status')
    if (status['model'] != model or status['cache_max_tokens'] != PROFILE_CONTEXT
            or type(status.get('loaded')) is not bool
            or (images and status['vision']['available'] is not True)):
        raise ValueError('Unexpected effective Strata profile or vision support')
    sample = api.available()
    if status['loaded']:
        pressure = api.memory_stop(sample, sample, budget)
        if pressure:
            raise ValueError(pressure)
    else:
        api.check_headroom(sample, budget)
    return status['loaded']


@contextlib.contextmanager
def private_session():
    """Keep one private fallback alive across Smart Jobseeker clients.

    Only the creator proceeds. The existence of the Windows object is the
    reservation, so there is no mutex wait, ownership transfer or task queue.
    The non-inherited handle closes after engine shutdown or on worker exit.
    Shared clients use Control's native admission without taking this handle.
    """
    import ctypes
    from ctypes import wintypes

    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    create = kernel.CreateMutexW
    create.argtypes = (wintypes.LPVOID, wintypes.BOOL, wintypes.LPCWSTR)
    create.restype = wintypes.HANDLE
    close = kernel.CloseHandle
    close.argtypes = (wintypes.HANDLE,)
    close.restype = wintypes.BOOL
    ctypes.set_last_error(0)
    handle = create(None, False, PRIVATE_SESSION)
    result = ctypes.get_last_error()
    if not handle:
        raise OSError(result, 'Cannot reserve the private Strata session')
    try:
        if result == 183:  # ERROR_ALREADY_EXISTS
            raise ValueError('A private Strata session is busy. Wait or use the shared profile.')
        yield
    finally:
        if not close(handle):
            raise ctypes.WinError(ctypes.get_last_error())


def check_private_start(psutil):
    """Refuse an engine already running outside the private session."""
    if any((p.info['name'] or '').lower() in ('strata.exe', 'strata-glimmer.exe', 'strata-q4-lite.exe')
           for p in psutil.process_iter(['name'])):
        raise ValueError('A Strata engine is active. Wait for it or use the shared profile.')


def preflight(api, psutil, request, port, images):
    """Avoid reading the model pack for a request that cannot start. Recheck after hashing."""
    shared = shared_owner(psutil, port, request['installed'])
    budget = request['ram_budget_gib']
    if shared is None:
        if request.get('shared_only'):
            raise ValueError('This client requires the registered shared Strata server')
        api.check_headroom(api.available(), budget)
        check_private_start(psutil)
    else:
        check_capacity(api, partial(post, api, shared, port, None), request['registration'], images, budget)
    return shared


def run(api, request, first):
    """Use the installed controller, never attach to another user's server or load alongside it."""
    import psutil
    task, budget = request['task'], request['ram_budget_gib']
    if task not in (*api.OBJECT_TASKS, 'search') or request.get('vision_seed') is not None:
        raise ValueError('This installed profile requires greedy workspace inference')
    images = task in api.IMAGE_TASKS
    directory = Path(__file__).resolve().parent
    with contextlib.ExitStack() as stack:
        profile, port, shared = prepare(api, request, stack, images, psutil)
        if shared != shared_owner(psutil, port, request['installed']):
            raise ValueError('Strata listener changed during file verification. Check the active profile.')
        muse = profile['model_name'] == MUSE
        render = muse_renderer(profile) if muse and images else None
        before = api.available()

        def workflow(owner, bound_port, key, guard=None):
            send = partial(post, api, owner, bound_port, key, guard=guard)

            def infer(prompt, name, marker):
                if check_capacity(api, send, profile['model_name'], images, budget):
                    verify_engine_process(owner, profile)
                result = turn(api, task, directory, send, prompt, name, marker, profile['model_name'], render)
                verify_engine_process(owner, profile)
                if guard is not None:
                    guard.check()
                return result

            return api.serve_workflow(task, first, directory, infer)

        if shared:
            guard = SharedRequestGuard()
            with api.supervise(None, before, budget, on_pressure=guard.stop) as minima:
                stats = workflow(shared, port, None, guard)
                check_listener(shared, port)
        else:
            api.check_headroom(before, budget)
            config = directory / 'profile.json'
            with config.open('x', encoding='utf-8') as output:
                json.dump(profile, output)
            ready = directory / 'ready.json'
            key = secrets.token_hex(32)
            win = Path(os.environ['SystemRoot'])
            engine = Path(profile['exe']).parent
            env = dict(SystemRoot=str(win), WINDIR=str(win), TEMP=str(directory), TMP=str(directory),
                       USERPROFILE=str(directory), APPDATA=str(directory), LOCALAPPDATA=str(directory),
                       HIP_VISIBLE_DEVICES='0', STRATA_HOME=str(directory),
                       STRATA_KEEP_LEFTOVERS='1', STRATA_API_KEY=key, STRATA_OWNER_ATTEST_KEY=secrets.token_hex(32),
                       PATH=os.pathsep.join(map(str, (engine, engine / 'rocm/bin', win / 'System32', win))))
            args = [sys.executable, '-I', '-B', str(Path(profile['cwd']) / 'serve/server.py'),
                    '--engine', 'strata', '--config', str(config), '--offline', '--owner-fd', '0',
                    '--host', LOOPBACK, '--port', '0', '--ready-file', str(ready),
                    '--no-fit-max-tokens', '--max-queue', '2', '--shutdown-timeout', '8']
            check_private_start(psutil)
            before = api.available()
            api.check_headroom(before, budget)
            if shared_owner(psutil, port, request['installed']) is not None:
                raise ValueError('Strata listener changed before startup. Check the active profile.')
            with subprocess.Popen(args, cwd=directory, env=env, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW) as child:
                with api.supervise(child, before, budget) as minima:
                    owner = psutil.Process(child.pid)
                    try:
                        port = wait_ready(child, owner, ready, profile)

                        stats = workflow(owner, port, key)
                    finally:
                        child.stdin.close()
                        child.wait(timeout=45)
                    if child.returncode != 0 or ready.exists() or owner.is_running():
                        raise ValueError('Strata shutdown was not confirmed')
    if muse:
        identity = dict(model=MUSE_WEIGHTS[0].removesuffix('.gguf'), engine_sha256=request['build']['engine_sha256'],
                        version=request['build']['version'], control_version=request['build']['control_version'],
                        kv='q8_0', weights_sha256=MUSE_WEIGHTS[2], draft_sha256=DFLASH[2],
                        template_sha256=MUSE_PACK[0][2], tokenizer_sha256=MUSE_PACK[1][2])
    else:
        identity = dict(model='Qwen4-35B-A3B-Unbound-Compact', engine_sha256=ENGINE,
                        version='0.1.94', control_version='0.1.96',
                        kv='int8', ple_io='direct', weights_sha256=api.ARTIFACTS[0][2],
                        ple_sha256=api.ARTIFACTS[1][2], mtp_sha256=MTP[2], draft_sha256=MTP[2],
                        template_sha256=TEMPLATE[2], tokenizer_sha256=PACK[1][2])
    if images:
        identity.update(vision_sha256=(MUSE_PROJECTOR if muse else PROJECTOR)[2], vision_device='cpu')
    return {'inference': {
        'engine': 'Strata', **identity,
        'backend': 'HIP', 'context_tokens': PROFILE_CONTEXT, 'reasoning_effort': 'xhigh',
        'reasoning_present': True, 'sampling': {'temperature': 0}, **stats,
        'ram_budget_gib': budget, **api.memory_receipt(before), 'vram_reserve_mib': request['reserve_mib'],
        'initial_free_ram': before[0], 'initial_free_commit': before[1],
        'minimum_free_ram': minima[0], 'minimum_free_commit': minima[1],
        'connection': 'shared' if shared else 'owned', 'admission_limit': 3,
        'listener_closed': shared is None, 'stopped': True}}
