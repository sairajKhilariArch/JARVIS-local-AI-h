"""Compatibility alias for brain.agents.session_search_agent."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.agents.session_search_agent")
