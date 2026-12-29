"""Local-only Saarthi connectivity probe. No task or file operations."""
from urllib.parse import urlsplit
import requests

def probe(base_url, health_path="/health", ca_bundle=True, timeout=3):
    url = urlsplit(base_url)
    if url.scheme != "https" or url.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError("Saarthi endpoint must be loopback HTTPS")
    if url.username or url.password or url.query or url.fragment:
        raise ValueError("Credentials and query strings are not accepted")
    if not health_path.startswith("/") or health_path.startswith("//"):
        raise ValueError("Health path must be an absolute path")
    session = requests.Session()
    session.trust_env = False
    with session:
        response = session.get(base_url.rstrip("/") + health_path,
                               timeout=timeout, verify=ca_bundle,
                               allow_redirects=False)
        return {"reachable": True, "status": response.status_code}
