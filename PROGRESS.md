# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): NV.7a on-demand shared mesh topology diagnostics, SVG action, worker/lease and stale-result handling. No geometry modification.
- Validation: added closed/open, winding, non-manifold, near-degenerate and stale-result tests; not compiled. Last verified Windows pass df1bf53; CA independent reference comparison passed.
- Next: validate current dev, NV.8/9 real Windows viewer/installer/performance acceptance; CB and textured DCM sample acceptance when evidence is available.
- Blockers: no local Windows compiler or dispatch; no hole-loop/self-intersection checks or repair, CB/CE unsupported; real scan validation pending. No release.
