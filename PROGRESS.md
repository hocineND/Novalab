# Novalab — development checkpoint
- Completed: R1 case selection guards edits/imports and clears stale case state; selecting an order now loads its existing digital dossier directly, including legacy files, previews, import, export and contextual integration actions. Detail workspace occupies the available width below selectors.
- Validation: Rust 1.100.1; Linux compilation and suite passed: 226 passed, 0 failed, 2 ignored (`cargo test --locked --features rfd/xdg-portal,rfd/async-std --no-fail-fast`). Windows UI acceptance remains pending.
- Next: connect prescription editing, production, consumption, costs, delivery and history within the dossier; finish interactive solid 3D viewing. R1 remains incomplete.
- Blockers: no tooling blocker. Changes committed locally on dev; no release published.
