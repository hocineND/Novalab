# Post-1.0 roadmap — Digital Laboratory Workspace

Agreed 2026-12-10; technical scope retained. The current [roadmap](../ROADMAP.md) supersedes earlier freeze and scheduling. Shared dossier consolidation is active 1.4 functional work, not a separate refactoring phase. See [ARCHITECTURE.md](../ARCHITECTURE.md). Dossiers and Atelier reuse one case and file manager; NovaStock/NovaDoro stay in NovaLab. The original digital inbox is now called À classer and appears only with authorized pending files. Detailed acceptance evidence remains separate from source-only implementation.

## Design principles
Native Windows Rust/Iced/WGPU; no WebView requirement. Reuse existing case_files.rs and structured working directories, extend to a shared digital asset registry across orders, dentists, production, personnel, stock/lot traceability, finance, invoicing, quality and delivery. Keep external CAD/CAM software responsible for design and fabrication. Files can have multiple authorized associations without unnecessary duplicate copies. Accept ordinary and technical files, unknown formats included as opaque assets; distinguish format recognition from parsing capability. Never infer patient identity, automatically create an order, change prices, execute a file or silently attach files based on names.

## Roadmap
- D1 Central file registry and metadata, stable identities, original names, categories, hashes, sizes, provenance and associations. Build on existing structured directories and import safeguards.
- D2 Global multi-file/folder drag-and-drop with contextual import panel: new order, existing order (suggest current selection), digital inbox. Review destination/category before confirmation. Preserve source files, prevent overwrite, show progress and failures.
- D3 Digital inbox, deferred classification, search and order/prosthesis association. Suggest classifications and links; require confirmation.
- D4 Versioning, permissions, audit trail, duplicate detection, safe archive handling, crash-safe staging/recovery and backups covering database AND files. Backup/recovery is a prerequisite to production adoption, not something to postpone until after unsafe imports. Preserve complete project directory structure; protect sensitive data and paths.
- D5 Native PDF/image/3D previews, initially common formats (STL, PLY, OBJ; others only when supported); bounded parsing and resource usage; WGPU rendering where appropriate. Proprietary files remain opaque unless supported.
- D6 Self-configuring external integrations: discover installed exocad DentalDB/DentalCAD, smart optics dental Scan and Blender; use version-scoped adapters, consented reversible vendor configuration edits, explicit project launch, initial supported DentalDB data import, persistent external identity mappings, bilateral metadata exchange, duplicate/conflict review and controlled return of revisions. Preserve dependencies; no claim of proprietary format compatibility without verification. See [1.3 integration specification](digital-integrations-1.3.md).
- D7 exocam/CAM exchange where documented; manufacturing jobs spanning multiple restorations/orders, printer/machine, material lot, actual consumption and time, job version and quality status. Explicit auditable cost allocation; avoid double counting stock/resource costs; do not infer price from file metadata.
- D8 Watched folders, automatic import suggestions and deduplication; no silent patient/order association.
- D9 Secure local-network iPhone access, initially read-only where appropriate; authentication, scoped authorization, privacy and transport security before exposure.

Example categories: prescriptions, scans/antagonists/bite, CAD designs, CAM/slicer/print files, photos, documents, archives and complete project folders, quality and delivery evidence, material certificates. STL alone does not distinguish scan from manufacturing output. Maintain shared UI patterns, existing SVG identity and progressive disclosure. Validate actual laboratory workflow with pilot users before expanding automation.

Superseded release scheduling: stable-channel 1.1 pilot, then versions 1.2–1.6 as allocated in version-roadmap.md. No feature implementation authorized merely by creating branches.

Bilateral data exchange details: [exocad exchange specification](exocad-bilateral-exchange-1.3.md). The revised 1.3 sequence supersedes earlier connector-only scheduling.

Compatibility priorities: DentalCAD 3.0 Galway and 3.2 Elefsina (original and FR), smart optics Activity 880/legacy Activity and dental Scan, Blender 3.5. See [compatibility matrix](exocad-compatibility-targets.md). Keep external viewer optional, native preview 1.4, and exocam/exoprint manufacturing exchange 1.6.

Expanded D6 scope: configuration-driven ecosystem discovery, dynamic technical catalogues, status evidence and reviewed stock/cost recipe mapping. D5 includes semantic object rendering independent of clinical shade; D7 includes verified printer/nesting workflows and actual consumption. See [ecosystem roadmap](dental-ecosystem-roadmap.md) for updated sequence and evidence boundaries.

## Pilot-specific viewer and manufacturing priorities — 2026-12-11
D5: native Rust/Iced/wgpu STL/PLY/OBJ viewer remains primary; one-click opening from dossier, orbit/pan/zoom, fit, multi-object visibility and opacity. Investigate optional installed 3Shape 3D Viewer launch and supported formats; Dental HPS CA/CC decoder is source-coded; full Windows validation remains pending. Medical DICOM and unsupported HPS variants remain opaque. D7: prioritize Ceramill Match 2/Motion 2 and Anycubic M7 Pro batch workflows; record P310 firing cycles as production resources. See [pilot profile](pilot-laboratory-equipment.md).
