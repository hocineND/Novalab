# R1 — Dossier maître
- Completed (source candidate): NV.6e DCM embedded single-image UV textures, labelled spline control polygons, shared visibility/warnings; DCMfx saved in docs/future-medical-imaging.md; removed broad refactoring phase from active roadmap.
- Validation: CA algorithm exact upstream PLY comparison from NV.6d; latest Rust/GPU tests pending (last Windows pass df1bf53). Added synthetic UV/control-point tests.
- Next: validate current dev, CB compatibility, then NV.7 mesh diagnostics and NV.9 Windows/performance acceptance.
- Blockers: no local Windows compiler or dispatch; real textured DCM sample and exact spline semantics needed. No CE/multi-image support; no release.
