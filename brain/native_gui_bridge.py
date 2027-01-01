"""Native GUI adapter for the existing Python assistant.

NDJSON is the transport; stdout must contain protocol messages only.
"""
import json
import os
import tempfile
import sys
import threading
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

# Capture the protocol channel before importing legacy code.
_protocol_stdout = sys.stdout
sys.stdout = sys.stderr
if hasattr(_protocol_stdout, "reconfigure"):
    _protocol_stdout.reconfigure(encoding="utf-8", errors="backslashreplace")

from brain.config.settings import Settings

_lock = threading.Lock()
def emit(kind, **fields):
    with _lock:
        _protocol_stdout.write(json.dumps({"type": kind, **fields}, ensure_ascii=False) + "\n")
        _protocol_stdout.flush()

def _get_json(url):
    with urllib.request.urlopen(url, timeout=2.5) as response:
        return json.loads(response.read().decode("utf-8"))

def _probe_lmstudio():
    lm_base = str(getattr(Settings, "LM_STUDIO_BASE_URL", "http://127.0.0.1:1234/v1") or "").rstrip("/")
    lm_url = lm_base + "/models" if lm_base.endswith("/v1") else lm_base + "/v1/models"
    try:
        data = _get_json(lm_url)
        items = data.get("data", []) if isinstance(data, dict) else []
        models = [str(item.get("id", "")).strip() for item in items if isinstance(item, dict) and str(item.get("id", "")).strip()]
        status = ", ".join(models) if models else "Connected; no models reported"
    except Exception as error:
        models = []
        status = f"Unavailable ({type(error).__name__})"
    return models, status

def _probe_ollama():
    ollama_base = str(os.environ.get("OLLAMA_HOST", "http://127.0.0.1:11434") or "http://127.0.0.1:11434").rstrip("/")
    if "://" not in ollama_base:
        ollama_base = "http://" + ollama_base
    try:
        data = _get_json(ollama_base + "/api/tags")
        items = data.get("models", []) if isinstance(data, dict) else []
        models = [str(item.get("name", "")).strip() for item in items if isinstance(item, dict) and str(item.get("name", "")).strip()]
        status = ", ".join(models) if models else "Connected; no models installed"
    except Exception as error:
        models = []
        status = f"Unavailable ({type(error).__name__})"
    return models, status

def list_local_models():
    """Report models currently served by LM Studio and Ollama."""
    _, lm_status = _probe_lmstudio()
    _, ollama_status = _probe_ollama()
    emit("provider_models", lmstudio=lm_status, ollama=ollama_status)

def collect_model_options():
    """Model choices for the active provider and the selected model."""
    try:
        from brain.app.llm_providers import active_connection
        connection = active_connection()
    except Exception:
        connection = None
    provider = str(getattr(connection, "provider", "lmstudio") or "lmstudio")
    label = str(getattr(connection, "label", "") or ("LM Studio" if provider == "lmstudio" else "FreeLLMAPI"))
    active = str(getattr(connection, "model", "") or getattr(Settings, "LLM_MODEL", "") or "").strip()
    if provider == "lmstudio":
        models, _ = _probe_lmstudio()
    else:
        models = ["auto"]
    if active and active not in models:
        models.insert(0, active)
    return [{"id": model, "name": model} for model in models], active, label

def emit_model_options():
    models, active, provider = collect_model_options()
    emit("model_options", models=models, active=active, provider=provider)

def memory_context_enabled(prefs, default=True):
    if prefs is None:
        return default
    value = prefs.get("memory_context")
    return value if type(value) is bool else default

def collect_memory_context(assistant, limit=2400):
    """Short, plain-text memory notes for the assistant system prompt."""
    parts = []
    memory = getattr(assistant, "memory", None)
    if memory is not None and callable(getattr(memory, "list_all", None)):
        try:
            raw = str(memory.list_all()).strip()
            if raw and raw != "Memory is empty.":
                parts.extend(line.strip() for line in raw.splitlines() if line.strip())
        except Exception:
            pass
    try:
        from brain.managed_memory import MemoryStore
        store = MemoryStore()
        try:
            rows = store.list("")
        except PermissionError:
            rows = []
        for row in rows if isinstance(rows, list) else []:
            if isinstance(row, dict):
                text = row.get("text")
                if isinstance(text, str) and text.strip():
                    parts.append(" ".join(text.split()))
    except Exception:
        pass
    unique = []
    for part in parts:
        clean = " ".join(str(part).split())
        if clean and clean not in unique:
            unique.append(clean)
    return "\n".join(f"- {item}" for item in unique)[:limit]

def audio_settings_path():
    base = Path(os.environ.get("LOCALAPPDATA", Path.home() / ".local" / "state"))
    return base / "jarvis" / "native-audio-v1.json"

def save_audio_settings(input_device, output_device):
    path = audio_settings_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as stream:
            temporary = Path(stream.name)
            json.dump({"version": 1, "input_device": input_device, "output_device": output_device}, stream)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)

