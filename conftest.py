"""Make the project and the legacy app importable in tests.

The old code uses flat imports such as ``app.ui.qt_window`` and
``computer_control.files``. It lives in brain/legacy/, and part of it uses
``brain.legacy.*``. brain.legacy_bootstrap maps both styles to one module.
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from brain.legacy_bootstrap import install  # noqa: E402

install()