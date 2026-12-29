# Rust GUI migration plan

## Scope

Add an independent Rust + Slint GUI under `gui/`. The existing Python brain,
Rust body, desktop launcher and security mechanisms remain authoritative.

## Verified starting point

The existing Rust body has a supervised Python child session and JSON-lines
IPC. The repository README documents a text/voice desktop application, code
workflow, settings, activity and optional Saarthi integration. The complete
Qt feature inventory has not yet been audited.

## Milestones

| Phase | Deliverable | Exit criterion |
| --- | --- | --- |
| 0 | Inventory current UI and backend contracts | Every feature mapped to source and tests |
| 1 | Independent Slint shell | Builds and runs on Windows |
| 2 | Reusable theme, controls and responsive layout | Keyboard and resize smoke tests |
| 3 | Backend adapter | Tested against actual protocol without bypassing permissions |
| 4 | Chat and history | Text and voice share existing conversation state |
| 5 | Code Studio and Activity | Real backend results only |
| 6 | Voice and HUD | Existing microphone ownership and state preserved |
| 7 | Settings, Saarthi and approvals | Explicit confirmations retained |
| 8 | Regression and performance | Feature parity and Windows validation |
| 9 | Documentation and release | Build, rollback and troubleshooting instructions |

## Initial prototype limitations

- Static status screen only; no backend connection.
- No conversation, voice, settings, tools, Saarthi or approvals.
- No native blur, custom window chrome or performance measurements.
- Slint dependencies are not locked or tested in this initial draft.

## Safety and rollback

Do not remove or modify the existing launcher until feature parity and
Windows integration tests pass. Roll back by continuing to use the existing
desktop launcher; the new crate is additive.
