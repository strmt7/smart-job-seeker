"""Create a new local Windows prototype bundle and collect third-party license files."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
from runpy import run_path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import urllib.request
import zipfile

REPO = Path(__file__).resolve().parents[3]
TARGET = 'x86_64-pc-windows-msvc'
RUNTIME_CATALOG = json.loads((REPO / 'apps/web_app/windows-runtime-artifacts.json').read_text(encoding='utf-8'))
PYTHON_URL = RUNTIME_CATALOG['python'][0]['url']
PYTHON_SHA256 = RUNTIME_CATALOG['python'][0]['sha256']
PDF_WHEELS = tuple((item['filename'], item['url'], item['sha256']) for item in RUNTIME_CATALOG['python'][1:])
# TheDocumentFoundation's published checksum and the winget x64 installer
# manifest for 26.8.2.2 agree on this exact 26.8.2 MSI.
OFFICE_MSI_URL = 'https://download.documentfoundation.org/libreoffice/stable/26.8.2/win/x86_64/LibreOffice_26.8.2_Win_x86-64.msi'
OFFICE_MSI_SHA256 = 'ff4b911403b67ee9e6249f820f9782c44bb32c94fdaa45b0da53a8e419e5307a'
OFFICE_MSI_MAX_BYTES = 512 * 1024 * 1024
OLLAMA_ARCHIVES = (
    ('ollama-windows-amd64.zip', 'https://github.com/ollama/ollama/releases/download/v0.40.16/ollama-windows-amd64.zip', 1618244995, '50fcf5ad54277f2fa5d173ebfc93bcb017adbc0c9ef2314daabc96ca9e6aa64e', 4 * 1024**3),
    ('ollama-windows-amd64-rocm.zip', 'https://github.com/ollama/ollama/releases/download/v0.40.16/ollama-windows-amd64-rocm.zip', 258665009, '0daf19f77f678a02264b5fa398d6988dece19832ca1682f1f7b8f81450d1f574', 2 * 1024**3),
)
OLLAMA_LICENSE_SHA256 = '5934ed2ce0d15154bcdb9c85203210abac0da4314af34081e36df4599f90b226'

def discover_libreoffice(environment):
    """Find a local candidate; bundling still validates and inventories it."""
    candidates = []
    configured = environment.get('WAYPOINT_SOFFICE')
    if configured:
        executable = Path(configured)
        if executable.name.lower() == 'soffice.com' and executable.parent.name.lower() == 'program':
            candidates.append(executable.parent.parent)
    for entry in environment.get('PATH', '').split(os.pathsep):
        if entry:
            directory = Path(entry)
            if directory.name.lower() == 'program':
                candidates.append(directory.parent)
    for key in ('PROGRAMFILES', 'PROGRAMW6432', 'PROGRAMFILES(X86)'):
        if environment.get(key):
            candidates.append(Path(environment[key]) / 'LibreOffice')
    if environment.get('LOCALAPPDATA'):
        candidates.append(Path(environment['LOCALAPPDATA']) / 'Programs' / 'LibreOffice')
    for root in candidates:
        if ((root / 'program' / 'soffice.com').is_file()
            and any((root / name).is_file() for name in ('LICENSE', 'LICENSE.txt', 'LICENSE.html'))):
            return root
    return None

def select_libreoffice(no_libreoffice, configured_root, environment):
    """Only reuse an explicitly chosen converter; default to the pinned package."""
    if no_libreoffice:
        return None
    return Path(configured_root) if configured_root else None

def copy_verified_office_msi(source, destination, expected_hash=OFFICE_MSI_SHA256):
    """Verify the official MSI bytes before any extraction."""
    digest = hashlib.sha256()
    size = 0
    with destination.open('xb') as out:
        while chunk := source.read(1024 * 1024):
            size += len(chunk)
            if size > OFFICE_MSI_MAX_BYTES:
                raise ValueError('LibreOffice installer exceeds the size limit')
            digest.update(chunk)
            out.write(chunk)
    if not size or digest.hexdigest() != expected_hash:
        raise ValueError('LibreOffice installer does not match the pinned SHA-256')

def provision_libreoffice(stage, local_msi=None):
    """Extract the official payload without starting an installation session."""
    if sys.platform != 'win32':
        raise ValueError('Automatic LibreOffice provisioning requires Windows')
    if shutil.disk_usage(stage).free < 4 * 1024 * 1024 * 1024:
        raise ValueError('At least 4 GiB of free disk space is required for converter provisioning')
    msi = stage / 'waypoint-libreoffice.msi'
    try:
        source = open(local_msi, 'rb') if local_msi else urllib.request.urlopen(OFFICE_MSI_URL, timeout=60)
        with source:
            copy_verified_office_msi(source, msi)
    except BaseException:
        # Before extraction the only staged artifact is the transfer itself.
        msi.unlink(missing_ok=True)
        raise
    office = stage / 'office'
    extract = run_path(str(Path(__file__).with_name('office_msi.py')))['extract']
    extract(msi, office, check_windows_bundle_path)
    if not (office / 'program' / 'soffice.com').is_file() or not (office / 'LICENSE.html').is_file():
        raise ValueError('Extracted LibreOffice distribution is incomplete')
    msi.unlink()
    return office

def check_windows_bundle_path(relative, seen, component):
    """Reject paths that cannot be reliably extracted onto Windows."""
    parts = relative.split('/')
    key = relative.casefold()
    if (any(part in ('', '.', '..') or part.endswith(('.', ' ')) for part in parts)
        or any(re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?', part) for part in parts)
        or re.search(r'[\\:*?"<>|\x00-\x1f]', relative)
        or key in seen):
        raise ValueError(f'Unsupported {component} file path: {relative}')
    seen.add(key)

def add_libreoffice(archive, root, *, replace_vcrt=False):
    """Bundle an existing complete distribution without modifying the host."""
    root = Path(root).resolve(strict=True)
    if not root.is_dir() or not (root / 'program' / 'soffice.com').is_file():
        raise ValueError('LibreOffice directory must contain program/soffice.com')
    if not any((root / name).is_file() for name in ('LICENSE', 'LICENSE.txt', 'LICENSE.html')):
        raise ValueError('LibreOffice distribution must include its license')
    files, seen = [], set()
    total = 0
    for path in root.rglob('*'):
        if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
            raise ValueError('LibreOffice distribution contains a link or junction')
        if not path.is_file():
            continue
        relative = path.relative_to(root).as_posix()
        if replace_vcrt and relative.casefold() in {'program/' + name.casefold() for name in RUNTIME_CATALOG['msvc']['files']}:
            continue
        check_windows_bundle_path(relative, seen, 'LibreOffice')
        total += path.stat().st_size
        files.append((path, relative))
        if len(files) > 50000 or total > 2 * 1024 * 1024 * 1024:
            raise ValueError('LibreOffice distribution exceeds package limits')
    hashes = {}
    for path, relative in sorted(files):
        destination = 'app/dependencies/libreoffice/' + relative
        sha = hashlib.sha256()
        with path.open('rb') as src, archive.open(destination, 'w') as dest:
            while chunk := src.read(1024 * 1024):
                sha.update(chunk)
                dest.write(chunk)
        hashes['dependencies/libreoffice/' + relative] = sha.hexdigest()
    return hashes


def provision_vcrt(stage, local_installer=None):
    """Admit Microsoft's artifact then extract its cabinets without installing it."""
    if sys.platform != 'win32':
        raise ValueError('Microsoft runtime extraction requires Windows')
    spec = RUNTIME_CATALOG['msvc']
    path = stage / 'VC_redist.x64.exe'
    source = open(local_installer, 'rb') if local_installer else urllib.request.urlopen(spec['url'], timeout=60)
    size, sha = 0, hashlib.sha256()
    with source, path.open('xb') as output:
        while chunk := source.read(1024 * 1024):
            size += len(chunk)
            if size > spec['bytes']:
                raise ValueError('Microsoft runtime exceeds its pinned size')
            sha.update(chunk)
            output.write(chunk)
    if size != spec['bytes'] or sha.hexdigest() != spec['sha256']:
        raise ValueError('Microsoft runtime does not match the pinned artifact')
    result = subprocess.run([
        str(Path(os.environ['SystemRoot']) / 'System32/WindowsPowerShell/v1.0/powershell.exe'),
        '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
        str(Path(__file__).with_name('provision-vcrt.ps1')), '-TargetRoot', str(stage), '-InstallerPath', str(path),
    ], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        creationflags=subprocess.CREATE_NO_WINDOW, timeout=120, check=False, encoding='utf-8')
    if result.returncode:
        raise ValueError('Microsoft runtime extraction failed: ' + result.stderr[-2000:])
    content = Path(result.stdout.strip()).resolve(strict=True)
    if not content.is_relative_to(stage.resolve(strict=True)) or not content.is_dir():
        raise ValueError('Microsoft runtime extraction returned an unexpected directory')
    for name, expected in spec['files'].items():
        if hashlib.sha256((content / name).read_bytes()).hexdigest() != expected:
            raise ValueError('Microsoft runtime DLL differs from its pinned inventory')
    return content


