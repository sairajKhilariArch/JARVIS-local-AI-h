"""Local-only Saarthi connectivity probe. No task or file operations."""
from urllib.parse import urlsplit
import requests

def probe(base_url, health_path="/api/host/v1/health", ca_bundle=True, timeout=3):
    if isinstance(timeout, bool) or not isinstance(timeout, (int, float)) or not 0 < timeout <= 30:
        raise ValueError("Timeout must be between 0 and 30 seconds")
    url = urlsplit(base_url)
    if url.scheme != "https" or url.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError("Saarthi endpoint must be loopback HTTPS")
    if url.username or url.password or url.query or url.fragment:
        raise ValueError("Credentials and query strings are not accepted")
    if not isinstance(health_path, str) or not health_path.startswith("/") or health_path.startswith("//") or any(c in health_path for c in "?#\\\\\r\n"):
        raise ValueError("Health path must be a safe absolute path without query or fragment")
    session = requests.Session()
    session.trust_env = False  # Never route local traffic through environment proxies
    with session:
        response = session.get(base_url.rstrip("/") + health_path,
                               timeout=timeout, verify=ca_bundle,
                               allow_redirects=False)
        return {"reachable": True, "status": response.status_code, "healthy": response.status_code == 200}
