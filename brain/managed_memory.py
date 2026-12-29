"""Local native memory management; independent of legacy assistant storage."""
import os
import sqlite3
from pathlib import Path
from contextlib import contextmanager

def database_path():
    root = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local" / "state")
    return root / "jarvis" / "managed-memory-v1.sqlite3"

class MemoryStore:
    def __init__(self, path=None):
        self.path = Path(path or database_path())

    @contextmanager
    def connect(self):
        self.path.parent.mkdir(parents=True, exist_ok=True)
        db = sqlite3.connect(self.path, timeout=5)
        try:
            with db:
                db.execute("CREATE TABLE IF NOT EXISTS memories (id INTEGER PRIMARY KEY, text TEXT NOT NULL)")
                db.execute("CREATE TABLE IF NOT EXISTS preferences (key TEXT PRIMARY KEY, value INTEGER NOT NULL)")
                yield db
        finally:
            db.close()

    def list(self, query=""):
        if not isinstance(query, str) or len(query) > 200:
            raise ValueError("Invalid search")
        self.require_enabled()
        with self.connect() as db:
            cursor = db.execute("SELECT id,text FROM memories ORDER BY id DESC")
            matches = []
            needle = query.casefold()
            while len(matches) < 100:
                rows = cursor.fetchmany(250)
                if not rows:
                    break
                for i, t in rows:
                    if needle in t.casefold():
                        matches.append({"id": i, "text": t})
                        if len(matches) == 100:
                            break
        return matches

    @staticmethod
    def validate(text):
        if not isinstance(text, str) or not text.strip() or len(text) > 2000:
            raise ValueError("Memory must contain 1–2000 characters")
        return text.strip()

    def add(self, text):
        self.require_enabled()
        text = self.validate(text)
        with self.connect() as db:
            return db.execute("INSERT INTO memories(text) VALUES (?)", (text,)).lastrowid

    def edit(self, memory_id, text):
        self.require_enabled()
        if type(memory_id) is not int or memory_id < 1:
            raise ValueError("Invalid memory ID")
        with self.connect() as db:
            if db.execute("UPDATE memories SET text=? WHERE id=?", (self.validate(text), memory_id)).rowcount != 1:
                raise LookupError("Memory not found")

    def delete(self, memory_id):
        self.require_enabled()
        if type(memory_id) is not int or memory_id < 1:
            raise ValueError("Invalid memory ID")
        with self.connect() as db:
            if db.execute("DELETE FROM memories WHERE id=?", (memory_id,)).rowcount != 1:
                raise LookupError("Memory not found")

    def privacy(self, enabled=None):
        if enabled is not None and type(enabled) is not bool:
            raise ValueError("Invalid privacy setting")
        with self.connect() as db:
            if enabled is not None:
                db.execute("INSERT INTO preferences(key,value) VALUES ('enabled',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", (int(enabled),))
            row = db.execute("SELECT value FROM preferences WHERE key='enabled'").fetchone()
            return bool(row[0]) if row else True

    def require_enabled(self):
        if not self.privacy():
            raise PermissionError("Managed memory disabled")
