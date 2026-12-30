"""Compatibility alias for brain.development.workflow_commands."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.development.workflow_commands")
