"""Stage a reviewed Windows ROCm qualification bundle without installing it."""
import argparse
import base64
import csv
import hashlib
import io
import json
from os.path import lexists
from pathlib import Path
from runpy import run_path
import shutil
import sys
import tempfile
from urllib.request import urlopen
from zipfile import BadZipFile


REPO = Path(__file__).resolve().parent.parent
SCRIPTS = REPO / "apps/web_app/scripts"
RECIPE = Path(__file__).with_name("windows-rocm-candidate.json")
RUNTIME = "dependencies/llama-cpp/"
COPY_BUFFER = 1024 * 1024


def archive_files(entries, check_path, label):
    """Index validated ordinary archive members for candidate assembly.

    Args:
        entries: Archive member inventory.
        check_path: Existing package path validator.
        label: Archive component label.

    Returns:
        Mapping of admitted member names to entries.

    Raises:
        ValueError: Archive member path or inventory is invalid.
    """
    seen, files = set(), {}
    for item in entries:
        kind = (item.external_attr >> 16) & 0o170000
        expected_kind = 0o040000 if item.is_dir() else 0o100000
        if item.flag_bits & 1 or kind not in (0, expected_kind):
            raise ValueError(f"{label} contains an unsupported archive member")
        name = item.filename.removesuffix("/") if item.is_dir() else item.filename
        check_path(name, seen, label)
        if not item.is_dir():
            files[name] = item
    return files


def wheel_records(archive, files, record_name):
    """Read the wheel's digest and size declarations without installing it."""
    if record_name not in files:
        raise ValueError("A pinned wheel is missing its RECORD")
    records = {}
    with io.TextIOWrapper(archive.open(files[record_name]), encoding="utf-8", newline="") as source:
        for row in csv.reader(source):
            if len(row) != 3 or row[0] in records or row[0] not in files:
                raise ValueError("A wheel RECORD row is invalid or duplicated")
            path, digest, size = row
            records[path] = (digest, size)
    return records


def selected_files(files, spec):
    """Yield the exact files and directory members selected by the pinned recipe.

    Args:
        files: Validated archive member mapping.
        spec: Pinned component selection recipe.

    Returns:
        Iterator of member/destination-name pairs.

    Raises:
        ValueError: Required recipe member is absent.
    """
    prefix = spec["prefix"]
    for name in spec["files"]:
        source = prefix + name
        if source not in files:
            raise ValueError(f"Pinned archive is missing {source}")
        yield files[source], name
    for source_dir, dest_dir in spec.get("directories", {}).items():
        source_prefix = prefix + source_dir
        selected = [(item, dest_dir + name.removeprefix(source_prefix))
                    for name, item in files.items() if name.startswith(source_prefix)]
        if not selected:
            raise ValueError(f"Pinned archive is missing {source_prefix}")
        yield from selected


def extract_archive(packager, sink, stage, spec, cache):
    """Stream the pinned selected archive members into the candidate sink.

    Args:
        packager: Existing pinned archive and validation helpers.
        sink: New candidate output sink.
        stage: Private work directory.
        spec: Pinned archive selection.
        cache: Optional verified source cache.

    Returns:
        Mapping of staged runtime paths to exact content digests.

    Raises:
        ValueError: Archive or retained wheel record differs.
    """
    label = spec["filename"]
    local = cache / label if cache is not None else None
    hashes = {}
    with packager["verified_runtime_zip"](stage, spec, local, label) as (archive, entries):
        files = archive_files(entries, packager["check_windows_bundle_path"], label)
        record_name = spec.get("record")
        records = wheel_records(archive, files, record_name) if record_name else None
        for item, name in selected_files(files, spec):
            destination = RUNTIME + name
            sha = hashlib.sha256()
            size = 0
            with archive.open(item) as source, sink.open("app/" + destination) as output:
                while chunk := source.read(COPY_BUFFER):
                    sha.update(chunk)
                    size += len(chunk)
                    output.write(chunk)
            if size != item.file_size:
                raise ValueError(f"Archive member length changed: {item.filename}")
            if records is not None:
                encoded = base64.urlsafe_b64encode(sha.digest()).rstrip(b"=").decode("ascii")
                if records.get(item.filename) != ("sha256=" + encoded, str(size)):
                    raise ValueError(f"Wheel member differs from its RECORD: {item.filename}")
            hashes[destination] = sha.hexdigest()
    return hashes


def stage_notices(sink, source, cache):
    """Stage the pinned component and source notices for the qualification candidate.

    Args:
        sink: New candidate output sink.
        source: Reviewed notice source recipe.
        cache: Optional local notice cache.

    Returns:
        Mapping of notice paths to verified content digests.

    Raises:
        ValueError: Pinned source notice differs.
    """
    groups = [("", "ROCm/rocm-libraries", source["rocm_libraries_commit"], source["files"])]
    for repository, component in source.get("additional_sources", {}).items():
        folder = repository.rsplit("/", 1)[-1] + "/"
        groups.append((folder, repository, component["commit"], component["files"]))

    hashes = {}
    for folder, repository, revision, files in groups:
        for name, pin in files.items():
            notice = folder + name
            url = f"https://raw.githubusercontent.com/{repository}/{revision}/{name}"
            stream = (cache / notice.replace("/", "-")).open("rb") if cache else urlopen(url, timeout=30)
            with stream:
                data = stream.read(pin["bytes"] + 1)
            digest = hashlib.sha256(data).hexdigest()
            if len(data) != pin["bytes"] or digest != pin["sha256"]:
                raise ValueError(f"ROCm source notice differs from the reviewed bytes: {notice}")
            relative = "licenses/ROCm/" + notice
            sink.writestr("app/" + relative, data)
            hashes[relative] = digest
    return hashes


