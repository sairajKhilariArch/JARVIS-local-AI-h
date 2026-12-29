import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from brain import native_gui_bridge as bridge


class AudioSettingsCleanupTests(unittest.TestCase):
    def test_write_failure_removes_temporary_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "audio.json"
            with patch.object(bridge, "audio_settings_path", return_value=path):
                with patch.object(bridge.os, "fsync", side_effect=OSError("simulated failure")):
                    with self.assertRaises(OSError):
                        bridge.save_audio_settings(1, 2)
                self.assertFalse(path.exists())
                self.assertEqual(list(root.iterdir()), [])

    def test_boolean_schema_version_is_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "audio.json"
            path.write_text('{"version": true, "input_device": 1, "output_device": 2}')
            with patch.object(bridge, "audio_settings_path", return_value=path):
                self.assertEqual(bridge.restore_audio_settings(None), (None, None))

    def test_replace_failure_preserves_existing_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "audio.json"
            path.write_text("previous")
            with patch.object(bridge, "audio_settings_path", return_value=path):
                with patch.object(bridge.os, "replace", side_effect=OSError("simulated failure")):
                    with self.assertRaises(OSError):
                        bridge.save_audio_settings(1, 2)
            self.assertEqual(path.read_text(), "previous")
            self.assertEqual(list(root.iterdir()), [path])
