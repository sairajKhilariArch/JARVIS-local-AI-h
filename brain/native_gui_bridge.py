"""Native GUI adapter for the existing Python assistant.

NDJSON is the transport; stdout must contain protocol messages only.
"""
import json
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

# Capture the protocol channel before importing legacy code.
_protocol_stdout = sys.stdout
sys.stdout = sys.stderr
if hasattr(_protocol_stdout, "reconfigure"):
    _protocol_stdout.reconfigure(encoding="utf-8", errors="backslashreplace")

from brain.legacy_bootstrap import install
install()

_lock = threading.Lock()
def emit(kind, **fields):
    with _lock:
        _protocol_stdout.write(json.dumps({"type": kind, **fields}, ensure_ascii=False) + "\n")
        _protocol_stdout.flush()

def main():
    sys.stdout = sys.stderr
    from app.assistant import JARVIS
    assistant = JARVIS()
    executor_lock = threading.Lock()
    stop = threading.Event()
    def run(text):
        try:
            previous = ""
            def chunk(full):
                nonlocal previous
                if not stop.is_set():
                    full = str(full)
                    if full.startswith(previous):
                        emit("text_delta", text=full[len(previous):])
                    else:
                        emit("text_replace", text=full)
                    previous = full
            result = assistant.ask(text, on_chunk=chunk, should_stop=stop.is_set)
            if not stop.is_set():
                emit("speak", text=str(result or ""))
        except Exception as exc:
            emit("error", text=str(exc))
        finally:
            emit("turn_done")
            executor_lock.release()
    emit("ready")
    worker = None
    for line in sys.stdin:
        try:
            command = json.loads(line)
            if not isinstance(command, dict):
                raise ValueError("Command must be a JSON object")
            kind = command.get("type")
            if kind == "shutdown":
                stop.set()
                break
            if kind == "cancel":
                stop.set()
                emit("status", text="Cancelling")
                continue
            if kind != "user_text":
                emit("error", text="Unsupported command")
                continue
            text = command.get("text")
            if not isinstance(text, str) or not text.strip():
                emit("error", text="Empty message")
                continue
            if not executor_lock.acquire(blocking=False):
                emit("error", text="Assistant busy")
                continue
            stop.clear()
            worker = threading.Thread(target=run, args=(text,), daemon=True)
            worker.start()
        except (ValueError, TypeError) as exc:
            emit("error", text=str(exc))
    stop.set()
    if worker:
        worker.join(timeout=2)

if __name__ == "__main__":
    main()