def add_vcrt(archive, root, *, with_office, with_ollama, with_llama_cpp=False):
    """Place DLLs next to their consumers; never modify global DLL search paths."""
    spec = RUNTIME_CATALOG['msvc']
    license_path = REPO / 'docs/MSVC_RUNTIME_LICENSE.docx'
    if hashlib.sha256(license_path.read_bytes()).hexdigest() != spec['license']['sha256']:
        raise ValueError('Microsoft runtime license differs from the reviewed document')
    prefixes = ['']
    if with_office:
        prefixes.append('dependencies/libreoffice/program/')
    if with_ollama:
        prefixes.append('dependencies/ollama/')
    if with_llama_cpp:
        prefixes.append('dependencies/llama-cpp/')
    hashes = {}
    for prefix in prefixes:
        for name, expected in sorted(spec['files'].items()):
            source = root / name
            if source.is_symlink() or not source.is_file() or hashlib.sha256(source.read_bytes()).hexdigest() != expected:
                raise ValueError('Microsoft runtime DLL differs from its pinned inventory')
            destination = prefix + name
            if 'app/' + destination in archive.NameToInfo:
                raise ValueError('Microsoft runtime would overwrite a bundled file')
            archive.write(source, 'app/' + destination)
            hashes[destination] = expected
    archive.write(license_path, 'app/licenses/MSVC_RUNTIME_LICENSE.docx')
    return hashes


def add_chromium(archive, root):
    """Bundle a supplied browser and its notices without changing the host."""
    root = Path(root).resolve(strict=True)
    full = (root / 'chrome.exe').is_file() and (root / 'LICENSES.chromium.html').is_file()
    headless = (root / 'chrome-headless-shell.exe').is_file() and (root / 'LICENSE.headless_shell').is_file()
    if not root.is_dir() or not (full or headless):
        raise ValueError('Chromium must include chrome.exe and LICENSES.chromium.html, or chrome-headless-shell.exe and LICENSE.headless_shell')
    files, seen, total = [], set(), 0
    for path in root.rglob('*'):
        if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
            raise ValueError('Chromium distribution contains a link or junction')
        if not path.is_file():
            continue
        relative = path.relative_to(root).as_posix()
        check_windows_bundle_path(relative, seen, 'Chromium')
        total += path.stat().st_size
        files.append((path, relative))
        if len(files) > 50000 or total > 2 * 1024**3:
            raise ValueError('Chromium distribution exceeds package limits')
    hashes = {}
    for path, relative in sorted(files):
        name = 'dependencies/chromium/' + relative
        digest = hashlib.sha256()
        with path.open('rb') as src, archive.open('app/' + name, 'w') as dest:
            while chunk := src.read(1024 * 1024):
                digest.update(chunk)
                dest.write(chunk)
        hashes[name] = digest.hexdigest()
    return hashes


