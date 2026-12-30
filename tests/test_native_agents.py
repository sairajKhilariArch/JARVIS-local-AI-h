import json
import unittest
from unittest.mock import patch

from brain import native_gui_bridge as bridge


class FakeAgent:
    def __init__(self, running=False):
        self.running = running


class FakeRegistry:
    def names(self):
        return ["open_application", "search_files"]


class FakeToolSystem:
    def __init__(self):
        self.registry = FakeRegistry()


class Assistant:
    def __init__(self):
        self.delegation = FakeAgent()
        self.memory = FakeAgent()
        self.scheduler = FakeAgent(running=True)
        self.tool_system = FakeToolSystem()


class AgentStatusTests(unittest.TestCase):
    def test_describe_agents_reports_real_attached_agents(self):
        rows = bridge.describe_agents(Assistant())
        by_name = {row["name"]: row for row in rows}
        self.assertEqual(by_name["Memory"]["kind"], "FakeAgent")
        self.assertEqual(by_name["Memory"]["status"], "Ready")
        self.assertEqual(by_name["Scheduler"]["status"], "Running")
        self.assertEqual(by_name["Tool System"]["kind"], "FakeToolSystem")
        self.assertIn("2 checked tools", by_name["Tool System"]["hint"])
        self.assertEqual(by_name["Documents"]["status"], "Off")

    def test_bridge_lists_agents(self):
        events = []
        with patch.object(
            bridge, "emit", side_effect=lambda kind, **fields: events.append((kind, fields))
        ):
            bridge.main(Assistant(), [json.dumps({"type": "list_agents"})])
        agents = next(fields["agents"] for kind, fields in events if kind == "agents")
        self.assertTrue(any(row["name"] == "Delegation" for row in agents))
