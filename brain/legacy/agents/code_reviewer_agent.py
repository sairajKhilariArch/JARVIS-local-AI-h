"""Compatibility alias for brain.agents.code_reviewer_agent."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.agents.code_reviewer_agent")
