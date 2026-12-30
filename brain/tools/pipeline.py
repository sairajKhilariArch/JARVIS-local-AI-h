"""
The tool pipeline.

One shared path for typed and spoken messages:

1. The message arrives.
2. The model may ask for one registered tool.
3. The executor checks the name, the arguments and the permissions.
4. The tool runs, or a confirmation is asked first.
5. The result goes back to the model.
6. The model answers in natural language.

A message can cause at most `TOOL_MAX_STEPS` tool calls, so a model can
never loop for ever. When the registry is empty, the pipeline does nothing
and the normal assistant answer runs as before.
"""

import json
import re
import time
from secrets import token_urlsafe

from brain.chat_history import recent_history
from brain.computer_control.file_commands import AFFIRMATIVE, NEGATIVE
from brain.config.settings import Settings
from brain.tools.audit import ToolAuditLog
from brain.tools.executor import ToolExecutor
from brain.tools.permissions import PermissionPolicy
from brain.tools.registry import ToolRegistry
from brain.tools.selection import ToolRequest, ToolSelector


CANCELLED = "Okay, I cancelled that."

LIMIT_REPLY = (
    "I stopped after {steps} tool calls, because that is my limit for one "
    "request. The last result was: {message}"
)

# A model reply with these phrases contradicts a successful screen tool.
DENIAL_PHRASES = (
    "did not capture",
    "didn't capture",
    "no capture",
    "was not captured",
    "wasn't captured",
    "no screenshot",
    "did not take a screenshot",
    "didn't take a screenshot",
    "could not capture",
    "cannot see your screen",
    "can't see your screen",
    "cannot see the screen",
    "can't see the screen",
    "unable to see your screen",
)


def grounded_screen_answer(result):
    """A deterministic reply for a successful screen tool, or None.

    The reply comes from the real tool result. It never says that the
    capture was skipped, and it keeps capture, OCR and vision separate.
    """

    if not result.ok:
        return None

    data = result.data or {}

    if result.tool == "extract_screen_text":
        header = (
            "Screen capture and OCR succeeded. I read "
            f"{data.get('characters', 0)} characters of visible text. "
        )

        if data.get("cleanup") == "failed":
            header += "I could not delete the picture file in the temp folder. "
        else:
            header += "The picture was deleted. "

        header += "No vision model analysed the picture."

        text = str(data.get("text") or "").strip()

        if not text:
            return header

        limit = int(getattr(Settings, "CONTROL_SCREEN_SPOKEN_CHARS", 900))

        if len(text) > limit:
            text = text[:limit].rstrip() + "..."

        return header + "\n\nScreen text (OCR):\n" + text

    if result.tool in (
        "describe_screen", "capture_screen_region", "capture_screen",
        "capture_active_window", "get_screen_information",
        "list_screen_windows", "extract_text_from_image",
    ):
        return result.message

    return None


def contradicts_screen_result(answer):
    """True when a model reply denies a screen action that already ran."""

    lowered = str(answer or "").lower()

    return any(phrase in lowered for phrase in DENIAL_PHRASES)

ANSWER_SYSTEM = (
    "You are JARVIS, a helpful assistant on the user's Windows computer. "
    "The tool calls below already ran. Tell the user what happened in one "
    "or two short sentences, in the language of the request. Use only the "
    "tool results. Do not say that you cannot do it. If a tool failed, "
    "quote the real error from the tool result. Never hide an error."
)

FILENAME_IN_TEXT = re.compile(
    r"(?<![\w.-])([A-Za-z0-9][A-Za-z0-9_-]*\.[A-Za-z0-9]{1,8})(?![\w.-])"
)
NAMED_FILE_IN_TEXT = re.compile(
    r"\b(?:as|named|called)\s+[\"'`]?([A-Za-z0-9][A-Za-z0-9_-]*)[\"'`]?"
    r"(?=\s+(?:in|inside|to|on|into)\b|\s*[.!?]?$)",
    re.IGNORECASE,
)
REFERENCE_TO_PREVIOUS = re.compile(
    r"\bthe code (?:you (?:created|wrote|made|saved|gave)|above|from before|"
    r"before)\b|\b(?:that|this|same|previous) code\b|\bwhat you (?:wrote|"
    r"created|made|saved)\b",
    re.IGNORECASE,
)
PRONOUN_REFERENCE = re.compile(r"\b(?:that|it|this|those|these)\b", re.IGNORECASE)
NEW_CONTENT_REQUEST = re.compile(
    r"\b(?:make|create|write|generate|build|design|invent|new)\b",
    re.IGNORECASE,
)
CODE_BLOCK = re.compile(r"```[^\n]*\n(.*?)```", re.DOTALL)


