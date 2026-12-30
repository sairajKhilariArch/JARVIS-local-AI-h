"""Compatibility alias for the canonical brain.tools.selection module."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.tools.selection")
