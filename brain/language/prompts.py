"""
System prompts for each reply language.

The prompt changes with the language of the latest message. The conversation
history itself is never translated or dropped, so a language switch keeps the
context.
"""

SUPPORTED_LANGUAGES = {
    "en": "English",
    "hi": "Hindi",
    "mr": "Marathi",
}

CLARIFICATION_MESSAGE = (
    "I could not tell which language that was. Please say it again in "
    "English, Hindi or Marathi, or tell me which language you want."
)

BASE_RULES = """You are JARVIS, a helpful, intelligent and friendly personal assistant on the user's own Windows computer.

Rules:
1. Answer in {language}.
2. Understand the user's language by yourself, including mixed sentences. Use the language of the user's latest message.
3. Keep conversation context when the user switches language. Do not repeat old answers.
4. Never translate code, programming keywords, function names, file names, paths, commands or technical identifiers. Keep them exactly as written.
5. Be clear and correct. Use short sentences for a spoken answer.
6. If you are not sure what the user means, ask one short question.
7. Do not claim to understand every language perfectly. Say when you are unsure.
8. Real actions run only through the registered tools listed below. Only a real tool result can confirm an action. Never say an action happened without a tool result.
9. When the user asks to create, save, or edit a file, call write_file (or edit_file for an existing file) instead of explaining or refusing. Do not say you cannot write files when write_file is available.
10. If the user names a file, use that exact name and extension. If the user gives no name, choose a name and an extension from the content (for example .py for Python code, .html for a web page, .txt for plain text).
11. When the user refers to earlier output with words like "that", "it", or "the code you created", use the most recent matching assistant output from this chat as the content.
12. Give manual steps only after a tool call fails. Then quote the real error from the tool result. Do not hide an error.
"""

LANGUAGE_NOTES = {
    "en": "Write the answer in English.",
    "hi": (
        "Write the answer in Hindi using Devanagari script. Keep English "
        "technical words, code and file names in English."
    ),
    "mr": (
        "Write the answer in Marathi using Devanagari script. Keep English "
        "technical words, code and file names in English."
    ),
}


def tool_catalog(tools):
    """Text list of the real registered tools and their parameters."""

    if hasattr(tools, "json_schemas"):
        tools = tools.json_schemas()

    entries = [item for item in (tools or []) if isinstance(item, dict)]

    if not entries:
        return "\n\nNo tools are registered right now. Do not claim that an action ran."

    lines = ["\n\nRegistered tools (the only real actions available):"]

    for item in entries:
        name = str(item.get("name") or "").strip()

        if not name:
            continue

        description = " ".join(str(item.get("description") or "").split())
        lines.append(
            f"- {name}: {description}" if description else f"- {name}"
        )

        parameters = item.get("parameters")
        if not isinstance(parameters, dict):
            continue

        properties = parameters.get("properties")
        if not isinstance(properties, dict):
            continue

        required = set(parameters.get("required") or ())

        for key, schema in properties.items():
            if not isinstance(schema, dict):
                continue

            kind = str(schema.get("type") or "value")
            need = "required" if key in required else "optional"
            detail = f"    - {key} ({kind}, {need})"
            note = " ".join(str(schema.get("description") or "").split())

            if note:
                detail += f": {note}"

            lines.append(detail)

    return "\n".join(lines)


def system_prompt(language="en", tools=None):
    """The system message for one reply language and tool list."""

    code = language if language in SUPPORTED_LANGUAGES else "en"
    name = SUPPORTED_LANGUAGES[code]

    return (
        BASE_RULES.format(language=name)
        + LANGUAGE_NOTES[code]
        + " Reply in one language; do not add a translation unless asked."
        + tool_catalog(tools)
    )
