# Windows computer-control validation

Run `python -m unittest discover -s tests` and `cargo check --locked --manifest-path gui/Cargo.toml`.

Manual checks on an interactive Windows desktop (not hosted CI):

- Load a local vision model and analyze a known image.
- Discover Brave and open a test HTTPS website after confirmation.
- Test mouse and keyboard against a disposable window after confirmation.
- Verify cancellation and invalid inputs.
- Submit a disposable Saarthi task, monitor and cancel a disposable run.
- Do not test destructive file actions against real data.

Record OS, commit, model, and pass/fail for each test. CI does not prove desktop interaction.
