"""Compatibility alias for brain.language.detector."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.language.detector")
