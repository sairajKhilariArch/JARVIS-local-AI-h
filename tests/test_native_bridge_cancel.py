"""Regression tests for native bridge command handling."""
import json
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
    def test_idle_cancel_does_not_report_cancelling(self):
        events = []
        with patch.object(bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))):
            bridge.main(Assistant(), [json.dumps({"type": "cancel"}), json.dumps({"type": "shutdown"})])
        self.assertFalse(any(fields.get("text") == "Cancelling" for _, fields in events))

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
        self.assertIn(("turn_done", {"cancelled": True}), events)
        self.assertFalse(any(kind == "speak" for kind, _ in events))


if __name__ == "__main__":
    unittest.main()
