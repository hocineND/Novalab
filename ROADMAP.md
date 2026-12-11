# Novalab — active roadmap

Current priority: architectural refactoring. Freeze unrelated features.

- R1 — Dossier maître: complete the central dentist/patient/order workspace. Reuse prescription editing, digital assets, direct interactive 3D viewing, photos, production, material consumption, costs, delivery and history. Preserve permissions and explicit saving. Use adaptive columns/cards and contextual toolbars. No duplicate storage or business logic.
- R2 — Workflow: Commandes, Production and Livraisons become specialized queues opening the same dossier; Boîte numérique handles incoming unassigned assets.
- R3 — Architecture: consolidate case state, navigation, shared components and business logic.
- R4 — UI/UX: coherent French UI, responsive layouts, theme-aware SVG icons, contextual actions, conditional scrolling, consistent dialogs and feedback.
- R5 — Optimization: remove obsolete paths and duplication; preserve native lightweight performance.
- R6 — Validation: regression tests, Windows acceptance, migration and integration checks; merge validated dev into main.

Detailed product roadmap: [docs/version-roadmap.md](docs/version-roadmap.md). Existing integration and release requirements remain applicable.

Agents: read PROGRESS.md and ARCHITECTURE.md first. Work on the current phase only unless directed otherwise. Update PROGRESS.md after each coherent batch; change this roadmap only when scope or priorities change.
