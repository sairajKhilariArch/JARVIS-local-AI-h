"""Compatibility alias for brain.tasks.understand."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.tasks.understand")
