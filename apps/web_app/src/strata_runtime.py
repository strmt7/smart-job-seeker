"""Read-only local inference over private Strata child pipes."""
import contextlib
import ctypes
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import threading

CONTEXT = 65536
OUTPUT = 4096
VISION_OUTPUT = 8192
MAX_IMAGE_TOKENS = 1024
CONTROL_FRAME_BYTES = 256 * 1024
# Mirror the Rust turn envelope, including its terminating newline. This is
# a transport ceiling, never an estimate of how many tokens a prompt uses.
TURN_FRAME_BYTES = 524288 * 8
OBJECT_TASKS = ('fit', 'vision', 'mapping', 'history', 'rehearsal', 'workspace', 'workspace_text')
IMAGE_TASKS = ('vision', 'rehearsal', 'workspace')
GIB = 1024**3
MANIFEST = '12f3aa36131ee6397a84ecdf6d004a83d3fa28cb8f6b38b165f49512b53067ad'
ENGINE = '4a63b26929ccc57ca4b42111050ae387de784a7e14020a37ce5cb51b928d3fd2'
ENGINES = {
    MANIFEST: ('0.1.83', ENGINE),
    '3e67c147e916eb9732ae23bf98d031974ac00643f88a9f713693ccdfbbf6e1a0': (
        '0.1.79', '40dcc4d0a42f0a35575d5fc24e09d5006a569bb0401567fbb902e8546decd270'),
}
VISION = ('Qwen4-35B-A3B-Vision.strata', 893190144,
          '950cf1924f70cc7022d77a8608e2530441c877c4668095571392ded39f2005b0')
ARTIFACTS = (
    ('Qwen4-35B-A3B-Unbound-Compact.strata', 11489329152, 'fc4e14c2f7c2fae269152f50611104eb1759eac58b8af8b63a221b715cab6f36'),
    ('Qwen4-35B-A3B-PLE-Q4.gguf', 11520226288, '2d98fe1c307fa80497dfc5e10ac47afddee0154a210f420431fe51831cda2c60'),
    ('tokenizer/tokenizer.json', 13305274, 'acfb8b5f1aefe5b6705cb33f4bd82e0525efcd6c26658f26a15397696983262e'),
)


def render(prompt, image=False):
    """Render one turn with an optional image placeholder owned by the adapter."""
    if not isinstance(prompt, str) or not prompt.strip() or '<|' in prompt or '|>' in prompt:
        raise ValueError('Unsupported token delimiter in the model input')
    if image:
        prompt = '<|vision_start|><|image_pad|><|vision_end|>' + prompt
    return ('<|im_start|>system\nReasoning effort is set to xhigh.<|im_end|>\n'
            f'<|im_start|>user\n{prompt}<|im_end|>\n<|im_start|>assistant\n<think>')


def unique(items):
    """Refuse ambiguous duplicate fields in a structured completion."""
    result = dict(items)
    if len(result) != len(items):
        raise ValueError('Duplicate local model field')
    return result


class InvalidAnswer(ValueError):
    """A naturally stopped generation with a malformed final answer."""


def parse_completion(text, task="search"):
    """Require separate nonempty reasoning and one complete JSON object."""
    reasoning, boundary, final = text.partition('</think>')
    if not boundary or not reasoning.strip() or '<think>' in text or '<|' in final:
        raise ValueError('Missing Qwen4 reasoning or final-answer boundary')
    return parse_final(final, task)


def parse_final(final, task):
    """Check the final channel independently from the backend's reasoning format."""
    final = final.strip()
    if task in OBJECT_TASKS and final.startswith('```json\n') and final.endswith('\n```'):
        final = final[8:-4]
    try:
        result = json.loads(final, object_pairs_hook=unique)
    except ValueError:
        raise InvalidAnswer('Qwen4 did not return a complete JSON object') from None
    if task in OBJECT_TASKS:
        if not isinstance(result, dict):
            raise InvalidAnswer('Expected one result object')
        return result
    if (task != 'search' or not isinstance(result, dict) or set(result) != {'queries'}
            or not isinstance(result['queries'], list) or not 1 <= len(result['queries']) <= 10
            or not all(isinstance(item, str) for item in result['queries'])):
        raise ValueError('Unexpected Qwen4 search response')
    return result


