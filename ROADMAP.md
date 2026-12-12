# Novalab — incremental architecture roadmap

Current focus: finish F3 stock and purchasing workflows on the shared inventory ledger. F1’s local file preview and compact controls are connected; the separate NovaViewer source and Windows acceptance are unavailable here. F2 history includes actual recorded consumption. F3 now has supplier records, explicit resumable count sessions, and receipt date / supplier document references distinct from payment. Regression test source is unrun. Continue in coherent local commits on `dev`; source-only work excludes compilation, tests, runtime checks and Actions.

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

The shared-dossier source batches B0–B8 and P1–P6 are implemented locally, including contextual read-only DentalDB review and focused regression test source. F1 now has a dedicated linked-file preview panel, category filter, per-file action menu and compact mesh controls. F2 exposes shared traceability/history including recorded physical material consumption, and the existing print chooser from a selected delivery case. This prints existing production documents only; a legally validated delivery note remains unverified. F3a reuses the guided catalogue and barcode flow; F3b has an additive supplier contact registry with actor-attributed edits while historical receipt names remain unchanged, plus separate receipt and supplier-invoice references and receipt dates. Sequential multi-item entry now retains shared supplier/document details while resetting per-item fields after each separately confirmed receipt; this is not an atomic purchase order or payable. F3c adds resumable lot-level count sessions with explicit confirmation and movement-based discrepancy posting. Expired stock can now be explicitly recorded as a loss but remains unavailable for prosthesis consumption. A supplier invoice reference is metadata only and creates no payable or payment. The standalone viewer engine and Windows behavior still need source access/runtime validation. Tests were not run. Vendor-specific project field extraction and interoperability remain evidence-gated. Continue remaining inventory operations before financial work. Legal, vendor and device acceptance gates remain explicit and cannot be inferred from source changes.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md).