def requested_filename(message):
    """The exact file name with extension the user asked for, or None."""

    text = str(message or "")
    names = []

    for match in FILENAME_IN_TEXT.finditer(text):
        name = match.group(1)
        if name.lower() in {"e.g", "i.e", "a.m", "p.m", "u.s"}:
            continue
        names.append(name)

    if names:
        return names[-1]

    match = NAMED_FILE_IN_TEXT.search(text)
    if match:
        name = match.group(1)
        if name.lower() not in {"a", "an", "the", "file", "new", "text"}:
            return name

    return None


def extension_for_content(content):
    """Choose an extension from the content when the user gave no name."""

    text = str(content or "").lstrip()
    lowered = text.lower()

    if (
        re.search(r"(?m)^\s*(?:def |class |from \w+ import |import \w+|print\()", text)
        or "pygame" in lowered
        or "if __name__" in lowered
    ):
        return ".py"

    if lowered.startswith(("<!doctype html", "<html")) or "<body" in lowered:
        return ".html"

    if text.startswith(("{", "[")):
        try:
            json.loads(text)
        except (ValueError, TypeError):
            pass
        else:
            return ".json"

    if re.search(r"\b(?:console\.log|document\.|addEventListener)\b", text):
        return ".js"

    if re.search(r"(?m)^#{1,6} ", text) or "\n- " in text:
        return ".md"

    return ".txt"


def _looks_like_code(content):
    text = str(content or "").strip()
    lowered = text.lower()

    return bool(
        CODE_BLOCK.search(text)
        or re.search(
            r"(?m)^\s*(?:def |class |import |from \w+ import |print\(|function |"
            r"const |let |var |#include|<!doctype html|<html)",
            text,
        )
        or "pygame" in lowered
    )


def referenced_content(message, history, last_written=None):
    """Content from the most recent matching assistant output in this chat."""

    text = str(message or "")

    if REFERENCE_TO_PREVIOUS.search(text):
        wants_reference = True
    elif PRONOUN_REFERENCE.search(text) and not NEW_CONTENT_REQUEST.search(text):
        wants_reference = True
    else:
        wants_reference = False

    if not wants_reference:
        return None

    entries = recent_history(history)

    for item in reversed(entries):
        if item.get("role") != "assistant":
            continue

        content = str(item.get("content") or "")
        blocks = CODE_BLOCK.findall(content)

        if blocks:
            return max(blocks, key=len).strip("\n")

        if _looks_like_code(content):
            return content.strip()

    if last_written is not None:
        return last_written

    for item in reversed(entries):
        if item.get("role") == "assistant" and str(item.get("content") or "").strip():
            return str(item["content"]).strip()

    return None


def _derived_filename(message, extension):
    words = re.findall(r"[A-Za-z0-9]+", str(message or "").lower())
    skip = {
        "a", "an", "the", "make", "create", "write", "save", "put", "it",
        "that", "this", "code", "file", "in", "into", "to", "on", "as",
        "folder", "documents", "document", "downloads", "and", "my", "of",
    }
    useful = [word for word in words if word not in skip][:3]
    stem = "_".join(useful) or "notes"
    return stem + extension


def normalize_file_request(request, message, history, last_written=None):
    """Keep the requested name and resolve references to earlier output."""

    if request.name != "write_file":
        return request

    arguments = dict(request.arguments)
    old_name = str(arguments.get("name") or "").strip()
    content = str(arguments.get("content") or "")

    referenced = referenced_content(message, history, last_written)
    if referenced is not None:
        content = referenced
        arguments["content"] = content

    exact_name = requested_filename(message)

    if exact_name:
        arguments["name"] = exact_name
    else:
        extension = extension_for_content(content)

        if old_name:
            stem = old_name.rsplit(".", 1)[0] if "." in old_name else old_name
            old_extension = (
                "." + old_name.rsplit(".", 1)[1].lower()
                if "." in old_name
                else ""
            )

            if old_extension == extension:
                arguments["name"] = old_name
            elif not old_extension or old_extension == ".txt":
                arguments["name"] = stem + extension
            else:
                arguments["name"] = old_name
        else:
            arguments["name"] = _derived_filename(message, extension)

    return ToolRequest(
        name=request.name, arguments=arguments, source=request.source
    )


