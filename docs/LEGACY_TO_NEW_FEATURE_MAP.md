# Legacy PySide6 to Rust/Slint feature map

This map compares the feature surface of the legacy PySide6 application
(`brain/legacy/app/ui`) with the Rust/Slint GUI (`gui/`) and the Python bridge
(`brain/native_gui_bridge.py`).

Status values:

- **Present**: works in the Rust GUI through the same Python backend checks.
- **Restored (this change)**: was missing or incomplete in the Rust GUI and is now wired to the real backend.
- **Partial**: some real backend capability is exposed, but the dedicated legacy surface is not complete.
- **Gap**: no Rust GUI surface yet. The legacy PySide6 app remains the fallback.

No tool, approval, or safety check was changed. The Rust GUI uses the same
backend registry, permission rules, and approval tokens as the legacy app.

| Capability | Legacy PySide6 surface | Rust/Slint surface | Status |
| --- | --- | --- | --- |
| Chat, streaming replies, cancel | Main chat, composer | Chat page, composer | Present |
| Conversation history, new/rename/delete, persistence | Sidebar conversations | Sidebar conversations + `gui/src/workspace.rs` | Present |
| Pin conversations | Sidebar pin | none | Gap |
| Message queue while busy | Queue controls | Composer stays enabled during Working/Needs approval, queue row with Clear, auto-send next on Done/Cancel/Failed | Restored (this change) |
| Text/code file attachments | Attach button + attachment block | Attach icon, real backend `attachments.py` check/read, error card on refusal | Restored (this change) |
| Image analysis | Analyze image picker | Analyze image now sends the selected path to vision after the dialog closes | Restored (this change) |
| Tools and Skills browser | Tools page | Tools page with registered tools, permission status, recent audit records | Restored (this change) |
| Task plan view | Task tab | Tasks page with last real planner plan and step status | Restored (this change) |
| Memory files and managed memory | Memory tab | Memory page + Settings > Advanced privacy controls | Restored (this change) |
| Agents status | Agents tab | Agents page with attached agents | Present |
| Activity log | Activity tab | Activity page | Present |
| Approvals | Approval card/tab | Approval card + Approvals page, backend token required | Present |
| Saarthi orchestration | Saarthi panel | Status/developer controls in Settings > Advanced | Partial |
| Voice input, continuous voice, wake word, interruption, auto-speak | Voice controls | Chat row + Settings > Voice & Responses | Restored earlier |
| HUD | HUD window | Single 320x160 HUD window | Present |
| Settings, providers, audio devices, appearance, reduced motion | Settings dialog | Settings page | Present |
| Screen read, quick app/site open, list apps | Tools popover | Composer tools popover | Present |
| Weather, news, web search, local calendar | Tool results in chat | Tool results in chat | Present (via tools only) |
| Code Studio editor, workflow validation, browser | Code Studio | Code page placeholder | Gap |
| Integrated terminal and git panel | Terminal/Git tabs | none | Gap |
| MCP server management | MCP settings/tools | Tools page lists MCP tools when registered; no server editor | Partial |
| Contextual right tabs (Task/Context/Changes/Review/Environment) | Right panel tabs | Dedicated pages replace some; changes/review/environment not shown | Partial |
| Export/import conversations | Store actions | none | Gap |

## Reliability parity brought across

- Composer queues instead of failing to send while a turn is active; queued
  text survives until the next turn starts and is bounded to 20 entries.
- Queued messages are sent only after the backend reports a completed, cancelled,
  or failed turn and the session can submit again.
- Queue is cleared on backend disconnect so stale messages are not sent after
  reconnect; attachments are rejected by the real legacy attachment checks with
  a visible error.
- Image analysis now actually sends the chosen image path to the backend.
- Memory page refreshes curated memory and managed memory together.
- Tools and Tasks pages show only backend-reported rows and plans, with an
  honest empty state when disconnected or when no plan exists.

## Known gaps

The legacy PySide6 app stays installed and unchanged as the fallback for Code
Studio, terminal/git, pinned chats, and export/import until those surfaces are
built and verified in the Rust GUI.

## New architecture move (this change)

- The Rust GUI bridge now imports `brain.app.assistant.JARVIS` and the new
  `brain.app`, `brain.attachments`, `brain.conversations`, `brain.voice` and
  `brain.speech` packages. It does not call `brain.legacy_bootstrap.install()`
  or import `brain.legacy`.
- `brain.app` holds the new application layer: assistant, LLM client and
  providers, model commands, secure credential store, vision, bounded queue,
  entry points, root-level `main.py` launcher, Qt UI/HUD (`brain.app.ui`),
  web bridge (`brain.app.wt_bridge`) and Saarthi integration.
- `brain/run.py` launches `brain.app.main` directly. `brain.legacy_bootstrap`
  is removed; production code has no `brain.legacy` imports.
- `PROJECT_ROOT` now points at `brain`. Shared memory, models, logs and voice
  notes were moved from `brain/legacy` to `brain/memory`, `brain/models`,
  `brain/logs` and `brain/voice_notes`. The Maya engine, MCP server config,
  assets and website were moved to `brain/maya_engine`, `brain/config`,
  `brain/assets` and `brain/website`.
- `brain/legacy/` remains only as compatibility shims for old flat imports and
  the legacy test suite.
- Voice fixes: recognized words now send automatically like the legacy app;
  silent recordings show a real "No speech recognized" error; backend errors
  show in the error card; "Interrupt speech" stops normal spoken replies,
  continuous voice and direct speech; speech failures show a clear error.
- WAV recordings have a built-in fallback reader when soundfile cannot open a
  file, so Whisper does not fail on the PyAV decoder mismatch.
