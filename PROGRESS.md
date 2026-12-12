# Novalab 1.4 — unified dev
- Integrated 30836e5 and 8d34f8c; corrected premature closing of stock navigation else block after build #184 failed at management.rs:236.
- Schema 58 diagnostics retained with additive recovery migrations 59–63. Syntax correction source-only; no subsequent build/test or runtime validation.
- Next: validate compilation/tests, upgrade from 58 and existing 63, viewer sessions, role boundaries, stock counts, settlements and exports.
- Keep recovery/novalab-dev until validation succeeds. CAD and fiscal acceptance remain external.