def reasoning_tokens(tokens):
    """Count generated IDs before the pinned tokenizer's closing think token.

    read_reply already excluded the terminal ID. Keep neither generated text
    nor token IDs in receipts. Each valid completion requires one final part.
    """
    if tokens.count(248069) != 1 or tokens[0] == 248069 or tokens[-1] == 248069:
        raise ValueError('Incomplete or ambiguous reasoning boundary')
    return tokens.index(248069)


def generation_budget(prompt_size, image, context=CONTEXT):
    """Reserve the largest possible image expansion before issuing GEN."""
    room = context - prompt_size - (MAX_IMAGE_TOKENS - 1 if image else 0)
    if prompt_size < 1 or room < OUTPUT:
        raise ValueError('The complete prompt exceeds the Strata context')
    return min(room, VISION_OUTPUT if image else OUTPUT)


def repeated_tail(tokens):
    """Measure the longest exactly periodic suffix in linear time, only on failure."""
    # Prefix function over reversed IDs. Two matching fragments alone do
    # not count unless at least two entire periods fit.
    prefix = [0] * len(tokens)
    span = period = 0
    for i in range(1, len(tokens)):
        matched = prefix[i - 1]
        while matched and tokens[-1 - i] != tokens[-1 - matched]:
            matched = prefix[matched - 1]
        if tokens[-1 - i] == tokens[-1 - matched]:
            matched += 1
        prefix[i] = matched
        width = i + 1 - matched
        if i + 1 >= 2 * width:
            span, period = i + 1, width
    return span, period


def stopped_generation(reason, tokens, limit, prompt_size, image_tokens, span, period):
    """Describe an incomplete turn without retaining any generated text or IDs."""
    boundaries = tokens.count(248069)
    if not boundaries:
        phase = 'no_closing_think'
    elif boundaries == 1 and tokens[0] != 248069:
        phase = f'after_closing_think={len(tokens) - tokens.index(248069) - 1}'
    else:
        phase = 'invalid_think_boundary'
    return (f'Strata generation stopped without a final answer ({reason}, {len(tokens)}/{limit} tokens, '
            f'prompt={prompt_size}, image={image_tokens}, context={CONTEXT}, {phase}, '
            f'repeated_tail={span}, period={period})')


class RepeatedReasoning(ValueError):
    """A fully accounted length stop, never a partial answer."""

    def __init__(self, message, evidence):
        super().__init__(message)
        self.evidence = evidence