def restore_audio_settings(sd):
    try:
        data = json.loads(audio_settings_path().read_text(encoding="utf-8"))
        if not isinstance(data, dict) or type(data.get("version")) is not int or data["version"] != 1:
            raise ValueError("Invalid audio settings")
        selected = []
        for key, check in (("input_device", sd.check_input_settings), ("output_device", sd.check_output_settings)):
            value = data.get(key)
            if value is not None and (type(value) is not int or value < 0):
                value = None
            if value is not None:
                try:
                    check(device=value, channels=1)
                except Exception:
                    value = None
            selected.append(value)
        return tuple(selected)
    except (OSError, ValueError, TypeError):
        return None, None

def voice_settings_path():
    return audio_settings_path().with_name("native-voice-v1.json")

def save_voice_parameters(speed, volume):
    path = voice_settings_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as stream:
            temporary = Path(stream.name)
            json.dump({"version": 1, "speed": speed, "volume": volume}, stream, allow_nan=False)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)

def restore_voice_parameters():
    import math
    try:
        data = json.loads(voice_settings_path().read_text(encoding="utf-8"))
        speed, volume = data["speed"], data["volume"]
        if type(data.get("version")) is not int or data["version"] != 1 or type(speed) not in (int, float) or type(volume) not in (int, float):
            raise ValueError("Invalid voice settings")
        if not math.isfinite(speed) or not math.isfinite(volume) or not (0.5 <= speed <= 2 and 0 <= volume <= 1):
            raise ValueError("Invalid voice settings")
        return float(speed), float(volume)
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        return 1.0, 1.0

def enumerate_audio_devices(sd):
    """Return JSON-safe PortAudio device descriptors."""
    devices = []
    for index, device in enumerate(sd.query_devices()):
        inputs = int(device["max_input_channels"])
        outputs = int(device["max_output_channels"])
        if inputs > 0 or outputs > 0:
            devices.append({"index": index, "name": str(device["name"]),
                            "input": inputs > 0, "output": outputs > 0})
    return devices

def voice_text(result):
    """Reject explicitly low-confidence Whisper output before sending it to the model."""
    if isinstance(result, dict):
        if result.get("confidence") == "low" or result.get("low_confidence") is True:
            return ""
        value = result.get("text", "")
    else:
        if getattr(result, "confidence", None) == "low":
            return ""
        value = getattr(result, "text", "")
    return str(value or "").strip()

_LEGACY_AGENTS = (
    ("delegation", "Delegate complex work across agents in parallel: 'delegate ... in parallel'"),
    ("documents", "Analyze or summarize a file: 'analyze <file path>'"),
    ("librarian", "Research a GitHub repository: 'research <repo url>'"),
    ("reviewer", "Review code or a git diff: 'review <file path>'"),
    ("memory", "Remember or recall facts: 'remember that ...' or 'what do you remember'"),
    ("session_search", "Search past conversations: 'search past conversations for ...'"),
    ("code_runner", "Run a short Python snippet: 'run python ...'"),
    ("scheduler", "Schedule reminders: 'remind me in 10 minutes to ...'"),
    ("tts_text", "Prepare text for speech: 'speech text ...'"),
    ("app_discovery", "Find installed apps: 'open <app name>'"),
    ("locations", "Find folders on this PC: 'where is my ... folder'"),
    ("files", "File commands: 'list files in ...'"),
    ("projects", "Explain project files: 'analyze this project'"),
    ("computer_use", "Desktop control through the backend approval checks"),
    ("tasks", "Natural-language tasks: 'open notepad'"),
    ("workflows", "Plan development workflows with approval checks"),
    ("tool_system", "Checked tool runner"),
)

def describe_agents(assistant):
    """Real legacy agent objects attached to the running assistant."""
    rows = []
    for attr, hint in _LEGACY_AGENTS:
        agent = getattr(assistant, attr, None)
        if agent is None:
            kind, status = "Unavailable", "Off"
        else:
            kind = type(agent).__name__
            status = "Running" if getattr(agent, "running", False) else "Ready"
            if attr == "tool_system":
                registry = getattr(agent, "registry", None)
                try:
                    names = list(registry.names())
                except Exception:
                    names = []
                if names:
                    shown = ", ".join(names[:6])
                    hint = f"{len(names)} checked tools: {shown}" + (" ..." if len(names) > 6 else "")
        rows.append({"name": attr.replace("_", " ").title(), "kind": kind, "status": status, "hint": hint})
    return rows

def describe_tools(assistant):
    """Real registered tools and recent audit records from the backend."""
    rows = []
    recent = []
    pipeline = getattr(assistant, "tool_system", None)
    registry = getattr(pipeline, "registry", None)
    try:
        tools = registry.tools() if registry is not None else ()
    except Exception:
        tools = ()
    for tool in tools:
        permissions = ", ".join(str(p) for p in (getattr(tool, "permissions", ()) or ())) or "no scope"
        kind = f"{getattr(tool, 'category', 'general')} · {permissions}"
        status = "Needs approval" if getattr(tool, "destructive", False) else "Allowed"
        description = " ".join(str(getattr(tool, "description", "")).split())[:300]
        rows.append({"name": str(getattr(tool, "name", "")), "kind": kind, "status": status, "hint": description})
    audit = getattr(pipeline, "audit", None)
    records = list(getattr(audit, "records", ()) or ())[-12:]
    for record in reversed(records):
        try:
            when = time.strftime("%H:%M:%S", time.localtime(float(getattr(record, "time", 0) or 0)))
        except Exception:
            when = ""
        message = " ".join(str(getattr(record, "message", "")).split())[:160]
        line = f"{when} {getattr(record, 'tool', '')} — {getattr(record, 'status', '')}".strip()
        recent.append(line + (f": {message}" if message else ""))
    return rows, recent

