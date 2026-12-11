# R1 — Dossier maître
- Completed (source candidate): shared host-neutral GPU events and camera operations; NovaViewer utility mode (--viewer [path]) uses the same executable/renderer, bounded local read-only loading, drag/drop, camera and display controls, no database/login.
- Validation: last successful Windows build 1a1817f; subsequent multi-model/navigation/prescription and this utility batch remain uncompiled. Camera regression test added.
- Next: validate current dev, then migrate Iced 0.14 / wgpu 27 in a dedicated batch; V3D.5 inspection and V3D.6 session restoration; installer shortcut/file association after validation.
- Blockers: no local compiler/Windows GPU or workflow dispatch in this session; no release requested. wgpu 30 deferred until stable Iced support.
