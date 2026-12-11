# Novalab — architectural conventions

## Product and stack
Native Windows application: Rust, Iced, SQLite. French operator UI. Keep dependencies and resource usage low. Prefer existing native components over embedded browsers or additional frameworks.

## Target architecture
- Dossier maître is the central case workspace; dentist, patient reference and order identify the context. Do not merge unrelated patients by blank reference.
- One independently manufactured prosthesis per new order; preserve legacy data.
- Operational queues share case context and reusable actions, not separate copies of business logic.
- Reuse the existing digital asset registry, storage, revision history and native viewer. Boîte numérique is the intake workspace, not a second dossier.
- NovaViewer is a small local utility mode of the same Novalab executable, not an independent product. Shared viewer events, renderer and bounded parsers; dossier access stays behind Novalab permissions. Local mode never opens the database or treats arbitrary files as verified case assets. Same installation/update channel.
- Keep role checks, transaction boundaries, audit history and immutable source assets. Explicit save and confirmation before discarding unsaved changes; no persistent hidden drafts.
- External CAD/CAM integrations must distinguish discovered software from verified compatibility. No unsupported vendor writes or automatic launches; preserve explicit review and rollback.

## UI
- NovaSuite Phase 1 uses one NovaLab management application with named NovaStock and NovaDoro sections, not separate stock/finance executables. NovaViewer retains its existing independent utility launch. Hybrid navigation: Atelier alone expands (open by default); top operational and bottom administrative destinations. Gestion/NovaStock/NovaDoro/settings use secondary navigation or narrow selectors; À classer is a dismissible Dossiers drawer using the existing inbox page and authorization; its navigation child is visible only with role-authorized pending files and shares the notification counter treatment. The counter is independent of page/filter; technicians retain conditional access without broader dossier permissions. Keep existing Page permissions and save handlers. No schema change for UI grouping.
Adaptive cards and columns on wide screens; compact layouts on smaller screens. Contextual grouped actions, theme-aware SVG icons, scrollbars only when needed. Direct file opening and interactive 3D controls. Consistent dialogs and status feedback. Preserve accessibility and keyboard/touch use.

## Development
Feature-first policy: complete the functional 1.4–1.6 scope before any broad architecture refactoring. Local fixes or minimal structural changes needed to deliver working functionality are allowed; do not make refactoring a prerequisite for feature delivery. ROADMAP.md is the authoritative current sequence.
Use dev for development and main for validated stable code. No parallel feature branches or force pushes. Inspect only relevant files, reuse existing logic, batch related changes, and avoid unnecessary intermediate CI runs. Run targeted checks when needed and full validation before merging. Never claim tests passed without evidence. Do not publish a release implicitly.
Read ROADMAP.md and PROGRESS.md at session start. Update the checkpoint after each batch; update this file only for durable decisions. Detailed design documents under docs/ remain authoritative for their specific subsystems; reconcile conflicts explicitly.
