"""Compatibility alias for brain.development.modification_commands."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.development.modification_commands")
