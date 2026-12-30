"""Compatibility alias for brain.monitoring.commands."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.monitoring.commands")
