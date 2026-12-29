import unittest
from unittest.mock import Mock
from brain.native_saarthi import NativeSaarthi

class NativeSaarthiTests(unittest.TestCase):
    def setUp(self):
        self.client = Mock()
        self.adapter = NativeSaarthi(self.client)

    def tearDown(self):
        self.adapter.close()

    def test_projects_and_run_detail(self):
        self.adapter.execute("projects", {})
        self.client.list_projects.assert_called_once()
        self.adapter.execute("run", {"id": "run"})
        self.client.get_run.assert_called_once_with("run")

    def test_create_requires_confirmation_and_token_is_one_time(self):
        proposal = self.adapter.execute("create", {"name": "demo"})["confirmation"]
        self.client.create_project.assert_not_called()
        self.adapter.execute("confirm", {"token": proposal["token"]})
        self.client.create_project.assert_called_once_with("demo", "")
        with self.assertRaises(ValueError):
            self.adapter.execute("confirm", {"token": proposal["token"]})

    def test_reject_prevents_mutation(self):
        proposal = self.adapter.execute("create", {"name": "demo"})["confirmation"]
        self.adapter.execute("reject", {})
        with self.assertRaises(ValueError):
            self.adapter.execute("confirm", {"token": proposal["token"]})
        self.client.create_project.assert_not_called()

    def test_submit_requires_explicit_confirmation(self):
        proposal = self.client.prepare_task_submission.return_value
        proposal.task_description = "inspect"
        token = self.adapter.execute("submit", {"id": "project", "text": "inspect"})["confirmation"]["token"]
        self.client.submit_development_task.assert_not_called()
        self.adapter.execute("confirm", {"token": token})
        proposal.confirm.assert_called_once_with(True)
        self.client.submit_development_task.assert_called_once()

    def test_cancel_requires_confirmation(self):
        proposal = self.client.prepare_run_cancellation.return_value
        token = self.adapter.execute("cancel", {"id": "run"})["confirmation"]["token"]
        self.client.cancel_run.assert_not_called()
        self.adapter.execute("confirm", {"token": token})
        proposal.confirm.assert_called_once_with(True)

    def test_close_prevents_reuse(self):
        self.adapter.close()
        with self.assertRaises(RuntimeError):
            self.adapter.connection()
