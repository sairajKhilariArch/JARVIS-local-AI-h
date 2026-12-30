import json
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

from brain import native_gui_bridge as bridge


class FakeTool:
    def __init__(self, name, category="general", permissions=(), destructive=False):
        self.name = name
        self.category = category
        self.permissions = permissions
        self.destructive = destructive
        self.description = f"Runs {name}"


class FakeToolSystem:
    def __init__(self):
        self.registry = SimpleNamespace(
            tools=lambda: (
                FakeTool("read_files", "files", ("read",)),
                FakeTool("delete_file", "files", ("write",), destructive=True),
            )
        )
        self.audit = SimpleNamespace(
            records=[
                SimpleNamespace(
                    time=0, tool="read_files", status="ok", message="Read README"
                )
            ]
        )


class ToolAndPlanTests(unittest.TestCase):
    def test_describe_tools_reports_real_tools_and_audit(self):
        assistant = SimpleNamespace(tool_system=FakeToolSystem())
        rows, recent = bridge.describe_tools(assistant)
        self.assertEqual([row["name"] for row in rows], ["read_files", "delete_file"])
        self.assertEqual(rows[0]["status"], "Allowed")
        self.assertEqual(rows[1]["status"], "Needs approval")
        self.assertIn("files", rows[0]["kind"])
        self.assertTrue(recent and "read_files" in recent[0])

    def test_describe_tools_empty_without_backend(self):
        rows, recent = bridge.describe_tools(SimpleNamespace())
        self.assertEqual(rows, [])
        self.assertEqual(recent, [])

    def test_describe_task_plan_formats_real_plan(self):
        plan = SimpleNamespace(
            goal="open apps",
            status="done",
            steps=[
                SimpleNamespace(
                    tool="open_application",
                    status="done",
                    reason="user asked",
                    message="opened",
                )
            ],
        )
        assistant = SimpleNamespace(planner=SimpleNamespace(_last_plan=plan))
        text = bridge.describe_task_plan(assistant)
        self.assertIn("Goal: open apps", text)
        self.assertIn("1. [done] open_application", text)
        self.assertIn("opened", text)

    def test_describe_task_plan_empty_state(self):
        text = bridge.describe_task_plan(SimpleNamespace(planner=SimpleNamespace()))
        self.assertIn("No task plan yet", text)

    def test_attachment_read_and_error_events(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "notes.txt"
            path.write_text("hello attachment", encoding="utf-8")
            events = []
            with patch.object(
                bridge,
                "emit",
                side_effect=lambda kind, **fields: events.append((kind, fields)),
            ):
                bridge.main(
                    SimpleNamespace(),
                    [
                        json.dumps({"type": "attachment_read", "path": str(path)}),
                        json.dumps(
                            {"type": "attachment_read", "path": str(path) + ".missing"}
                        ),
                    ],
                )
        attach = [fields for kind, fields in events if kind == "attachment"]
        self.assertEqual(len(attach), 1)
        self.assertEqual(attach[0]["name"], "notes.txt")
        self.assertIn("hello attachment", attach[0]["text"])
        errors = [fields for kind, fields in events if kind == "attachment_error"]
        self.assertEqual(len(errors), 1)
        self.assertTrue(errors[0]["text"])


if __name__ == "__main__":
    unittest.main()
