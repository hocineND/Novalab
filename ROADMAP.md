# Novalab — incremental architecture roadmap

Current focus: shared dossier consolidation. Source-only work continues in small committed batches on `dev`; compile, tests, runtime checks and Actions require an explicit validation request.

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

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md).
