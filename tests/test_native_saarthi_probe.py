"""Security regression tests for the local Saarthi health probe."""
import unittest
from unittest.mock import patch
from brain.native_saarthi_probe import probe

class ProbeTests(unittest.TestCase):
    def test_rejects_non_loopback_or_plain_http(self):
        for url in ("http://localhost:8766", "https://example.com", "https://127.0.0.2"):
            with self.subTest(url=url), self.assertRaises(ValueError):
                probe(url)

    def test_invalid_timeouts_fail_before_network(self):
        for timeout in (0, -1, 31, True, "3", None):
            with self.subTest(timeout=timeout), patch("brain.native_saarthi_probe.requests.Session") as session:
                with self.assertRaises(ValueError):
                    probe("https://localhost:8766", timeout=timeout)
                session.assert_not_called()

    def test_rejects_redirect_style_path(self):
        with self.assertRaises(ValueError):
            probe("https://localhost:8766", "//example.com")

    def test_loopback_probe_does_not_follow_redirects_or_use_proxy_env(self):
        with patch("brain.native_saarthi_probe.requests.Session") as factory:
            session = factory.return_value
            session.__enter__.return_value = session
            session.get.return_value.status_code = 302
            result = probe("https://localhost:8766")
            self.assertFalse(session.trust_env)
            session.get.assert_called_once_with("https://localhost:8766/api/host/v1/health",
                timeout=3, verify=True, allow_redirects=False)
            self.assertEqual(result["status"], 302)
            self.assertFalse(result["healthy"])
