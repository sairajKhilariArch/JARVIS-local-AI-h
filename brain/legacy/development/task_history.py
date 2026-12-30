"""Compatibility alias for brain.development.task_history."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.development.task_history")
