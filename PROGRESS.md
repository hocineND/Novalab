# R1 — Dossier maître
- Completed (candidate): shared case selection and existing linked-file panel (photos, 3D, import/export, revisions); admin reception-stage prescription edit using the existing form and save checks; reset stale case context on selection changes.
- Validation: source-only candidate; two case-context tests added, not executed. Requires GitHub Actions validation on this commit.
- Next: validate this batch, then integrate existing production, consumption, costing and delivery actions.
- Blockers: no local Rust compiler/network checkout; Windows runtime and vendor acceptance still pending. Do not mark R1 complete.
- Separate requested candidate: read-only Relevé de travaux PDF (A5 purple reference layout, itemized date/reference/quantity/amount, latest receipt) and Comptes clients default navigation added; no ledger mutations or removal of invoices. Validate together with pending R1 code; R1 scope unchanged.
