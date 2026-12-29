# Recovery and local preferences

- The composer retains text until Rust accepts it into the command queue.
- Queue failures, backend rejection and unexpected disconnection restore the pending request if the composer is empty.
- A disconnected session cannot submit; reconnect explicitly before retrying.
- Duplicate readiness must not unlock an active turn.
- Compact spacing is stored in a versioned local JSON file with a previous valid backup.
- Conversation history and settings are separate. Copy/export remains available from the conversation sidebar.

## Windows acceptance

1. Start GUI without Body. Type text and press Send: text must remain.
2. Connect Body and submit. Interrupt Body before completion: text must be restored, then reconnect and retry.
3. Change compact spacing, restart GUI, verify preference.
4. Corrupt primary settings after two saves and verify previous valid value loads.
5. Run `cargo test --manifest-path gui/Cargo.toml` and inspect Windows CI before merging.

Known limitation: accepted text may already be visible in history when restored for retry. Backend request IDs and deduplication are not implemented.
