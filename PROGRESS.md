# R1 — Dossier maître
- Completed (candidate): two-column workspace/session restoration, native indexed GPU viewer, 3Shape-style right-drag orbit, left/middle pan, six file-coordinate views and camera tests. Agreed V3D roadmap saved in docs/native-3d-viewer-1.4.md.
- Validation: #170 passed before GPU changes; latest candidate has not been compiled. Run existing dev Validation only workflow with compile + automated tests, then test actual GPU rendering on Windows.
- Next: after successful validation, smooth rendering and multi-model scene; continue R1 production, consumption, costing and delivery actions. Do not start R2.
- Blockers: no local Rust compiler/network checkout or workflow dispatch action; no Windows GPU runtime here. Multi-model, touch/pinch, measurements and managed PDF viewing pending. No release requested.
