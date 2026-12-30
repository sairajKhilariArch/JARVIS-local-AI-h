"""Web search for JARVIS: search, read pages, and summarise with LM Studio."""

from brain.websearch.commands import WebController
from brain.websearch.errors import WebSearchError
from brain.websearch.service import WebSearchService

__all__ = ["WebController", "WebSearchError", "WebSearchService"]
