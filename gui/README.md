# JARVIS Rust GUI — development preview

The Windows launcher starts the Rust/Slint interface. It is still a development preview: the Python fallback remains available until Windows behavior and feature-parity gates pass.

## One-click launch (Windows)

From the repository root, run or double-click:

```powershell
.\start_jarvis.bat
```

The launcher checks for Cargo, attempts to install Rust through Windows Package Manager if needed, selects the stable toolchain, builds the release executable, and starts it. The first build needs internet access and can take several minutes. Rust on Windows also requires Microsoft C++ build tools.

The previous Python interface remains available through `start_jarvis_legacy.bat`.

## Preview connection

1. Set up the project Python environment and local model as documented.
2. Launch the GUI and click **Connect local brain**.
3. Wait for the ready status before sending a request.

The GUI starts `brain/native_gui_bridge.py`, which uses the canonical application in `brain.app` and the feature packages under `brain/`. The assistant, services, voice, computer-control, tool policy, approvals, and Saarthi paths are shared with the Python application.

Some Rust views and acceptance checks are still incomplete. The Code Studio page is not yet a complete replacement for the Python tools, and Windows runtime, accessibility, device, and failure-path checks remain open.

## Safety boundary

Computer actions continue through the Python tool registry, permission policy, confirmation flow, and audit path. The GUI transport does not add a separate authorization path. The backend remains responsible for reporting whether an action succeeded.

## Migration rules

- Keep the Python launcher and fallback until feature-parity and Windows acceptance checks pass.
- Preserve the backend’s permissions, confirmations, audit records, and microphone ownership.
- Keep backend work off the UI thread.
- Do not claim feature parity until each acceptance gate has recorded evidence.
