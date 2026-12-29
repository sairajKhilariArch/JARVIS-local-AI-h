"""Fail-closed native GUI confirmation broker.

This adapter is opt-in; callers must route execution through it. Never expose
the underlying executor's confirmed flag to an untrusted transport.
"""
from copy import deepcopy
from secrets import token_urlsafe
from threading import Lock

class ConfirmationBroker:
    def __init__(self, executor):
        self.executor = executor
        self._pending = {}
        self._lock = Lock()

    def request(self, name, arguments):
        result = self.executor.execute(name, arguments, confirmed=False)
        if not result.needs_confirmation:
            return None, result
        with self._lock:
            if len(self._pending) >= 128:
                raise RuntimeError("Too many pending confirmations")
            token = token_urlsafe(24)
            while token in self._pending:
                token = token_urlsafe(24)
            self._pending[token] = (name, deepcopy(arguments or {}))
        return token, result

    def resolve(self, token, approved):
        with self._lock:
            call = self._pending.pop(token, None)
        if call is None:
            raise ValueError("Unknown or expired confirmation")
        if approved is not True:
            return None
        return self.executor.execute(*call, confirmed=True)

    def clear(self):
        with self._lock:
            self._pending.clear()
