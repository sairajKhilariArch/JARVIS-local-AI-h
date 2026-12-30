"""
Computer control for JARVIS: files, clipboard, windows, system, and the real
mouse, keyboard, screen and OCR tools.
"""

from brain.computer_control.clipboard_commands import ClipboardController
from brain.computer_control.computer_use import (
    ComputerUseAgent,
    ControlConfirmationRequired,
    build_computer_use_registry,
)
from brain.computer_control.control_commands import ControlController
from brain.computer_control.file_commands import FileController
from brain.computer_control.keyboard import KeyboardControl
from brain.computer_control.mouse import MouseControl
from brain.computer_control.ocr import OcrEngine
from brain.computer_control.screen import ScreenCapture
from brain.computer_control.system_commands import SystemController
from brain.computer_control.tools import ToolRegistry, default_registry
from brain.computer_control.window_commands import WindowController

__all__ = [
    "ClipboardController",
    "ComputerUseAgent",
    "ControlConfirmationRequired",
    "ControlController",
    "FileController",
    "KeyboardControl",
    "MouseControl",
    "OcrEngine",
    "ScreenCapture",
    "SystemController",
    "ToolRegistry",
    "WindowController",
    "build_computer_use_registry",
    "default_registry",
]
