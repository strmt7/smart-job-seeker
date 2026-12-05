"""Private runtime repair using the same pinned distributions as packaging.

Executed by the native app with its own Python in a bounded hidden Windows job.
Only the native caller creates this fresh, private source/staging tree.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


class DirectoryArchive:
    """Stream the packager's validated archive members directly into a fresh tree."""
    def __init__(self, root, check_path, relative_prefix=''):
        """Initialize a new staged archive sink with a validated path policy.

        Args:
            root: Fresh staged output directory.
            check_path: Package member path validation callable.
            relative_prefix: Optional component path prefix removed during staging.

        Returns:
            None; initializes the new inventory and ownership state.
        """
        self.root = root
        self.check_path = check_path
        self.relative_prefix = relative_prefix
        self.NameToInfo = {}
        self.seen = set()

    def namelist(self):
        """List the original package member names admitted by this sink.

        Returns:
            List of names in insertion order.
        """
        return list(self.NameToInfo)

    def destination(self, name):
        """Admit a new app member and resolve its staged destination.

        Args:
            name: Original package member name.

        Returns:
            Staged destination Path after recording the member.

        Raises:
            ValueError: Invalid path, repeated member or inventory limit.
        """
        if not name.startswith('app/'):
            raise ValueError('Runtime output must stay inside its app directory')
        path = 'app/' + name.removeprefix('app/').removeprefix(self.relative_prefix)
        self.check_path(path, self.seen, 'runtime')
        if len(self.seen) > 50000:
            raise ValueError('Runtime inventory exceeds its entry limit')
        destination = self.root / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        self.NameToInfo[name] = True
        return destination

    def open(self, name, mode='w', **_options):
        """Open a newly admitted staged member for exclusive binary write.

        Args:
            name: Original package member name.
            mode: Only the archive write mode is supported.
            _options: Unused archive-compatible options.

        Returns:
            Owned binary stream; caller closes it.

        Raises:
            ValueError: Unsupported mode or path.
            OSError: Exclusive creation failed.
        """
        if mode != 'w':
            raise ValueError('Runtime sink only supports new writes')
        return self.destination(name).open('xb')

    def write(self, source, name):
        """Stream a local file into a newly admitted staged member.

        Args:
            source: Existing source file.
            name: Intended package member name.

        Returns:
            None; writes the new member.

        Raises:
            OSError: Source read or destination write failed.
        """
        with Path(source).open('rb') as src, self.open(name) as dest:
            shutil.copyfileobj(src, dest, length=1024 * 1024)

    def writestr(self, name, data):
        """Write supplied bytes into a newly admitted staged member.

        Args:
            name: Intended package member name.
            data: Member content bytes.

        Returns:
            None; writes the new member.

        Raises:
            OSError: Destination write failed.
        """
        with self.open(name) as dest:
            dest.write(data)


def digest(path):
    """Return the SHA-256 hex digest of one ordinary runtime file.

    Args:
        path: Path to the existing file.

    Returns:
        Lowercase SHA-256 text.

    Raises:
        OSError: The file could not be read.
    """
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def verify_inventory(output, hashes):
    """Verify the complete staged app inventory and read back every file.

    Args:
        output: Fresh output directory containing app/.
        hashes: Mapping of relative app paths to expected SHA-256 digests.

    Returns:
        None; no inventory is published here.

    Raises:
        ValueError: Inventory is missing, oversized, unmatched or changed.
        OSError: Readback could not finish.
    """
    if not hashes or len(hashes) > 50000:
        raise ValueError('Runtime inventory is empty or too large')
    actual = {p.relative_to(output / 'app').as_posix()
              for p in (output / 'app').rglob('*') if p.is_file()}
    if actual != set(hashes):
        raise ValueError('Runtime output differs from its complete inventory')
    for relative, expected in hashes.items():
        path = output / 'app' / relative
        if path.is_symlink() or not path.is_file() or digest(path) != expected:
            raise ValueError('Runtime readback differs from its verified inventory')


