"""Compatibility alias for brain.app.saarthi.ui_model."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.app.saarthi.ui_model")