def read_reply(stream, prompt_size, *, image=False, on_first_token=None):
    """Collect ordered generated tokens through a stop, rejecting truncated outputs."""
    tokens = []
    image_tokens = 0
    limit = generation_budget(prompt_size, image)
    for _ in range(limit + CONTEXT + 8):
        line = stream.readline(4097)
        if not line.endswith(b'\n') or len(line) > 4096:
            raise ValueError('Strata ended without a complete response')
        row = line.split()
        if row[:1] == [b'IMG']:
            if (not image or image_tokens or tokens or len(row) != 3 or row[1] != b'1'
                    or not row[2].isdigit() or not 1 <= int(row[2]) <= MAX_IMAGE_TOKENS):
                raise ValueError('Invalid native image acknowledgment')
            image_tokens = int(row[2])
            prompt_size += image_tokens - 1
        elif row[:1] == [b'T'] and len(row) == 2 and row[1].isdigit():
            if image and not image_tokens:
                raise ValueError('Strata did not confirm the image before generation')
            if len(tokens) >= limit or int(row[1]) >= 248320:
                raise ValueError('Invalid generated token')
            tokens.append(int(row[1]))
            if len(tokens) == 1 and on_first_token is not None:
                on_first_token()
        elif row[:1] == [b'DONE']:
            if len(row) != 11 or not tokens:
                raise ValueError('Incomplete Strata generation receipt')
            if row[1] != str(len(tokens)).encode() or row[2] != str(prompt_size).encode():
                raise ValueError('Strata token accounting did not match the observed stream')
            try:
                prefill, decode = map(float, row[3:5])
            except ValueError:
                raise ValueError('Invalid Strata timing') from None
            if not all(math.isfinite(x) and x > 0 for x in (prefill, decode)):
                raise ValueError('Missing native timings')
            if row[5] != b'stop':
                reason = row[5].decode() if row[5] in (b'length', b'cancel', b'nonfinite') else 'unknown'
                span, period = repeated_tail(tokens)
                message = stopped_generation(reason, tokens, limit, prompt_size, image_tokens, span, period)
                if (reason == 'length' and image and len(tokens) == limit
                        and not any(t in (248069, 248046, 248044) for t in tokens)):
                    # Most of the budget and at least three complete identical cycles.
                    if span * 2 > limit and span >= 3 * period:
                        raise RepeatedReasoning(message, dict(tokens=limit, prompt_tokens=prompt_size,
                            image_tokens=image_tokens, repeated_tail=span, period=period,
                            prefill_ms=prefill, elapsed_ms=decode))
                raise ValueError(message)
            if tokens[-1] not in (248046, 248044) or any(t in (248046, 248044) for t in tokens[:-1]):
                raise ValueError('Missing or misplaced Qwen4 end token')
            timing = {'tokens': len(tokens), 'elapsed_ms': decode, 'prefill_ms': prefill}
            if image:
                timing['image_tokens'] = image_tokens
            return tokens[:-1], timing
        elif row[:1] not in ([b'PP'], [b'STAT']):
            raise ValueError('Unexpected Strata generation status')
    raise ValueError('Excessive Strata response')


def hold(stack, base, rel, size, expected):
    """Hold verified plain files read-only until native exit."""
    from local_model_worker import reader, under
    path = under(base, rel)
    handle = stack.enter_context(reader(path))
    if os.fstat(handle.fileno()).st_size != size or hashlib.file_digest(handle, 'sha256').hexdigest() != expected:
        raise ValueError('Strata artifact differs from its pinned revision')
    return path


def check_inventory(engine, expected):
    """Visit only directories named by the manifest, without following links."""
    from local_model_worker import plain
    names = set(expected) | {'engine-component.json'}
    folders = {parent for name in names for parent in Path(name).parents}
    for folder in sorted(folders, key=lambda p: len(p.parts)):
        base = engine / folder
        plain(base, True)
        for path in base.iterdir():
            relative = path.relative_to(engine)
            if relative not in folders and relative.as_posix() not in names:
                raise ValueError('Strata runtime inventory changed')
            plain(path, relative in folders)
    # Missing entries fail when opened and held for hashing below.


def verify(stack, engine, pack):
    """Check the complete Windows HIP inventory and the matching Qwen4 pack."""
    from local_model_worker import under, reader
    manifest = stack.enter_context(reader(under(engine, 'engine-component.json')))
    raw = manifest.read(1024**2)
    identity = ENGINES.get(hashlib.sha256(raw).hexdigest())
    if not identity:
        raise ValueError('Select a verified Strata 0.1.83 or 0.1.79 Windows HIP engine directory')
    files = json.loads(raw)['files']
    expected = {entry['path']: entry for entry in files}
    check_inventory(engine, expected)
    if expected['strata-q4-lite.exe']['sha256'] != identity[1]:
        raise ValueError('Strata runtime inventory changed')
    for item in files:
        hold(stack, engine, item['path'], item['bytes'], item['sha256'])
    return [hold(stack, pack, *item) for item in ARTIFACTS], identity


