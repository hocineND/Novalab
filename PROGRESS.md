# R1 — Dossier maître
- Completed (source candidate): Iced 0.14.0 / wgpu 27 migration of startup, shared viewer GPU pipeline, touch workspace, orientation cube, theme and widget calls. NovaViewer remains the same-executable local utility.
- Validation: source compared against tagged Iced 0.14 APIs; no compilation/tests executed. Last successful Windows build 1a1817f; later candidates remain unvalidated.
- Next: Windows validation and one correction pass, then V3D.5 inspection (selected MIT Polyscope code) and V3D.6 session restoration; installer shortcut/association after validation.
- Blockers: no local Rust compiler, Windows GPU or dispatch capability. No release. wgpu 30 deferred until stable Iced support.
