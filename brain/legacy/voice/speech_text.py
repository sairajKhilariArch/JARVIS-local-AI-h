"""Compatibility alias for brain.voice.speech_text."""

import importlib as _importlib
import sys as _sys

_sys.modules[__name__] = _importlib.import_module("brain.voice.speech_text")
