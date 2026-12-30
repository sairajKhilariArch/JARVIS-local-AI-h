# GUI verification

Run these commands from the repository root. Record the result for each command in the pull request description. A successful build does not replace the Windows manual checks below.

```powershell
cargo fmt --manifest-path gui/Cargo.toml -- --check
cargo clippy --manifest-path gui/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path gui/Cargo.toml
cargo build --release --manifest-path gui/Cargo.toml
cargo build --manifest-path body/Cargo.toml
cd brain; python -m pytest tests -q
```

## Implemented in this preview

- The Python Body remains the existing backend. Protocol stdout isolation is already in `main`; stdout carries NDJSON while Python-level diagnostics go to stderr.
- The main window has an explicit Offline, Connecting, Connected, Busy, and Error state. The HUD is constructed once and shown or hidden through the same instance.
- Sidebar integrations scroll. Chat archives hide below 900 px. Composer voice controls use short labels in two rows. The root layout no longer binds its width and height back to its parent.
- Settings groups AI Models, Voice & Responses, Computer / Permissions, Access, HUD, Saarthi, Bars, About, and Appearance. Saarthi developer actions and managed-memory controls are collapsed under Advanced / Developer.
- Voice, screen analysis, Saarthi, and approvals use existing protocol commands. Copy remains the only per-message action because the backend has no regenerate, reaction, edit, or delete-message command.
- Attach and Build, Plan, Mission, and Skills are disabled with accessible reasons because the current protocol has no matching commands. Screen analysis and Speak use existing commands.
- CPU, RAM, GPU, VRAM, and session time are not provided by the current backend. The Settings page queries LM Studio and Ollama for model lists when the Body is ready; provider reachability depends on their local servers being available. Microphone and speaker lists show a connection hint or an empty-device message.
- Code Studio says it is not available in this build. Saarthi shows the response from `saarthi_status` and exposes the existing action command. Approvals show the requested tool and message and resolve through `resolve_approval`.
- The palette uses opaque panels with cyan borders. Windows acrylic or mica blur is not enabled. Orbitron, Rajdhani, and JetBrains Mono font files are bundled with their SIL Open Font License texts; the app does not fetch fonts at runtime.
- The Python PySide6 fallback and launcher paths are unchanged. No GUI parity with the Python application is claimed.

## Automated checks observed in this checkout

| Command | Result |
| --- | --- |
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | Failed. The GUI Rust sources have broad existing formatting diffs; no repository-wide formatting-only rewrite was applied. |
| `cargo clippy --manifest-path gui/Cargo.toml --all-targets -- -D warnings` | Passed. |
| `cargo test --manifest-path gui/Cargo.toml` | Passed: 88 tests. |
| `cargo build --release --manifest-path gui/Cargo.toml` | Passed. |
| `cargo build --manifest-path body/Cargo.toml` | Passed. |
| `python -m pytest brain/tests -q` using the project virtual environment | Passed: 20 tests. Pytest emitted a cache permission warning; test results were successful. |

The built GUI was started on Windows and the main window reached `Connected` with the Python Body. The Activity page showed `Backend ready`, `Connection requested`, and `GUI started`. The Settings page reported LM Studio and Ollama unavailable; a direct check of the configured LM Studio endpoint (`127.0.0.1:1234/v1/models`) timed out. Provider model listing therefore remains unverified against a live model server.

## Manual Windows checks still required

- Disconnect or make Body fail to start and confirm the Error state and retry controls.
- Send a message, cancel a running request, and confirm the composer controls for each state.
- Inspect 720 × 480 and 1100 × 720 windows. Check sidebar, archive, System panel, composer, buttons, and long labels at 100% and 150% scaling.
- Open and hide the HUD repeatedly and confirm there is only one HUD window. Check idle, connecting, busy, voice, error, and reduced-motion states.
- Use voice input, voice conversation, spoken output, and interruption with real microphone and speaker devices; verify empty and failed-device paths.
- Confirm Saarthi status reflects the backend response and that approvals show the tool and request message. Approve once and Deny, then confirm `approval_cleared` closes the panel.
- Check keyboard focus and activation, contrast, resize behavior, settings persistence, and reduced-motion behavior.
- Confirm the launcher still falls back to the Python PySide6 app.

## Known limits

- Computer control remains governed by the existing Python approval and safety checks. The GUI change does not grant additional permissions.
- The current backend protocol does not report model identity, LM Studio state, host resource metrics, session duration, or per-message actions.
- Code Studio remains unavailable in the Rust preview. The Python application remains the full-featured fallback.
- Opaque panels are used instead of OS blur. Font license texts are under `gui/assets/fonts/` next to each bundled family.
- No parity, end-to-end Windows runtime, DPI, device, or reviewer manual check should be marked complete until someone runs it and records evidence.
