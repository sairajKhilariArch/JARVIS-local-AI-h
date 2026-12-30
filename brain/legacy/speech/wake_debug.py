"""Compatibility alias for brain.speech.wake_debug."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.speech.wake_debug")
