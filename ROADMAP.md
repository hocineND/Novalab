# Novalab — feature-first roadmap

Current focus: consolidate the shared dossier de travail in 1.4, then complete the remaining functional and viewer acceptance work. NovaLab is still in development, not deployed in the laboratory. No separate refactoring project, new branch, crate split or database rewrite. Preserve working functionality and development data; implement the agreed architecture incrementally.

## 1.4 — Complete the dental laboratory workspace (active)

### Shared dossier consolidation — active implementation sequence

Proceed one coherent source-only batch at a time; PROGRESS.md identifies the next unfinished batch. Do not start a parallel UI implementation.

- A — Shared case context and lifecycle. Introduce a single authoritative selected order/prosthesis and active dossier tab. Route existing entry points through it; reuse current loaders, session checks and editor guards. Preserve explicit owner IDs/tokens for asynchronous file/PDF/viewer operations. No schema changes.
- B — Shared dossier presentation. Extract reusable summary, prescription, files, production, traceability and history sections from existing screens. Keep the existing prescription editor and business actions. Respect role and stage restrictions; do not broaden technician access through a shared component.
- C — Dossiers browser. Searchable expandable cabinet → patient reference → work tree, compact rows, independent navigation/detail scrolling, responsive list/detail fallback. Group patients only within the same dentist and nonblank confirmed reference; show missing references individually. Restore selection on return.
- D — Atelier queues. Commandes handles reception/creation/confirmation; Production executes stages/quality/consumption; À livrer handles ready work; Historique consults delivered work. Existing work opens the same dossier from each queue, with appropriate initial tab and contextual actions. Preserve multi-prosthesis history and current single-restoration new-order UI.
- E — Shared file manager. Compact file/category views (virtual folders over existing metadata), contextual actions, on-demand PDF/image/3D preview, review/association/revision and external CAD handoffs. Preserve source files, permissions and explicit confirmations. À classer remains conditional, with role-scoped pending count; no duplicate inbox.
- F — Remove replaced UI paths and obsolete state only when all callers have moved. Keep one codebase, database, installer and updater. Preserve NovaStock/NovaDoro workspaces, hybrid sidebar and theme-aware SVGs.
- G — User-requested validation checkpoint: Windows build/test, permissions, dirty editors, order context, files and revisions, queues, narrow/compact layouts, stock/finance and viewer regressions. Do not execute automatically or label source-only work as validated.

### Remaining 1.4 functional scope
- Finish NovaViewer (see [native viewer plan](docs/native-3d-viewer-1.4.md)): native and standalone inspection, multi-model views, dental DCM support, sections, measurement, textures, curves, integrity checks, Windows opening, performance and practical validation.
- Complete usable catalogue/stock/material consumption, production-based cost estimation and price suggestions, payment and document/printing workflows. Never infer actual consumption, change agreed prices or create arbitrary standard tariffs.
- Complete useful DentalCAD/DentalDB/scanner discovery and reviewed handoff; keep Blender external and optional. Verify actual installed versions before claiming integration. No speculative CAD writes.
- Keep NovaStock and NovaDoro as dedicated sections in NovaLab for Phase 1; reuse existing inventory/financial functionality, one database and login. NovaViewer remains the separately launchable utility. No four-executable split or new shared-crate restructuring now.
- Hybrid UI: Accueil, Dossiers (conditional À classer child with pending-file badge), Atelier (Commandes, Production, À livrer, Historique) at top; Gestion, NovaStock, NovaDoro, Paramètres, Notifications and Mon compte at bottom. Secondary workspace navigation for management/settings; searchable master-detail dossier tree as specified above. Keep permission checks, save guards and existing workflow data.
- Finish remaining operator-facing UI/UX corrections, responsive layouts, SVG consistency, conditional scrolling, and real laboratory acceptance. Validate migration, installer, updater and permissions.

## 1.5 — Backup, recovery and portability
- Complete database AND associated digital-file backup, tested restore, safe CAD/CAM directory recovery, portable integration settings and optional protected cloud backup. No live SQLite synchronization.

## 1.6 — Manufacturing ecosystem and local connectivity
- Verified CAM/exocam/exoprint and machine/printer handoffs, multi-order manufacturing and nesting, material lot tracking, actual resource consumption and reviewed cost allocation. Prioritize actual laboratory equipment.
- Watched folders with reviewed import suggestions; authenticated, scoped local iPhone access and lightweight order/production consultation and photo upload.
- Complete functional and practical acceptance for the agreed product scope. Fix demonstrated performance bottlenecks.

## After feature completion — final cleanup (not active)
Only after the agreed functionality is accepted: address remaining measured maintainability/performance problems. The targeted dossier consolidation is already part of active 1.4, not a separate refactoring milestone. No standalone refactoring project or parallel feature branches. Regression and Windows acceptance before any stable publication.

Detailed requirements and historical evidence: [version roadmap](docs/version-roadmap.md), [digital laboratory](docs/post-1.0-digital-laboratory-roadmap.md), [ecosystem](docs/dental-ecosystem-roadmap.md). Deferred medical imaging: [DCMfx](docs/future-medical-imaging.md).

## Agent workflow — credit-saving source development

Work exclusively in hocineND/Novalab on dev. No force pushes, merges, other branches/repositories, or releases without explicit approval. At the start of each session read PROGRESS.md and the active roadmap subsection; consult ARCHITECTURE.md for structural decisions. Historical docs are not active instructions. Read only source and technical specifications necessary for the current batch, not the whole repository. Use GitHub source read/write and commit operations directly where available.

During development, only inspect relevant source, edit/add/delete code, update the existing checkpoint and commit coherent batches. No terminal commands for compilation, cargo check, cargo fmt, clippy, tests, running the application, builds, diagnostics or code auditing; no CI dispatch, environment setup or repeated checks. Reason from the inspected source and existing interfaces. Do not read every line or repeat previous inspections. Do not add a separate refactor/work log Markdown file. Write or adjust tests as source when directly relevant, but never execute them unless the user specifically requests validation.

One commit per coherent batch on dev, including a replacement PROGRESS.md checkpoint of 3–5 concise lines: completed, validation (source only unless actually tested), next, blockers. Stop at a coherent boundary if necessary. "Next" resumes the next unfinished batch without re-auditing or restating the full plan. If credits run out, the last committed checkpoint is the restart point. Do not claim a compilation, runtime behavior or acceptance that has not been verified. Windows validation is a distinct, user-triggered activity; no release or merge without explicit approval.
