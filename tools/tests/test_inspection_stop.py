"""A stopped field scan cannot count as a completed or unrelated preview."""
from contextlib import redirect_stderr
from copy import deepcopy
from io import StringIO
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import inspection_stop_case as case
import qualify_preparation_ui as prep


class InspectionStopTests(unittest.TestCase):
    def setUp(self):
        self.fixture = dict(job_id="job", copy_id="a" * 32, archive_inventory_sha256="b" * 64)
        self.task = "c" * 32
        self.running = dict(task_id=self.task, job_id="job", preview=True, status="running",
                            phase="checking_fields")
        self.stopped = dict(task_id=self.task, attempt_id=self.task, job_id="job",
                            status="cancelled", record_saved=True, kind="recorded_preview",
                            source_page=dict(attempt_id="a" * 32, inventory_sha256="b" * 64))

    def test_preview_uses_no_inputs_or_model(self):
        def request(route, payload):
            self.assertEqual(route, case.START)
            self.assertEqual(set(payload), {"id", "attempt_id", "operation_key"})
            self.assertEqual(payload["attempt_id"], self.fixture["copy_id"])
            self.assertEqual(payload["id"], "job")
            return {"task_id": self.task}

        self.assertEqual(case.begin(request, self.fixture), self.task)

    def test_stop_requires_the_bound_preview_in_the_inspection_phase(self):
        def observe(status):
            return case.wait(lambda *_: status, self.fixture, self.task, inspecting=True)

        self.assertEqual(observe(self.running), self.running)
        for edit in (dict(task_id="other"), dict(job_id="another"), dict(preview=False),
                     dict(preparation={"saved_contacts": True}), dict(status="complete")):
            with self.subTest(edit=edit), self.assertRaises(RuntimeError):
                observe(self.running | edit)
        with patch.object(case, "read_status", side_effect=[self.running | {"phase": "preview"},
                                                            self.stopped]), self.assertRaises(RuntimeError):
            observe(None)

    def test_reopened_record_requires_exact_identity_and_no_result(self):
        case.verify_stopped(self.stopped, self.fixture, self.task)
        for key, value in (("job_id", "another"), ("status", "complete"), ("record_saved", False),
                           ("attempt_id", self.fixture["copy_id"]), ("task_id", "other"),
                           ("kind", "copy"), ("result", {}), ("source_page.attempt_id", "other"),
                           ("source_page.inventory_sha256", "d" * 64)):
            changed = deepcopy(self.stopped)
            parent, _, name = key.rpartition(".")
            (changed[parent] if parent else changed)[name] = value
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                case.verify_stopped(changed, self.fixture, self.task)

    def test_recovery_checks_the_sample_and_exact_image(self):
        with TemporaryDirectory() as folder:
            record = Path(folder)
            image = record / "screenshots" / "0001.png"
            image.parent.mkdir()
            image.write_bytes(b"fixture")
            view = dict(fields=[dict(label="Office 1", control=dict(selector="#office-0"))],
                        field_count=130, omitted_fields=129, wall_count=0,
                        image=image.name, sha256=case.digest(image))
            case.verify_view(view, record)
            for edit in (dict(omitted_fields=0), dict(field_count=1), dict(wall_count=1),
                         dict(fields=[], omitted_fields=130), dict(image="../0001.png"),
                         dict(fields=[dict(label="Office 1", control=dict(selector="#office-1"))])):
                with self.subTest(edit=edit), self.assertRaises(RuntimeError):
                    case.verify_view(view | edit, record)
            image.write_bytes(b"changed")
            with self.assertRaises(RuntimeError):
                case.verify_view(view, record)

    def test_inspection_mode_cannot_start_model_or_use_external_inputs(self):
        for extra in (["--strata"], ["--strata-cancel"], ["--fixture", "another"],
                      ["--model-directory", "another"], ["--interrupt"]):
            args = ["qualify", "--inspection-stop", "--package", "fixture", *extra]
            with self.subTest(extra=extra), patch.object(sys, "argv", args), redirect_stderr(StringIO()), \
                    patch.object(prep, "native_paths") as launch, self.assertRaises(SystemExit) as error:
                prep.main()
            self.assertEqual(error.exception.code, 2)
            launch.assert_not_called()
