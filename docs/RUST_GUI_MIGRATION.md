# Rust GUI migration plan

## Scope

Add an independent Rust + Slint GUI under `gui/`. The existing Python brain,
Rust body, desktop launcher and security mechanisms remain authoritative.

## Starting point

The existing Rust Body supervises the Python brain using NDJSON. The legacy
desktop launcher starts the full Qt application. README documents chat,
voice, tools, Code Studio, settings, activity and optional Saarthi. The full
Qt feature inventory and the production UI adapter are still outstanding.

## Current draft implementation

- Separate Slint shell with sidebar and placeholder views.
- Experimental text-only connection through Rust Body using opt-in NDJSON stdio.
- Worker thread for process and protocol I/O; UI updates on the event loop.
- Body denies all tools in GUI preview mode; one text turn at a time.
- Windows CI build/test workflow, not yet confirmed passing.
- No launcher switch and no modification to existing backend.

## Milestones

| Phase | Deliverable | Exit criterion |
| --- | --- | --- |
| 0 | Inventory current UI and backend contracts | Every feature mapped to source and tests |
| 1 | Independent Slint shell | Builds and runs on Windows |
| 2 | Reusable theme, controls and responsive layout | Keyboard and resize smoke tests |
| 3 | Production Body adapter | Tested against actual protocol and policy |
| 4 | Chat and history | Text and voice share existing conversation state |
| 5 | Code Studio and Activity | Real backend results only |
| 6 | Voice and HUD | Existing microphone ownership and state preserved |
| 7 | Settings, Saarthi and approvals | Explicit confirmations retained |
| 8 | Regression and performance | Feature parity and Windows validation |
| 9 | Documentation and release | Build, rollback and troubleshooting instructions |

## Known limitations

See `docs/LEGACY_TO_NEW_FEATURE_MAP.md` for the full legacy to new surface map.

- Chat, history, voice, HUD, Agents, Activity, Approvals, Settings, Tools, Tasks,
  Memory, text attachments, image analysis, quick controls and message queue are
  wired to the real backend. Approval and tool safety checks are unchanged.
- Code Studio editor, terminal/git panels, pinned chats, and export/import are
  still gaps; the Python PySide6 application remains the full-featured fallback.
- Glass is drawn with translucent layers; native Windows blur is not enabled.
- The launcher still defaults to the Python fallback; no parity claim until the
  remaining gaps and Windows manual acceptance checks pass.
- Build GUI with `cargo build --release --manifest-path gui/Cargo.toml`. Set
  `JARVIS_GUI_BODY` to override the Body executable path if needed.

## Safety and rollback

Do not remove or modify the existing launcher until feature parity and
Windows integration tests pass. Continue using `python brain/run.py` for the
existing application. Do not claim a tool ran unless the authoritative
execution layer reports its result.