def describe_task_plan(assistant):
    """Text for the last real task plan, or an honest empty state."""
    planner = getattr(assistant, "planner", None)
    plan = getattr(planner, "_last_plan", None) if planner is not None else None
    if plan is None:
        return "No task plan yet. Ask in Chat for two or more actions, for example: open notepad then open calculator."
    lines = [f"Goal: {getattr(plan, 'goal', '')}", f"Status: {getattr(plan, 'status', '')}", ""]
    marks = {"done": "done", "failed": "failed", "waiting": "waiting", "skipped": "skipped", "running": "running"}
    for number, step in enumerate(getattr(plan, "steps", ()) or (), 1):
        state = marks.get(str(getattr(step, "status", "")), "pending")
        detail = " ".join(str(getattr(step, "message", "")).split())[:240]
        reason = " ".join(str(getattr(step, "reason", "")).split())[:160]
        line = f"{number}. [{state}] {getattr(step, 'tool', '')}"
        if reason:
            line += f" — {reason}"
        if detail:
            line += f" ({detail})"
        lines.append(line)
    return "\n".join(lines)

def wait_for_wake(stop):
    """Wait for one local Hey JARVIS detection; cancellation closes the stream."""
    import numpy as np
    import sounddevice as sd
    from openwakeword.model import Model
    from brain.speech.wake_listener import SAMPLE_RATE, CHUNK_SIZE, THRESHOLD
    model = Model(wakeword_models=["hey_jarvis"], inference_framework="onnx")
    with sd.InputStream(samplerate=SAMPLE_RATE, channels=1, dtype="int16",
                        blocksize=CHUNK_SIZE, device=Settings.VOICE_INPUT_DEVICE) as microphone:
        while not stop.is_set():
            audio, overflow = microphone.read(CHUNK_SIZE)
            if overflow:
                continue
            scores = model.predict(np.squeeze(audio))
            if any(float(score) >= THRESHOLD for score in scores.values()):
                return True
    return False

_VOICE_LANGUAGES = ("en", "hi", "mr")
_ENGINE_LABELS = {"piper": "Piper", "maya": "Maya 2 Native"}

def load_voice_preferences():
    """User interface preferences, or None when they cannot be read."""
    try:
        from brain.app.ui.prefs import Preferences
        return Preferences()
    except Exception:
        return None

def _engine_rows(agent):
    return [{"id": engine_id, "name": _ENGINE_LABELS.get(engine_id, engine_id.title())}
            for engine_id in agent.available_engines()]

def _voice_rows(agent, prefs, code):
    """Voice rows and the selected id for one language on the active engine."""
    if agent.active_engine_id == "maya":
        try:
            from brain.voice.maya_engine import DEFAULT_VOICE, VOICES, voices_for
        except Exception:
            return [{"id": "", "name": "No voice downloaded"}], ""
        saved = prefs.get("maya_voice_choices") if prefs is not None else None
        saved = saved if isinstance(saved, dict) else {}
        picked = str(saved.get(code) or "")
        rows, names = [], []
        for info in voices_for(code):
            name = str(info.get("name", ""))
            if not name:
                continue
            gender = str(info.get("gender", "")).strip()
            names.append(name)
            rows.append({"id": name, "name": f"{name} · {gender}" if gender else name})
        if picked not in names:
            default = str(DEFAULT_VOICE)
            picked = default if default in names else (names[0] if names else "")
        if not rows:
            rows = [{"id": "", "name": "No voice downloaded"}]
            picked = ""
        return rows, picked
    catalog = getattr(Settings, "PIPER_VOICES", {}) or {}
    choices = getattr(Settings, "PIPER_VOICE_CHOICES", {}) or {}
    picked = str(choices.get(code) or "")
    rows = []
    for voice_id, info in catalog.items():
        if not isinstance(info, dict) or info.get("language") != code:
            continue
        path = info.get("path")
        if not path or not Path(path).is_file():
            continue
        name = str(info.get("name") or voice_id)
        gender = str(info.get("gender") or "").strip()
        label = f"{name} · {gender}" if gender else name
        if info.get("default"):
            label += " · Default"
        rows.append({"id": str(voice_id), "name": label})
    ids = [row["id"] for row in rows]
    if picked not in ids:
        picked = ids[0] if ids else ""
    if not rows:
        rows = [{"id": "", "name": "No voice downloaded"}]
    return rows, picked

def emit_voice_settings(agent, prefs):
    emit("voice_engines", engines=_engine_rows(agent), active=agent.active_engine_id)
    for code in _VOICE_LANGUAGES:
        rows, selected = _voice_rows(agent, prefs, code)
        emit("voice_list", language=code, voices=rows, selected=selected)

def apply_saved_voices(agent, prefs, engine_id):
    """Apply saved per-language voices to one engine. Errors stay quiet."""
    if prefs is None:
        return
    choices = prefs.get("maya_voice_choices" if engine_id == "maya" else "voice_choices")
    if not isinstance(choices, dict):
        return
    catalog = getattr(Settings, "PIPER_VOICES", {}) or {}
    for code, value in choices.items():
        if code not in _VOICE_LANGUAGES or not isinstance(value, str) or not value.strip():
            continue
        if engine_id != "maya":
            info = catalog.get(value)
            if not isinstance(info, dict) or info.get("language") != code:
                continue
            Settings.PIPER_VOICE_CHOICES[code] = value
        try:
            agent.engine.set_voice(code, value)
        except Exception:
            pass

