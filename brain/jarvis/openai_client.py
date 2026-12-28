"""OpenAI-compatible chat client (LM Studio, etc.). It never exits the process."""

import json

import httpx

from brain.jarvis.ollama_client import DECISION_SCHEMA


class PlannerUnavailable(RuntimeError):
    pass


class OpenAIClient:
    def __init__(self, base_url, model, timeout_s=120, transport=None):
        self.base_url = str(base_url).rstrip("/")
        self.model = str(model)
        self.timeout_s = float(timeout_s)
        self._transport = transport

    def ask(self, messages):
        payload = {
            "model": self.model,
            "messages": messages,
            "temperature": 0,
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "jarvis_decision",
                    "schema": DECISION_SCHEMA,
                    "strict": True,
                },
            },
        }

        try:
            with httpx.Client(
                timeout=self.timeout_s,
                transport=self._transport,
            ) as client:
                response = client.post(
                    self.base_url + "/chat/completions",
                    json=payload,
                )
                response.raise_for_status()
                data = response.json()
        except Exception as error:
            raise PlannerUnavailable(
                f"The planner is unavailable: {error}"
            ) from None

        try:
            content = data["choices"][0]["message"]["content"]
        except (KeyError, IndexError, TypeError):
            raise PlannerUnavailable(
                "The planner returned an empty answer."
            ) from None

        if not isinstance(content, str) or not content.strip():
            raise PlannerUnavailable(
                "The planner returned an empty answer."
            )

        try:
            parsed = json.loads(content)
        except ValueError:
            raise PlannerUnavailable(
                "The planner did not return JSON."
            ) from None

        if not isinstance(parsed, dict):
            raise PlannerUnavailable("The planner JSON is not an object.")

        return parsed
