# GUI verification

Run from repository root:

```powershell
cargo fmt --manifest-path gui/Cargo.toml -- --check
cargo test --manifest-path gui/Cargo.toml
cargo build --manifest-path body/Cargo.toml
cargo run --manifest-path gui/Cargo.toml
```

Manual checks:
- Start Body and send a text request.
- Confirm accepted and reply messages appear.
- Restart GUI and verify history.
- Test disconnected, busy, and empty input.
- Close while a request is running.
- Test long messages and narrow window.
- Confirm tools remain disabled in this preview.

History is stored locally in the OS state directory (LOCALAPPDATA on Windows). JARVIS_GUI_HISTORY overrides the path for development. History is plaintext; do not put secrets in it. Persistence errors should not stop chat. This is a single conversation, not a multi-conversation database.

The Python GUI remains the full-featured interface until parity is verified.
