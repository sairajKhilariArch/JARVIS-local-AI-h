import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from brain.managed_memory import MemoryStore

class PhaseAuditTests(unittest.TestCase):
    def test_search_reaches_older_entries(self):
        with tempfile.TemporaryDirectory() as d:
            store = MemoryStore(Path(d) / "memory.sqlite")
            store.add("unique older target")
            with store.connect() as db:
                db.executemany("INSERT INTO memories(text) VALUES (?)", [("unrelated",)] * 501)
            self.assertEqual(store.list("UNIQUE OLDER TARGET")[0]["text"], "unique older target")

    def test_search_limit(self):
        with tempfile.TemporaryDirectory() as d:
            store = MemoryStore(Path(d) / "memory.sqlite")
            with store.connect() as db:
                db.executemany("INSERT INTO memories(text) VALUES (?)", [("match",)] * 150)
            self.assertEqual(len(store.list("match")), 100)

    def test_recycle_rejection_does_not_execute(self):
        from brain.legacy.computer_control.files import FileManager, FileAccessError
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            outside = root.parent / "outside-audit-test.txt"
            manager = FileManager(allowed_directories=[root])
            with self.assertRaises(FileAccessError):
                manager.recycle(outside)
            with self.assertRaises(FileAccessError):
                manager.recycle(root)
