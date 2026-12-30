"""Compatibility alias for brain.mcp_host.config."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.mcp_host.config")