def create_speech_agent():
    """Shared speech agent with the saved engine and voices applied."""
    from brain.voice.speech_agent import SpeechAgent
    prefs = load_voice_preferences()
    agent = SpeechAgent()
    if prefs is not None:
        engine_id = str(prefs.get("speech_engine") or "piper")
        if engine_id in agent.available_engines():
            try:
                agent.set_engine(engine_id)
            except Exception:
                pass
        apply_saved_voices(agent, prefs, agent.active_engine_id)
    return agent, prefs

def reply_language(text, assistant=None):
    """Speech language for one reply: the text first, then saved defaults."""
    try:
        from brain.language.detector import detect_language
        detection = detect_language(text)
        if not detection.needs_clarification and detection.language in _VOICE_LANGUAGES:
            return detection.language
    except Exception:
        pass
    language = getattr(assistant, "language", None)
    if language in _VOICE_LANGUAGES:
        return language
    code = str(getattr(Settings, "SPEECH_DEFAULT_LANGUAGE", "en") or "en").lower()
    return code if code in _VOICE_LANGUAGES else "en"

def speak_with_agent(agent, text, stop_event=None, assistant=None):
    """Speak one reply with the selected engine and return True on sound."""
    if stop_event is not None and stop_event.is_set():
        return False
    return bool(agent.speak(text, language=reply_language(text, assistant)))

def stop_speech(agent):
    try:
        agent.stop()
    except Exception:
        pass

