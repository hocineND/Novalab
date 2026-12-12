# Novalab — incremental architecture roadmap

Current focus: finish remaining shared-dossier workflow links (P6), then continue unfinished 1.4 work. Focused source regressions have been added but not executed. Continue in coherent local commits on `dev`; source-only work excludes compilation, tests, runtime checks and Actions.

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

The shared-dossier source batches B0–B8, patient identity/browsing P1–P2, bounded review P3, unified case intake P4 and contextual read-only DentalDB review P5 are implemented locally. Initial P6 regression test source covers patient aliases, conflicts, source identity scope and corrected-target retry; tests were not run. Vendor-specific project field extraction and interoperability remain evidence-gated. Continue P6 before moving to remaining workflows, stock/finance, recovery, manufacturing/connectivity and payroll. Do not begin a later batch while an earlier feasible dependency remains unfinished. Legal, vendor and device acceptance gates remain explicit and cannot be inferred from source changes.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md).