def verify_runtime_inventory(output, hashes, expected):
    """Verify the staged qualification runtime against the expected complete inventory.

    Args:
        output: Candidate output directory.
        hashes: Recorded staged file digests.
        expected: Expected recipe file inventory.

    Returns:
        Observed verified runtime inventory.

    Raises:
        ValueError: Staged runtime differs.
    """
    files = {name.removeprefix(RUNTIME): sha for name, sha in hashes.items() if name.startswith(RUNTIME)}
    payload = json.dumps(files, sort_keys=True, separators=(",", ":")).encode()
    observed = {
        "files": len(files),
        "bytes": sum((output / "app" / RUNTIME / name).stat().st_size for name in files),
        "sha256": hashlib.sha256(payload).hexdigest(),
    }
    if observed != expected:
        raise ValueError("The staged ROCm runtime differs from the reviewed native inventory")
    return observed


def assemble(packager, setup, recipe, stage, output, caches, msvc_dir):
    """Assemble a private runtime qualification candidate from the reviewed pinned recipe.

    Args:
        packager: Packaging helper namespace.
        setup: Runtime setup helper namespace.
        recipe: Reviewed candidate recipe.
        stage: Private assembly work directory.
        output: New output directory.
        caches: Optional pinned source caches.
        msvc_dir: Optional verified local runtime source.

    Returns:
        Candidate assembly receipt, not GPU qualification or release evidence.

    Raises:
        ValueError: Component or candidate inventory fails verification.
    """
    sink = setup["DirectoryArchive"](output, packager["check_windows_bundle_path"])
    hashes = {}
    archives, notices = caches
    for archive in recipe["archives"]:
        hashes.update(extract_archive(packager, sink, stage, archive, archives))
    for name, pin in recipe["notice_source"]["core_wheel"]["files"].items():
        relative = RUNTIME + name
        if hashes.get(relative) != pin["sha256"] or (output / "app" / relative).stat().st_size != pin["bytes"]:
            raise ValueError(f"The staged ROCm component differs from the reviewed core wheel RECORD: {name}")
    license_text = (REPO / "docs/LLAMA_CPP_LICENSE.txt").read_bytes()
    digest = hashlib.sha256(license_text).hexdigest()
    if digest != recipe["llama_license_sha256"]:
        raise ValueError("The llama.cpp source license differs from the reviewed bytes")
    sink.writestr("app/" + RUNTIME + "LICENSE", license_text)
    hashes[RUNTIME + "LICENSE"] = digest
    hashes.update(packager["add_vcrt"](sink, msvc_dir, with_office=False, with_llama_cpp=True))
    catalog = packager["RUNTIME_CATALOG"]
    hashes["licenses/MSVC_RUNTIME_LICENSE.docx"] = catalog["msvc"]["license"]["sha256"]
    hashes.update(stage_notices(sink, recipe["notice_source"], notices))
    inventory = verify_runtime_inventory(output, hashes, recipe["runtime_inventory"])
    setup["verify_inventory"](output, hashes)
    return {
        "schema": 1,
        "scope": "qualification_candidate",
        **{key: recipe[key] for key in ("backend", "build", "commit", "rocm_version", "target", "notice_source")},
        "archives": {item["filename"]: item["sha256"] for item in recipe["archives"]},
        "runtime_inventory": inventory,
        "files": hashes,
    }


def main():
    """Parse the private candidate assembly inputs and retain its qualification receipt.

    Returns:
        None; does not qualify inference or publish a release.

    Raises:
        SystemExit: Invalid CLI arguments.
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path, help="New directory under this repo's target/")
    parser.add_argument("--msvc-dir", required=True, type=Path, help="App-local DLLs from the existing pinned Windows package")
    parser.add_argument("--archives", type=Path, help="Use the pinned filenames in this local cache")
    parser.add_argument("--notices", type=Path, help="Use the reviewed source notices in this local cache")
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error("This stage publishes Windows qualification bundles on Windows")
    target = (REPO / "target").resolve(strict=True)
    output = args.output.parent.resolve(strict=True) / args.output.name
    if not target.is_relative_to(REPO) or output == target or not output.is_relative_to(target) or lexists(output):
        parser.error("Choose a fresh output under target/")

    recipe_bytes = RECIPE.read_bytes()
    recipe = json.loads(recipe_bytes)
    if recipe.get("schema") != 1:
        raise ValueError("Unknown ROCm qualification recipe version")
    required = recipe["runtime_inventory"]["bytes"] + max(item["bytes"] for item in recipe["archives"])
    if shutil.disk_usage(output.parent).free < required:
        raise ValueError(f"The reviewed bundle and its archive staging need {required} available bytes")
    packager = run_path(str(SCRIPTS / "package-windows.py"))
    packager["check_windows_bundle_path"](output.name, set(), "ROCm output")
    setup = run_path(str(SCRIPTS / "runtime-setup.py"))
    with tempfile.TemporaryDirectory(prefix=".rocm-", dir=output.parent) as temp:
        stage = Path(temp)
        prepared = stage / "candidate"
        prepared.mkdir()
        report = assemble(packager, setup, recipe, stage, prepared, (args.archives, args.notices), args.msvc_dir)
        report["recipe_sha256"] = hashlib.sha256(recipe_bytes).hexdigest()
        (prepared / "candidate.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n",
                                                 encoding="utf-8")
        prepared.rename(output)
    print(json.dumps({key: report[key] for key in ("scope", "build", "target", "runtime_inventory")}))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, BadZipFile, csv.Error) as error:
        raise SystemExit(str(error)) from error
