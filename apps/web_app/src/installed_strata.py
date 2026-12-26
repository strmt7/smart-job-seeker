"""Run installed Strata Control under the workspace's private Windows Job.

Control owns the chat template, vision expansion and engine settings. The
workspace owns the server lifetime, local listener and task evidence.
"""
import base64
import contextlib
import hashlib
import http.client
import json
import math
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time

from local_model_worker import reader, root, under

MODEL = 'qwen4-35b-a3b-compact'
LOOPBACK = '127.0.0.1'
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


def prepare(api, request, stack, images):
    """Bind the installed paths and build an offline invocation without inheriting user commands."""
    profile = stack.enter_context(reader(local_file(request['installed'])))
    cfg = checked_json(profile.read(65537), request['config_sha256'], api)
    if (cfg.get('model_name') != MODEL or cfg.get('backend') != 'hip'
            or cfg.get('arch') != 'qwen4exp_q4_lite' or cfg.get('exe') != 'component:strata-q4-lite'
            or cfg.get('qwen4_loop') or cfg.get('qwen4_mtp_mode') != 'auto'
            or cfg.get('before_load') or cfg.get('mcp_servers')):
        raise ValueError('Select the Strata Qwen4 Compact HIP profile with automatic MTP and Loop off')
    control = root(cfg['cwd'])
    if not os.path.samefile(sys.executable, under(control, 'python/python.exe')):
        raise ValueError('Strata Control interpreter changed')
    vision = cfg['vision']
    engine = local_file(vision['exe']).parent
    manifest = stack.enter_context(reader(under(engine, 'engine-component.json')))
    inventory = checked_json(manifest.read(1024**2), MANIFEST, api)['files']
    api.check_inventory(engine, {entry['path']: entry for entry in inventory})
    for entry in inventory:
        api.hold(stack, engine, entry['path'], entry['bytes'], entry['sha256'])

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
    def plain(path):
        return str(path).removeprefix('\\\\?\\')

    args = ['--pack', plain(base / 'pack'), '--native', plain(native),
            '--native-dense-gguf', plain(native), '--ple-gguf', plain(ple),
            '--expert-profile', plain(placement), '--ple-io', 'direct', '--expert-cache', 'auto',
            '--kv-grow', '--prefill', '4096', '--kv', 'int8']
    result = dict(exe=plain(engine / 'strata.exe'), cwd=plain(control), arch=cfg['arch'],
                  backend='hip', model_name=MODEL, tokenizer=plain(base / 'pack/tokenizer'),
                  drafting='auto', qwen4_mtp=plain(base / 'mtp/rt'), qwen4_mtp_mode='auto',
                  qwen4_mtp_sidecar=plain(mtp), qwen4_mtp_spec=2, effort='xhigh', thinking='on',
                  env={'STRATA_PREFILL_CPU_SHARE': 'auto'}, lib_dirs=[], open_browser=False)
    if images:
        api.hold(stack, base, *PROJECTOR)
        args.append('--vision')
        result['vision'] = dict(exe=plain(engine / 'strata-vision.exe'),
                                mmproj=plain(base / PROJECTOR[0]), model=plain(native),
                                gpu=False, max_tokens=api.MAX_IMAGE_TOKENS)
    result['args'] = args + ['--spec', '2', '--max-context', str(api.CONTEXT),
                             '--vram-reserve-mib', str(request['reserve_mib'])]
    return result


def check_listener(owner, port):
    if not owner.is_running() or not any(
            row.status == 'LISTEN' and row.laddr == (LOOPBACK, port)
            for row in owner.net_connections('tcp')):
        raise ValueError('The private Strata listener changed owner')


def post(api, owner, port, key, route, payload):
    """Use a fresh direct connection. Confirm the accepted socket before sending any data."""
    check_listener(owner, port)
    client = http.client.HTTPConnection(LOOPBACK, port, timeout=300)
    try:
        client.connect()
        peer = client.sock.getsockname()
        if not owner.is_running() or not any(
                row.status == 'ESTABLISHED' and row.laddr == (LOOPBACK, port) and row.raddr == peer
                for row in owner.net_connections('tcp')):
            raise ValueError('The private Strata connection changed owner')
        client.request('POST', route, body=json.dumps(payload, allow_nan=False).encode(),
                       headers={'Authorization': 'Bearer ' + key, 'Content-Type': 'application/json'})
        response = client.getresponse()
        if response.status != 200:
            raise ValueError(f'Strata rejected {route} (HTTP {response.status})')
        raw = response.read(2**20 + 1)
        if len(raw) > 2**20:
            raise ValueError('Strata response exceeded the local frame budget')
        check_listener(owner, port)
        try:
            return json.loads(raw, object_pairs_hook=api.unique)
        except ValueError:
            raise ValueError('Malformed Strata response') from None
    finally:
        client.close()


def prompt_evidence(api, result, image):
    """Verify the actual rendered context and one ordered image expansion."""
    ids = result['tokens']
    if (result.get('max_model_len') != api.CONTEXT or not isinstance(ids, list)
            or not ids or result.get('count') != len(ids)
            or any(type(i) is not int or not 0 <= i < 248320 for i in ids)):
        raise ValueError('Strata did not confirm the rendered context')
    count = ids.count(248056)
    if (not int(image) <= count <= (api.MAX_IMAGE_TOKENS if image else 0)
            or ids.count(248053) != int(image) or ids.count(248054) != int(image)):
        raise ValueError('Unexpected Strata image expansion')
    if image:
        start = ids.index(248053)
        if ids[start+1:start+2+count] != [248056] * count + [248054]:
            raise ValueError('The image tokens are out of sequence')
    digest = hashlib.sha256(json.dumps(ids, separators=(',', ':')).encode()).hexdigest()
    return len(ids), count, digest


