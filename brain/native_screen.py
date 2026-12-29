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
        from legacy.app.vision import VisionClient
        return VisionClient().analyse(path, question=question)

    def analyse_screen(self, question="Describe this screen"):
        capture = self.capture()
        try:
            return self.analyse(capture.path, question)
        finally:
            capture.path.unlink(missing_ok=True)

    @staticmethod
    def applications():
        from legacy.computer_control.app_directory import scan_installed_applications
        return [str(item) for item in scan_installed_applications()]
