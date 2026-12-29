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

History is stored locally in the OS state directory (LOCALAPPDATA on Windows). JARVIS_GUI_HISTORY overrides the path for development. History is plaintext; do not put secrets in it. Persistence errors should not stop chat. The workspace supports multiple conversations.

The Python GUI remains the full-featured interface until parity is verified.

## Multi-conversation workspace

- Start a new chat, rename it, switch between chats, and confirm deletion.
- Restart and verify selected chat and messages restore.
- Verify the old single-chat history imports when no v2 workspace exists.
- Confirm switching is disabled while a Body turn is pending.
- Corrupt the primary workspace with a valid backup and verify recovery.
- History remains plaintext and local. Do not store secrets.

The workspace uses a versioned JSON file and one backup. Writes are staged and synced before replacement; recovery uses one validated backup. It is not encrypted or a fully transactional database. Voice, tools, Code Studio and Saarthi remain outside this PR.

## PR 9 stability verification

- Run the Windows GitHub Actions workflow and confirm GUI tests, release build, and Body debug build.
- Verify the event worker can capture the thread-safe workspace and the GUI builds.
- Verify missing/corrupt primary recovery and preservation of the previous version.
- Rename a chat, switch to another chat, and confirm stale rename text clears.
- Manually verify startup, reconnect, sending, closing during a turn, and long transcript rendering.
- Known limitation: replacing an existing file on Windows requires a remove/rename window; the backup is the recovery path. No crash/power-loss guarantee is claimed.

## Chat interaction and shutdown follow-up

- Connect Body and submit a prompt with Enter; confirm exactly one request.
- Submit using Send; confirm the same behavior and that empty input is ignored.
- Verify the input disables while a turn is pending and rejected input is restored.
- Close the GUI during an idle and active session; confirm the Body exits within the shutdown timeout.
- Start Body with both `--gui-stdio --config config.toml` and `--config config.toml --gui-stdio`.
- Verify GUI protocol events arrive without buffering delay.
- Streaming, Markdown, clipboard actions and auto-scroll are not implemented by this follow-up.
