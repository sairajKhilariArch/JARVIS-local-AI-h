"""Regression tests for native bridge command handling."""
import json
import types
import subprocess
import sys
import threading
import unittest
from unittest.mock import patch

from brain import native_gui_bridge as bridge


class Assistant:
    def __init__(self):
        self.started = threading.Event()
        self.finished = threading.Event()

    def ask(self, text, on_chunk, should_stop):
        self.started.set()
        while not should_stop():
            self.finished.wait(0.01)
        return "cancelled"


class BridgeTests(unittest.TestCase):
    def run_turn(self, assistant):
        events = []
        done = threading.Event()
        def capture(kind, **fields):
            events.append((kind, fields))
            if kind == "turn_done":
                done.set()
        def commands():
            yield json.dumps({"type": "user_text", "text": "hello"})
            if not done.wait(2):
                raise RuntimeError("turn did not finish")
            yield json.dumps({"type": "shutdown"})
        with patch.object(bridge, "emit", side_effect=capture):
            bridge.main(assistant, commands())
        return events

    def test_audio_enumeration_preserves_indices_and_capabilities(self):
        sd = types.SimpleNamespace(query_devices=lambda: [
            {"name": "Mic", "max_input_channels": 1, "max_output_channels": 0},
            {"name": "Unused", "max_input_channels": 0, "max_output_channels": 0},
            {"name": "Speakers", "max_input_channels": 0, "max_output_channels": 2},
        ])
        with patch.dict(sys.modules, {"sounddevice": sd}):
            devices = bridge.enumerate_audio_devices(sd)
        self.assertEqual(devices, [
            {"index": 0, "name": "Mic", "input": True, "output": False},
            {"index": 2, "name": "Speakers", "input": False, "output": True},
        ])
        self.assertEqual(bridge.enumerate_audio_devices(types.SimpleNamespace(query_devices=lambda: [])), [])

    def test_audio_settings_roundtrip_and_unavailable_fallback(self):
        with bridge.tempfile.TemporaryDirectory() as directory:
            path = bridge.Path(directory) / "audio.json"
            sd = types.SimpleNamespace(check_input_settings=lambda **kw: None, check_output_settings=lambda **kw: None)
            with patch.object(bridge, "audio_settings_path", return_value=path):
                bridge.save_audio_settings(2, 5)
                self.assertEqual(bridge.restore_audio_settings(sd), (2, 5))
                def unavailable(**kwargs):
                    raise RuntimeError("disconnected")
                sd.check_input_settings = unavailable
                self.assertEqual(bridge.restore_audio_settings(sd), (None, 5))
                path.write_text("invalid", encoding="utf-8")
                self.assertEqual(bridge.restore_audio_settings(sd), (None, None))

    def test_low_confidence_voice_text_is_rejected(self):
        self.assertEqual(bridge.voice_text({"text": "noise", "confidence": "low"}), "")
        self.assertEqual(bridge.voice_text({"text": "noise", "low_confidence": True}), "")
        self.assertEqual(bridge.voice_text({"text": "hello", "confidence": "high"}), "hello")
        self.assertEqual(bridge.voice_text({"text": "namaste"}), "namaste")

    def test_multilingual_transcripts_preserve_original_script(self):
        samples = {
            "en": "Open the calculator",
            "hi": "कैलकुलेटर खोलो",
            "mr": "कॅल्क्युलेटर उघडा",
        }
        for language, text in samples.items():
            with self.subTest(language=language):
                self.assertEqual(bridge.voice_text({"text": text, "language": language, "confidence": "high"}), text)

    def test_continuous_voice_retries_and_exits_cleanly(self):
        events = []
        done = threading.Event()
        class Recorder:
            def record(self, *args, **kwargs):
                raise RuntimeError("fake microphone failure")
        class Recognizer:
            def transcribe(self, path):
                raise AssertionError("must not transcribe")
        recorder = types.ModuleType("brain.speech.recorder")
        recorder.VoiceRecorder = Recorder
        recognizer = types.ModuleType("brain.speech.recognizer")
        recognizer.SpeechRecognizer = Recognizer
        def capture(kind, **fields):
            events.append((kind, fields))
            if kind == "voice_done":
                done.set()
        def commands():
            yield json.dumps({"type": "continuous_start"})
            if not done.wait(5):
                raise RuntimeError("continuous worker timeout")
            yield json.dumps({"type": "shutdown"})
        with patch.dict(sys.modules, {"brain.speech.recorder": recorder, "brain.speech.recognizer": recognizer}), patch.object(bridge, "emit", side_effect=capture):
            bridge.main(Assistant(), commands())
        self.assertEqual(sum(kind == "status" and fields.get("text", "").startswith("Voice retry") for kind, fields in events), 3)
        self.assertEqual(sum(kind == "voice_done" for kind, _ in events), 1)
        self.assertIn(("status", {"text": "Continuous voice stopped"}), events)

    def test_speech_language_modes_roundtrip(self):
        from brain.config.settings import Settings
        events = []
        commands = [json.dumps({"type":"get_settings"}),
                    json.dumps({"type":"set_speech_language","language":"hi"}),
                    json.dumps({"type":"set_speech_language","language":"auto"}),
                    json.dumps({"type":"set_speech_language","language":"invalid"})]
        with patch.object(Settings, "SPEECH_AUTO_DETECT", True), patch.object(Settings, "SPEECH_DEFAULT_LANGUAGE", "en"), patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), commands)
        languages = [fields["speech_language"] for kind, fields in events if kind == "settings"]
        self.assertEqual(languages, ["auto", "hi", "auto"])
        self.assertIn(("error", {"text":"Unsupported speech language"}), events)

    def test_settings_reports_both_audio_devices(self):
        from brain.config.settings import Settings
        events = []
        with patch.object(Settings, "VOICE_INPUT_DEVICE", 2), patch.object(Settings, "VOICE_OUTPUT_DEVICE", 5), patch.object(bridge, "restore_audio_settings", return_value=(2, 5)), patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), [json.dumps({"type": "get_settings"})])
        settings = next(fields for kind, fields in events if kind == "settings")
        self.assertEqual(settings["input_device"], 2)
        self.assertEqual(settings["output_device"], 5)

    def test_memory_snapshot_is_explicit_and_read_only(self):
        class Memory:
            def __init__(self):
                self.reads = 0
            def list_all(self):
                self.reads += 1
                return "local fact"
        assistant = Assistant()
        assistant.memory = Memory()
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(assistant, [json.dumps({"type":"get_memory"})])
        self.assertEqual(assistant.memory.reads, 1)
        self.assertIn(("memory_snapshot", {"text":"local fact"}), events)

    def test_memory_preview_sanitizes_and_marks_truncation(self):
        assistant = Assistant()
        assistant.memory = type("Memory", (), {"list_all": lambda self: "a\x1b\x00" + "x" * 17000})()
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(assistant, [json.dumps({"type": "get_memory"})])
        text = next(fields["text"] for kind, fields in events if kind == "memory_snapshot")
        self.assertNotIn("\x1b", text)
        self.assertNotIn("\x00", text)
        self.assertTrue(text.endswith("[Preview truncated]"))
        self.assertLessEqual(len(text), 16000)

    def test_memory_unavailable_is_reported(self):
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), [json.dumps({"type":"get_memory"})])
        self.assertIn(("memory_snapshot", {"text":"Persistent memory is disabled or unavailable."}), events)

    def test_normal_completion_is_not_cancelled(self):
        class CompletingAssistant:
            def ask(self, text, on_chunk, should_stop):
                on_chunk("Hello")
                on_chunk("Hello")
                on_chunk("Hello world")
                return "Hello world"
        events = self.run_turn(CompletingAssistant())
        self.assertEqual([fields["text"] for kind, fields in events if kind == "text_delta"],
                         ["Hello", " world"])
        self.assertIn(("speak", {"text": "Hello world"}), events)
        self.assertEqual([fields for kind, fields in events if kind == "turn_done"],
                         [{"cancelled": False, "failed": False}])

    def test_assistant_error_still_finishes_turn(self):
        class FailingAssistant:
            def ask(self, text, on_chunk, should_stop):
                raise RuntimeError("backend failed")
        events = self.run_turn(FailingAssistant())
        self.assertIn(("error", {"text": "backend failed"}), events)
        self.assertEqual([fields for kind, fields in events if kind == "turn_done"],
                         [{"cancelled": False, "failed": True}])
        self.assertFalse(any(kind == "speak" for kind, _ in events))

    def test_oversized_text_and_speech_are_rejected(self):
        events = []
        commands = [json.dumps({"type": kind, "text": "x" * 200001}) for kind in ("user_text", "voice_output")]
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), commands)
        self.assertIn(("error", {"text": "Message exceeds size limit"}), events)
        self.assertIn(("error", {"text": "Speech exceeds size limit"}), events)
        self.assertFalse(any(kind == "speak" for kind, _ in events))

    def test_invalid_command_types_are_rejected(self):
        events = []
        commands = [json.dumps({"type": value}) for value in (None, "", 42, [])]
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), commands)
        self.assertEqual([fields["text"] for kind, fields in events if kind == "error"],
                         ["Command type must be a non-empty string"] * 4)

    def test_non_object_json_commands_are_rejected(self):
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), ["[]", "null", '"text"'])
        self.assertEqual([fields["text"] for kind, fields in events if kind == "error"],
                         ["Command must be a JSON object"] * 3)

    def test_missing_final_uses_streamed_answer(self):
        class StreamOnly:
            def ask(self, text, on_chunk, should_stop):
                on_chunk("hello")
                return None
        events = self.run_turn(StreamOnly())
        self.assertIn(("speak", {"text":"hello"}), events)

    def test_empty_final_uses_streamed_answer(self):
        class StreamOnly:
            def ask(self, text, on_chunk, should_stop):
                on_chunk("hello")
                return ""
        self.assertIn(("speak", {"text":"hello"}), self.run_turn(StreamOnly()))

    def test_whitespace_final_uses_streamed_answer(self):
        class StreamOnly:
            def ask(self, text, on_chunk, should_stop):
                on_chunk("नमस्ते")
                return "   "
        self.assertIn(("speak", {"text":"नमस्ते"}), self.run_turn(StreamOnly()))

    def test_idle_cancel_does_not_report_cancelling(self):
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), [json.dumps({"type": "cancel"}), json.dumps({"type": "shutdown"})])
        self.assertFalse(any(fields.get("text") == "Cancelling" for _, fields in events))

    def test_microphone_controls_do_not_cancel_text(self):
        assistant = Assistant()
        events = []
        done = threading.Event()
        def emit(kind, **fields):
            events.append((kind, fields))
            if kind == "turn_done":
                done.set()
        def commands():
            yield json.dumps({"type": "microphone_cancel"})
            yield json.dumps({"type": "microphone_finish"})
            yield json.dumps({"type": "user_text", "text": "hello"})
            self.assertTrue(assistant.started.wait(2))
            yield json.dumps({"type": "microphone_cancel"})
            yield json.dumps({"type": "microphone_finish"})
            self.assertFalse(done.wait(.05))
            yield json.dumps({"type": "cancel"})
            self.assertTrue(done.wait(2))
            yield json.dumps({"type": "shutdown"})
        with patch.object(bridge, "emit", side_effect=emit):
            bridge.main(assistant, commands())
        self.assertNotIn(("status", {"text": "Microphone cancelled"}), events)
        self.assertIn(("turn_done", {"cancelled": True, "failed": False}), events)

    def test_real_python_subprocess_emits_ndjson(self):
        script = r"""
import json, threading
from brain import native_gui_bridge as bridge
done = threading.Event()
original = bridge.emit
def emit(kind, **fields):
    original(kind, **fields)
    if kind == "turn_done":
        done.set()
bridge.emit = emit
class Fake:
    def ask(self, text, on_chunk, should_stop):
        print("diagnostic must not enter protocol")
        on_chunk("Hello")
        on_chunk("Hello world")
        return "Hello world"
def commands():
    yield json.dumps({"type": "user_text", "text": "hello"})
    if not done.wait(5):
        raise RuntimeError("turn timeout")
    yield json.dumps({"type": "shutdown"})
bridge.main(Fake(), commands())
"""
        proc = subprocess.run(
            [sys.executable, "-u", "-c", script], capture_output=True,
            text=True, encoding="utf-8", timeout=15, check=True,
        )
        events = [json.loads(line) for line in proc.stdout.splitlines()]
        self.assertEqual([e["type"] for e in events],
                         ["ready", "text_delta", "text_delta", "speak", "turn_done"])
        self.assertEqual(events[-1], {"type": "turn_done", "cancelled": False, "failed": False})
        self.assertIn("diagnostic", proc.stderr)

    def test_cancelled_worker_error_is_not_reported(self):
        class CancelError(Assistant):
            def ask(self, text, on_chunk, should_stop):
                self.started.set()
                while not should_stop():
                    self.finished.wait(.01)
                raise RuntimeError("late failure")
        assistant = CancelError()
        events = []
        done = threading.Event()
        def emit(kind, **fields):
            events.append((kind, fields))
            if kind == "turn_done": done.set()
        def commands():
            yield json.dumps({"type":"user_text","text":"hello"})
            if not assistant.started.wait(2): raise RuntimeError("worker timeout")
            yield json.dumps({"type":"cancel"})
            if not done.wait(2): raise RuntimeError("completion timeout")
        with patch.object(bridge, "emit", side_effect=emit):
            bridge.main(assistant, commands())
        self.assertFalse(any(kind == "error" for kind, _ in events))
        self.assertTrue(any(kind == "turn_done" and fields["cancelled"] for kind, fields in events))

    def test_microphone_open_failure_finishes_operation(self):
        events = []
        done = threading.Event()
        class Recorder:
            def record(self, *args, **kwargs):
                raise RuntimeError("fake microphone disconnected")
        recorder = types.ModuleType("brain.speech.recorder")
        recorder.VoiceRecorder = Recorder
        recognizer = types.ModuleType("brain.speech.recognizer")
        recognizer.SpeechRecognizer = object
        def capture(kind, **fields):
            events.append((kind, fields))
            if kind == "voice_done":
                done.set()
        def commands():
            yield json.dumps({"type": "voice_input"})
            if not done.wait(2):
                raise RuntimeError("voice operation timeout")
            yield json.dumps({"type": "shutdown"})
        with patch.dict(sys.modules, {"brain.speech.recorder": recorder, "brain.speech.recognizer": recognizer}), patch.object(bridge, "emit", side_effect=capture):
            bridge.main(Assistant(), commands())
        self.assertTrue(any(kind == "error" for kind, _ in events))
        self.assertEqual(sum(kind == "voice_done" for kind, _ in events), 1)

    def test_speaker_failure_finishes_operation(self):
        events = []
        done = threading.Event()
        class Speaker:
            def speak(self, *args, **kwargs):
                raise RuntimeError("fake speaker disconnected")
        speaker = types.ModuleType("brain.voice.speaker")
        speaker.Speaker = Speaker
        def capture(kind, **fields):
            events.append((kind, fields))
            if kind == "voice_done":
                done.set()
        def commands():
            yield json.dumps({"type": "voice_output", "text": "hello"})
            if not done.wait(2):
                raise RuntimeError("speaker operation timeout")
            yield json.dumps({"type": "shutdown"})
        with patch.dict(sys.modules, {"brain.voice.speaker": speaker}), patch.object(bridge, "emit", side_effect=capture), patch.object(bridge, "load_voice_preferences", return_value=None):
            bridge.main(Assistant(), commands())
        self.assertTrue(any(kind == "error" for kind, _ in events))
        self.assertEqual(sum(kind == "voice_done" for kind, _ in events), 1)

    def test_shutdown_stops_active_worker(self):
        assistant = Assistant()
        events = []
        def commands():
            yield json.dumps({"type": "user_text", "text": "hello"})
            if not assistant.started.wait(2):
                raise RuntimeError("worker did not start")
            yield json.dumps({"type": "shutdown"})
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(assistant, commands())
        self.assertIn(("turn_done", {"cancelled": True, "failed": False}), events)
        self.assertFalse(any(fields.get("text") == "Backend worker did not stop within shutdown timeout" for _, fields in events))

    def test_active_cancel_reports_cancelled_turn(self):
        assistant = Assistant()
        events = []
        done = threading.Event()
        def emit(kind, **fields):
            events.append((kind, fields))
            if kind == "turn_done":
                done.set()
        def commands():
            yield json.dumps({"type": "user_text", "text": "hello"})
            if not assistant.started.wait(2):
                raise RuntimeError("worker did not start")
            yield json.dumps({"type": "cancel"})
            if not done.wait(2):
                raise RuntimeError("worker did not finish")
            yield json.dumps({"type": "shutdown"})
        with patch.object(bridge, "emit", side_effect=emit):
            bridge.main(assistant, commands())
        self.assertIn(("turn_done", {"cancelled": True, "failed": False}), events)
        self.assertFalse(any(kind == "speak" for kind, _ in events))


if __name__ == "__main__":
    unittest.main()
