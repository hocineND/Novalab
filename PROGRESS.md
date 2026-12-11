# R1 — Dossier maître
- Completed (candidate): two-column workspace and session restoration; native wgpu indexed shaded surface/depth renderer for STL/PLY/OBJ, mouse orbit/pan/wheel zoom and expandable viewport.
- Validation: previous build #170 succeeded; two-column and GPU candidate not compiled locally. Validate latest dev once via Windows workflow; verify actual GPU rendering and gestures on Windows.
- Next: validate GPU and dossier behavior, then integrate existing production, consumption, costing and delivery actions. Multi-model, touch/pinch, measurements and managed PDF viewing remain pending.
- Blockers: no local Rust compiler or Windows GPU; shader/API reviewed against Iced 0.13.1/wgpu 0.19; fixed event Status path and WGSL parameter name in static review, runtime unverified. R1 incomplete; no release requested.
