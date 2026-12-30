"""Launch the canonical JARVIS desktop application.

This starts the Qt window, HUD, voice system, local model client, computer
tools, and Saarthi through packages under brain/.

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
