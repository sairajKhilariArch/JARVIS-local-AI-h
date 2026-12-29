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

## Multi-conversation workspace

- Start a new chat, rename it, switch between chats, and confirm deletion.
- Restart and verify selected chat and messages restore.
- Verify the old single-chat history imports when no v2 workspace exists.
- Confirm switching is disabled while a Body turn is pending.
- Corrupt the primary workspace with a valid backup and verify recovery.
- History remains plaintext and local. Do not store secrets.

The workspace uses a versioned JSON file and one backup. It is not encrypted or transactional. Voice, tools, Code Studio and Saarthi remain outside this PR.
