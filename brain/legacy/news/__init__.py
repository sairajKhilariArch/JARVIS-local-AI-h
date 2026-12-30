"""News and daily briefings for JARVIS, from public RSS feeds."""

from brain.news.commands import NewsController
from brain.news.errors import NewsError
from brain.news.service import NewsService

__all__ = ["NewsController", "NewsError", "NewsService"]
