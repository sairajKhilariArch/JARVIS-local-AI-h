"""Native bridge adapter for the existing authenticated Saarthi client."""
import threading
from legacy.app.saarthi.client import SaarthiClient
from legacy.app.saarthi.config import SaarthiConfig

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
