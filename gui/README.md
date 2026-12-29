# JARVIS Rust GUI — development preview

Independent Slint GUI. The existing desktop launcher remains the production
entry point. This preview provides navigation placeholders and an explicitly
connected, text-only experimental brain adapter. It is NOT feature parity.

## Build and run (Windows PowerShell)

Install stable Rust and Windows C++ build tools, then from the repository root:

```powershell
cargo run --manifest-path gui/Cargo.toml
cargo test --manifest-path gui/Cargo.toml
cargo build --release --manifest-path gui/Cargo.toml
```

The first build needs dependency downloads. Commit the generated lockfile
after resolving dependencies. Windows runtime and compilation have not been
verified in this draft. A Windows CI workflow runs build and tests.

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