@contextmanager
def verified_runtime_zip(stage, spec, local_archive, label):
    """Spool a bounded package and verify it before inspecting executable entries."""
    with tempfile.TemporaryFile(dir=stage) as temporary:
        source = open(local_archive, 'rb') if local_archive else urllib.request.urlopen(spec['url'], timeout=60)
        sha, size = hashlib.sha256(), 0
        with source:
            while chunk := source.read(1024 * 1024):
                size += len(chunk)
                if size > spec['bytes']:
                    raise ValueError(f'{label} archive exceeds its pinned size')
                sha.update(chunk)
                temporary.write(chunk)
        if size != spec['bytes'] or sha.hexdigest() != spec['sha256']:
            raise ValueError(f'{label} archive does not match its pinned size and SHA-256')
        temporary.seek(0)
        with zipfile.ZipFile(temporary) as source_zip:
            entries = source_zip.infolist()
            if len(entries) > 4096 or sum(item.file_size for item in entries) > spec['max_unpacked_bytes']:
                raise ValueError(f'{label} contents exceed package limits')
            yield source_zip, entries


def provision_chromium(stage, local_archive=None, *, spec=None):
    """Extract a pinned redistributable headless browser in private staging."""
    spec = RUNTIME_CATALOG['browser'] if spec is None else spec
    if shutil.disk_usage(stage).free < 1024**3:
        raise ValueError('At least 1 GiB of free disk space is required for browser provisioning')
    engine = stage / 'chromium'
    engine.mkdir()
    with verified_runtime_zip(stage, spec, local_archive, 'Browser') as (source_zip, entries):
        files, seen = [], set()
        for item in entries:
            if (item.flag_bits & 1 or ((item.external_attr >> 16) & 0o170000) == 0o120000
                or not item.filename.startswith(spec['archive_prefix'])):
                raise ValueError('Browser archive contains an unsupported entry')
            relative = item.filename.removeprefix(spec['archive_prefix'])
            if item.is_dir():
                if relative:
                    check_windows_bundle_path(relative.rstrip('/'), set(), 'Chromium')
                continue
            check_windows_bundle_path(relative, seen, 'Chromium')
            files.append((item, relative))
        if not {'chrome-headless-shell.exe', 'icudtl.dat', 'license.headless_shell'} <= seen:
            raise ValueError('Browser archive is incomplete')
        for item, relative in files:
            destination = engine / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            with source_zip.open(item) as source, destination.open('xb') as output:
                shutil.copyfileobj(source, output, length=1024 * 1024)
    return engine


def add_llama_cpp(archive, stage, local_archive=None):
    """Bundle the pinned server, its loadable backends, and their notices."""
    spec = RUNTIME_CATALOG['llama_cpp']
    license_bytes = (REPO / 'docs/LLAMA_CPP_LICENSE.txt').read_bytes()
    if hashlib.sha256(license_bytes).hexdigest() != spec['license_sha256']:
        raise ValueError('llama.cpp license differs from the pinned source')
    prefix = 'dependencies/llama-cpp/'
    with verified_runtime_zip(stage, spec, local_archive, 'llama.cpp') as (source, entries):
        files = spec['files']
        seen, selected = set(), {}
        for item in entries:
            if item.is_dir() or item.flag_bits & 1 or ((item.external_attr >> 16) & 0o170000) not in (0, 0o100000):
                raise ValueError('llama.cpp archive contains an unsupported entry')
            if '/' in item.filename:
                raise ValueError('The pinned llama.cpp archive must have a flat layout')
            check_windows_bundle_path(item.filename, seen, 'llama.cpp')
            if item.filename in files:
                selected[item.filename] = item
        if set(selected) != set(files):
            raise ValueError('llama.cpp archive is missing pinned server files')
        hashes = {}
        for name, item in sorted(selected.items()):
            relative = prefix + name
            sha = hashlib.sha256()
            with source.open(item) as reader, archive.open('app/' + relative, 'w') as output:
                while chunk := reader.read(1024 * 1024):
                    sha.update(chunk)
                    output.write(chunk)
            if sha.hexdigest() != files[name]:
                raise ValueError(f'Bundled llama.cpp file differs from its inventory: {name}')
            hashes[relative] = files[name]
    archive.writestr('app/' + prefix + 'LICENSE', license_bytes)
    hashes[prefix + 'LICENSE'] = spec['license_sha256']
    return hashes

