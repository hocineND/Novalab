# Novalab — development checkpoint
- Completed: R1 case selection now checks the existing edit/import guard and clears stale files, previews, revision comparison, PDF and history when switching cabinet, patient or order.
- Validation: Rust 1.100.1 installed; Linux test compilation and suite passed after one corrective pass: 226 passed, 0 failed, 2 ignored (`cargo test --features rfd/xdg-portal,rfd/async-std --no-fail-fast`). Windows runtime acceptance remains pending.
- Next: connect the existing digital dossier and prescription editing to Dossiers, then production, costs, consumption, delivery and history; R1 remains incomplete.
- Blockers: no local tooling blocker remains. No release published; work remains exclusively on dev.
