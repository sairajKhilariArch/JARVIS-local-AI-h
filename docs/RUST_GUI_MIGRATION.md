# Rust GUI and brain migration

## Goal

Move the desktop application to a Rust + Slint interface and place the complete Python feature set in canonical packages under `brain/`. Keep behavior, permission checks, local data, and Windows fallback paths working throughout the migration.

## Current architecture

- The Rust GUI starts `brain/native_gui_bridge.py`.
- The bridge composes `brain.app.assistant.JARVIS` and canonical packages under `brain/`.
- `python brain/run.py` starts the Python desktop app through `brain.app.main`.
- Compatibility modules remain under `brain/legacy/` for old imports and the existing regression suite. Production modules under `brain/` no longer import from that tree.
- `brain/main.py` remains a separate, reduced NDJSON brain. It is not the runtime launched by the Rust GUI and does not yet have full feature parity.

## Migrated feature groups

Canonical packages now contain settings, tool contracts and policy, agents, information services, speech and voice, computer control, development tools, MCP, and app composition. Pull requests are stacked in the repository’s migration series. Compatibility aliases preserve old call paths while the test suite and remaining assets move.

## Remaining work

1. Keep the stacked migration changes together and review their import and behavior changes.
2. Run the complete Python regression suite against the canonical packages, including failure, cancellation, approval, persistence, speech, and computer-control cases.
3. Migrate the regression tests and any remaining runtime assets or data stores out of `brain/legacy/` without moving or losing user data.
4. Unify or retire the reduced `brain/main.py` protocol so there is one full-featured brain runtime.
5. Complete Rust GUI acceptance, accessibility, device, reconnect, and Windows manual checks before replacing the Python fallback.

## Acceptance

A package move or successful compile alone is not feature-parity evidence. The migration is complete only when the Python tests pass against canonical imports, the Rust GUI uses the full application service, data and safety behavior are preserved, and the Windows acceptance gates have recorded results.
