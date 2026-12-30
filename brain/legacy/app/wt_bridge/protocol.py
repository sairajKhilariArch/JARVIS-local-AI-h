"""Compatibility alias for brain.app.wt_bridge.protocol."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.app.wt_bridge.protocol")
