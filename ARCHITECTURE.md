# Novalab — architectural conventions

## Product and stack
Native Rust/Iced desktop application, SQLite and French operator UI. Keep dependencies and resource use low. NovaViewer remains the existing independently launchable utility; NovaStock and NovaDoro are sections within Novalab.

## Shared case workspace
One order, one shared dossier, multiple entry points. Dossiers browses dentist → patient reference → work. Atelier queues focus on reception, production, delivery or history and open the same case context. A shared selected-case context owns the current order, optional restoration and dossier tab; legacy selections remain adapters until their callers migrate. Preserve explicit owner IDs and session tokens for asynchronous work.

Reuse existing prescription, digital asset, production, inventory and finance handlers. Do not duplicate storage or business logic. Preserve permissions, transaction boundaries, audit and revision history, immutable source files, explicit saves and discard confirmation. New orders have no persisted identity until explicit confirmation.

## Data and access
Never group blank patient references into one person or merge patients across dentists. Keep role boundaries at handlers and database operations, not only in the UI. Do not add schema or database migration work without explicit approval. Do not invent compatibility with external CAD/CAM software or write to vendor databases.

## UI
Adaptive desktop master-detail layout. Dossiers uses a compact searchable cabinet/patient/order tree and contextual shared case pane; narrow windows use drill-down navigation. À classer is a conditional child of Dossiers when authorized unassociated files exist. Fichiers reuses the managed asset registry, categories, revisions and existing previews. Use progressive disclosure, compact rows, theme-aware SVG icons and conditional scrolling; avoid duplicate buttons and persistent technical instructions.

## Development
Work only on `dev`; no merges, pushes to `main`, force pushes, releases or other repositories. Implement in small coherent batches. Source-only mode: do not compile, run tests, linters, formatters, the app or GitHub Actions, and do not install dependencies. Review code by reading relevant call sites. Update `PROGRESS.md` in every source batch commit. Validation is separate and requires an explicit user request.
