# Novalab — development checkpoint
- Completed: B0–B8 and P1 remain intact. Reception now searches existing patients or stages a new patient to be created atomically with the explicitly saved order; known dentist-scoped aliases are reused safely.
- Validation: source-only; migration regression test authored but not run. No build, test, formatter, linter or runtime validation was performed.
- Next: add patient/dentist browsing perspectives to Dossiers, preserving role limits and unlinked orders (P2); then continue reviewed import intake (P3–P4).
- Blockers: authentication limits pushing only; local work remains on `dev`. Vendor and legal compatibility claims remain gated by evidence.
