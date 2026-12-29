import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from brain import native_gui_bridge as bridge


class VoiceSettingsTests(unittest.TestCase):
    def test_round_trip_and_defaults(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "voice.json"
            with patch.object(bridge, "voice_settings_path", return_value=path):
                self.assertEqual(bridge.restore_voice_parameters(), (1.0, 1.0))
                bridge.save_voice_parameters(1.25, 0.4)
                self.assertEqual(bridge.restore_voice_parameters(), (1.25, 0.4))
                self.assertEqual(json.loads(path.read_text())["version"], 1)

    def test_invalid_values_fall_back(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "voice.json"
            with patch.object(bridge, "voice_settings_path", return_value=path):
                for speed, volume in [(True, 1), (3, 1), (1, -1), (float("nan"), 1)]:
                    path.write_text(json.dumps({"version": 1, "speed": speed, "volume": volume}))
                    self.assertEqual(bridge.restore_voice_parameters(), (1.0, 1.0))
                path.write_text(json.dumps({"version": True, "speed": 1, "volume": 1}))
                self.assertEqual(bridge.restore_voice_parameters(), (1.0, 1.0))
                path.write_text("{")
                self.assertEqual(bridge.restore_voice_parameters(), (1.0, 1.0))


if __name__ == "__main__":
    unittest.main()
