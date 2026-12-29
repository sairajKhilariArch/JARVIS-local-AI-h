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

## HUD design system

- Verify every custom button is visible, clickable and disabled when required.
- Verify hover, pressed and disabled states at 100% and 150% scaling.
- Verify keyboard activation and focus visibility; custom button keyboard support remains a release gate.
- Verify dark background, cyan accents and readable muted text on Windows.
- Run cargo test and release build before merging.

## Reactor orb

- Verify offline, idle, thinking, listening, speaking and error appearances.
- Verify the 33ms animation timer stops in offline and reduce-motion modes.
- Verify reduced motion produces a static indicator.
- Verify lifecycle events do not leave the orb stale after disconnect.
- Voice amplitude is not connected in this increment; speaking uses the default level.
- Motion preference is session-only until settings persistence is extended.

## HUD shell

- Check sidebar, workspace and footer at minimum window size and default size.
- Check online, offline and processing labels against backend lifecycle.
- Check long backend status wraps without obscuring footer.
- Verify keyboard navigation after custom button migration.
- Windows CI must pass before merging; Body compiler fixes included from failed ancestor checks.

## HUD chat timeline

- Verify user and assistant messages use distinct role labels and rails.
- Copy must preserve original message content, not display formatting.
- Verify empty state, streaming draft, long text wrapping and narrow window layout.
- Verify multiline input, send button, offline and processing labels.
- No edit, regenerate, delete-message, feedback or timestamp functionality is added here.

## Workspace navigation

- Verify all six navigation buttons switch to their corresponding pages.
- Verify selected workspace indicator updates on every switch.
- Verify switching pages clears pending delete confirmation and rename draft.
- Verify chat selection, search, rename, copy and delete remain functional.
- Verify keyboard activation of navigation buttons and layout at minimum width.
- Code, Saarthi and Approvals remain placeholders; this change only reorganizes navigation.