class ToolPipeline:
    """Asks for tools and runs them through the executor."""

    def __init__(
        self,
        llm,
        registry=None,
        executor=None,
        selector=None,
        audit=None,
        policy=None,
        max_steps=None,
        enabled=None,
        gate=None,
    ):

        self.llm = llm
        self.registry = (
            registry if registry is not None else ToolRegistry()
        )
        self.audit = audit if audit is not None else ToolAuditLog()
        self.policy = (
            policy
            if policy is not None
            else PermissionPolicy(
                granted=frozenset(Settings.TOOL_PERMISSIONS),
                blocked_tools=frozenset(Settings.TOOL_BLOCKED_TOOLS),
            )
        )
        self.executor = (
            executor
            if executor is not None
            else ToolExecutor(self.registry, self.policy, self.audit)
        )
        self.selector = (
            selector if selector is not None else ToolSelector(llm)
        )
        self.max_steps = (
            int(max_steps)
            if max_steps is not None
            else int(Settings.TOOL_MAX_STEPS)
        )
        self.enabled = (
            bool(Settings.TOOL_SYSTEM_ENABLED)
            if enabled is None
            else bool(enabled)
        )

        # Optional cheap check before the model is asked. It saves a model
        # call for a message that cannot need one of the current tools.
        self.gate = gate

        # A destructive call that waits for "confirm".
        self.pending = None
        self.confirmation_listener = None
        # The last structured execution result for this pipeline.
        self.last_execution = None
        self.current_turn_id = ""
        # Content of the last file written in this conversation session.
        # Used only for in-session references such as "put that code in ...".
        self.last_written_content = None

    # ------------------------------------------------------------------

    def _pending_expired(self):
        pending = self.pending

        if pending is None:
            return False

        timeout = float(
            getattr(Settings, "TOOL_PENDING_TIMEOUT_SECONDS", 120) or 0
        )

        if timeout <= 0:
            return False

        started = float(pending.get("at") or 0.0)

        if started <= 0:
            # A pending record without a time stamp is treated as fresh.
            return False

        return (time.monotonic() - started) > timeout

    def _cancelled_execution(self, pending):
        """A cancelled execution record for a dropped confirmation."""

        from brain.tools.lifecycle import CANCELLED as CANCELLED_STATUS, ExecutionResult

        request = pending.get("request") if isinstance(pending, dict) else None
        name = str(getattr(request, "name", "") or "")
        return ExecutionResult(
            turn_id=str(pending.get("turn_id") or ""),
            capability=name,
            operation=name,
            status=CANCELLED_STATUS,
            message=CANCELLED,
            error_category="cancelled",
        )

    def handle(self, message, history=None, turn_id=""):
        """A reply, or None when no tool is used for this message."""

        turn_id = str(
            turn_id or getattr(self, "current_turn_id", "") or ""
        )
        self.last_execution = None

        if not self.enabled or len(self.registry) == 0:
            return None

        text = " ".join(str(message or "").split())

        if not text:
            return None

        if self.pending is not None:
            if self._pending_expired():
                # An old confirmation must not authorize a new request.
                self.last_execution = self._cancelled_execution(self.pending)
                self.pending = None
                self._notify_confirmation(None)
            else:
                return self._confirmation(text)

        if self.gate is not None and not self.gate(text):
            return None

        request = self.selector.choose(text, self.registry, history)

        if request is None:
            return None

        return self._run(text, history, request, turn_id=turn_id)

    # ------------------------------------------------------------------

    @staticmethod
    def _call_key(request):
        return request.name + "|" + json.dumps(
            request.arguments, sort_keys=True, ensure_ascii=False
        )

    def _run(self, message, history, request, turn_id=""):

        results = []
        seen = set()

        for _step in range(self.max_steps):

            request = normalize_file_request(
                request, message, history, self.last_written_content
            )

            key = self._call_key(request)

            if key in seen:
                # The model asked for the same call again. Stop here and
                # answer from the real results instead of repeating it.
                return self._answer(message, history, results)

            seen.add(key)

            result = self.executor.execute(
                request.name, request.arguments
            )
            results.append(result)

            if result.ok and request.name == "write_file":
                self.last_written_content = str(
                    request.arguments.get("content") or ""
                )
            self.last_execution = result.execution(
                turn_id=turn_id,
                capability=request.name,
                operation=request.name,
            )

            if result.needs_confirmation:
                self.pending = {
                    "native_token": token_urlsafe(24),
                    "request": request,
                    "message": message,
                    "history": history,
                    "turn_id": turn_id,
                    "at": time.monotonic(),
                }

                self._notify_confirmation(self.pending)
                return result.message

            if not result.ok:
                return result.message

            grounded = grounded_screen_answer(result)

            if grounded is not None:
                return grounded

            request = self.selector.choose(
                message, self.registry, history, tool_results=results
            )

            if request is None:
                return self._answer(message, history, results)

        last = results[-1].message if results else ""

        return LIMIT_REPLY.format(steps=self.max_steps, message=last)

    def clear_context(self):
        """Forget in-session references when a new chat starts."""

        self.last_written_content = None

    def _notify_confirmation(self, pending):
        if callable(self.confirmation_listener):
            try:
                self.confirmation_listener(pending)
            except Exception:
                pass  # UI failure never authorizes a tool

    def resolve_native(self, token, approved):
        if not isinstance(token, str) or not isinstance(approved, bool):
            raise ValueError("Invalid approval")
        pending = self.pending
        if pending is None or self._pending_expired() or pending.get("native_token") != token:
            raise ValueError("Unknown or expired approval")
        return self._confirmation("confirm" if approved else "cancel")

    def _confirmation(self, message):
        pending = self.pending
        self.pending = None
        self._notify_confirmation(None)

        normalized = " ".join(
            "".join(
                character if character.isalnum() else " "
                for character in message.lower()
            ).split()
        )

        if normalized in AFFIRMATIVE:
            request = pending["request"]
            result = self.executor.execute(
                request.name, request.arguments, confirmed=True
            )
            if result.ok and request.name == "write_file":
                self.last_written_content = str(
                    request.arguments.get("content") or ""
                )
            self.last_execution = result.execution(
                turn_id=pending.get("turn_id", ""),
                capability=request.name,
                operation=request.name,
            )

            if not result.ok:
                return result.message

            grounded = grounded_screen_answer(result)

            if grounded is not None:
                return grounded

            return self._answer(pending["message"], pending["history"], [result])

        if normalized in NEGATIVE:
            self.last_execution = self._cancelled_execution(pending)
            return CANCELLED

        # Anything else cancels the waiting action, so a later "yes" cannot
        # run an old action by accident.
        self.last_execution = self._cancelled_execution(pending)
        return None

    # ------------------------------------------------------------------

    def _answer(self, message, history, results):

        if not results:
            return None

        lines = []

        for result in results:
            line = f"- {result.tool}: {result.status}: {result.message}"
            data = result.data or {}

            if data:
                text = json.dumps(data, ensure_ascii=False)

                if len(text) > Settings.TOOL_RESULT_MAX_CHARS:
                    text = (
                        text[: Settings.TOOL_RESULT_MAX_CHARS].rstrip()
                        + "..."
                    )

                line += f"\n  data: {text}"

            lines.append(line)

        messages = [{"role": "system", "content": ANSWER_SYSTEM}]

        for item in recent_history(history):
            messages.append(item)

        messages.append({
            "role": "user",
            "content": (
                f"Request: {message}\n\nTool results:\n"
                + "\n".join(lines)
            ),
        })

        try:
            answer = self.llm.generate(messages, temperature=0.3)
        except Exception:
            # The action happened, so the tool message is still the truth.
            return results[-1].message

        answer = str(answer or "").strip()

        if contradicts_screen_result(answer):
            for result in reversed(results):
                grounded = grounded_screen_answer(result)

                if grounded is not None:
                    return grounded

        return answer or results[-1].message
