# Novalab — incremental architecture roadmap

Current focus: connect the patient registry to the Dossiers browsing perspectives (P2), then reviewed case intake. Continue in coherent local commits on `dev`; source-only work excludes compilation, tests, runtime checks and Actions.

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

The shared-dossier source batches B0–B8 are complete at the current local checkpoint; they remain uncompiled and unvalidated. Next implementation order follows the master roadmap: P1–P6 (patient identity and case intake), remaining 1.4 workflow connections and stock/finance, then R (recovery), M (manufacturing/connectivity), and H (personnel/payroll foundations). Do not begin a later batch while an earlier feasible dependency remains unfinished. Legal, vendor and device acceptance gates remain explicit and cannot be inferred from source changes.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md).
