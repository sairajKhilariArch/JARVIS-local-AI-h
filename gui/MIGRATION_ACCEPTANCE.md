# Rust GUI migration acceptance gates

Status: planning document, not implementation evidence.

The Rust/Slint GUI replaces PySide6 only after all gates pass on Windows.
The Python Brain remains local and tool permissions must not be weakened.

## Release blockers

- Resolve outstanding stacked PRs and confirm main contains their intended changes.
- Build with cargo fmt --check, cargo clippy --all-targets -- -D warnings and cargo test.
- Launch from a clean checkout and verify Python Body startup, disconnect and shutdown.
- Verify conversation persistence, recovery and streaming without committing partial answers.
- Verify microphone permission, device selection, capture, STT cancellation and local model availability.
- Verify TTS playback, interruption, voice selection and audio device failure.
- Verify floating HUD, drag, resize, DPI scaling, monitor changes, transparency and persisted position.
- Verify keyboard-only navigation, focus order, readable contrast and accessible labels.
- Verify settings persistence, reset and invalid configuration recovery.
- Verify Code Studio workspace isolation, file access boundaries, diff review and explicit confirmation before writes.
- Verify laptop control through existing authorization and audit mechanisms; no arbitrary command execution.
- Verify optional Saarthi connection independently; never merge project responsibilities.
- Verify offline operation with no external API calls.

## Acceptance evidence

Each feature needs implementation, automated tests, Windows manual evidence and failure-path testing. A draft PR or documentation alone does not count as completion.

## Rollback

Keep PySide6 entry points available until feature parity and stability are demonstrated. Do not delete the existing implementation before a verified replacement is available.
