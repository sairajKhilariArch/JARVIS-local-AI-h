"""Simple GUI for the JARVIS body.

The GUI wraps the Rust body process. It reads brain messages from
the body's stdout and sends user input through the body's stdin.

Run with: python -m brain.gui (or python brain/gui.py)
"""

import subprocess
import sys
import threading
import os
import re

from PySide6.QtCore import Qt, Signal, QObject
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


class MainWindow(QMainWindow):
    def __init__(self, body_path, config_path):
        super().__init__()
        self.setWindowTitle("JARVIS")
        self.resize(700, 500)

        central = QWidget()
        self.setCentralWidget(central)
        layout = QVBoxLayout(central)

        # Chat display
        self.chat = QTextEdit()
        self.chat.setReadOnly(True)
        layout.addWidget(self.chat, 1)

        # Status bar
        self.status_label = QLabel("Starting...")
        self.status_label.setStyleSheet("color: gray;")
        layout.addWidget(self.status_label)

        # Input row
        input_row = QHBoxLayout()
        self.input_field = QLineEdit()
        self.input_field.setPlaceholderText("Ask JARVIS anything...")
        self.input_field.returnPressed.connect(self.send_message)
        input_row.addWidget(self.input_field, 1)

        self.send_btn = QPushButton("Send")
        self.send_btn.clicked.connect(self.send_message)
        input_row.addWidget(self.send_btn)

        layout.addLayout(input_row)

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
        self.chat.append(f"<b>JARVIS:</b> {text}")

    def on_status(self, text):
        self.status_label.setText(text)
        if text.startswith("JARVIS body ready"):
            self.chat.append("<i>Body ready. Type a message.</i>")

    def send_message(self):
        text = self.input_field.text().strip()
        if not text:
            return
        self.chat.append(f"<b>You:</b> {text}")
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
