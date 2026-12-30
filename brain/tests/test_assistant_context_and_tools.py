import json
from pathlib import Path
from unittest.mock import patch

from brain.app.assistant import JARVIS
from brain.computer_control.file_toolset import build_file_registry
from brain.computer_control.files import FileManager
from brain.language.prompts import system_prompt
from brain.tools.pipeline import ToolPipeline
from brain.tools.registry import ToolRegistry
from brain.tools.selection import ToolRequest, ToolSelector


class RecordingLLM:
    def __init__(self):
        self.calls = []

    def generate(self, messages, temperature=None):
        self.calls.append([dict(item) for item in messages])
        return "Reply number %d" % len(self.calls)

    def generate_stream(self, messages, on_chunk=None, should_stop=None):
        return self.generate(messages)


class FakeSelector:
    def __init__(self, requests):
        self.requests = list(requests)
        self.calls = []

    def choose(self, message, registry, history=None, tool_results=None):
        self.calls.append(
            {
                "message": message,
                "history": list(history or []),
                "tool_results": list(tool_results or []),
            }
        )
        if not self.requests:
            return None
        return self.requests.pop(0)


def make_assistant(llm):
    assistant = JARVIS.__new__(JARVIS)
    assistant.llm = llm
    assistant.language = "en"
    assistant.conversation = [
        {"role": "system", "content": system_prompt("en")}
    ]
    assistant._last_path = None
    assistant.current_turn_id = ""
    for name in (
        "workflows",
        "history",
        "control",
        "planner",
        "clipboard",
        "system",
        "windows",
        "web_commands",
        "launch",
        "projects",
        "tool_system",
        "modifications",
        "code",
        "monitoring",
        "model_info",
        "calendar",
        "weather",
        "news",
        "web",
        "locations",
        "files",
        "documents",
        "librarian",
        "reviewer",
        "memory",
        "tts_text",
        "session_search",
        "code_runner",
        "scheduler",
        "delegation",
        "tasks",
        "vision",
        "mcp_host",
    ):
        setattr(assistant, name, None)
    return assistant


def make_pipeline(tmp_path, selector, llm=None):
    documents = tmp_path / "Documents"
    documents.mkdir()
    manager = FileManager(allowed_directories=[documents])
    registry = build_file_registry(ToolRegistry(), manager=manager)
    return ToolPipeline(
        llm=llm or RecordingLLM(),
        registry=registry,
        selector=selector,
        enabled=True,
        gate=lambda text: True,
    )


def test_second_request_contains_first_turn():
    llm = RecordingLLM()
    assistant = make_assistant(llm)

    assistant.ask("My name is Sam.")
    assistant.ask("What is my name?")

    assert len(llm.calls) == 2
    second = llm.calls[1]
    contents = [item["content"] for item in second]
    assert "My name is Sam." in contents
    assert "Reply number 1" in contents
    assert second[-1] == {"role": "user", "content": "What is my name?"}


def test_write_file_is_in_tool_list_sent_to_model(tmp_path):
    documents = tmp_path / "Documents"
    documents.mkdir()
    manager = FileManager(allowed_directories=[documents])
    registry = build_file_registry(ToolRegistry(), manager=manager)

    prompt = system_prompt("en", tools=registry.json_schemas())
    assert "write_file" in prompt
    for parameter in ("folder", "name", "content"):
        assert parameter in prompt
    assert "cannot create" not in prompt.lower()

    seen = {}

    class ToolListLLM:
        def chat(self, messages, temperature=None, tools=None):
            seen["messages"] = messages
            seen["tools"] = tools
            return {"content": "{\"tool\": null}"}

        def generate(self, messages, temperature=None):
            return "{\"tool\": null}"

    selector = ToolSelector(ToolListLLM(), mode="native")
    selector.choose("write game.py in Documents", registry, history=[])

    tools = seen["tools"]
    write = next(
        item
        for item in tools
        if item["function"]["name"] == "write_file"
    )
    properties = write["function"]["parameters"]["properties"]
    assert set(("folder", "name", "content")) <= set(properties)
    system = seen["messages"][0]["content"]
    assert "write_file" in system
    assert '"name": "write_file"' in system


def test_requested_filename_is_used_exactly(tmp_path):
    documents = tmp_path / "Documents"
    selector = FakeSelector(
        [
            ToolRequest(
                "write_file",
                {
                    "folder": "Documents",
                    "name": "snake_game.txt",
                    "content": "print('snake')",
                },
            )
        ]
    )
    pipeline = make_pipeline(tmp_path, selector)

    reply = pipeline.handle(
        "put that code in the game.py file in the document folder",
        history=[],
    )

    assert reply
    assert (documents / "game.py").read_text(encoding="utf-8") == "print('snake')"
    assert not (documents / "snake_game.txt").exists()


def test_reference_uses_recent_assistant_output(tmp_path):
    documents = tmp_path / "Documents"
    selector = FakeSelector(
        [
            ToolRequest(
                "write_file",
                {
                    "folder": "Documents",
                    "name": "notes.txt",
                    "content": "wrong content",
                },
            )
        ]
    )
    pipeline = make_pipeline(tmp_path, selector)
    history = [
        {"role": "user", "content": "make a snake game"},
        {
            "role": "assistant",
            "content": "```python\nprint('snake game')\n```",
        },
    ]

    reply = pipeline.handle(
        "put that code in notes.txt in Documents",
        history=history,
    )

    assert reply
    assert (
        documents / "notes.txt"
    ).read_text(encoding="utf-8").strip() == "print('snake game')"


def test_failed_write_returns_real_error_text(tmp_path):
    selector = FakeSelector(
        [
            ToolRequest(
                "write_file",
                {
                    "folder": "Documents",
                    "name": "game.py",
                    "content": "print('snake')",
                },
            )
        ]
    )
    pipeline = make_pipeline(tmp_path, selector)

    with patch.object(FileManager, "save_text", side_effect=OSError("disk full")):
        reply = pipeline.handle(
            "save the game code in game.py in Documents",
            history=[],
        )

    assert "disk full" in reply


def test_extension_is_chosen_from_content_when_no_name(tmp_path):
    documents = tmp_path / "Documents"
    selector = FakeSelector(
        [
            ToolRequest(
                "write_file",
                {
                    "folder": "Documents",
                    "name": "snake_game.txt",
                    "content": "import pygame\nprint('snake')",
                },
            )
        ]
    )
    pipeline = make_pipeline(tmp_path, selector)

    reply = pipeline.handle("save the snake game in Documents", history=[])

    assert reply
    assert (documents / "snake_game.py").exists()
    assert not (documents / "snake_game.txt").exists()
