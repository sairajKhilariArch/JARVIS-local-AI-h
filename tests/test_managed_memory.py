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
