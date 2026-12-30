"""Compatibility alias for brain.mcp_host.toolset."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.mcp_host.toolset")
