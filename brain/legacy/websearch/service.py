"""Compatibility alias for brain.websearch.service."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.websearch.service")
