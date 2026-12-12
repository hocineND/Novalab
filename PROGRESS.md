# Novalab 1.4 — unified dev
- Integrated 30836e5 and 8d34f8c; fixed stock navigation syntax (#184), then addressed all ten reported Rust diagnostics from #185, including separate import channels, DCM recognition, count ownership, patient migration lifetime and dossier UI types.
- Schema 58 diagnostics retained with additive recovery migrations 59–63. Latest corrections source-only; no subsequent compilation/test or runtime validation.
- Next: new dev build, then validate upgrade from 58 and existing 63, viewer sessions, role boundaries, stock counts, settlements and exports.
- Keep recovery/novalab-dev until validation succeeds. CAD and fiscal acceptance remain external.
