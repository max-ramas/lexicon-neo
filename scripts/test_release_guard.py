"""Safety checks for repeated release runs; no network or credentials needed."""
import importlib.util
import io
import sys
from pathlib import Path
import unittest
from unittest.mock import patch
from urllib.error import HTTPError, URLError

sys.dont_write_bytecode = True

spec = importlib.util.spec_from_file_location(
    "release_guard", Path(__file__).with_name("check-release-available.py")
)
guard = importlib.util.module_from_spec(spec)
spec.loader.exec_module(guard)


class ReleaseGuardTests(unittest.TestCase):
    def test_only_missing_release_allows_publication(self):
        missing = HTTPError("https://api.github.com", 404, "not found", {}, None)
        with patch.object(guard, "urlopen", side_effect=missing):
            guard.require_unused_release("max-ramas/lexicon-neo", "v0.4.2", "test")

    def test_existing_release_is_refused(self):
        with patch.object(guard, "urlopen", return_value=io.BytesIO(b"{}")):
            with self.assertRaisesRegex(RuntimeError, "already exists"):
                guard.require_unused_release("max-ramas/lexicon-neo", "v0.4.1", "test")

    def test_api_errors_and_network_fail_closed(self):
        for error in [HTTPError("https://api.github.com", 403, "denied", {}, None),
                      HTTPError("https://api.github.com", 503, "unavailable", {}, None),
                      URLError("offline")]:
            with self.subTest(error=error), patch.object(guard, "urlopen", side_effect=error):
                with self.assertRaises((RuntimeError, OSError)):
                    guard.require_unused_release("max-ramas/lexicon-neo", "v0.4.2", "test")


if __name__ == "__main__":
    unittest.main()
