# Novalab — active roadmap

Current priority: finish NovaViewer functionality and validate R1 on Windows. Broad architectural refactoring is suspended; do not start a dedicated refactor phase.

- R1 — Dossier maître: complete the central dentist/patient/order workspace. Reuse prescription editing, digital assets, direct interactive 3D viewing, photos, production, material consumption, costs, delivery and history. Preserve permissions and explicit saving. Use adaptive columns/cards and contextual toolbars. No duplicate storage or business logic.
- R2 — Workflow: Commandes, Production and Livraisons become specialized queues opening the same dossier; Boîte numérique handles incoming unassigned assets.
- R4 — UI/UX: coherent French UI, responsive layouts, theme-aware SVG icons, contextual actions, conditional scrolling, consistent dialogs and feedback.
- R5 — Performance: measure load time, memory and interaction responsiveness; fix demonstrated bottlenecks only.
- R6 — Validation: regression tests, Windows acceptance, migration and integration checks. Merge/release only with explicit approval.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md). Existing integration and release requirements remain applicable.

Agents: work on dev only; read PROGRESS.md and the active phase. Consult ARCHITECTURE.md only for structural decisions. Finish R1 before starting later phases. Batch related changes, reuse existing code, and update PROGRESS.md after each batch. No speculative refactoring, branch merges or releases. Future medical imaging: [DCMfx notes](docs/future-medical-imaging.md).
