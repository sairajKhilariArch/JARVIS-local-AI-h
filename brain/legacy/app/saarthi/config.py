"""Compatibility alias for brain.app.saarthi.config."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.app.saarthi.config")
