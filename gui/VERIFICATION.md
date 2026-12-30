# GUI verification

Run these commands from the repository root. Record the result for each command in the pull request description. A successful build does not replace the Windows manual checks below.

```powershell
cargo fmt --manifest-path gui/Cargo.toml -- --check
cargo clippy --manifest-path gui/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path gui/Cargo.toml
cargo build --release --manifest-path gui/Cargo.toml
cd brain; python -m pytest tests -q
```

## Redesign follow-up fixes

- Message cards now size their own height. User messages are right-aligned bubbles with a 70% column width cap. Assistant messages are left-aligned with the orb avatar and no bubble. The Copy action is a small button on the right shown on hover.
- The header puts the page title next to the wordmark. All icon-only buttons use the bundled line icons with tooltips and accessible labels.
- The composer is one row: add button, multiline field, microphone toggle, and a cyan Send button that is dimmed when the field is empty or the backend is not Connected. The microphone replaces the old text button and shows a ring while listening.
- Conversation rows show titles, grouped under TODAY, YESTERDAY, and EARLIER, with a right-aligned timestamp. Rename and Delete sit behind the pencil button in the CONVERSATIONS header. Empty placeholder chats are not created by New chat, and the old empty "l" entry is hidden.
- The System panel uses one compact list of 40px readout rows. It shows only values reported by the backend: assistant state, connection state, LM Studio and Ollama status, voice state, microphone, computer control, and pending approvals. It does not show CPU, RAM, GPU, or VRAM.
- Activity, Approvals, Saarthi, Code, Settings, and Chat empty states are top-aligned and centered where needed. Saarthi shows "Not checked" until a check runs and turns the backend JSON error into a short unavailable line.
- The HUD window is a 320x160 frameless window with one instance created at startup.
- `JARVIS_GUI_WINDOW_SIZE` starts the window at a given logical size for layout checks.

## Automated checks observed in this checkout

| Command | Result |
| --- | --- |
| `cargo fmt --manifest-path gui/Cargo.toml -- --check` | Passed after running `cargo fmt` on the GUI Rust sources. |
| `cargo clippy --manifest-path gui/Cargo.toml --all-targets -- -D warnings` | Passed. |
| `cargo test --manifest-path gui/Cargo.toml` | Passed after the legacy feature restoration (queue, tools, task plan, attachment events). |
| `cargo build --release --manifest-path gui/Cargo.toml` | Passed. |
| `cd brain && python -m pytest tests -q` with the project virtual environment | Passed: 20 tests. |

The GUI was started on Windows with the Python bridge and reached `Connected` with the live LM Studio and Ollama status text. Screenshots were captured at 1920x1080, 1280x800, and 720x480. At 720x480 the rail collapses to icons, the conversation list opens behind the top-bar button, and the System panel is hidden.

## Screenshot checks observed

- 1920x1080: chat with messages, empty composer, Connected state; Code empty state.
- 1280x800: chat with messages, conversation list with TODAY, YESTERDAY, EARLIER, empty composer, Connected state; composer with draft text; Activity event log.
- 720x480: chat with messages, conversation list, empty composer, Connected state; composer with typed text.
- HUD window opened separately and stayed a single instance.

## Not yet captured or checked in this round

- Approval card with a live `approval_requested` event; Approval page with one pending item. The Rust and Slint sides still call `resolve_approval`, but no live approval was triggered for a screenshot.
- Every Settings section screenshot; only Appearance was checked on screen.
- Composer with the tools popover open and the attachment-style actions.
- Voice input/output with a real microphone and speaker.
- 150% DPI scaling and keyboard-only tab walk.

## Manual Windows checks still required

- Disconnect or make the bridge fail to start and confirm the Error state and Retry action.
- Send a message, cancel a running request, and confirm the composer controls for each state.
- Inspect 720x480 and 1100x720 windows at 100% and 150% scaling.
- Open and hide the HUD repeatedly and confirm one HUD window and reduced-motion behavior.
- Use voice input, voiced replies, and interruption with real devices.
- Confirm Saarthi status and approvals end to end.
- Confirm the launcher still falls back to the Python PySide6 app.

## Known limits

- See `docs/LEGACY_TO_NEW_FEATURE_MAP.md` for the current legacy to new feature map.
- Tools, Tasks, Memory pages, text attachments, image analysis dispatch and the
  message queue were added after this screenshot round; they still need Windows
  visual checks in the Rust GUI.
- Computer control remains governed by the existing Python approval and safety checks. The GUI change does not grant additional permissions.
- The current backend protocol does not report a single active model name, host resource metrics, session duration, or per-message edit/regenerate/reaction actions. The System panel shows the two provider status lines the backend reports.
- Code workspace remains unavailable in the Rust preview. The Python PySide6 application remains the full-featured fallback.
- Glass is drawn with layered translucent panels, highlights, and hairlines. Windows acrylic blur is not enabled.
- No parity with the PySide6 application is claimed.
