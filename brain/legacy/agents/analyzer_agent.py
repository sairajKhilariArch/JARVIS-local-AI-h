"""Compatibility alias for brain.agents.analyzer_agent."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.agents.analyzer_agent")