def add_pdf_wheels(archive, wheel_dir=None):
    for name, url, expected_hash in PDF_WHEELS:
        with tempfile.TemporaryFile() as temporary:
            source = open(Path(wheel_dir) / name, 'rb') if wheel_dir else urllib.request.urlopen(url, timeout=60)
            sha = hashlib.sha256()
            size = 0
            with source:
                while chunk := source.read(1024 * 1024):
                    size += len(chunk)
                    if size > 50 * 1024 * 1024:
                        raise ValueError(f'{name} exceeds the size limit')
                    sha.update(chunk)
                    temporary.write(chunk)
            if sha.hexdigest() != expected_hash:
                raise ValueError(f'{name} does not match the pinned SHA-256')
            temporary.seek(0)
            with zipfile.ZipFile(temporary) as wheel:
                members = [entry for entry in wheel.infolist() if not entry.is_dir()]
                if sum(entry.file_size for entry in members) > 150 * 1024 * 1024:
                    raise ValueError(f'{name} contents exceed the size limit')
                for entry in members:
                    relative = entry.filename
                    if '\\' in relative or any(part in ('', '.', '..') for part in relative.split('/')) or '.data/' in relative:
                        raise ValueError(f'Unexpected wheel path in {name}')
                    dest_name = 'app/dependencies/python/Lib/site-packages/' + relative
                    if dest_name in archive.NameToInfo:
                        raise ValueError(f'Duplicate bundled Python file: {relative}')
                    with wheel.open(entry) as src, archive.open(dest_name, 'w') as dest:
                        shutil.copyfileobj(src, dest, length=1024 * 1024)

def add_python_runtime(archive, package_path=None):
    # Stream a pinned, official x64 distribution into the package; do not
    # extract it into or modify the developer's Python installation.
    with tempfile.TemporaryFile() as temporary:
        if package_path:
            source = open(package_path, 'rb')
        else:
            source = urllib.request.urlopen(PYTHON_URL, timeout=60)
        sha = hashlib.sha256()
        size = 0
        with source:
            while chunk := source.read(1024 * 1024):
                size += len(chunk)
                if size > 50 * 1024 * 1024:
                    raise ValueError('Python runtime package exceeds the size limit')
                sha.update(chunk)
                temporary.write(chunk)
        if sha.hexdigest() != PYTHON_SHA256:
            raise ValueError('Python runtime package does not match the pinned SHA-256')
        temporary.seek(0)
        with zipfile.ZipFile(temporary) as source_zip:
            members = [entry for entry in source_zip.infolist() if entry.filename.startswith('tools/') and not entry.is_dir()]
            if sum(entry.file_size for entry in members) > 150 * 1024 * 1024:
                raise ValueError('Python runtime contents exceed the size limit')
            names = {entry.filename for entry in members}
            if not {'tools/python.exe', 'tools/LICENSE.txt', 'tools/Lib/ensurepip/__init__.py'}.issubset(names):
                raise ValueError('Python runtime package is incomplete')
            for entry in members:
                relative = entry.filename.removeprefix('tools/')
                if '\\' in relative or any(part in ('', '.', '..') for part in relative.split('/')):
                    raise ValueError('Unexpected Python runtime package path')
                with source_zip.open(entry) as src, archive.open('app/dependencies/python/' + relative, 'w') as dest:
                    shutil.copyfileobj(src, dest, length=1024 * 1024)

