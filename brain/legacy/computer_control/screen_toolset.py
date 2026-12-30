"""Compatibility alias for brain.computer_control.screen_toolset."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.computer_control.screen_toolset")
