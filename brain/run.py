"""Launch the full JARVIS desktop application.

This starts the original app: the Qt window, the HUD, the voice system,
LM Studio, the computer tools and Saarthi. All of that code lives in
brain/legacy/ and is unchanged.

Run with:
    python brain/run.py
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from brain.legacy_bootstrap import install  # noqa: E402

install()

from app.main import main  # noqa: E402


if __name__ == "__main__":
    raise SystemExit(main())