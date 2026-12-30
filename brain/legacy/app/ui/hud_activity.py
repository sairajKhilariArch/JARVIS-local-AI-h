"""Compatibility alias for brain.app.ui.hud_activity."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.app.ui.hud_activity")