def probe(binary, tool, stage):
    """Run the staged Windows runtime version check with a separate profile.

    Args:
        binary: Staged executable path.
        tool: Browser, office or llama-cpp component name.
        stage: Private staging directory for probe profiles.

    Returns:
        Bounded version text from a successful process exit.

    Raises:
        ValueError: The process or its bounded version receipt is invalid.
        subprocess.TimeoutExpired: Version check exceeded 30 seconds.
    """
    environment = os.environ.copy()
    profile = stage / 'probe-profile'
    for name, relative in {'USERPROFILE':'user', 'APPDATA':'roaming', 'LOCALAPPDATA':'local',
                           'TEMP':'temp', 'TMP':'temp'}.items():
        directory = profile / relative
        directory.mkdir(parents=True, exist_ok=True)
        environment[name] = str(directory)
    if tool == 'llama-cpp':
        environment = {key: value for key, value in environment.items()
                       if key.upper() in {'SYSTEMROOT', 'WINDIR', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'TEMP', 'TMP'}}
    args = [str(binary), '--version']
    if tool == 'office':
        args = [str(binary), '-env:UserInstallation=' + (stage / 'office-profile').as_uri(),
                '--headless', '--version']
    completed = subprocess.run(args, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, timeout=30,
                               env=environment,
                               creationflags=subprocess.CREATE_NO_WINDOW, check=False)
    if completed.returncode:
        raise ValueError(f'The private {tool} runtime version check exited with 0x{completed.returncode & 0xffffffff:08x}')
    if not completed.stdout or len(completed.stdout) > 16000:
        raise ValueError('The private runtime did not pass its version check')
    return completed.stdout.decode('utf-8', errors='replace').strip()[:1000]


def install(package, tool, stage):
    """Stage and verify a pinned runtime component without overwriting an installation.

    Args:
        package: Loaded packaging module with pinned component providers.
        tool: Component to prepare (browser, office or llama-cpp).
        stage: Fresh private staging directory.

    Returns:
        Tool, relative executable path, version and verified inventory count.

    Raises:
        ValueError: Unknown component, insufficient space, invalid inventory or check failure.
        OSError: Staging or readback failed.
    """
    required_sizes = {'browser': 2, 'office': 4, 'llama-cpp': 1}
    if tool not in required_sizes:
        raise ValueError('Unknown runtime component')
    required = required_sizes[tool] * 1024**3
    if shutil.disk_usage(stage).free < required:
        raise ValueError(f'At least {required // 1024**3} GiB free disk space is required')
    output = stage / 'output'
    output.mkdir()  # Never reuse or overwrite an existing installation.
    # LibreOffice resolves other resources relative to its executable. Keep
    # the private repair path short for both its probe and normal operation.
    relative_prefix = 'dependencies/libreoffice/' if tool == 'office' else ''
    sink = DirectoryArchive(output, package.check_windows_bundle_path, relative_prefix)
    work = stage / 'work'
    work.mkdir()
    if tool == 'browser':
        engine = package.provision_chromium(work)
        hashes = package.add_chromium(sink, engine)
        relative = 'dependencies/chromium/chrome-headless-shell.exe'
    else:
        if tool == 'office':
            office = package.provision_libreoffice(work)
            hashes = package.add_libreoffice(sink, office, replace_vcrt=True)
            relative = 'program/soffice.com'
        else:
            hashes = package.add_llama_cpp(sink, work)
            relative = 'dependencies/llama-cpp/llama-server.exe'
        runtime = package.provision_vcrt(work)
        hashes.update(package.add_vcrt(sink, runtime, with_office=tool == 'office',
                                      with_llama_cpp=tool == 'llama-cpp'))
        hashes['licenses/MSVC_RUNTIME_LICENSE.docx'] = package.RUNTIME_CATALOG['msvc']['license']['sha256']
    if relative_prefix:
        hashes = {name.removeprefix(relative_prefix): digest for name, digest in hashes.items()}
    verify_inventory(output, hashes)
    version = probe(output / 'app' / relative, tool, stage)
    if tool == 'llama-cpp':
        spec = package.RUNTIME_CATALOG['llama_cpp']
        if f"(build {spec['version'][1:]}, commit {spec['commit'][:9]})" not in version:
            raise ValueError('The verified llama.cpp server reported an unexpected build')
    (output / 'inventory.json').write_text(json.dumps({'tool': tool, 'files': hashes,
                                                     'version': version}), encoding='utf-8')
    return {'tool': tool, 'relative': relative, 'version': version, 'files': len(hashes)}


def main():
    """Parse the runtime component and write its bounded staged-result receipt.

    Returns:
        None on success.

    Raises:
        SystemExit: Invalid arguments, unsupported host or repair failure.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('tool', choices=['browser', 'office', 'llama-cpp'])
    args = parser.parse_args()
    stage = Path(__file__).resolve().parents[3]
    report = stage / 'result.json'
    try:
        if sys.platform != 'win32':
            raise ValueError('Runtime provisioning supports Windows x64 only')
        source = Path(__file__).with_name('package-windows.py')
        spec = importlib.util.spec_from_file_location('smart_jobseeker_package', source)
        package = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(package)
        result = install(package, args.tool, stage)
        report.write_text(json.dumps({'ok': True, 'result': result}), encoding='utf-8')
    except Exception as error:
        report.write_text(json.dumps({'ok': False, 'error': str(error)[:2000]}), encoding='utf-8')
        raise SystemExit(1)


if __name__ == '__main__':
    main()
