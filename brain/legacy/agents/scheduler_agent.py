"""Compatibility alias for brain.agents.scheduler_agent."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.agents.scheduler_agent")
