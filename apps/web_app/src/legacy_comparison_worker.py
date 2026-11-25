"""Historical comparison cache and listener fixtures used only by tests."""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import socket
import struct
import tempfile
import time
import uuid


CORE = runpy.run_path(str(Path(__file__).with_name('local_model_worker.py')))
GIB = CORE['GIB']
plain = CORE['plain']
root = CORE['root']
under = CORE['under']
bounded = CORE['bounded']
transfer = CORE['transfer']
cache_lock = CORE['cache_lock']


def manifest_paths(name):
    if not isinstance(name, str) or len(name) > 256 or not re.fullmatch(r'[A-Za-z0-9_.\-/]+:[A-Za-z0-9_.-]+', name):
        raise ValueError('Use an explicit installed local model and tag')
    name, tag = name.rsplit(':', 1)
    parts = name.split('/')
    if any(not p or p in ('.', '..') for p in [*parts, tag]):
        raise ValueError('Invalid model identity')
    hosts = ['ollama.com', 'registry.ollama.ai']
    if len(parts) > 1 and ('.' in parts[0] or parts[0] == 'localhost'):
        hosts = [parts.pop(0)]
    if len(parts) == 1:
        parts.insert(0, 'library')
    return [str(Path(kind, host, *parts, tag).as_posix())
            for kind in ['manifests-v2', 'manifests'] for host in hosts]


def inventory(store, choice):
    expected = choice.get('digest', '')
    if not re.fullmatch('[a-f0-9]{64}', expected):
        raise ValueError('Invalid selected-model digest')
    for relative in manifest_paths(choice['name']):
        candidate = store / relative
        if candidate.exists():
            raw = bounded(under(store, relative), 1024**2)
            if hashlib.sha256(raw).hexdigest() != expected:
                raise ValueError('The installed model changed after selection')
            break
    else:
        raise ValueError('Selected manifest was not found; check the model storage folder')
    value = json.loads(raw)
    if not isinstance(value, dict) or not isinstance(value.get('layers'), list) or len(value['layers']) > 63:
        raise ValueError('Invalid selected-model manifest')
    files = {relative: {'sha256': expected, 'size': len(raw)}}
    for item in [value.get('config'), *value['layers']]:
        if not isinstance(item, dict) or not re.fullmatch(r'sha256:[a-f0-9]{64}', item.get('digest', '')):
            raise ValueError('Invalid model blob descriptor')
        size = item.get('size')
        if type(size) is not int or not 0 < size <= 20 * GIB:
            raise ValueError('Invalid model blob size')
        path = 'blobs/' + item['digest'].replace(':', '-')
        if plain(under(store, path)).st_size != size:
            raise ValueError('Model blob size differs from its manifest')
        descriptor = {'sha256': item['digest'].split(':')[1], 'size': size}
        if path in files and files[path] != descriptor:
            raise ValueError('Conflicting model blob descriptors')
        files[path] = descriptor
    if len(files) > 65 or sum(f['size'] for f in files.values()) > 20 * GIB:
        raise ValueError('Selected model exceeds the private cache budget')
    return files


def resolve_choice(request):
    """Resolve metadata locally; preparation later hashes every weight blob."""
    name = request['model']
    location = request['directory'] or os.environ.get('OLLAMA_MODELS') or str(Path.home() / '.ollama/models')
    store = root(location)
    manifests = [bounded(under(store, path), 1024**2)
                 for path in manifest_paths(name) if (store / path).exists()]
    if not manifests:
        raise ValueError('Selected model is not installed in this folder; install it in Settings')
    if any(raw != manifests[0] for raw in manifests[1:]):
        raise ValueError('Conflicting model manifests need repair before selection')
    def unique(pairs):
        value = {}
        for key, item in pairs:
            if key in value:
                raise ValueError('Duplicate model metadata key')
            value[key] = item
        return value
    raw = manifests[0]
    manifest = json.loads(raw, object_pairs_hook=unique)
    digest = hashlib.sha256(raw).hexdigest()
    files = inventory(store, {'name': name, 'digest': digest})
    descriptor = manifest['config']
    path = 'blobs/' + descriptor['digest'].replace(':', '-')
    config_raw = bounded(under(store, path), 1024**2)
    if hashlib.sha256(config_raw).hexdigest() != files[path]['sha256']:
        raise ValueError('Model configuration content differs from its descriptor')
    config = json.loads(config_raw, object_pairs_hook=unique)
    if (not isinstance(config, dict) or config.get('model_format') != 'gguf'
            or any(config.get(key) not in (None, '') for key in ['remote_host', 'remote_model'])):
        raise ValueError('Only local GGUF models without remote forwarding are supported')
    size = sum(item['size'] for item in [descriptor, *manifest['layers']])
    if not GIB <= size <= 16 * GIB:
        raise ValueError('Installed model size is outside the supported 1-16 GiB range')
    return {'name': name, 'digest': digest, 'size_bytes': size, 'directory': request['directory']}


