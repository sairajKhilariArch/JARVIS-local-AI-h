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

## Message rendering and clipboard

- Run `cargo test --manifest-path gui/Cargo.toml` and `cargo build --release --manifest-path gui/Cargo.toml`.
- Send Markdown with headings, lists, inline code, and fenced code; verify readable text and language labels.
- Click Copy and paste into an editor; verify the original Markdown is copied exactly.
- Restart and verify the original Markdown persists. Test Unicode, long messages, and clipboard failure.
- Send a multiline first message and verify the chat title is one line.
- The presentation is plain text, not syntax-highlighted rich Markdown. The streaming display infrastructure is present; genuine model token streaming and automatic scroll behavior still require end-to-end verification.

## Streaming turn and shutdown verification

- Run GUI and Body builds on Windows and inspect both workflow results before merging.
- Verify multiple speech segments survive a later streamed reply without duplication.
- Verify whitespace, Hindi, Marathi and emoji chunks remain intact.
- Confirm partial output is persisted only when a turn completes.
- Close the GUI while a request is pending and verify Body and Brain processes terminate.
- Stop the local model server and verify a visible startup or planner error.
- Restart after a completed turn and verify the transcript persists.
- The preview still denies tools; do not treat this as feature parity with the Python interface.

## Session recovery and chat actions

- Connect, submit a prompt, then terminate Body before `turn_done`: the draft must disappear, no JARVIS message must be persisted, and the original prompt must be restored.
- Reconnect and submit the restored prompt: only the new completed turn is persisted.
- Switch to Activity: connection, turn state, and latest backend status must be visible.
- Use Reuse on a previous user message: it should populate the composer without modifying history.
- Copy conversation: clipboard should contain the selected chat title and raw Markdown messages.
- Verify rapid disconnect/reconnect does not let old reader events overwrite the new session.
- Run `cargo test --manifest-path gui/Cargo.toml` and both Windows CI workflows before promotion.
