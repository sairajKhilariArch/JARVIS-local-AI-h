import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch
from brain.native_screen import NativeScreen

class NativeScreenTests(unittest.TestCase):
    def test_capture_deleted_after_ocr(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "screen.png"
            path.touch()
            capture = Mock(path=path)
            with patch("brain.native_screen.ScreenCapture") as grab, patch("brain.native_screen.OcrEngine") as ocr:
                grab.return_value.capture.return_value = capture
                ocr.return_value.read.return_value = "visible text"
                result = NativeScreen().read()
            self.assertEqual(result["text"], "visible text")
            self.assertFalse(path.exists())

    def test_capture_deleted_when_ocr_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "screen.png"
            path.touch()
            with patch("brain.native_screen.ScreenCapture") as grab, patch("brain.native_screen.OcrEngine") as ocr:
                grab.return_value.capture.return_value = Mock(path=path)
                ocr.return_value.read.side_effect = RuntimeError()
                with self.assertRaises(RuntimeError):
                    NativeScreen().read()
            self.assertFalse(path.exists())

    def test_invalid_extension_rejected(self):
        with tempfile.NamedTemporaryFile(suffix=".txt") as f:
            with self.assertRaises(ValueError):
                NativeScreen.validate_image(f.name)
