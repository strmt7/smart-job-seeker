import base64
import hashlib
from pathlib import Path
from runpy import run_path
import tempfile
import unittest
from zipfile import ZipFile, ZipInfo

from tools import assemble_windows_rocm_candidate as candidate


class WindowsRocmCandidateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.packager = run_path(str(candidate.SCRIPTS / "package-windows.py"))
        cls.setup = run_path(str(candidate.SCRIPTS / "runtime-setup.py"))

    def setUp(self):
        stage = tempfile.TemporaryDirectory()
        self.addCleanup(stage.cleanup)
        self.root = Path(stage.name)
        self.output = self.root / "output"
        self.sink = self.setup["DirectoryArchive"](
            self.output, self.packager["check_windows_bundle_path"]
        )

    def wheel(self, record_hash=None, extra=None):
        archive = self.root / "sample.whl"
        payload = b"fixture runtime bytes"
        sha = hashlib.sha256(payload)
        record_hash = record_hash or base64.urlsafe_b64encode(sha.digest()).rstrip(b"=").decode()
        path = "_rocm/bin/fixture.dll"
        record = "sample.dist-info/RECORD"
        with ZipFile(archive, "w") as output:
            output.writestr(path, payload)
            if extra:
                output.writestr(*extra)
            output.writestr(record, f"{path},sha256={record_hash},{len(payload)}\n{record},,\n")
        return {
            "filename": archive.name,
            "bytes": archive.stat().st_size,
            "sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
            "max_unpacked_bytes": 4096,
            "prefix": "_rocm/bin/",
            "record": record,
            "files": ["fixture.dll"],
        }, sha.hexdigest()

    def extract(self, spec):
        return candidate.extract_archive(self.packager, self.sink, self.root, spec, self.root)

    def test_stages_the_pinned_wheel_member_and_verifies_readback(self):
        spec, sha = self.wheel()
        relative = candidate.RUNTIME + "fixture.dll"
        hashes = self.extract(spec)
        self.assertEqual(hashes, {relative: sha})
        self.setup["verify_inventory"](self.output, hashes)
        staged = self.output / "app" / relative
        staged.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "readback differs"):
            self.setup["verify_inventory"](self.output, hashes)

    def test_refuses_a_wheel_with_different_bytes_before_extraction(self):
        spec, _ = self.wheel()
        spec["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "pinned size and SHA-256"):
            self.extract(spec)
        self.assertFalse(self.output.exists())

    def test_rejects_an_authenticated_wheel_with_an_inconsistent_record(self):
        spec, _ = self.wheel(record_hash="different")
        with self.assertRaisesRegex(ValueError, "differs from its RECORD"):
            self.extract(spec)

    def test_stages_pinned_notices_in_their_source_folders(self):
        notices = {
            "projects/fixture/LICENSE": b"library notice",
            "rocm-systems/LICENSE": b"systems notice",
            "zstd/LICENSE": b"decompression notice",
        }
        for name, data in notices.items():
            (self.root / name.replace("/", "-")).write_bytes(data)
        pins = {name: {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
                for name, data in notices.items()}
        source = {
            "rocm_libraries_commit": "library-source",
            "files": {"projects/fixture/LICENSE": pins["projects/fixture/LICENSE"]},
            "additional_sources": {
                "ROCm/rocm-systems": {"commit": "systems-source", "files": {"LICENSE": pins["rocm-systems/LICENSE"]}},
                "facebook/zstd": {"commit": "zstd-source", "files": {"LICENSE": pins["zstd/LICENSE"]}},
            },
        }
        hashes = candidate.stage_notices(self.sink, source, self.root)
        self.assertEqual(hashes, {f"licenses/ROCm/{name}": pin["sha256"] for name, pin in pins.items()})
        self.setup["verify_inventory"](self.output, hashes)

    def test_rejects_case_collisions_and_link_members_before_extracting(self):
        for member in ("_rocm/BIN/FIXTURE.dll", ZipInfo("_rocm/bin/also.dll")):
            with self.subTest(member=member):
                if isinstance(member, ZipInfo):
                    member.create_system = 3
                    member.external_attr = 0o120777 << 16
                spec, _ = self.wheel(extra=(member, b"redirected"))
                with self.assertRaisesRegex(ValueError, "Unsupported|unsupported"):
                    self.extract(spec)
                self.assertFalse(self.output.exists())


if __name__ == "__main__":
    unittest.main()
