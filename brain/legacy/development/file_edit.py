"""Compatibility alias for brain.development.file_edit."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.development.file_edit")
