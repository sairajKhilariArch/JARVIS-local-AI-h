"""Native bridge adapter for the existing authenticated Saarthi client."""
import threading
from brain.legacy.app.saarthi.client import SaarthiClient
from brain.legacy.app.saarthi.config import SaarthiConfig

class NativeSaarthi:
    def __init__(self, client=None):
        self.client = client
        self.lock = threading.Lock()
        self.pending = {}
        self.closed = False

    def connection(self):
        if self.closed:
            raise RuntimeError("Saarthi connection closed")
        if self.client is None:
            config = SaarthiConfig.from_env()
            if not config.enabled or not config.verify_tls or not config.host_token:
                raise RuntimeError("Saarthi authentication and verified TLS required")
            self.client = SaarthiClient(config)
        return self.client

    def close(self):
        self.closed = True
        self.pending.clear()
        if self.client is not None:
            self.client.close()

    def status(self):
        status = self.connection().check_connection()
        return status.to_dict()

    def prepare(self, action, payload):
        client = self.connection()
        if action == "create":
            name = payload.get("name")
            if not isinstance(name, str) or not name.strip():
                raise ValueError("Project name required")
            proposal = ("create", name.strip(), payload.get("folder", ""))
        elif action == "activate":
            proposal = ("activate", payload["id"], client.prepare_workspace_activation(payload["id"]))
        elif action == "submit":
            proposal = ("submit", payload["id"], client.prepare_task_submission(payload["id"], payload["text"]))
        elif action == "cancel":
            proposal = ("cancel", payload["id"], client.prepare_run_cancellation(payload["id"]))
        else:
            raise ValueError("Unsupported operation")
        import secrets
        token = secrets.token_urlsafe(24)
        self.pending.clear()
        self.pending[token] = proposal
        return {"token": token, "action": action, "preview": str(payload)}

    def execute(self, action, payload):
        with self.lock:
            if action == "confirm":
                proposal = self.pending.pop(payload.get("token"), None)
                if proposal is None:
                    raise ValueError("Confirmation required")
                client = self.connection()
                kind = proposal[0]
                if kind == "create":
                    return client.create_project(proposal[1], proposal[2]).to_dict()
                if kind == "activate":
                    return client.activate_project(proposal[1], confirmation=proposal[2].confirm(True)).to_dict()
                if kind == "submit":
                    return client.submit_development_task(proposal[1], proposal[2].task_description, confirmation=proposal[2].confirm(True)).to_dict()
                return client.cancel_run(proposal[1], confirmation=proposal[2].confirm(True)).to_dict()
            if action == "reject":
                self.pending.clear()
                return {"cancelled": True}
            client = self.connection()
            if action == "projects": return client.list_projects().to_dict()
            if action == "runs": return client.list_recent_runs().to_dict()
            if action == "run": return client.get_run(payload["id"]).to_dict()
            if action == "progress":
                detail = client.get_run(payload["id"]).to_dict()
                return {"progress": detail}
            if action == "result":
                detail = client.get_run(payload["id"]).to_dict()
                return {"result": detail}
            if action in ("create", "activate", "submit", "cancel"):
                return {"confirmation": self.prepare(action, payload)}
            raise ValueError("Unsupported operation")
