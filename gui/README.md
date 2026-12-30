# JARVIS Rust GUI — development preview

The default Windows launcher starts the Rust/Slint GUI. This remains a development preview, not feature parity with the Python interface.

## One-click launch (Windows)

From the repository root, run or double-click:

```powershell
.\start_jarvis.bat
```

The launcher checks for Cargo, attempts to install Rust through Windows Package Manager if missing, selects the stable toolchain, builds the release executable, and starts it. Each launch runs an incremental build so local source changes are included. The first build needs internet access and can take several minutes. Rust on Windows also requires Microsoft C++ build tools; compiler errors are shown in the terminal and the window stays open on failure.

The previous Python interface remains available through `start_jarvis_legacy.bat`. It is not started automatically if the Rust build fails.

For development and testing:

```powershell
cargo run --manifest-path gui/Cargo.toml
cargo test --manifest-path gui/Cargo.toml
```

Set `JARVIS_GUI_WINDOW_SIZE` (for example `1280x800`) to start the window at a
specific logical size for layout checks. Set `JARVIS_GUI_HISTORY` to a workspace
file path to use separate chat history for a test run.

Windows runtime and compilation must be verified before treating this preview as a production replacement.

## Preview connection

1. Set up the existing Python virtual environment and local model as documented
   by the repository. The GUI defaults to the repository's `.venv` Python.
2. Launch the GUI, then click **Connect local brain**.
3. Wait for the ready status before sending one text request at a time.

`JARVIS_GUI_PYTHON` optionally overrides the Python executable. The adapter
uses the repository's existing `config.toml`; it does not force a local
endpoint, so inspect your planner configuration before connecting. The GUI
does not add any cloud provider.

### Safety boundary

The preview starts the existing Python brain directly, not the Rust Body.
It denies **every** tool request and does not execute or approve any tool.
Do not use it as a replacement for the desktop application. It does not
provide microphone capture, speech output, persistent history, Code Studio,
Saarthi, approvals, settings, native blur or HUD window management.
A production adapter must preserve the existing Body and approval policy.

## Migration rules

- Audit all existing UI actions and source before replacing the launcher.
- Preserve backend, microphone ownership, confirmations and security policy.
- Keep backend work off the UI thread.
- Validate Windows behavior and feature parity before switching launchers.
- Native blur and performance are unverified; use an opaque fallback.