class PerformanceInfo(ctypes.Structure):
    """Windows PERFORMANCE_INFORMATION with native page-count widths."""
    _fields_ = [('size', ctypes.c_uint32)] + [
        (name, ctypes.c_size_t) for name in (
            'commit_total', 'commit_limit', 'commit_peak', 'physical_total',
            'physical_available', 'system_cache', 'kernel_total', 'kernel_paged',
            'kernel_nonpaged', 'page_size')
    ] + [(name, ctypes.c_uint32) for name in ('handles', 'processes', 'threads')]


def available():
    """Return free physical RAM and free system commit bytes from Windows."""
    perf = PerformanceInfo()
    if not ctypes.WinDLL('psapi').GetPerformanceInfo(ctypes.byref(perf), ctypes.sizeof(perf)):
        raise ValueError('Could not measure Windows memory')
    if not perf.page_size or not 0 < perf.physical_total or perf.physical_available > perf.physical_total:
        raise ValueError('Invalid physical RAM measurement')
    return (perf.physical_available * perf.page_size,
            (perf.commit_limit - perf.commit_total) * perf.page_size,
            perf.physical_total * perf.page_size)


def ram_reserve(total):
    """Minimum free bytes for a whole-host physical RAM ceiling of 90%."""
    if type(total) is not int or total <= 0:
        raise ValueError('Invalid total physical memory')
    return (total + 9) // 10


def memory_receipt(sample):
    return dict(total_physical_bytes=sample[2], ram_reserve_bytes=ram_reserve(sample[2]))


def check_headroom(sample, ram_gib):
    """Reserve physical headroom and the original system commit allowance independently."""
    if type(ram_gib) is not int or ram_gib not in (10, 12, 16, 22):
        raise ValueError('Invalid Strata memory budget')
    ram, commit, total = sample
    if ram < ram_gib * GIB + ram_reserve(total):
        raise ValueError('Insufficient physical RAM for this worker while keeping 10% available')
    if commit < max(24, ram_gib + 8) * GIB:
        raise ValueError(f'Strata needs {max(24, ram_gib + 8)} GiB free system commit capacity to start')


def memory_stop(before, current, ram_gib):
    """Identify a breached host limit without attributing global totals to one process."""
    if before[2] != current[2] or current[0] < ram_reserve(current[2]):
        return 'Strata stopped at the 90% physical RAM ceiling or a change in total RAM'
    for label, start, free, ceiling in zip(('physical RAM', 'system commit'),
                                           before[:2], current[:2], (ram_gib, 16), strict=True):
        if label == 'system commit' and free < 8 * GIB:
            return f'Strata stopped with under 8 GiB available {label}'
        # Windows commit includes GPU reservations and other processes. If
        # enough remains to admit another full worker, the global delta alone
        # is not pressure. The Job cap and physical checks remain independent.
        if label == 'system commit' and free >= 24 * GIB:
            continue
        if start - free > ceiling * GIB:
            return f'Strata stopped after available {label} fell by more than {ceiling} GiB'
    return None


def sampling_profile(task, seed):
    """Use greedy decoding by default and allow reproducible Qwen vision trials."""
    if seed is None:
        return {'temperature': 0}
    if task not in ('vision', 'rehearsal') or type(seed) is not int or not 1 <= seed <= 2**32 - 1:
        raise ValueError('Expected a positive 32-bit vision sampling seed')
    return {'temperature': 1, 'top_k': 20, 'top_p': 0.95, 'min_p': 0,
            'penalty_repeat': 1, 'penalty_present': 0, 'seed': seed}


def image_request(task, request, sequence):
    """Require the exact frame shape for this task, even with a resident projector."""
    plain = {'prompt', 'sequence'}
    picture = plain | {'png_sha256', 'png_bytes'}
    if (not isinstance(request, dict) or type(request.get('sequence')) is not int
            or request['sequence'] != sequence or not isinstance(request.get('prompt'), str)):
        raise ValueError('Invalid Strata request sequence')
    if task in IMAGE_TASKS and set(request) == picture:
        return True
    if task != 'vision' and set(request) == plain:
        return False
    raise ValueError('Invalid Strata request fields')


