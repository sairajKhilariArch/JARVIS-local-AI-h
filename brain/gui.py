"""Simple GUI for the JARVIS body.

The GUI wraps the Rust body process. It reads brain messages from
the body's stdout and sends user input through the body's stdin.

Run with: python -m brain.gui (or python brain/gui.py)

This aims to match the legacy JARVIS GUI style with chat display,
input area, and status panel.
"""

import subprocess
import sys
import threading
import os

from PySide6.QtCore import Qt, QPoint, QSize, QTimer, Signal, QEvent, QObject
from PySide6.QtGui import QColor, QFont, QPainter, QFontDatabase
from PySide6.QtWidgets import (
    QApplication,
    QMainWindow,
    QWidget,
    QVBoxLayout,
    QHBoxLayout,
    QTextEdit,
    QLineEdit,
    QPushButton,
    QLabel,
    QScrollArea,
    QSplitter,
    QFrame,
)


class BrainReader(QObject):
    message = Signal(str)
    status = Signal(str)

    def __init__(self, process):
        super().__init__()
        self.process = process

    def run(self):
        for line in iter(self.process.stdout.readline, b""):
            try:
                text = line.decode("utf-8", errors="replace").rstrip("\n").rstrip("\r")
            except Exception:
                text = str(line)
            if not text.strip():
                continue
            if text.startswith("JARVIS:"):
                self.message.emit(text[7:].strip())
            elif text.startswith("[status]"):
                self.status.emit(text[8:].strip())
            elif text.startswith("[turn complete]"):
                self.status.emit("Turn complete.")
            elif text.startswith("brain is down"):
                self.status.emit("Brain is down.")
            elif text.startswith("brain restarted"):
                self.status.emit("Brain restarted.")
            elif text.startswith("brain heartbeat"):
                self.status.emit("Heartbeat missed; restarting.")
            elif text.startswith("listening:"):
                self.status.emit(text.strip())
            else:
                self.status.emit(text.strip())


class ChatArea(QScrollArea):
    def __init__(self, parent=None):
        super().__init__(parent)
        self.setWidgetResizable(True)
        self.widget = QWidget()
        self.layout = QVBoxLayout(self.widget)
        self.layout.setAlignment(Qt.AlignTop)
        self.layout.setSpacing(2)
        self.setWidget(self.widget)

    def add_message(self, role, text):
        label = QLabel(f"<b>{role}:</b> {text}")
        label.setTextInteractionFlags(Qt.TextSelectableByMouse)
        label.setStyleSheet(
            "padding: 3px; border-radius: 4px; "
            "margin: 2px; min-height: 20px;"
        )
        # Align left for user, right for JARVIS
        if role == "You":
            label.setProperty("class", "user-message")
        else:
            label.setProperty("class", "jarvis-message")
        self.layout.addWidget(label)
        # Auto-scroll to bottom
        self.ensureVisible(0, self.widget.height() - 1, 1, 1)


class MainWindow(QMainWindow):
    def __init__(self, body_path, config_path):
        super().__init__()
        self.setWindowTitle("JARVIS")
        self.resize(800, 600)

        central = QWidget()
        self.setCentralWidget(central)
        layout = QVBoxLayout(central)

        # Create splitter for layout (like legacy: conversations | chat | status)
        self.splitter = QSplitter(Qt.Horizontal)
        layout.addWidget(self.splitter, 1)

        # Left: Chat history
        self.chat_area = ChatArea()
        self.splitter.addWidget(self.chat_area)

        # Middle: Input area (stretch more)
        input_widget = QWidget()
        input_layout = QVBoxLayout(input_widget)
        self.input_field = QLineEdit()
        self.input_field.setPlaceholderText("Ask JARVIS anything...")
        self.input_field.returnPressed.connect(self.send_message)
        input_layout.addWidget(self.input_field)

        self.send_btn = QPushButton("Send")
        self.send_btn.clicked.connect(self.send_message)
        input_layout.addWidget(self.send_btn)

        self.splitter.addWidget(input_widget)

        # Right: Status bar / info
        self.status_widget = QWidget()
        status_layout = QVBoxLayout(self.status_widget)
        self.status_label = QLabel("Starting...")
        self.status_label.setStyleSheet("color: gray; font-size: 12px;")
        status_layout.addWidget(self.status_label)
        self.status_info = QLabel("")
        self.status_info.setStyleSheet("color: palette(text); font-size: 11px;")
        status_layout.addWidget(self.status_info)
        self.status_widget.setMaximumWidth(200)
        self.splitter.addWidget(self.status_widget)

        # Set splitter sizes (like legacy: 30% | 50% | 20%)
        self.splitter.setSizes([240, 400, 160])

        # Start body process
        cmd = [body_path, "--config", config_path]
        self.process = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            bufsize=1,
        )

        self.reader = BrainReader(self.process)
        self.reader.message.connect(self.on_message)
        self.reader.status.connect(self.on_status)

        self.thread = threading.Thread(target=self.reader.run, daemon=True)
        self.thread.start()

    def on_message(self, text):
        self.chat_area.add_message("JARVIS", text)

    def on_status(self, text):
        self.status_label.setText(text)
        if text.startswith("JARVIS body ready"):
            self.chat_area.add_message("System", "Body ready. Type a message.")
        # Also show in status info
        self.status_info.setText(text[-80:] if len(text) > 80 else text)

    def send_message(self):
        text = self.input_field.text().strip()
        if not text:
            return
        self.chat_area.add_message("You", text)
        self.input_field.clear()
        try:
            self.process.stdin.write(text + "\n")
            self.process.stdin.flush()
        except Exception as e:
            self.status_label.setText(f"Send error: {e}")

    def closeEvent(self, event):
        try:
            self.process.stdin.write("quit\n")
            self.process.stdin.flush()
        except Exception:
            pass
        self.process.wait(timeout=5)
        event.accept()


def main():
    if len(sys.argv) < 3:
        body_path = os.path.join("body", "target", "debug", "jarvis-body.exe")
        config_path = "config.toml"
    else:
        body_path = sys.argv[1]
        config_path = sys.argv[2]

    app = QApplication(sys.argv)
    window = MainWindow(body_path, config_path)
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()