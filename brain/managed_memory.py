"""Local native memory management; independent of legacy assistant storage."""
import os
import sqlite3
from pathlib import Path

def database_path():
    root = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local" / "state")
    return root / "jarvis" / "managed-memory-v1.sqlite3"

class MemoryStore:
    def __init__(self, path=None):
        self.path = Path(path or database_path())

    def connect(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        db = sqlite3.connect(self.path, timeout=5)
        db.execute("CREATE TABLE IF NOT EXISTS memories (id INTEGER PRIMARY KEY, text TEXT NOT NULL)")
        return db

    def list(self, query=""):
        if not isinstance(query, str) or len(query) > 200:
            raise ValueError("Invalid search")
        with self.connect() as db:
            rows = db.execute("SELECT id,text FROM memories ORDER BY id DESC LIMIT 500").fetchall()
        return [{"id": i, "text": t} for i, t in rows if query.casefold() in t.casefold()][:100]

    @staticmethod
    def validate(text):
        if not isinstance(text, str) or not text.strip() or len(text) > 2000:
            raise ValueError("Memory must contain 1–2000 characters")
        return text.strip()

    def add(self, text):
        text = self.validate(text)
        with self.connect() as db:
            return db.execute("INSERT INTO memories(text) VALUES (?)", (text,)).lastrowid

    def edit(self, memory_id, text):
        if type(memory_id) is not int or memory_id < 1:
            raise ValueError("Invalid memory ID")
        with self.connect() as db:
            if db.execute("UPDATE memories SET text=? WHERE id=?", (self.validate(text), memory_id)).rowcount != 1:
                raise LookupError("Memory not found")

    def delete(self, memory_id):
        if type(memory_id) is not int or memory_id < 1:
            raise ValueError("Invalid memory ID")
        with self.connect() as db:
            if db.execute("DELETE FROM memories WHERE id=?", (memory_id,)).rowcount != 1:
                raise LookupError("Memory not found")
