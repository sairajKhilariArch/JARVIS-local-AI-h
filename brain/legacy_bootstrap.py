"""Make the legacy app importable with one module identity.

The old code lives in brain/legacy/ and used flat imports such as
``tools.registry``. Part of it was later changed to ``brain.legacy.tools``.
Python would then load two copies of the same module, and isinstance
checks across them fail.

This module puts brain/legacy/ on sys.path and installs a small finder
that maps every flat legacy name to the same module as ``brain.legacy.*``.
Both import styles then share one module object.
"""

import importlib
import importlib.abc
import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEGACY = ROOT / "brain" / "legacy"

LEGACY_PACKAGES = (
    "agents",
    "app",
    "computer_control",
    "config",
    "development",
    "language",
    "localcalendar",
    "maya_engine",
    "mcp_host",
    "memory",
    "monitoring",
    "news",
    "scripts",
    "speech",
    "tasks",
    "tools",
    "voice",
    "weather",
    "websearch",
    "website",
)


class _LegacyAliasFinder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    """Load ``tools.x`` and ``brain.legacy.tools.x`` as one module."""

    def find_spec(self, fullname, path=None, target=None):
        top = fullname.split(".")[0]
        if top not in LEGACY_PACKAGES:
            return None
        if fullname.startswith("brain."):
            return None
        return importlib.util.spec_from_loader(fullname, self)

    def create_module(self, spec):
        return importlib.import_module("brain.legacy." + spec.name)

    def exec_module(self, module):
        # The real module is already executed under its brain.legacy name.
        return None


def install():
    for entry in (str(LEGACY), str(ROOT)):
        if entry not in sys.path:
            sys.path.insert(0, entry)
    if not any(isinstance(item, _LegacyAliasFinder) for item in sys.meta_path):
        sys.meta_path.insert(0, _LegacyAliasFinder())