def generate_turn(child, ids, attachment, sampling, marker, recover):
    """Re-read the held image once after a greedy reasoning loop. Never replay a browser action."""
    image = bool(attachment)
    limit = generation_budget(len(ids), image)
    encoded = ','.join(map(str, ids)).encode() + b'\n'

    def request(profile):
        decoding = ' '.join(f'{key}={value}' for key, value in profile.items())
        child.stdin.write(f'GEN {limit} {decoding} {attachment}'.encode() + encoded)
        child.stdin.flush()
        return read_reply(child.stdout, len(ids), image=image, on_first_token=marker)

    try:
        tokens, timing = request(sampling)
        return tokens, timing, None
    except RepeatedReasoning as stopped:
        if not recover or sampling != {'temperature': 0}:
            raise
        evidence = stopped.evidence
    # Leave the exception scope so the previous token buffers are released.
    evidence['retry_sampling'] = sampling_profile('rehearsal', 137)
    tokens, timing = request(evidence['retry_sampling'])
    if timing['image_tokens'] != evidence['image_tokens']:
        raise ValueError('Image expansion changed during reasoning recovery')
    return tokens, timing, evidence


@contextlib.contextmanager
def supervise(child, before, ram_gib, *, on_pressure=None):
    """Sample host capacity while the outer Job bounds the whole process tree."""
    finished = threading.Event()
    stop_reason = None
    minima = list(before)
    initial = memory_stop(before, before, ram_gib)
    if initial:
        raise ValueError(initial)

    def watch():
        nonlocal stop_reason
        try:
            while not finished.wait(.5):
                current = available()
                for i, value in enumerate(current):
                    minima[i] = min(minima[i], value)
                stop_reason = memory_stop(before, current, ram_gib)
                if stop_reason:
                    break
        except Exception:
            stop_reason = 'Strata stopped because host memory could not be measured'
        if stop_reason:
            if child is not None:
                child.kill()
            elif on_pressure is not None:
                on_pressure(stop_reason)

    monitor = threading.Thread(target=watch)
    monitor.start()
    try:
        yield minima
    finally:
        finished.set()
        monitor.join()
        if child is not None and child.poll() is None:
            child.kill()
            child.wait(timeout=5)
        if stop_reason:
            raise ValueError(stop_reason)


def serve_workflow(task, first, directory, infer):
    """Bind each turn to its frame and aggregate only verified responses."""
    count = invalid = 0
    totals = {'tokens': 0, 'reasoning_tokens': 0, 'elapsed_ms': 0., 'prefill_ms': 0.}
    prompts = 0
    image_total = 0
    recoveries = []
    while True:
        request = first if first is not None else receive(turn=True)
        first = None
        if set(request) == {'finish'} and request['finish'] is True:
            break
        if task == 'search' and count:
            raise ValueError('Search accepts one generation only')
        image = image_request(task, request, count + 1)
        prompt = request['prompt']
        if task in OBJECT_TASKS:
            prompt += ('\nAfter reasoning, return one valid JSON object in the requested shape. '
                       'Use double quotes, no comments, no Markdown and no surrounding prose.')
        with contextlib.ExitStack() as frame:
            name = None
            if image:
                name = f'frame-{count + 1}.png'
                hold(frame, directory, name, request['png_bytes'], request['png_sha256'])
            marker = None
            if task in ('mapping', 'history') and not count and sys.argv[1:] == ['--observe-first-token']:
                marker = (directory / 'generation.started').touch
            try:
                decode, timing, recovery, prompt_size, rendered_hash = infer(prompt, name, marker)
            except ValueError as error:
                raise ValueError(f'Generation {count + 1}: {error}') from None
            if marker and task == 'history':
                (directory / 'generation.finished').touch()
        image_total += timing.get('image_tokens', 0)
        count += 1
        if recovery:
            recovery.update(sequence=count, png_sha256=request['png_sha256'],
                            rendered_sha256=rendered_hash)
            recoveries.append(recovery)
        prompts += prompt_size
        for key in totals:
            totals[key] += timing[key]
        try:
            parsed = decode()
        except InvalidAnswer:
            if task != 'fit':
                raise
            # Only the existing application validator can decide to repair.
            invalid += 1
            parsed = None
        send({'sequence': count, 'response': parsed, 'prompt_tokens': prompt_size,
              **({'recovery': recovery} if recovery else {}),
              **({'png_sha256': request['png_sha256'],
                  'rendered_sha256': rendered_hash} if image else {}),
              'invalid_answer': parsed is None, 'timing': timing, 'reasoning_present': True})
    if not count:
        raise ValueError('Strata finished without a generation')
    return dict(prompt_tokens=prompts, verified_completions=count - invalid,
                invalid_completions=invalid, decode_timing=totals,
                **({'image_tokens': image_total} if task in IMAGE_TASKS else {}),
                **({'recoveries': recoveries} if recoveries else {}))


