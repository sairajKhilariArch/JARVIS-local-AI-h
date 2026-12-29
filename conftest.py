"""Make the project and the legacy app importable in tests.

The old code uses flat imports such as ``app.ui.qt_window`` and
``computer_control.files``. It lives in brain/legacy/, so that folder must
be on sys.path for its tests to run.
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LEGACY = ROOT / "brain" / "legacy"

for path in (str(LEGACY), str(ROOT)):
    if path not in sys.path:
        sys.path.insert(0, path)