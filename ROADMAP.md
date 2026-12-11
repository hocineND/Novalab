# Novalab — feature-first roadmap

Current focus: finish the native NovaViewer in 1.4 on dev, then complete the remaining product functionality. No dedicated refactoring phase during feature development. Preserve existing behavior and use small necessary fixes only. Full architectural cleanup comes after the agreed feature set is implemented and accepted.

## 1.4 — Complete the dental laboratory workspace (active)
- Finish NovaViewer (see [native viewer plan](docs/native-3d-viewer-1.4.md)): native and standalone inspection, multi-model views, dental DCM support, sections, measurement, textures, curves, integrity checks, Windows opening, performance and practical validation.
- Complete and connect the existing reception, prescriptions, digital dossier/inbox, photographs, order and production workflows, deliveries and history. One order-centered workspace; operational queues open the appropriate context. Preserve explicit saves, historical multi-restoration orders and permissions.
- Complete usable catalogue/stock/material consumption, production-based cost estimation and price suggestions, payment and document/printing workflows. Never infer actual consumption, change agreed prices or create arbitrary standard tariffs.
- Complete useful DentalCAD/DentalDB/scanner discovery and reviewed handoff; keep Blender external and optional. Verify actual installed versions before claiming integration. No speculative CAD writes.
- Keep NovaStock and NovaDoro as dedicated sections in NovaLab for Phase 1; reuse existing inventory/financial functionality, one database and login. NovaViewer remains the separately launchable utility. No four-executable split or new shared-crate restructuring now.
- Hybrid UI: Accueil, Dossiers (conditional À classer child with pending-file badge), Atelier (Commandes, Production, À livrer, Historique) at top; Gestion, NovaStock, NovaDoro, Paramètres, Notifications and Mon compte at bottom. Secondary workspace navigation for management/settings; reuse existing master-detail dossiers. Keep permission checks, save guards and existing workflow data.
- Finish remaining operator-facing UI/UX corrections, responsive layouts, SVG consistency, conditional scrolling, and real laboratory acceptance. Validate migration, installer, updater and permissions.

## 1.5 — Backup, recovery and portability
- Complete database AND associated digital-file backup, tested restore, safe CAD/CAM directory recovery, portable integration settings and optional protected cloud backup. No live SQLite synchronization.

## 1.6 — Manufacturing ecosystem and local connectivity
- Verified CAM/exocam/exoprint and machine/printer handoffs, multi-order manufacturing and nesting, material lot tracking, actual resource consumption and reviewed cost allocation. Prioritize actual laboratory equipment.
- Watched folders with reviewed import suggestions; authenticated, scoped local iPhone access and lightweight order/production consultation and photo upload.
- Complete functional and practical acceptance for the agreed product scope. Fix demonstrated performance bottlenecks.

## After feature completion — final cleanup (not active)
Only after the above functionality is working and accepted: review architecture, remove obsolete paths, consolidate genuinely duplicated state and components, simplify navigation and improve maintainability. No new standalone refactoring project or parallel feature branches. Regression and Windows acceptance before any stable publication.

Detailed requirements and historical evidence: [version roadmap](docs/version-roadmap.md), [digital laboratory](docs/post-1.0-digital-laboratory-roadmap.md), [ecosystem](docs/dental-ecosystem-roadmap.md). Deferred medical imaging: [DCMfx](docs/future-medical-imaging.md).

Agents: work exclusively on dev; read PROGRESS.md and the active roadmap section. Consult ARCHITECTURE.md only for structural decisions. Reuse existing code; batch related functional changes and update PROGRESS.md with concise completion, validation, next step and blockers. Compile and test at meaningful checkpoints; if validation fails, attempt one corrective batch and revalidate, then stop/report if still failing. No claim of passing tests without evidence. No force pushes, other branches, merges or releases without explicit approval.
