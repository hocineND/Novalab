# Novalab — development checkpoint
- Completed: B0–B8 and P1–P6. F1 adds file preview and compact tools; F2 connects case history, consumption and delivery documents; F3 adds supplier records, resumable counts, sequential receiving and expired-lot loss recording. F4a adds a non-fiscal work-statement preview, audited expense corrections protected from accidental discard, category totals, expense CSV export and validated monthly finance filtering.
- Validation: source-only review and `git diff --check` passed. No build, tests, CI, push or runtime validation; Windows/PDF rendering remains unverified.
- Next: continue F4 operational-finance foundations, preserving the boundary between internal reports and legally validated fiscal documents.
- Blockers: multi-model standalone viewer features require the separate NovaViewer source; vendor-specific CAD compatibility requires external acceptance evidence.
