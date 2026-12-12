# Novalab — incremental architecture roadmap

Current focus: consolidate the reviewed import flow into one contextual dialog (P4), then reconcile the authorized DentalDB/CAD handoff (P5). Continue in coherent local commits on `dev`; source-only work excludes compilation, tests, runtime checks and Actions.

- B0 — Record the approved shared-dossier architecture and source-only workflow.
- B1 — Add shared selected-case identity and tab semantics; keep existing order contexts as adapters while migrating.
- B2 — Reuse one dossier presentation for identity, prescription, files and production without duplicating handlers.
- B3 — Replace the bulky Dossiers browser with a searchable, expandable cabinet → patient → order tree and adaptive detail pane.
- B4 — Make Commandes a focused reception queue opening the shared dossier.
- B5 — Make Production a focused work queue using shared dossier actions, consumption, costing and history.
- B6 — Connect À livrer and Historique to the same dossier while preserving delivery rules.
- B7 — Consolidate linked files into the dossier Fichiers workspace with existing previews and revision protections.
- B8 — Remove only code proven obsolete after migration and record honest remaining limitations.
- V — Separate validation phase, started only at the user's explicit request. No merge or release unless explicitly requested.

The shared-dossier source batches B0–B8 and patient identity/browsing P1–P2 are complete at the current local checkpoint. P3 now reviews explicit file selections off the UI thread, presents signature confidence and a non-binding route suggestion, blocks executables/conflicting formats, and improves role-aware case targeting. It remains source-only and is not externally validated; vendor-specific project field extraction and interoperability remain evidence-gated. Continue P4–P6 before moving to remaining workflows, stock/finance, recovery, manufacturing/connectivity and payroll. Do not begin a later batch while an earlier feasible dependency remains unfinished. Legal, vendor and device acceptance gates remain explicit and cannot be inferred from source changes.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md).