def answer(body, size, pixels, limit):
    """Require one natural stop, nonempty reasoning and matching native token counters."""
    if body.get('model') != MODEL or len(body.get('choices', [])) != 1:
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
    if usage['prompt_tokens'] != size:
        raise ValueError('Strata prompt count differs from the native tokenizer')
    if usage['total_tokens'] != size + n or detail['predicted_n'] != n:
        raise ValueError('Strata decoded token counts disagree')
    if any(type(t) not in (int, float) or not math.isfinite(t) or t < 0
           for t in (detail['predicted_ms'], detail['prompt_ms'])) or not detail['predicted_ms']:
        raise ValueError('Invalid native prefill or decode duration')
    timing = dict(tokens=n, reasoning_tokens=reasoning, elapsed_ms=detail['predicted_ms'],
                  prefill_ms=detail['prompt_ms'])
    if pixels:
        timing['image_tokens'] = pixels
    return message['content'], timing


def turn(api, task, directory, send, prompt, name, marker):
    if marker:
        raise ValueError('First-token tests require a streaming observer')
    if not prompt.strip() or '<|' in prompt or '|>' in prompt:
        raise ValueError('Unsupported token delimiter in the model input')
    parts = []
    if name:
        image = base64.b64encode((directory / name).read_bytes()).decode('ascii')
        parts.append({'type': 'image_url', 'image_url': {'url': 'data:image/png;base64,' + image}})
    parts.append({'type': 'text', 'text': prompt})
    payload = dict(model=MODEL, messages=[dict(role='user', content=parts)], stream=False,
                   reasoning_effort='xhigh', temperature=0, response_format={'type': 'json_object'})
    size, pixels, digest = prompt_evidence(api, send('/tokenize', payload), bool(name))
    limit = api.generation_budget(size - pixels + int(bool(name)), bool(name))
    payload['max_tokens'] = limit
    content, timing = answer(send('/v1/chat/completions', payload), size, pixels, limit)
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
            or record.get('model_id') != MODEL or record.get('bound_host') != LOOPBACK
            or record.get('model_state') != 'ready' or record.get('api_state') != 'ready'):
        raise ValueError('Unexpected Strata readiness record')
    check_listener(owner, port)
    engines = [p for p in owner.children(recursive=True) if p.name().lower() == 'strata.exe']
    if len(engines) != 1 or not os.path.samefile(engines[0].exe(), profile['exe']):
        raise ValueError('Expected exactly one installed HIP engine')
    args = engines[0].cmdline()
    if '--serve' not in args or '--mtp' not in args or '--loop-adapter' in args:
        raise ValueError('The installed engine did not enable MTP')
    return port


def run(api, request, first):
    """Use the installed controller, never attach to another user's server or load alongside it."""
    import psutil
    task, budget = request['task'], request['ram_budget_gib']
    if task not in (*api.OBJECT_TASKS, 'search') or request.get('vision_seed') is not None:
        raise ValueError('This installed profile requires greedy workspace inference')
    images = task in api.IMAGE_TASKS
    directory = Path(__file__).resolve().parent
    with contextlib.ExitStack() as stack:
        api.check_headroom(api.available(), budget)
        profile = prepare(api, request, stack, images)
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
                '--no-fit-max-tokens', '--shutdown-timeout', '8']
        if any((p.info['name'] or '').lower() in ('strata.exe', 'strata-glimmer.exe', 'strata-q4-lite.exe')
               for p in psutil.process_iter(['name'])):
            raise ValueError('A Strata engine is already running. Unload the active model before checking.')
        before = api.available()
        api.check_headroom(before, budget)
        with subprocess.Popen(args, cwd=directory, env=env, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW) as child:
            with api.supervise(child, before, budget) as minima:
                owner = psutil.Process(child.pid)
                try:
                    port = wait_ready(child, owner, ready, profile)

                    def send(route, data):
                        return post(api, owner, port, key, route, data)

                    def infer(prompt, name, marker):
                        return turn(api, task, directory, send, prompt, name, marker)

                    stats = api.serve_workflow(task, first, directory, infer)
                finally:
                    child.stdin.close()
                    child.wait(timeout=45)
                if child.returncode != 0 or ready.exists() or owner.is_running():
                    raise ValueError('Strata shutdown was not confirmed')
    return {'inference': {
        'engine': 'Strata', 'version': '0.1.94', 'control_version': '0.1.96', 'engine_sha256': ENGINE,
        'model': 'Qwen4-35B-A3B-Unbound-Compact', 'backend': 'HIP', 'context_tokens': api.CONTEXT,
        'reasoning_effort': 'xhigh', 'reasoning_present': True, 'kv': 'int8', 'ple_io': 'direct',
        'weights_sha256': api.ARTIFACTS[0][2], 'ple_sha256': api.ARTIFACTS[1][2], 'mtp_sha256': MTP[2],
        'template_sha256': TEMPLATE[2], 'tokenizer_sha256': PACK[1][2], 'sampling': {'temperature': 0},
        **({'vision_sha256': PROJECTOR[2], 'vision_device': 'cpu'} if images else {}), **stats,
        'ram_budget_gib': budget, 'ram_reserve_gib': 8, 'vram_reserve_mib': request['reserve_mib'],
        'initial_free_ram': before[0], 'initial_free_commit': before[1],
        'minimum_free_ram': minima[0], 'minimum_free_commit': minima[1],
        'listener_closed': True, 'stopped': True}}
