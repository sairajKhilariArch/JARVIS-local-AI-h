import tempfile
import unittest
from pathlib import Path
from brain.managed_memory import MemoryStore

class PersistenceTests(unittest.TestCase):
    def test_reopen_edit_delete(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "memory.sqlite3"
            first = MemoryStore(path)
            memory_id = first.add("first")
            second = MemoryStore(path)
            self.assertEqual(second.list(), [{"id": memory_id, "text": "first"}])
            second.edit(memory_id, "updated")
            self.assertEqual(first.list(), [{"id": memory_id, "text": "updated"}])
            first.delete(memory_id)
            self.assertEqual(MemoryStore(path).list(), [])

    def test_invalid_input(self):
        with tempfile.TemporaryDirectory() as directory:
            store = MemoryStore(Path(directory) / "memory.sqlite3")
            for text in ("", " ", "x" * 2001, None):
                with self.assertRaises(ValueError):
                    store.add(text)
            with self.assertRaises(ValueError):
                store.delete(True)

    def test_search_and_privacy_persist(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "memory.sqlite3"
            store = MemoryStore(path)
            store.add("Marathi project")
            store.add("Python project")
            self.assertEqual([r["text"] for r in store.list("marathi")], ["Marathi project"])
            self.assertEqual(store.list("missing"), [])
            store.privacy(False)
            self.assertFalse(MemoryStore(path).privacy())
            for action in (lambda: store.list(), lambda: store.add("blocked"), lambda: store.edit(1, "blocked"), lambda: store.delete(1)):
                with self.assertRaises(PermissionError):
                    action()
            store.privacy(True)
            self.assertEqual(len(store.list()), 2)

    def test_sql_text_is_data(self):
        with tempfile.TemporaryDirectory() as directory:
            store = MemoryStore(Path(directory) / "memory.sqlite3")
            text = "'); DROP TABLE memories; --"
            store.add(text)
            self.assertEqual(store.list()[0]["text"], text)
            self.assertEqual(len(store.list()), 1)
