import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch, Mock
from brain.native_screen import NativeScreen

class NativeComputerTests(unittest.TestCase):
    def test_unknown_action_rejected(self):
        with self.assertRaises(ValueError):
            NativeScreen().prepare_action("shell", {"command": "echo test"})

    def test_confirmation_one_time(self):
        screen = NativeScreen()
        token = screen.prepare_action("website", {"url": "https://example.com"})["token"]
        with patch("webbrowser.open", return_value=True) as opener:
            screen.resolve_action(token, True)
            with self.assertRaises(ValueError):
                screen.resolve_action(token, True)
        opener.assert_called_once()

    def test_rejection_never_executes(self):
        screen = NativeScreen()
        token = screen.prepare_action("keyboard_type", {"text": "hello"})["token"]
        self.assertTrue(screen.resolve_action(token, False)["cancelled"])
        with self.assertRaises(ValueError):
            screen.resolve_action(token, True)

    def test_invalid_scheme_never_opens(self):
        screen = NativeScreen()
        token = screen.prepare_action("website", {"url": "file:///secret"})["token"]
        with patch("webbrowser.open") as opener:
            with self.assertRaises(ValueError):
                screen.resolve_action(token, True)
        opener.assert_not_called()

    def test_local_vision_receives_validated_path(self):
        screen = NativeScreen()
        with tempfile.NamedTemporaryFile(suffix=".png") as f:
            path = Path(f.name)
            with patch.object(screen, "validate_image", return_value=path), patch("brain.legacy.app.vision.ScreenVisionService") as service, patch("brain.legacy.app.vision.VisionClient") as client:
                service.return_value.resolve_model.return_value = ("local-model", {})
                screen.analyse(path, "question")
                client.return_value.analyse.assert_called_once_with(path, question="question")
