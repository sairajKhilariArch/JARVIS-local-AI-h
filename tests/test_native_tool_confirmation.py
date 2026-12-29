import unittest
from types import SimpleNamespace
from unittest.mock import Mock, patch
from brain.native_tool_confirmation import ConfirmationBroker

class BrokerTests(unittest.TestCase):
    def test_one_shot_approval(self):
        executor = Mock()
        executor.execute.side_effect = [
            SimpleNamespace(needs_confirmation=True), "done"]
        broker = ConfirmationBroker(executor)
        token, _ = broker.request("delete", {"path": "x"})
        self.assertEqual(broker.resolve(token, True), "done")
        with self.assertRaises(ValueError):
            broker.resolve(token, True)
        self.assertEqual(executor.execute.call_count, 2)

    def test_denial_does_not_execute_again(self):
        executor = Mock()
        executor.execute.return_value.needs_confirmation = True
        broker = ConfirmationBroker(executor)
        token, _ = broker.request("delete", {})
        self.assertIsNone(broker.resolve(token, False))
        self.assertEqual(executor.execute.call_count, 1)

    def test_denied_token_cannot_be_replayed(self):
        executor = Mock()
        executor.execute.return_value.needs_confirmation = True
        broker = ConfirmationBroker(executor)
        token, _ = broker.request("delete", {})
        broker.resolve(token, False)
        with self.assertRaises(ValueError):
            broker.resolve(token, True)
        self.assertEqual(executor.execute.call_count, 1)

    def test_unknown_token_fails_closed(self):
        executor = Mock()
        broker = ConfirmationBroker(executor)
        with self.assertRaises(ValueError):
            broker.resolve("unknown", True)
        executor.execute.assert_not_called()

    def test_pending_capacity_fails_closed(self):
        executor = Mock()
        executor.execute.return_value.needs_confirmation = True
        broker = ConfirmationBroker(executor)
        for i in range(128):
            broker.request("delete", {"path": str(i)})
        with self.assertRaises(RuntimeError):
            broker.request("delete", {})
        self.assertEqual(len(broker._pending), 128)

    def test_clear_invalidates_tokens(self):
        executor = Mock()
        executor.execute.return_value.needs_confirmation = True
        broker = ConfirmationBroker(executor)
        token, _ = broker.request("delete", {})
        broker.clear()
        with self.assertRaises(ValueError):
            broker.resolve(token, True)

if __name__ == "__main__":
    unittest.main()
