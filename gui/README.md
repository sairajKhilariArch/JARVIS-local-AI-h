# JARVIS Rust GUI — prototype

This is an independent Slint GUI crate. It does not replace the existing
desktop launcher yet. The current prototype only displays a status screen;
it does not connect to the Python brain, Rust body, voice, tools, settings,
or Saarthi. Keep using the existing desktop launcher for real functionality.

## Build and run (Windows PowerShell)

Install a stable Rust toolchain and the Windows C++ build tools required by
Rust. From the repository root:

```powershell
cargo run --manifest-path gui/Cargo.toml
cargo test --manifest-path gui/Cargo.toml
cargo build --release --manifest-path gui/Cargo.toml
```

The first build requires downloading dependencies. These commands have not
been verified on Windows in this initial draft. Commit the generated
`gui/Cargo.lock` after resolving and testing dependencies on the target.

## Migration rules

- Preserve the existing backend and desktop launcher until parity is tested.
- Do not duplicate or bypass the existing approval and security boundaries.
- Keep UI events separate from backend work; never block the UI thread.
- Preserve local-first operation; do not introduce cloud AI services.
- Treat Saarthi as an optional external integration.
- Native backdrop, transparency and GPU performance are not yet verified.

## Next phases

1. Audit the existing desktop UI and enumerate every feature and action.
2. Extract reusable visual components and responsive layout.
3. Define a tested backend adapter against the existing protocol.
4. Migrate chat, code, activity, voice, settings and approvals incrementally.
5. Run Windows smoke tests and feature-parity tests before switching launchers.
