"""Compatibility alias for brain.speech.continuous_listener."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.speech.continuous_listener")
