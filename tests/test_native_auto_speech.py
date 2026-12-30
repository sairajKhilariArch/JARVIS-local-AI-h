import json
import sys
import threading
import types
import unittest
from unittest.mock import patch
from brain import native_gui_bridge as bridge


class AutoSpeechTests(unittest.TestCase):
    def run_case(self, reply, enabled):
        events, spoken = [], []
        done = threading.Event()
        class Assistant:
            def ask(self, text, on_chunk, should_stop):
                on_chunk(reply)
                return reply
        class Speaker:
            def speak(self, text, stop_event=None):
                if stop_event is None:
                    raise AssertionError("missing cancellation event")
                spoken.append(text)
        module = types.ModuleType("brain.voice.speaker")
        module.Speaker = Speaker
        def emit(kind, **fields):
            events.append((kind, fields))
            if kind == "turn_done":
                done.set()
        def commands():
            yield json.dumps({"type":"user_text","text":"hello","auto_speak":enabled})
            if not done.wait(3):
                raise AssertionError("turn timed out")
            yield json.dumps({"type":"shutdown"})
        with patch.dict(sys.modules, {"brain.voice.speaker":module}), patch.object(bridge,"emit",side_effect=emit):
            bridge.main(Assistant(),commands())
        return events, spoken

    def test_opt_in_speaks_final_reply(self):
        events, spoken = self.run_case("Hello", True)
        self.assertEqual(spoken, ["Hello"])
        self.assertIn(("speak", {"text":"Hello"}), events)

    def test_default_text_mode_does_not_speak(self):
        _, spoken = self.run_case("Hello", False)
        self.assertEqual(spoken, [])

    def test_empty_reply_is_not_spoken(self):
        _, spoken = self.run_case("", True)
        self.assertEqual(spoken, [])
