# Rust GUI migration acceptance

Status: the preview now exposes the existing voice, Saarthi, computer-action, and approval protocol paths. It is not a replacement for the Python PySide6 application. The Python application and its launcher fallback must remain available until the open gates below pass.

## Acceptance gates

Every gate remains open until its automated checks, Windows manual evidence, and failure-path checks have been recorded. A merged change or successful compile alone is not acceptance evidence.

| Gate | Status | Evidence still required |
| --- | --- | --- |
| Build and static checks | Open | Run the fmt, clippy, GUI tests, GUI release build, and Body build in `VERIFICATION.md`; retain the results. |
| Backend startup, disconnect, retry, and shutdown | Open | On Windows, verify the explicit Offline, Connecting, Connected, Busy, and Error states, clean startup, connection failure, reconnect, and shutdown. |
| Conversation persistence and recovery | Open | Verify multi-chat persistence, backup recovery, invalid settings handling, draft recovery, and no partial reply after disconnect. |
| Streaming, cancel, and failure paths | Open | Verify accepted, delta, replace, final reply, cancel, backend failure, and disconnect during a partial answer. |
| Voice and audio devices | Open | Verify microphone and speaker enumeration, selection, capture, STT cancellation, voice conversation, wake mode, TTS, interruption, and device failures. |
| Responsive layout and accessibility | Open | Inspect 720 × 480 and 1100 × 720 at 100% and 150% scaling. Check wrapping, keyboard navigation, focus, accessible labels, contrast, and clipped controls. |
| HUD lifecycle and behavior | Open | Open and hide repeatedly; confirm one HUD instance, status changes, voice indicators, error state, reduced motion, positioning, DPI, and monitor changes. |
| Settings persistence | Open | Verify all visible preference changes, Advanced / Developer default-hidden behavior, device empty states, settings reset, and corrupted-file recovery. |
| Code Studio boundary | Open | Confirm the Rust page clearly reports that Code Studio is unavailable and does not show a fake editor. A workspace-scoped editor remains future work. |
| Computer control safety | Open | Confirm each action uses the Python backend's existing authorization, approval, and audit path. No arbitrary command execution may be added. |
| Saarthi integration | Open | Check real disconnected and connected states, project operations, explicit confirmations, run monitoring, cancellation, and ambiguous outcomes. |
| Approval flow | Open | Exercise `approval_requested`, display the real tool name and message, approve once, deny, and verify `approval_cleared` end to end. |
| Offline behavior and data boundaries | Open | Verify startup and chat drafts offline, no external API calls, local history boundaries, and no invented status or telemetry values. |
| Python fallback and launcher | Open | Confirm the unchanged launcher still starts the full-featured PySide6 application when the preview cannot be used. |

## Implemented preview behavior

- The GUI uses the existing NDJSON protocol. No new protocol message types were added.
- The backend continues to own tool permissions and computer-control safety checks.
- Unsupported model identity, LM Studio, CPU, RAM, GPU, VRAM, and session-time values are marked unavailable or omitted.
- The preview uses bundled Orbitron, Rajdhani, and JetBrains Mono fonts with their license files. Panels use an opaque fallback; OS blur is not enabled.
- No feature-parity claim is made. The fallback remains until every acceptance gate has evidence.
