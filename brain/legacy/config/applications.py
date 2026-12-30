"""Compatibility alias for the canonical brain.config.applications module."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.config.applications")
