"""The provider qualifier verifies the app's saved observation format."""

from contextlib import contextmanager
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]), *sys.path]):
    import qualify_jobicy_live as qualification


class JobicyQualificationTests(unittest.TestCase):
    def test_native_observations_reopen_when_the_listing_age_advances(self):
        observations = ("open", "closed", "unknown")
        requested = []
        checked = False
        age = 0

        def request(route, data=None, *, method="POST"):
            nonlocal checked, age
            requested.append(route)
            if route in ("/api/discover/start", "/api/jobicy-status/start"):
                return {"task_id": "fixture", "listings": 3}
            if route == "/api/discover/status":
                coverage = {"sources": [{"state": "ok", "results": 3}]}
                return {"status": "complete", "cancelled": False, "history": [{"coverage": coverage}]}
            if route == "/api/jobicy-status/poll":
                checked = True
                return {"status": "complete", "listings": 3, "updated": 3}
            self.assertEqual((route, method), ("/api/state", "GET"))
            age += 1
            return {"jobs": [{
                "job": {"id": f"fixture-{index}", "source": "jobicy"},
                "jobicy_status_supported": True,
                "jobicy_status": {"status": status, "checked_at": 200} if checked else None,
                "observation": {"status": "recent", "age_seconds": age},
            } for index, status in enumerate(observations)]}

        @contextmanager
        def owned_app(_executable, _scratch, _env, label, exits, _routes):
            yield request
            exits[label] = {"app_exit_code": 0, "workspace_listener_closed": True}

        receipt = {"teardown": {}}
        with TemporaryDirectory() as folder, patch.object(qualification, "headless_workspace", owned_app):
            qualification.qualify("fixture", Path(folder), receipt)
        self.assertEqual(receipt["observations"], dict.fromkeys(observations, 1))
        self.assertEqual(set(receipt["teardown"]), {"search", "reopen"})
        self.assertEqual(requested.count("/api/jobicy-status/start"), 1)


if __name__ == "__main__":
    unittest.main()