def generate(engine, paths, identity, task, reserve, ram_gib, vision=None, seed=None, first=None):
    """Run one private HIP child inside the application-owned Windows Job."""
    from tokenizers import Tokenizer
    sampling = sampling_profile(task, seed)
    weights, ple, vocab = paths
    tokenizer = Tokenizer.from_file(str(vocab))
    directory = Path(__file__).resolve().parent
    win = Path(os.environ['SystemRoot'])
    env = dict(SystemRoot=str(win), WINDIR=str(win), TEMP=str(directory), TMP=str(directory),
               HIP_VISIBLE_DEVICES='0', STRATA_HOME=str(directory),
               PATH=os.pathsep.join(map(str, (engine, engine / 'rocm/bin', win / 'System32', win))))
    args = [str(engine / 'strata-q4-lite.exe'), '--serve', '--model', str(weights),
            '--ple-gguf', str(ple), '--max-ctx', str(CONTEXT), '--device', '0',
            '--kv', 'int8', '--ram-budget-mib', str(ram_gib * 1024), '--ram-reserve-mib', '8192',
            '--usage-profile', 'off', '--vram-reserve', str(reserve), '--ple-io', 'mmap']
    if vision:
        args.extend(['--vision', str(vision), '--vision-device', 'cpu'])
    before = available()
    check_headroom(before, ram_gib)
    with subprocess.Popen(args, cwd=directory, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW) as child:
        with supervise(child, before, ram_gib) as minima:
            info = child.stdout.readline(4097)
            if (not info.startswith(b'INFO engine=strata-q4-lite-serve-0 ')
                    or b'arch=qwen4exp_q4_lite' not in info
                    or (vision and b'images=1' not in info.split())
                    or child.stdout.readline(256).split() != [b'READY', str(CONTEXT).encode(), b'stop']):
                raise ValueError('Strata did not confirm its Qwen4 context')

            def infer(prompt, name, marker):
                image = name is not None
                rendered = render(prompt, image)
                ids = tokenizer.encode(rendered, add_special_tokens=False).ids
                tokens, timing, recovery = generate_turn(
                    child, ids, f'image={name} ' if image else '', sampling, marker, task == 'rehearsal')
                timing['reasoning_tokens'] = reasoning_tokens(tokens)
                size = len(ids) + (timing['image_tokens'] - 1 if image else 0)

                def decode():
                    return parse_completion(tokenizer.decode(tokens, skip_special_tokens=False), task)

                return decode, timing, recovery, size, hashlib.sha256(rendered.encode()).hexdigest()

            stats = serve_workflow(task, first, directory, infer)
            child.stdin.write(b'QUIT\n')
            child.stdin.flush()
            try:
                status = child.wait(timeout=15)
            except subprocess.TimeoutExpired:
                raise ValueError('Strata shutdown timed out') from None
            if status != 0:
                raise ValueError('Strata did not exit normally')
    return {'inference': {
        'engine': 'Strata', 'version': identity[0], 'engine_sha256': identity[1], 'backend': 'HIP',
        **({'vision_sha256': VISION[2], 'vision_device': 'cpu'} if vision else {}),
        'weights_sha256': ARTIFACTS[0][2], 'ple_sha256': ARTIFACTS[1][2], 'tokenizer_sha256': ARTIFACTS[2][2],
        'model': 'Qwen4-35B-A3B-Unbound-Compact', 'context_tokens': CONTEXT,
        'sampling': sampling,
        **stats,
        'reasoning_effort': 'xhigh', 'reasoning_present': True, 'kv': 'int8', 'ple_io': 'mmap',
        'ram_budget_gib': ram_gib, **memory_receipt(before),
        'initial_free_ram': before[0], 'initial_free_commit': before[1],
        'vram_reserve_mib': reserve, 'minimum_free_ram': minima[0], 'minimum_free_commit': minima[1],
        'stopped': True}}


