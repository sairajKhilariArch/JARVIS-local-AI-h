"""On-demand native screenshot and local OCR; never captures in background."""
from pathlib import Path
from legacy.computer_control.screen import ScreenCapture
from legacy.computer_control.ocr import OcrEngine

class NativeScreen:
    def capture(self):
        return ScreenCapture().capture()

    def read(self):
        capture = self.capture()
        try:
            return {"text": OcrEngine().read(capture), "source": "local OCR"}
        finally:
            capture.path.unlink(missing_ok=True)

    @staticmethod
    def validate_image(path):
        path = Path(path).resolve(strict=True)
        if path.suffix.lower() not in (".png", ".jpg", ".jpeg", ".webp"):
            raise ValueError("Unsupported image format")
        if path.stat().st_size > 10 * 1024 * 1024:
            raise ValueError("Image exceeds 10 MiB")
        from PIL import Image
        import warnings
        with warnings.catch_warnings():
            warnings.simplefilter("error", Image.DecompressionBombWarning)
            with Image.open(path) as image:
                if image.width * image.height > 25_000_000:
                    raise ValueError("Image dimensions exceed limit")
                image.verify()
        return path

    def analyse(self, path, question="Describe this image"):
        path = self.validate_image(path)
        from legacy.app.vision import VisionClient, ScreenVisionService
        model, _status = ScreenVisionService().resolve_model()
        if not model: raise RuntimeError("No local vision model available")
        return VisionClient(model=model).analyse(path, question=question)

    def analyse_screen(self, question="Describe this screen"):
        capture = self.capture()
        try:
            return self.analyse(capture.path, question)
        finally:
            capture.path.unlink(missing_ok=True)

    @staticmethod
    def applications():
        from legacy.computer_control.app_directory import scan_installed_applications
        return scan_installed_applications()

    def __init__(self):
        self.pending = {}
        from threading import Lock
        self._pending_lock = Lock()

    def prepare_action(self, action, args):
        import secrets
        if action not in {"website", "app_open", "browser_open", "window_focus", "window_minimize", "window_maximize", "window_restore", "mouse_move", "mouse_click", "mouse_drag", "mouse_scroll", "mouse_double", "keyboard_type", "keyboard_shortcut", "file_delete", "file_list", "file_copy", "file_move", "file_rename"}:
            raise ValueError("Unsupported computer action")
        if not isinstance(args, dict) or any(not isinstance(v, (str, int)) or isinstance(v, bool) for v in args.values()):
            raise ValueError("Invalid action arguments")
        required = {
            "website": {"url"}, "app_open": {"name"}, "browser_open": {"url"},
            "window_focus": {"title"}, "window_minimize": {"title"}, "window_maximize": {"title"}, "window_restore": {"title"},
            "mouse_move": {"x", "y"}, "mouse_click": set(), "mouse_drag": {"x", "y"}, "mouse_scroll": {"amount"}, "mouse_double": set(),
            "keyboard_type": {"text"}, "keyboard_shortcut": {"keys"}, "file_delete": {"path"}, "file_list": {"path"},
            "file_copy": {"source", "destination"}, "file_move": {"source", "destination"}, "file_rename": {"source", "name"},
        }[action]
        optional = {"browser_open": {"browser"}, "mouse_click": {"x", "y", "button"}, "mouse_drag": {"button"}, "mouse_double": {"button"}}.get(action, set())
        if not required <= args.keys() or args.keys() - required - optional:
            raise ValueError("Invalid action argument names")
        if sum(len(str(v)) for v in args.values()) > 4000:
            raise ValueError("Action too large")
        if "button" in args and args["button"] not in {"left", "right", "middle"}:
            raise ValueError("Invalid mouse button")
        if any(type(args[key]) is not int for key in ("x", "y", "amount") if key in args):
            raise ValueError("Mouse coordinates and scroll amount must be integers")
        if action == "mouse_click" and (("x" in args) != ("y" in args)):
            raise ValueError("Mouse click requires both coordinates or neither")
        if any(not isinstance(value, str) or not value.strip() for key, value in args.items() if key not in {"x", "y", "amount", "button"}):
            raise ValueError("Text arguments must be non-empty strings")
        if any(any(ord(char) < 32 for char in value) for value in args.values() if isinstance(value, str)):
            raise ValueError("Control characters are not allowed")
        if "amount" in args and not -100 <= args["amount"] <= 100:
            raise ValueError("Scroll amount exceeds limit")
        if action == "file_rename" and (args["name"] in {".", ".."} or "/" in args["name"] or chr(92) in args["name"]):
            raise ValueError("Rename target must be a file name")
        token = secrets.token_urlsafe(24)
        import time
        with self._pending_lock:
            self.pending.clear()
            self.pending[token] = (action, dict(args), time.monotonic() + 120)
        return {"token": token, "action": action, "arguments": dict(args)}

    def resolve_action(self, token, approved):
        import time
        with self._pending_lock:
            item = self.pending.pop(token, None)
        if item is None or time.monotonic() > item[2]:
            raise ValueError("Unknown or expired confirmation")
        if approved is not True:
            return {"cancelled": True}
        action, args, _deadline = item
        if action == "app_open":
            from legacy.computer_control.app_launcher import AppLauncher
            return {"result": str(AppLauncher().open_app(args["name"]))}
        if action == "browser_open":
            from urllib.parse import urlsplit
            parts = urlsplit(args["url"])
            if parts.scheme not in ("http", "https") or not parts.hostname or parts.username or parts.password:
                raise ValueError("Only HTTP(S) websites allowed")
            from legacy.computer_control.app_launcher import BrowserLauncher
            return {"result": str(BrowserLauncher().open(args["url"], browser=args.get("browser")))}
        if action == "website":
            from urllib.parse import urlsplit
            import webbrowser
            url = args["url"]
            parts = urlsplit(url)
            if parts.scheme not in ("http", "https") or not parts.hostname or parts.username or parts.password:
                raise ValueError("Only HTTP(S) websites allowed")
            return {"opened": webbrowser.open(url)}
        if action.startswith("window_"):
            from legacy.computer_control.window_manager import WindowManager
            manager = WindowManager()
            window = manager.find(args["title"])
            if window is None: raise ValueError("Window not found")
            return {"result": str(getattr(manager, action[7:])(window))}
        if action.startswith("mouse_"):
            from legacy.computer_control.mouse import MouseControl
            mouse = MouseControl()
            if action == "mouse_move": return {"result": str(mouse.move(args["x"], args["y"]))}
            if action == "mouse_drag": return {"result": str(mouse.drag(args["x"], args["y"], button=args.get("button", "left")))}
            if action == "mouse_scroll": return {"result": str(mouse.scroll(args["amount"]))}
            if action == "mouse_double": return {"result": str(mouse.double_click(button=args.get("button", "left")))}
            return {"result": str(mouse.click(args.get("x"), args.get("y"), button=args.get("button", "left")))}
        if action == "file_delete":
            from legacy.computer_control.files import FileManager
            return {"result": str(FileManager().recycle(args["path"]))}
        if action == "keyboard_shortcut":
            from legacy.computer_control.keyboard import KeyboardControl
            keys = args["keys"].split("+")
            keyboard = KeyboardControl()
            if keyboard.needs_confirmation(keys): raise ValueError("Restricted shortcut")
            return {"result": str(keyboard.hotkey(keys))}
        if action == "keyboard_type":
            from legacy.computer_control.keyboard import KeyboardControl
            value = KeyboardControl().type_text(args["text"])
            return {"characters": len(value)}
        from legacy.computer_control.files import FileManager
        manager = FileManager()
        if action == "file_list": return {"entries": manager.list_directory(args["path"])}
        if action == "file_copy": return {"result": str(manager.copy(args["source"], args["destination"]))}
        if action == "file_move": return {"result": str(manager.move(args["source"], args["destination"]))}
        return {"result": str(manager.rename(args["source"], args["name"]))}

    def route_text(self, text):
        import re
        text = str(text).strip()
        if len(text) > 500: return None
        patterns = ((r"open app (.+)", "app_open", "name"), (r"open (https?://\S+)", "website", "url"), (r"focus window (.+)", "window_focus", "title"), (r"minimize window (.+)", "window_minimize", "title"), (r"maximize window (.+)", "window_maximize", "title"), (r"type text (.+)", "keyboard_type", "text"))
        for pattern, action, key in patterns:
            match = re.fullmatch(pattern, text, re.I)
            if match: return self.prepare_action(action, {key: match.group(1)})
        return None
