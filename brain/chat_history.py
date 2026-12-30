"""Shared recent-chat history window for every model request."""

from brain.config.settings import Settings


def history_limit_messages():
    """Maximum user/assistant messages kept from the current chat."""

    turns = int(getattr(Settings, "CHAT_HISTORY_TURNS", 20) or 0)

    if turns < 1:
        turns = 1

    return turns * 2


def recent_history(history, limit_messages=None):
    """User and assistant messages from the current chat, oldest first."""

    items = []

    for item in list(history or []):
        if not isinstance(item, dict):
            continue

        role = item.get("role")
        content = item.get("content")

        if role not in {"user", "assistant"}:
            continue

        if not isinstance(content, str) or not content.strip():
            continue

        items.append({"role": role, "content": content})

    limit = (
        int(limit_messages)
        if limit_messages is not None
        else history_limit_messages()
    )

    if limit <= 0:
        return []

    return items[-limit:]