def prepare(request):
    choice = request['choice']
    if not isinstance(choice, dict) or set(choice) != {'name', 'digest', 'size_bytes', 'directory'}:
        raise ValueError('Invalid selected model')
    if type(choice['size_bytes']) is not int or not GIB <= choice['size_bytes'] <= 16 * GIB:
        raise ValueError('Invalid selected-model size')
    cache = root(request['cache_root'])
    location = choice['directory'] or os.environ.get('OLLAMA_MODELS') or str(Path.home() / '.ollama/models')
    store = root(location)
    deadline = time.monotonic() + 600
    files = inventory(store, choice)
    final = cache / choice['digest']
    warning = None
    with cache_lock(cache / (choice['digest'] + '.lock')):
        if final.exists():
            plain(final, True)
            record = json.loads(bounded(under(final, 'cache-record.json'), 64 * 1024))
            if record.get('schema') != 1 or record.get('name') != choice['name'] or record.get('digest') != choice['digest']:
                raise ValueError('An unrecognized private cache was preserved')
            try:
                for relative, descriptor in files.items():
                    transfer(under(final / 'models', relative), descriptor, deadline)
                return {'name': choice['name'], 'digest': choice['digest'], 'models': str(final / 'models'), 'reused': True, 'files': files}
            except (OSError, ValueError):
                # Preserve a damaged, recognized cache while replacing it.
                retained = cache / (choice['digest'] + '.replaced-' + uuid.uuid4().hex)
                if final.resolve().parent != cache or retained.resolve().parent != cache or retained.exists():
                    raise ValueError('Private cache repair path changed')
                if len(list(cache.glob(choice['digest'] + '.replaced-*'))) >= 2:
                    raise ValueError('Private cache repair needs disk review; prior copies were preserved')
                warning = retained.name
        needed = sum(item['size'] for item in files.values()) + 2 * GIB
        if shutil.disk_usage(cache).free < needed:
            raise ValueError('Insufficient disk space for a verified model copy and 2 GiB reserve')
        staged = Path(tempfile.mkdtemp(prefix='model-stage-', dir=cache))
        try:
            for relative, descriptor in files.items():
                target = staged / 'models' / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                transfer(under(store, relative), descriptor, deadline, target)
            record = {'schema': 1, 'name': choice['name'], 'digest': choice['digest'], 'files': files}
            (staged / 'cache-record.json').write_text(json.dumps(record), encoding='utf-8')
            if warning:
                os.rename(final, cache / warning)
            if staged.resolve().parent != cache or final.resolve().parent != cache:
                raise ValueError('Private cache destination changed')
            os.rename(staged, final)
        finally:
            if staged.exists():
                if staged.is_symlink() or staged.is_junction() or staged.resolve().parent != cache:
                    raise ValueError('Private staging cleanup path changed')
                shutil.rmtree(staged)
    return {'name': choice['name'], 'digest': choice['digest'], 'models': str(final / 'models'), 'reused': False, 'files': files, 'retained_cache': warning}


def listener(request):
    if os.name != 'nt' or type(request['port']) is not int or not 0 < request['port'] < 65536:
        raise ValueError('Native listener verification requires Windows and a valid port')
    expected = request.get('pid')
    if expected is not None and (type(expected) is not int or not 0 < expected <= 0xffffffff):
        raise ValueError('Invalid expected listener process')
    class Row4(ctypes.Structure):
        _fields_ = [(name, wintypes.DWORD) for name in ['state', 'local', 'port', 'remote', 'remote_port', 'pid']]
    class Row6(ctypes.Structure):
        _fields_ = [('local', ctypes.c_ubyte * 16), ('scope', wintypes.DWORD), ('port', wintypes.DWORD),
                    ('remote', ctypes.c_ubyte * 16), ('remote_scope', wintypes.DWORD),
                    ('remote_port', wintypes.DWORD), ('state', wintypes.DWORD), ('pid', wintypes.DWORD)]
    api = ctypes.WinDLL('iphlpapi', use_last_error=True).GetExtendedTcpTable
    api.argtypes = [ctypes.c_void_p, ctypes.POINTER(wintypes.DWORD), wintypes.BOOL, wintypes.ULONG, ctypes.c_int, wintypes.ULONG]
    api.restype = wintypes.DWORD
    listeners = []
    for family, row_type in [(socket.AF_INET, Row4), (socket.AF_INET6, Row6)]:
        size = wintypes.DWORD()
        if api(None, ctypes.byref(size), False, family, 3, 0) not in (0, 122):
            raise OSError('Listener table could not be sized')
        for _ in range(3):
            if not 4 <= size.value <= 4 * 1024**2:
                raise ValueError('Listener table exceeded its bounds')
            buffer = ctypes.create_string_buffer(size.value)
            code = api(buffer, ctypes.byref(size), False, family, 3, 0)
            if code == 122:
                continue
            if code:
                raise OSError('Listener ownership could not be read')
            count = wintypes.DWORD.from_buffer(buffer).value
            if count > (len(buffer) - 4) // ctypes.sizeof(row_type):
                raise ValueError('Invalid listener row count')
            for index in range(count):
                row = row_type.from_buffer(buffer, 4 + index * ctypes.sizeof(row_type))
                if socket.ntohs(row.port & 0xffff) == request['port']:
                    address = (socket.inet_ntoa(struct.pack('<I', row.local)) if family == socket.AF_INET
                               else socket.inet_ntop(socket.AF_INET6, bytes(row.local)))
                    listeners.append((family, address, row.pid))
            break
        else:
            raise ValueError('Listener table kept changing')
    if expected is None:
        return {'port': request['port'], 'owners': sorted({pid for _, _, pid in listeners})}
    if listeners != [(socket.AF_INET, '127.0.0.1', expected)]:
        raise ValueError('Private listener ownership changed or is ambiguous')
    return {'pid': expected, 'port': request['port']}


def dispatch(request):
    action = request.get('action')
    if action == 'prepare' and set(request) == {'action', 'choice', 'cache_root'}:
        return prepare(request)
    if action == 'resolve' and set(request) == {'action', 'model', 'directory'}:
        return resolve_choice(request)
    if action == 'listener' and set(request) == {'action', 'port', 'pid'}:
        return listener(request)
    if action == 'endpoint' and set(request) == {'action', 'port'}:
        return listener(request)
    return CORE['dispatch'](request)


if __name__ == '__main__':
    CORE['serve'](dispatch)
