"""Compatibility alias for brain.agents.file_analysis_agent."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.agents.file_analysis_agent")