def main(assistant=None, commands=None):
    sys.stdout = sys.stderr
    if assistant is None:
        from brain.app.assistant import JARVIS
        assistant = JARVIS()
    Settings.TTS_SPEED, Settings.TTS_VOLUME = restore_voice_parameters()
    if commands is None:
        if hasattr(sys.stdin, "reconfigure"):
            sys.stdin.reconfigure(encoding="utf-8", errors="strict")
        commands = sys.stdin
    pipeline = getattr(assistant, "tool_system", None)
    if pipeline is not None and hasattr(pipeline, "confirmation_listener"):
        def approval_changed(pending):
            if pending is None:
                emit("approval_cleared")
            else:
                emit("approval_requested", token=pending["native_token"], tool=pending["request"].name, message=str(pending["request"].arguments))
        pipeline.confirmation_listener = approval_changed
    executor_lock = threading.Lock()
    stop = threading.Event()
    finish_recording = threading.Event()
    playback_stop = threading.Event()
    pending_memory = {}
    from brain.native_saarthi import NativeSaarthi
    saarthi = NativeSaarthi()
    from brain.native_screen import NativeScreen
    computer = NativeScreen()
    speech, prefs = create_speech_agent()
    memory_on = memory_context_enabled(prefs)
    temporary_chat = False
    if prefs is not None:
        try:
            from brain.app.llm_providers import apply_preferences
            apply_preferences(prefs)
        except Exception:
            pass
    operation = None  # owned by the command loop; only the matching worker uses it
    def run(text, auto_speak=False, approval=None, release=True, turn_playback=None):
        failed = False
        try:
            previous = ""
            def chunk(full):
                nonlocal previous
                if not stop.is_set():
                    full = str(full)
                    if full == previous:
                        return
                    if full.startswith(previous):
                        emit("text_delta", text=full[len(previous):], offset=len(previous))
                    else:
                        emit("text_replace", text=full)
                    previous = full
            if approval is not None:
                result = pipeline.resolve_native(*approval)
            else:
                try:
                    use_memory = memory_on and not temporary_chat
                    assistant.memory_context = collect_memory_context(assistant) if use_memory else ""
                except Exception:
                    try:
                        assistant.memory_context = ""
                    except Exception:
                        pass
                result = assistant.ask(text, on_chunk=chunk, should_stop=stop.is_set)
            if not stop.is_set():
                reply = str(result) if result and str(result).strip() else previous
                emit("speak", text=reply)
                if auto_speak and reply.strip() and not stop.is_set():
                    try:
                        playback = turn_playback if turn_playback is not None else playback_stop
                        playback.clear()
                        emit("status", text="Speaking", output=speech.active_engine_id)
                        spoken = speak_with_agent(speech, reply, playback, assistant)
                        if not spoken and not playback.is_set() and not stop.is_set():
                            emit("error", text=speech.last_error or "Speech playback failed. Check the voice model and output device.")
                        elif spoken and not playback.is_set():
                            emit("status", text="Speech finished")
                    except Exception as exc:
                        emit("error", text=f"Speech playback failed: {exc}")
            elif auto_speak and playback_stop.is_set():
                emit("status", text="Speech stopped")
        except Exception as exc:
            failed = True
            if not stop.is_set():
                emit("error", text=str(exc))
        finally:
            emit("turn_done", cancelled=stop.is_set(), failed=failed)
            if release:
                executor_lock.release()
    emit("ready", protocol_version=1)
    worker = None
    for line in commands:
        try:
            if len(line.encode("utf-8")) > 1_000_000:
                raise ValueError("Command exceeds size limit")
            command = json.loads(line)
            if not isinstance(command, dict):
                raise ValueError("Command must be a JSON object")
            kind = command.get("type")
            if not isinstance(kind, str) or not kind:
                raise ValueError("Command type must be a non-empty string")
            if kind == "reset_conversation":
                if not executor_lock.acquire(blocking=False):
                    emit("error", text="Assistant busy")
                    continue
                try:
                    assistant.reset()
                    emit("conversation_reset")
                except Exception as exc:
                    emit("error", text=str(exc))
                finally:
                    executor_lock.release()
                continue
            if kind == "memory_manage":
                try:
                    from brain.managed_memory import MemoryStore
                    store = MemoryStore()
                    action = command.get("action", "list")
                    if action == "privacy":
                        pending_memory.clear()
                        enabled = command.get("enabled")
                        if type(enabled) is not bool: raise ValueError("Invalid privacy setting")
                        emit("memory_privacy", enabled=store.privacy(enabled))
                        continue
                    if action == "privacy_status":
                        emit("memory_privacy", enabled=store.privacy())
                        continue
                    if action == "cancel":
                        pending_memory.clear()
                        emit("memory_result", rows=store.list())
                        continue
                    if action == "prepare":
                        import secrets
                        operation = command.get("operation")
                        if operation not in ("add", "edit", "delete"):
                            raise ValueError("Invalid operation")
                        memory_id = command.get("id")
                        if operation != "add" and (type(memory_id) is not int or not any(row["id"] == memory_id for row in store.list())):
                            raise ValueError("Invalid memory ID")
                        text = None if operation == "delete" else store.validate(command.get("text"))
                        pending_memory.clear()
                        token = secrets.token_urlsafe(24)
                        pending_memory[token] = (operation, memory_id, text)
                        emit("memory_confirmation", token=token, operation=operation, id=memory_id, text=text)
                        continue
                    if action == "confirm":
                        operation, memory_id, text = pending_memory.pop(command.get("token"), (None, None, None))
                        if operation is None:
                            raise ValueError("Invalid confirmation")
                        if operation == "add": store.add(text)
                        elif operation == "edit": store.edit(memory_id, text)
                        else: store.delete(memory_id)
                        emit("memory_result", rows=store.list())
                        continue
                    if action != "list":
                        raise ValueError("Explicit confirmation required")
                    try:
                        rows = store.list(command.get("query", ""))
                    except PermissionError:
                        emit("memory_privacy", enabled=False)
                        rows = []
                    emit("memory_result", rows=rows)
                except PermissionError:
                    pending_memory.clear()
                    emit("memory_privacy", enabled=False)
                    emit("memory_error", text="Managed memory is disabled")
                except Exception:
                    pending_memory.clear()
                    emit("memory_error", text="Managed memory request failed")
                continue
            if kind == "computer_action":
                try:
                    action = command.get("action")
                    if action == "route": result = {"confirmation": computer.route_text(command.get("text", ""))}
                    elif action == "prepare": result = {"confirmation": computer.prepare_action(command["operation"], command.get("arguments", {}))}
                    elif action == "resolve": result = computer.resolve_action(command.get("token"), command.get("approved"))
                    else: raise ValueError("Unsupported action")
                    emit("screen_result", data=result)
                except Exception:
                    emit("screen_result", data={"error": "Computer action failed or was rejected"})
                continue
            if kind in ("vision_screen", "vision_image", "list_applications"):
                try:
                    from brain.native_screen import NativeScreen
                    screen = NativeScreen()
                    if kind == "vision_screen": result = screen.analyse_screen(command.get("question") or "Describe this screen")
                    elif kind == "vision_image": result = screen.analyse(command["path"], command.get("question") or "Describe this image")
                    else: result = screen.applications()
                    emit("screen_result", data=result)
                except Exception:
                    emit("screen_result", data={"error": "Local vision or application discovery unavailable"})
                continue
            if kind == "screen_read":
                try:
                    from brain.native_screen import NativeScreen
                    emit("screen_result", data=NativeScreen().read())
                except Exception:
                    emit("screen_result", data={"error": "Local screen reading unavailable"})
                continue
            if kind == "saarthi_action":
                try:
                    emit("saarthi_result", data=saarthi.execute(command.get("action"), command.get("payload", {})))
                except Exception:
                    emit("saarthi_result", data={"error": "Saarthi operation failed; check connection and input"})
                continue
            if kind == "saarthi_status":
                try:
                    emit("saarthi_result", data=saarthi.status())
                except Exception:
                    emit("saarthi_result", data={"ready": False, "error": "Saarthi unavailable or not configured"})
                continue
            if kind == "list_agents":
                try:
                    emit("agents", agents=describe_agents(assistant))
                except Exception:
                    emit("error", text="Agent status could not be read")
                continue
            if kind == "list_tools":
                try:
                    rows, recent = describe_tools(assistant)
                    emit("tools", tools=rows, recent=recent)
                except Exception:
                    emit("error", text="Tool status could not be read")
                continue
            if kind == "get_task_plan":
                try:
                    emit("task_plan", text=describe_task_plan(assistant))
                except Exception:
                    emit("task_plan", text="Task plan could not be read.")
                continue
            if kind == "attachment_read":
                try:
                    from brain.attachments import (
                        AttachmentError,
                        check_path,
                        is_image,
                        read_text_file,
                    )
                    resolved, ext, size = check_path(command.get("path"))
                    if is_image(ext):
                        raise AttachmentError("Use Analyze image for pictures. Text and code files attach here.")
                    block = read_text_file(resolved, ext, size)
                    emit("attachment", name=resolved.name, text=block)
                except Exception as exc:
                    emit("attachment_error", text=str(exc) or "Attachment failed")
                continue
            if kind == "get_memory":
                if executor_lock.locked():
                    emit("error", text="Assistant busy; memory was not read")
                    continue
                memory = getattr(assistant, "memory", None)
                if memory is None or not callable(getattr(memory, "list_all", None)):
                    emit("memory_snapshot", text="Persistent memory is disabled or unavailable.")
                else:
                    try:
                        raw_memory = str(memory.list_all())
                        preview = "".join(ch for ch in raw_memory if ch in "\n\r\t" or ord(ch) >= 32 and ord(ch) != 127)
                        if len(preview) > 16000:
                            preview = preview[:15980] + "\n[Preview truncated]"
                        emit("memory_snapshot", text=preview)
                    except Exception:
                        emit("memory_snapshot", text="Persistent memory could not be read.")
                continue
            if kind == "set_voice_parameters":
                speed, volume = command.get("speed"), command.get("volume")
                if type(speed) not in (int, float) or type(volume) not in (int, float) or not (0.5 <= speed <= 2.0 and 0.0 <= volume <= 1.0):
                    emit("error", text="Invalid voice speed or volume")
                    continue
                if executor_lock.locked():
                    emit("error", text="Assistant busy")
                    continue
                save_voice_parameters(float(speed), float(volume))
                Settings.TTS_SPEED, Settings.TTS_VOLUME = float(speed), float(volume)
                emit("voice_parameters", speed=Settings.TTS_SPEED, volume=Settings.TTS_VOLUME)
                continue
            if kind == "list_model_options":
                emit_model_options()
                continue
            if kind == "set_model":
                model = command.get("model")
                if not isinstance(model, str) or not model.strip() or len(model) > 200 or any(ord(ch) < 32 for ch in model):
                    emit("error", text="Invalid model name")
                    continue
                if executor_lock.locked():
                    emit("error", text="Assistant busy; model was not changed")
                    continue
                chosen = model.strip()
                try:
                    from brain.app.llm_providers import active_connection, save_selected_model
                    connection = active_connection()
                    if prefs is not None:
                        save_selected_model(prefs, connection.provider, chosen)
                    else:
                        Settings.LLM_MODEL = chosen
                        if connection.provider == "lmstudio":
                            Settings.LM_STUDIO_MODEL = chosen
                        else:
                            Settings.FREELLMAPI_MODEL = chosen
                    llm = getattr(assistant, "llm", None)
                    if llm is not None and callable(getattr(llm, "_refresh_settings", None)):
                        try:
                            llm._refresh_settings()
                        except Exception:
                            pass
                except Exception as exc:
                    emit("error", text=f"Model switch failed: {exc}")
                    continue
                emit_model_options()
                continue
            if kind == "set_memory_context":
                enabled = command.get("enabled")
                if type(enabled) is not bool:
                    emit("error", text="Invalid memory context setting")
                    continue
                if prefs is not None:
                    prefs.set("memory_context", enabled)
                memory_on = enabled
                emit("memory_context", enabled=memory_on, active=memory_on and not temporary_chat)
                continue
            if kind == "set_temporary_chat":
                temporary = command.get("temporary")
                if type(temporary) is not bool:
                    emit("error", text="Invalid temporary chat setting")
                    continue
                temporary_chat = temporary
                emit("memory_context", enabled=memory_on, active=memory_on and not temporary_chat)
                continue
            if kind == "get_settings":
                try:
                    import sounddevice as sd
                    Settings.VOICE_INPUT_DEVICE, Settings.VOICE_OUTPUT_DEVICE = restore_audio_settings(sd)
                except Exception:
                    Settings.VOICE_INPUT_DEVICE = Settings.VOICE_OUTPUT_DEVICE = None
                emit("settings", supported_languages=["en", "hi", "mr"], speech_language=("auto" if Settings.SPEECH_AUTO_DETECT else Settings.SPEECH_DEFAULT_LANGUAGE),
                     input_device=Settings.VOICE_INPUT_DEVICE, output_device=Settings.VOICE_OUTPUT_DEVICE)
                emit("memory_context", enabled=memory_on, active=memory_on and not temporary_chat)
                emit_voice_settings(speech, prefs)
                continue
            if kind == "list_models":
                list_local_models()
                continue
            if kind == "list_audio_devices":
                try:
                    import sounddevice as sd
                    devices = enumerate_audio_devices(sd)
                    input_device, output_device = restore_audio_settings(sd)
                    Settings.VOICE_INPUT_DEVICE, Settings.VOICE_OUTPUT_DEVICE = input_device, output_device
                    emit("audio_device_list", devices=devices)
                    emit("audio_devices", input_device=input_device, output_device=output_device)
                except Exception:
                    emit("error", text="Audio device enumeration failed")
                continue
            if kind == "set_audio_devices":
                if executor_lock.locked():
                    emit("error", text="Assistant busy")
                    continue
                input_device, output_device = command.get("input_device"), command.get("output_device")
                if any(value is not None and (type(value) is not int or value < 0) for value in (input_device, output_device)):
                    emit("error", text="Audio devices must be non-negative integer indices or null")
                    continue
                try:
                    import sounddevice as sd
                    if input_device is not None:
                        sd.check_input_settings(device=input_device, channels=1)
                    if output_device is not None:
                        sd.check_output_settings(device=output_device, channels=1)
                except Exception:
                    emit("error", text="Audio device is unavailable")
                    continue
                try:
                    save_audio_settings(input_device, output_device)
                except OSError:
                    emit("error", text="Audio settings could not be saved")
                    continue
                Settings.VOICE_INPUT_DEVICE = input_device
                Settings.VOICE_OUTPUT_DEVICE = output_device
                emit("audio_devices", input_device=input_device, output_device=output_device)
                continue
            if kind == "set_speech_language":
                language = command.get("language")
                if language not in ("auto", "en", "hi", "mr"):
                    emit("error", text="Unsupported speech language")
                    continue
                if executor_lock.locked():
                    emit("error", text="Assistant busy")
                    continue
                Settings.SPEECH_AUTO_DETECT = language == "auto"
                if language != "auto":
                    Settings.SPEECH_DEFAULT_LANGUAGE = language
                emit("settings", speech_language=language,
                     input_device=Settings.VOICE_INPUT_DEVICE, output_device=Settings.VOICE_OUTPUT_DEVICE)
                continue
            if kind == "set_speech_engine":
                engine_id = command.get("engine")
                if not isinstance(engine_id, str) or engine_id not in speech.available_engines():
                    emit("error", text="Speech engine is not available")
                    continue
                stop_speech(speech)
                if not speech.set_engine(engine_id):
                    emit("error", text=speech.last_error or "Speech engine is not available")
                    continue
                if prefs is not None:
                    prefs.set("speech_engine", engine_id)
                apply_saved_voices(speech, prefs, engine_id)
                emit_voice_settings(speech, prefs)
                continue
            if kind == "set_voice":
                language = command.get("language")
                voice_id = command.get("voice")
                if language not in _VOICE_LANGUAGES or not isinstance(voice_id, str) or not voice_id.strip():
                    emit("error", text="Invalid voice selection")
                    continue
                try:
                    ok = bool(speech.set_voice(language, voice_id))
                except Exception:
                    ok = False
                if not ok:
                    emit("error", text=speech.last_error or "That voice is not available")
                    continue
                if speech.active_engine_id == "piper":
                    Settings.PIPER_VOICE_CHOICES[language] = voice_id
                if prefs is not None:
                    key = "maya_voice_choices" if speech.active_engine_id == "maya" else "voice_choices"
                    choices = prefs.get(key)
                    choices = dict(choices) if isinstance(choices, dict) else {}
                    choices[language] = voice_id
                    prefs.set(key, choices)
                emit_voice_settings(speech, prefs)
                continue
            if kind == "preview_voice":
                language = command.get("language")
                voice_id = command.get("voice")
                if language not in _VOICE_LANGUAGES or not isinstance(voice_id, str) or not voice_id.strip():
                    emit("error", text="Invalid voice preview")
                    continue
                if executor_lock.locked():
                    emit("error", text="Assistant busy")
                    continue
                def preview(language=language, voice_id=voice_id):
                    try:
                        emit("status", text="Playing voice preview", output=speech.active_engine_id)
                        if not speech.preview_voice(language, voice_id):
                            emit("error", text=speech.last_error or "Voice preview failed")
                    except Exception as exc:
                        emit("error", text=f"Voice preview failed: {exc}")
                threading.Thread(target=preview, daemon=True).start()
                continue
            if kind == "shutdown":
                stop.set()
                playback_stop.set()
                stop_speech(speech)
                break
            if kind == "cancel":
                if executor_lock.locked() and operation in ("text", "speech"):
                    stop.set()
                    playback_stop.set()
                    stop_speech(speech)
                    emit("status", text="Cancelling", operation=operation)
                continue
            if kind == "voice_output":
                text = command.get("text")
                if not isinstance(text, str) or not text.strip():
                    emit("error", text="Empty speech text")
                    continue
                if len(text.encode("utf-8")) > 200_000:
                    emit("error", text="Speech exceeds size limit")
                    continue
                if not executor_lock.acquire(blocking=False):
                    emit("error", text="Assistant busy")
                    continue
                operation = "speech"
                stop.clear()
                playback_stop.clear()
                def speak_text(text=text):
                    try:
                        emit("status", text="Speaking", output=speech.active_engine_id)
                        spoken = speak_with_agent(speech, text, playback_stop, assistant)
                        if not spoken and not playback_stop.is_set() and not stop.is_set():
                            emit("error", text=speech.last_error or "Speech playback failed. Check the voice model and output device.")
                    except Exception as exc:
                        if not stop.is_set():
                            emit("error", text=f"Speech playback failed: {exc}")
                    finally:
                        emit("voice_done", operation="speech")
                        executor_lock.release()
                worker = threading.Thread(target=speak_text, daemon=True)
                worker.start()
                continue
            if kind == "interrupt_speech":
                playback_stop.set()
                stop_speech(speech)
                emit("status", text="Speech stopped")
                continue
            if kind == "continuous_stop":
                if operation == "continuous":
                    stop.set()
                    playback_stop.set()
                    stop_speech(speech)
                continue
            if kind in ("continuous_start", "wake_start"):
                if not executor_lock.acquire(blocking=False):
                    emit("error", text="Assistant busy")
                    continue
                operation = "continuous"
                wake_required = kind == "wake_start"
                stop.clear()
                def conversation_loop():
                    try:
                        from brain.speech.recorder import VoiceRecorder
                        from brain.speech.recognizer import SpeechRecognizer
                        if wake_required:
                            emit("status", text="Waiting for Hey JARVIS")
                            if not wait_for_wake(stop):
                                return
                        recorder = VoiceRecorder()
                        recognizer = SpeechRecognizer()
                        with tempfile.TemporaryDirectory() as directory:
                            path = Path(directory) / "command.wav"
                            failures = 0
                            while not stop.is_set():
                                try:
                                    emit("status", text="Listening")
                                    path.unlink(missing_ok=True)
                                    if not recorder.record(path, stop_event=stop):
                                        if stop.wait(0.15):
                                            break
                                        continue
                                    if stop.is_set():
                                        break
                                    emit("status", text="Transcribing")
                                    result = recognizer.transcribe(path)
                                    text = voice_text(result)
                                    failures = 0
                                    if not text or stop.is_set():
                                        continue
                                    emit("accepted", text=text)
                                    playback_stop.clear()
                                    if stop.is_set():
                                        break
                                    run(text, auto_speak=True, release=False, turn_playback=playback_stop)
                                except Exception as exc:
                                    if stop.is_set():
                                        break
                                    failures += 1
                                    emit("status", text=f"Voice retry {failures}/3: {exc}")
                                    if failures >= 3 or stop.wait(0.5 * failures):
                                        emit("error", text="Continuous voice stopped after repeated failures")
                                        break
                    except Exception as exc:
                        if not stop.is_set():
                            emit("error", text=str(exc))
                    finally:
                        emit("voice_done", operation="continuous")
                        emit("status", text="Continuous voice stopped")
                        executor_lock.release()
                worker = threading.Thread(target=conversation_loop, daemon=True)
                worker.start()
                continue
            if kind == "microphone_finish":
                if executor_lock.locked() and operation == "microphone":
                    finish_recording.set()
                continue
            if kind == "microphone_cancel":
                if executor_lock.locked() and operation == "microphone":
                    stop.set()
                    emit("status", text="Microphone cancelled")
                continue
            if kind == "voice_input":
                if not executor_lock.acquire(blocking=False):
                    emit("error", text="Assistant busy")
                    continue
                operation = "microphone"
                stop.clear()
                finish_recording.clear()
                def listen():
                    try:
                        from brain.speech.recorder import VoiceRecorder
                        from brain.speech.recognizer import SpeechRecognizer
                        with tempfile.TemporaryDirectory() as directory:
                            path = Path(directory) / "command.wav"
                            emit("status", text="Listening")
                            if not VoiceRecorder().record(path, stop_event=stop, finish_event=finish_recording):
                                if stop.is_set():
                                    return
                                emit("error", text="No speech recognized. Please try again.")
                                return
                            if stop.is_set():
                                return
                            emit("status", text="Transcribing")
                            result = SpeechRecognizer().transcribe(path)
                            if stop.is_set():
                                return
                            text = voice_text(result)
                            if stop.is_set():
                                return
                            if text:
                                emit("voice_transcript", text=text, source="whisper")
                            else:
                                emit("error", text="No speech recognized")
                    except Exception as exc:
                        if not stop.is_set():
                            emit("error", text=str(exc))
                    finally:
                        emit("voice_done", operation="microphone")
                        executor_lock.release()
                worker = threading.Thread(target=listen, daemon=True)
                worker.start()
                continue
            approval = None
            if kind == "resolve_approval":
                if pipeline is None or not hasattr(pipeline, "resolve_native") or not isinstance(command.get("token"), str) or not isinstance(command.get("approved"), bool):
                    emit("error", text="Invalid approval")
                    continue
                approval = (command["token"], command["approved"])
                kind = "user_text"
                command = {"text": "Approval decision"}
            if kind != "user_text":
                emit("error", text="Unsupported command")
                continue
            text = command.get("text")
            if not isinstance(text, str) or not text.strip():
                emit("error", text="Empty message")
                continue
            if len(text.encode("utf-8")) > 200_000:
                emit("error", text="Message exceeds size limit")
                continue
            if not executor_lock.acquire(blocking=False):
                emit("error", text="Assistant busy")
                continue
            auto_speak = command.get("auto_speak", False)
            if not isinstance(auto_speak, bool):
                executor_lock.release()
                raise ValueError("auto_speak must be boolean")
            operation = "text"
            stop.clear()
            worker = threading.Thread(target=run, args=(text, auto_speak, approval), daemon=True)
            worker.start()
        except (ValueError, TypeError) as exc:
            emit("error", text=str(exc))
    stop.set()
    playback_stop.set()
    stop_speech(speech)
    saarthi.close()
    if worker:
        worker.join(timeout=2)
        if worker.is_alive():
            emit("status", text="Backend worker did not stop within shutdown timeout")

if __name__ == "__main__":
    main()
