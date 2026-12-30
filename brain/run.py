"""Launch the full JARVIS desktop application.

The application, Qt window, HUD, voice system and all tools now live in the
new brain packages.

Run with:
    python brain/run.py
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from brain.app.main import main  # noqa: E402


if __name__ == "__main__":
    raise SystemExit(main())
