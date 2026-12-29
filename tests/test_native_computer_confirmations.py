import unittest
from unittest.mock import patch
from brain.native_screen import NativeScreen


class NativeComputerConfirmationTests(unittest.TestCase):
    def test_invalid_arguments(self):
        screen = NativeScreen()
        for action, args in [("app_open", {}), ("app_open", {"name": 1}),
                             ("mouse_click", {"x": 1}), ("mouse_scroll", {"amount": 101}),
                             ("mouse_double", {"button": "invalid"}),
                             ("file_rename", {"source": "a", "name": "../b"})]:
            with self.subTest(action=action, args=args), self.assertRaises(ValueError):
                screen.prepare_action(action, args)

    def test_confirmation_snapshot_and_one_time_rejection(self):
        screen = NativeScreen()
        args = {"name": "Brave"}
        proposal = screen.prepare_action("app_open", args)
        proposal["arguments"]["name"] = "changed"
        self.assertEqual(screen.resolve_action(proposal["token"], False), {"cancelled": True})
        with self.assertRaises(ValueError):
            screen.resolve_action(proposal["token"], True)

    def test_expired_confirmation_is_rejected(self):
        screen = NativeScreen()
        with patch("time.monotonic", side_effect=[100, 221]):
            proposal = screen.prepare_action("app_open", {"name": "Brave"})
            with self.assertRaises(ValueError):
                screen.resolve_action(proposal["token"], True)
