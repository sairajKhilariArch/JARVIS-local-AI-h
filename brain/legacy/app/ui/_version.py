"""The app version comes from Git tags. No version file to edit.

The nearest version tag is the base. Each later commit raises the last
number by one. Example: tag v4.0.0 and 5 commits give 4.0.5.

If Git is not present, or there is no version tag, the version is 4.0.0.
"""

import subprocess

FALLBACK = "4.0.0"


def _read_version():
    try:
        out = subprocess.run(
            ["git", "describe", "--tags", "--long", "--match", "v[0-9]*"],
            capture_output=True, text=True, timeout=5,
        )
    except Exception:
        return FALLBACK
    if out.returncode != 0:
        return FALLBACK

    text = (out.stdout or "").strip()
    # Example: v4.0.0-5-gabc1234
    parts = text.rsplit("-", 2)
    if len(parts) != 3:
        return FALLBACK

    tag = parts[0].lstrip("v")
    try:
        major, minor, patch = (int(piece) for piece in tag.split("."))
        count = int(parts[1])
    except ValueError:
        return FALLBACK

    return f"{major}.{minor}.{patch + count}"


APP_VERSION = _read_version()
