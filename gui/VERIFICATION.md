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
- The presentation is plain text, not syntax-highlighted rich Markdown. The draft transcript supports delta events; genuine model token streaming and automatic scrolling still require runtime verification.

## Turn integrity and recovery

- Test a committed reply followed by streamed text and a final reply. Earlier replies must remain visible.
- Disconnect during a partial turn. No incomplete assistant reply should be persisted.
- Try sending while disconnected. The composer must retain its text.
- Corrupt both settings files and verify saving refuses to overwrite the invalid primary.
- Automated regression tests cover segmented replies, Unicode preview, whitespace-only turns, explicit discard, and invalid settings backups.

## Activity diagnostics

- Open Activity, connect Body and send a request. Verify lifecycle entries appear newest first.
- Verify clear activity empties the list without deleting conversation history.
- Diagnostics are bounded to 100 entries and must not contain prompt or assistant text.
- Disconnect during a response and verify the incomplete assistant reply is discarded and pending input can be retried.
- Run Rust tests and Windows CI before merging.

## Reconnect isolation

- Connect, terminate the Body during a request, then reconnect immediately.
- Verify late events from the previous Body cannot clear the new session or commit an old reply.
- Repeat reconnect several times and verify only the latest process updates the GUI.
- Automated generation tests cover identity comparison and event envelope; Windows process-race testing remains required.

## PR 28 reconnect and compiler regression

- Windows preview CI reported five Body compile errors: four incorrectly underscored tool-result bindings and one malformed hotkey initialization expression. Correct those before GUI checks can run.
- Connect, wait for Ready, terminate Body while idle, and verify Connect becomes enabled and the header reports offline.
- Repeat while processing, verify incomplete response is discarded and input restored.
- Reconnect, send successfully, verify Connect remains disabled after completion.
- Trigger a rejected request and verify readiness reflects the session state.
- Run both Windows workflows; this document is not evidence of a successful build.

## Bridge shutdown and executable selection

- Build Body in debug mode and launch GUI; confirm debug executable is used.
- Build only release Body and launch GUI; confirm release executable fallback.
- Set JARVIS_GUI_BODY to an explicit executable and confirm it takes precedence.
- Close GUI during a request; verify Body receives shutdown or is terminated after timeout, and no child remains.
- Verify worker panic is reported without replacing the GUI result. Runtime verification remains required.

## Brain failure lifecycle

- Start GUI with invalid Brain configuration; Body must emit an error and exit, GUI must become disconnected, and Connect must become available.
- Connect successfully, terminate Brain while idle, and verify the current Body exits instead of silently restarting behind a Ready GUI.
- Repeat during a request; verify incomplete response is discarded and pending input restored.
- Simulate heartbeat loss and verify the same disconnect/reconnect path.
- Console mode retains its existing automatic Brain restart behavior. GUI mode requires explicit reconnect.

## Navigation and status polish

- Confirm offline input and Send are disabled, Connect is enabled.
- Connect successfully; verify header changes to Connected and chat status to Ready.
- Send a request; verify Working/Processing labels and disabled input.
- Confirm Copy conversation is disabled for empty history and enabled after a message.
- Verify placeholder pages explicitly name the unavailable feature.
- Resize window at minimum dimensions and inspect sidebar layout.