def execute(request):
    """Admit one local workflow from the Rust owner, using one supervised engine."""
    first = None
    if request.get('task') in ('rehearsal', 'workspace', 'workspace_text'):
        # Input validation and manual walls may need no generation.
        # Wait for the first real request before hashing weights or loading HIP.
        first = receive(turn=True)
        if set(first) == {'finish'} and first['finish'] is True:
            return {'unused': True}
        image_request(request['task'], first, 1)
    if 'installed' in request:
        import installed_strata
        return installed_strata.run(sys.modules[__name__], request, first)
    from local_model_worker import root
    try:
        import tokenizers
    except ImportError:
        raise ValueError('Select a local Python with tokenizers 0.23.3 installed') from None
    if tokenizers.__version__ != '0.23.3':
        raise ValueError('This Strata profile requires tokenizers 0.23.3')
    ram_gib = request['ram_budget_gib']
    check_headroom(available(), ram_gib)
    if request.get('task') not in (*OBJECT_TASKS, 'search'):
        raise ValueError('Unsupported local model task')
    with contextlib.ExitStack() as stack:
        engine = root(request['engine'])
        paths, identity = verify(stack, engine, root(request['pack']))
        vision = hold(stack, root(request['vision_dir']), *VISION) if request['task'] in IMAGE_TASKS else None
        return generate(engine, paths, identity, request['task'], request['reserve_mib'], ram_gib, vision,
                        request.get('vision_seed'), first)


def receive(*, turn=False):
    """Read one bounded UTF-8 frame from the owning process."""
    limit = TURN_FRAME_BYTES if turn else CONTROL_FRAME_BYTES
    raw = sys.stdin.buffer.readline(limit + 1)
    if not raw.endswith(b'\n') or len(raw) > limit:
        raise ValueError('Invalid or incomplete Strata request')
    request = json.loads(raw, object_pairs_hook=unique)
    if not isinstance(request, dict):
        raise ValueError('Invalid Strata request')
    return request


def failure_summary(error):
    """Report only worker-owned call sites and numeric OS errors, never payloads."""
    trace = error.__traceback__
    sites = []
    while trace is not None:
        code = trace.tb_frame.f_code
        if Path(code.co_filename).name in ('strata_runtime.py', 'installed_strata.py') and code.co_name != '<module>':
            sites.append(f'{code.co_name}:{trace.tb_lineno}')
        trace = trace.tb_next
    location = ' / '.join(sites[-3:]) or 'startup'
    kind = type(error).__name__ if type(error).__module__ == 'builtins' else 'RuntimeError'
    number = getattr(error, 'winerror', None) or getattr(error, 'errno', None)
    suffix = f' OS {number}' if type(number) is int else ''
    return f'Local Strata execution failed at {location} ({kind}{suffix})'


def send(result):
    """Emit only complete structured results and numeric generation evidence."""
    print(json.dumps(result, allow_nan=False, separators=(',', ':')), flush=True)


if __name__ == '__main__':
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    try:
        send(execute(receive()))
    except ValueError as error:
        send({'error': str(error)[:300]})
        sys.exit(1)
    except Exception as error:
        send({'error': failure_summary(error)})
        sys.exit(1)