def add_ollama_runtime(archive, local_archives=None, *, specs=OLLAMA_ARCHIVES, license_path=None, license_hash=OLLAMA_LICENSE_SHA256):
    """Stream pinned official archives into an app-local runtime inventory."""
    license_path = Path(license_path) if license_path else REPO / 'docs/OLLAMA_LICENSE.txt'
    license_bytes = license_path.read_bytes().replace(b'\r\n', b'\n')
    if hashlib.sha256(license_bytes).hexdigest() != license_hash:
        raise ValueError('Ollama license does not match the reviewed version')
    hashes = {}
    seen = set()
    existing = {name.casefold() for name in archive.namelist()}
    for name, url, expected_size, expected_hash, max_unpacked in specs:
        with tempfile.TemporaryFile(dir=REPO / 'target') as temporary:
            source = open(Path(local_archives) / name, 'rb') if local_archives else urllib.request.urlopen(url, timeout=60)
            sha = hashlib.sha256()
            size = 0
            with source:
                while chunk := source.read(1024 * 1024):
                    size += len(chunk)
                    if size > expected_size:
                        raise ValueError(f'{name} exceeds its pinned size')
                    sha.update(chunk)
                    temporary.write(chunk)
            if size != expected_size or sha.hexdigest() != expected_hash:
                raise ValueError(f'{name} does not match its pinned size and SHA-256')
            temporary.seek(0)
            with zipfile.ZipFile(temporary) as source_zip:
                entries = source_zip.infolist()
                if len(entries) > 50000 or sum(entry.file_size for entry in entries) > max_unpacked:
                    raise ValueError(f'{name} contents exceed runtime limits')
                for entry in entries:
                    if entry.is_dir():
                        continue
                    relative = entry.filename
                    parts = relative.split('/')
                    if (not relative or '\\' in relative or any(part in ('', '.', '..') or part.endswith(('.', ' ')) for part in parts)
                        or any(re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?', part) for part in parts)
                        or re.search(r'[\x00-\x1f:*?"<>|]', relative)
                        or entry.flag_bits & 1 or ((entry.external_attr >> 16) & 0o170000) == 0o120000):
                        raise ValueError(f'Unexpected Ollama archive path in {name}')
                    key = relative.casefold()
                    if key in seen or key == 'license':
                        raise ValueError(f'Duplicate Ollama runtime path in {name}')
                    seen.add(key)
                    destination = 'app/dependencies/ollama/' + relative
                    if destination.casefold() in existing:
                        raise ValueError('Ollama runtime would overwrite a bundled file')
                    existing.add(destination.casefold())
                    digest = hashlib.sha256()
                    with source_zip.open(entry) as src, archive.open(destination, 'w', force_zip64=True) as dest:
                        while chunk := src.read(1024 * 1024):
                            digest.update(chunk)
                            dest.write(chunk)
                    hashes['dependencies/ollama/' + relative] = digest.hexdigest()
    required = {'ollama.exe', 'lib/ollama/llama_cpp_license', 'lib/ollama/vulkan/ggml-vulkan.dll', 'lib/ollama/rocm_v7_1/ggml-hip.dll'}
    if not required.issubset(seen):
        raise ValueError('Ollama runtime archives are incomplete')
    archive.writestr('app/dependencies/ollama/LICENSE', license_bytes)
    hashes['dependencies/ollama/LICENSE'] = hashlib.sha256(license_bytes).hexdigest()
    return hashes


def add_ollama_from_package(archive, package_path, expected_hash, *, provisioned_vcrt=()):
    """Reuse a caller-pinned runtime and keep the newly provisioned MSVC DLLs."""
    if not re.fullmatch(r'[a-fA-F0-9]{64}', expected_hash or ''):
        raise ValueError('A SHA-256 is required to reuse an Ollama package')
    package_path = Path(package_path)
    existing = {name.casefold() for name in archive.namelist()}
    retained = {}
    with package_path.open('rb') as source:
        digest = hashlib.sha256()
        while chunk := source.read(1024 * 1024):
            digest.update(chunk)
        if digest.hexdigest() != expected_hash.lower():
            raise ValueError('The previous package does not match the specified SHA-256')
        source.seek(0)
        with zipfile.ZipFile(source) as previous:
            try:
                manifest_info = previous.getinfo('app/package-manifest.json')
            except KeyError as error:
                raise ValueError('The previous package manifest is missing') from error
            if manifest_info.file_size > 8 * 1024 * 1024:
                raise ValueError('The previous package manifest exceeds the size limit')
            manifest = json.loads(previous.read(manifest_info))
            if not isinstance(manifest, dict):
                raise ValueError('The previous package manifest is invalid')
            files = manifest.get('ollama_files')
            if not isinstance(files, dict) or not 1 <= len(files) <= 50000:
                raise ValueError('The previous package lacks a bounded Ollama inventory')
            seen = set()
            for name, value in files.items():
                if not isinstance(name, str) or not name.startswith('dependencies/ollama/') or not isinstance(value, str) or not re.fullmatch(r'[a-fA-F0-9]{64}', value):
                    raise ValueError('The previous Ollama inventory is invalid')
                relative = name.removeprefix('dependencies/ollama/')
                parts = relative.split('/')
                if (not relative or '\\' in relative or any(part in ('', '.', '..') or part.endswith(('.', ' ')) for part in parts)
                    or any(re.fullmatch(r'(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\..*)?', part) for part in parts)
                    or re.search(r'[\x00-\x1f:*?"<>|]', relative) or relative.casefold() in seen):
                    raise ValueError('The previous Ollama inventory contains an invalid path')
                seen.add(relative.casefold())
            required = {'ollama.exe', 'license', 'lib/ollama/llama_cpp_license', 'lib/ollama/vulkan/ggml-vulkan.dll', 'lib/ollama/rocm_v7_1/ggml-hip.dll'}
            if not required.issubset(seen):
                raise ValueError('The previous Ollama inventory is incomplete')
            if files.get('dependencies/ollama/LICENSE', '').lower() != OLLAMA_LICENSE_SHA256:
                raise ValueError('The previous package has an unexpected Ollama license')
            prefix = 'app/dependencies/ollama/'
            entries = [item for item in previous.infolist() if item.filename.startswith(prefix) and not item.is_dir()]
            names = [item.filename.removeprefix('app/') for item in entries]
            if len(entries) != len(files) or len(set(name.casefold() for name in names)) != len(entries) or set(names) != set(files):
                raise ValueError('The previous Ollama files do not match its inventory')
            if sum(item.file_size for item in entries) > 6 * 1024**3:
                raise ValueError('The previous Ollama runtime exceeds the size limit')
            for item, name in zip(entries, names):
                destination = 'app/' + name
                already_provisioned = destination.casefold() in existing
                if already_provisioned and name not in provisioned_vcrt:
                    raise ValueError('Previous Ollama runtime would overwrite a bundled file')
                if item.flag_bits & 1 or ((item.external_attr >> 16) & 0o170000) == 0o120000:
                    raise ValueError('The previous Ollama runtime contains an unsupported entry')
                with previous.open(item) as src:
                    if already_provisioned:
                        sha = hashlib.file_digest(src, 'sha256')
                    else:
                        sha = hashlib.sha256()
                        with archive.open(destination, 'w', force_zip64=True) as dest:
                            while chunk := src.read(1024 * 1024):
                                sha.update(chunk)
                                dest.write(chunk)
                if sha.hexdigest() != files[name].lower():
                    raise ValueError('A previous Ollama runtime file does not match its inventory')
                if not already_provisioned:
                    retained[name] = files[name]
        source.seek(0)
        final_digest = hashlib.sha256()
        while chunk := source.read(1024 * 1024):
            final_digest.update(chunk)
        if final_digest.hexdigest() != expected_hash.lower():
            raise ValueError('The previous package changed while it was being copied')
        return retained


def dependency_license_files(root, package):
    """Include nested native-component notices, refusing paths outside a package."""
    root = Path(root).resolve(strict=True)
    files = set()
    for path in root.rglob('*'):
        if path.is_symlink() or getattr(path, 'is_junction', lambda: False)():
            raise ValueError('Dependency source contains a link or junction')
        if path.is_file() and path.name.lower().startswith(('license', 'licence', 'copying', 'notice')):
            if path.stat().st_size > 2 * 1024 * 1024:
                raise ValueError('Dependency license file exceeds size limit')
            files.add(path.resolve())
    if package.get('license-file'):
        declared = (root / package['license-file']).resolve(strict=True)
        if (not declared.is_relative_to(root) or not declared.is_file()
                or declared.stat().st_size > 2 * 1024 * 1024):
            raise ValueError('Invalid dependency license-file path')
        files.add(declared)
    return files


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--output', required=True, help='New ZIP path inside this repository')
    parser.add_argument('--release', action='store_true')
    parser.add_argument('--build-dir', help='Directory containing the executable and its build receipt (defaults to target/<profile>)')
    parser.add_argument('--python-package', help='Optional local copy of the pinned Python NuGet package for offline packaging')
    parser.add_argument('--wheel-dir', help='Optional directory of pinned PDF wheels for offline packaging')
    parser.add_argument('--vcrt-installer', help='Optional pinned Microsoft runtime EXE for offline, read-only extraction')
    browser = parser.add_mutually_exclusive_group()
    browser.add_argument('--chromium-dir', help='Use a complete redistributable Chromium directory with notices')
    browser.add_argument('--chromium-archive', help='Use the pinned headless-browser ZIP for offline provisioning')
    browser.add_argument('--no-chromium', action='store_true', help='Explicitly omit the browser from a minimal development bundle')
    ollama = parser.add_mutually_exclusive_group()
    ollama.add_argument('--with-ollama', action='store_true', help='Bundle the pinned Ollama comparison runtime')
    ollama.add_argument('--ollama-archive-dir', help='Bundle the comparison runtime from pinned local archives')
    ollama.add_argument('--no-ollama', action='store_true', help='Skip the comparison runtime (the default)')
    ollama.add_argument('--ollama-from-package', help='Reuse the comparison runtime from a verified package')
    parser.add_argument('--ollama-package-sha256', help='Required SHA-256 of the previous package')
    llama = parser.add_mutually_exclusive_group()
    llama.add_argument('--llama-cpp-archive', help='Use a local copy of the pinned llama.cpp ZIP')
    llama.add_argument('--no-llama-cpp', action='store_true', help='Omit llama.cpp from a minimal development bundle')
    office = parser.add_mutually_exclusive_group()
    office.add_argument('--libreoffice-dir', help='Bundle this complete LibreOffice distribution for PDF conversion')
    office.add_argument('--libreoffice-msi', help='Use a local copy of the pinned LibreOffice MSI for offline provisioning')
    office.add_argument('--no-libreoffice', action='store_true', help='Explicitly omit the document converter from a minimal development bundle')
    parser.add_argument('--openssl-root', default=os.environ.get('OPENSSL_DIR'), help='OpenSSL installation used for the build')
    args = parser.parse_args()
    if bool(args.ollama_from_package) != bool(args.ollama_package_sha256):
        raise ValueError('--ollama-from-package and --ollama-package-sha256 must be used together')
    with_ollama = bool(args.with_ollama or args.ollama_archive_dir or args.ollama_from_package)
    if with_ollama:
        target_dir = REPO / 'target'
        target_dir.mkdir(exist_ok=True)
        if shutil.disk_usage(target_dir).free < 8 * 1024**3:
            raise ValueError('At least 8 GiB of free disk space is required for runtime bundling')
    office_root = select_libreoffice(args.no_libreoffice, args.libreoffice_dir, os.environ)
    output = Path(args.output).resolve()
    if not output.is_relative_to(REPO) or output.suffix.lower() != '.zip' or output.exists():
        raise ValueError('Output must be a new .zip path inside the repository')
    profile = 'release' if args.release else 'debug'
    build = Path(args.build_dir).resolve() if args.build_dir else REPO / 'target' / profile
    exe = build / 'waypoint_web.exe'
    dlls = list(build.glob('libcrypto*.dll'))
    if not exe.is_file() or len(dlls) != 1:
        raise ValueError('Build Smart Jobseeker first and ensure exactly one libcrypto DLL is next to the executable')
    receipt_path = build / 'waypoint-build.json'
    if not receipt_path.is_file(): raise ValueError('Build receipt is missing; use build-windows.ps1 first')
    receipt = json.loads(receipt_path.read_text(encoding='utf-8-sig'))
    digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
    if (receipt.get('profile') != profile or receipt.get('sqlcipher') is not True
        or receipt.get('executable_sha256') != digest(exe)
        or receipt.get('openssl_dll') != dlls[0].name
        or receipt.get('openssl_sha256') != digest(dlls[0])
        or receipt.get('cargo_lock_sha256') != digest(REPO / 'Cargo.lock')):
        raise ValueError('Build receipt does not match the executable, runtime or Cargo.lock; rebuild first')
    program_files = Path(os.environ.get('ProgramFiles', 'C:/Program Files'))
    # The build may have run in another process with a custom OpenSSL root.
    # Explicit overrides take precedence over the path recorded in its receipt.
    roots = ([Path(args.openssl_root)] if args.openssl_root else
             [Path(receipt['openssl_root'])] if isinstance(receipt.get('openssl_root'), str) and receipt['openssl_root'] else
             [program_files / 'OpenSSL-Win64', program_files / 'OpenSSL'])
    matching = [root for root in roots if (root / 'bin' / dlls[0].name).is_file()
                and digest(root / 'bin' / dlls[0].name) == digest(dlls[0])
                and (root / 'license.txt').is_file()]
    if not matching:
        raise ValueError('OpenSSL runtime does not match the specified license source')
    openssl_license = matching[0] / 'license.txt'
    # Native source providers can be build dependencies while their C code is
    # linked into the executable. Include both normal and build closures.
    tree = subprocess.check_output(['cargo','tree','-p','waypoint_web','-e','normal,build','--target',TARGET,'--locked','--offline','--prefix','none','--format','{p}'],cwd=REPO,text=True,encoding='utf-8')
    metadata = json.loads(subprocess.check_output(['cargo','metadata','--format-version','1','--locked','--offline','--filter-platform',TARGET],cwd=REPO,text=True,encoding='utf-8'))
    by_package = {}
    for item in metadata['packages']:
        by_package.setdefault((item['name'], item['version']), []).append(item)
    workspace_members = set(metadata['workspace_members'])
    packages = {}
    for line in tree.splitlines():
        match = re.match(r'^([^ ]+) v([^ ]+)',line)
        if not match:
            raise ValueError('Unexpected Cargo dependency output')
        name, version = match.groups()
        if (name, version) in packages: continue
        candidates = by_package.get((name, version), [])
        if len(candidates) != 1: raise ValueError(f'Missing or ambiguous dependency metadata for {name} {version}')
        item = candidates[0]
        if item['id'] in workspace_members: continue
        root = Path(item['manifest_path']).parent
        package = tomllib.loads(Path(item['manifest_path']).read_text(encoding='utf-8')).get('package',{})
        files = dependency_license_files(root, package)
        # The published crate omits its license file. This is the upstream
        # LICENSE blob ca4e06058707e187b049ee4da06ed553b1854243 at the crate's
        # .cargo_vcs_info.json revision 14011d08c42a7cd368698fe28f77eb4cd0b65bf0.
        if (name, version) == ('mutants', '0.0.4') and not files:
            files.add((REPO / 'docs/MUTANTS_LICENSE.txt').resolve())
        # Published crates omit the license files. The unchanged MIT option was
        # checked at each crate's .cargo_vcs_info.json revision; 0.2.2 points to
        # b7d2ba173e3a4a9e6f36e4a4c96299f6109e3060, LICENSE-MIT blob bc24999a...
        if name == 'gpuviewer-core' and version in ('0.1.1', '0.2.2') and not files:
            fallback = (REPO / 'docs/GPUVIEWER_CORE_LICENSE.txt').resolve()
            if hashlib.sha256(fallback.read_bytes().replace(b'\r\n', b'\n')).hexdigest() != 'd82bb4454c3439167bdb64d9dd598d391978133cac416d2f417e6ef9450ab398':
                raise ValueError('The gpuviewer-core license does not match its upstream revision')
            files.add(fallback)
        if (name, version) == ('selectors', '0.41.0') and not files:
            revision = json.loads((root / '.cargo_vcs_info.json').read_bytes())
            fallback = REPO / 'docs/SELECTORS_LICENSE.txt'
            if (package.get('license') != 'MPL-2.0'
                or revision.get('git', {}).get('sha1') != '34d25f741765a0bdb894f8271852e633299352d8'
                or digest(fallback) != '3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04'):
                raise ValueError('The published selectors package or its Mozilla license differs from the reviewed copy')
            files.add(fallback)
        if not files: raise ValueError(f'No local license text for {name} {version}')
        packages[(name,version)] = (package.get('license'), sorted(files))
    output.parent.mkdir(parents=True,exist_ok=True)
    office_stage = None
    if not args.no_libreoffice and (args.libreoffice_msi or office_root is None):
        target_dir = (REPO / 'target').resolve()
        office_stage = Path(tempfile.mkdtemp(prefix='waypoint-office-', dir=target_dir)).resolve()
        if office_stage.parent != target_dir:
            raise ValueError('Invalid converter staging directory')
        print('Provisioning the pinned LibreOffice converter into an isolated build directory.')
        try:
            office_root = provision_libreoffice(office_stage, args.libreoffice_msi)
        except (OSError, ValueError) as error:
            # Preserve the directory on failure, especially if the installer
            # service may still be running after a timeout.
            raise ValueError(f'{error}; converter staging retained at {office_stage}') from error
    if office_root is not None:
        print(f'Bundling LibreOffice from {office_root}; this can substantially increase package size.')
    else:
        print('LibreOffice bundling was explicitly disabled; document conversion will require separate setup.')
    # Exclusive creation avoids replacing an existing artifact; remove a partial ZIP on failure.
    created = False
    try:
        raw = output.open('x+b')
        created = True
        with raw, zipfile.ZipFile(raw,'w',zipfile.ZIP_DEFLATED,strict_timestamps=False) as archive:
            def add(path, dest): archive.write(path, dest)
            add(exe,'app/SmartJobseeker.exe');add(dlls[0],f'app/{dlls[0].name}')
            # Check native extraction before the large browser/model downloads.
            with tempfile.TemporaryDirectory(prefix='waypoint-vcrt-', dir=REPO / 'target') as vcrt_stage:
                vcrt_root = provision_vcrt(Path(vcrt_stage), args.vcrt_installer)
                vcrt_hashes = add_vcrt(archive, vcrt_root, with_office=office_root is not None,
                                       with_ollama=with_ollama, with_llama_cpp=not args.no_llama_cpp)
            add_python_runtime(archive, args.python_package)
            add_pdf_wheels(archive, args.wheel_dir)
            llama_hashes = {}
            if not args.no_llama_cpp:
                with tempfile.TemporaryDirectory(prefix='waypoint-llama-cpp-', dir=REPO / 'target') as llama_stage:
                    llama_hashes = add_llama_cpp(archive, Path(llama_stage), args.llama_cpp_archive)
                llama_hashes.update({name: value for name, value in vcrt_hashes.items() if name.startswith('dependencies/llama-cpp/')})
            office_hashes = add_libreoffice(archive, office_root, replace_vcrt=True) if office_root else {}
            if args.no_chromium:
                chromium_hashes = {}
            elif args.chromium_dir:
                chromium_hashes = add_chromium(archive, args.chromium_dir)
            else:
                with tempfile.TemporaryDirectory(prefix='waypoint-browser-', dir=REPO / 'target') as browser_stage:
                    chromium_hashes = add_chromium(archive, provision_chromium(Path(browser_stage), args.chromium_archive))
            if not with_ollama:
                ollama_hashes = {}
            elif args.ollama_from_package:
                ollama_hashes = add_ollama_from_package(
                    archive, args.ollama_from_package, args.ollama_package_sha256, provisioned_vcrt=vcrt_hashes)
            else:
                ollama_hashes = add_ollama_runtime(archive, args.ollama_archive_dir)
            office_hashes.update({name: value for name, value in vcrt_hashes.items() if name.startswith('dependencies/libreoffice/')})
            ollama_hashes.update({name: value for name, value in vcrt_hashes.items() if name.startswith('dependencies/ollama/')})
            vcrt_hashes = {name: value for name, value in vcrt_hashes.items() if '/' not in name}
            runtime_hashes = {}
            for info in archive.infolist():
                if info.filename.startswith('app/dependencies/python/'):
                    digest_runtime = hashlib.sha256()
                    with archive.open(info) as runtime_file:
                        while chunk := runtime_file.read(1024 * 1024):
                            digest_runtime.update(chunk)
                    runtime_hashes[info.filename.removeprefix('app/')] = digest_runtime.hexdigest()
            add(REPO/'apps/web_app/scripts/install-package.ps1','install.ps1')
            add(REPO/'apps/web_app/README.md','app/README.md')
            add(REPO/'docs/WEB_PROTOTYPE_CHECKPOINT.md','app/docs/WEB_PROTOTYPE_CHECKPOINT.md')
            add(receipt_path,'app/build-receipt.json')
            add(REPO/'LICENSE','app/licenses/waypoint-LICENSE')
            add(REPO/'docs/SQLCIPHER_LICENSE.txt','app/licenses/sqlcipher-LICENSE.txt')
            add(openssl_license,'app/licenses/openssl-LICENSE.txt')
            inventory=[]
            for (name,version),(license_expr,files) in sorted(packages.items()):
                for index,path in enumerate(files): add(path,f'app/licenses/crates/{name}-{version}/{index}-{path.name}')
                entry = {'name':name,'version':version,'license':license_expr,'files':len(files)}
                if (name,version) == ('selectors','0.41.0'):
                    entry['source_archive'] = 'https://static.crates.io/crates/selectors/selectors-0.41.0.crate'
                    entry['source_revision'] = 'https://github.com/servo/stylo/tree/34d25f741765a0bdb894f8271852e633299352d8/selectors'
                inventory.append(entry)
            archive.writestr('app/licenses/dependencies.json',json.dumps(inventory,indent=2))
            archive.writestr('app/package-manifest.json',json.dumps({'profile':profile,'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'openssl_dll':dlls[0].name,'openssl_sha256':hashlib.sha256(dlls[0].read_bytes()).hexdigest(),'static_crt_requested':receipt.get('static_crt_requested') is True,'python_files':runtime_hashes,'libreoffice_files':office_hashes,'ollama_files':ollama_hashes,'llama_cpp_files':llama_hashes,'chromium_files':chromium_hashes,'vcrt_files':vcrt_hashes,'note':'Prototype bundle. Website interactions can transmit or submit data; do not interact with real forms when an application must not be sent.'},indent=2))
            office_note = 'LibreOffice is bundled.' if office_hashes else 'LibreOffice is not bundled and needs separate setup for document conversion.'
            ollama_note = 'The Ollama comparison runtime is bundled. ' if ollama_hashes else ''
            llama_note = 'The private llama.cpp server is bundled.' if llama_hashes else 'The private llama.cpp server is available from Settings.'
            browser_note = 'The application browser is bundled.' if chromium_hashes else 'Browser bundling was explicitly disabled; browser features need a compatible browser.'
            archive.writestr(
                'INSTALL.txt',
                'Extract the entire archive. On Windows, run install.ps1 in PowerShell for a per-user copy, '
                'or launch app/SmartJobseeker.exe directly.\n\n'
                'To repair, use install.ps1 from the original package with -InstallDirectory and -Repair.\n'
                'To upgrade, exit Smart Jobseeker. Run install.ps1 from the new package with -InstallDirectory '
                'and -UpgradeFrom pointing to the folder containing the previous package installer. '
                'The upgrade retains the previous program files and keeps the current workspace path.\n'
                'To recover an interrupted replacement, run install.ps1 from the previous package with '
                '-InstallDirectory and -RestoreFrom pointing to the adjacent recovery folder. '
                'The installation path must be free.\n'
                'To uninstall, exit Smart Jobseeker and use install.ps1 from the original package with '
                '-InstallDirectory and -Uninstall. The workspace and previous recovery copies are preserved. '
                'If removal is interrupted, repeat the same command.\n\n'
                f'Python and PDF libraries are included. {office_note} {llama_note} {ollama_note}{browser_note} '
                'Microsoft C++ runtime DLLs are included beside their consumers. See app/README.md.\n',
            )
    except BaseException:
        if created and output.is_file(): output.unlink()
        raise
    finally:
        if office_stage is not None:
            target_dir = (REPO / 'target').resolve()
            resolved_stage = office_stage.resolve(strict=True)
            if (resolved_stage != office_stage or resolved_stage.parent != target_dir
                or not resolved_stage.name.startswith('waypoint-office-')):
                raise ValueError('Refusing to remove an unexpected converter staging directory')
            shutil.rmtree(resolved_stage)
    print(f'Created {output} with {len(packages)} dependency license inventories.')

if __name__ == '__main__':
    try: main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f'Packaging failed: {error}',file=sys.stderr);sys.exit(1)
