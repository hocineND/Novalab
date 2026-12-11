# Novalab — development checkpoint
- Completed: R1 guarded case switching and direct digital dossier; administrators and technicians can now edit a reception-stage prescription inside Dossiers with the existing form, explicit save, discard confirmation and commercial-change checks. Refresh retains the selected prescription details.
- Validation: Rust 1.100.1; Linux compilation and suite passed: 226 passed, 0 failed, 2 ignored (`cargo test --locked --features rfd/xdg-portal,rfd/async-std --no-fail-fast`). Windows UI acceptance remains pending.
- Next: connect production, consumption, costs, delivery and history within the dossier; finish interactive solid 3D viewing. R1 remains incomplete.
- Blockers: no tooling blocker. Changes committed locally on dev; no release published.
