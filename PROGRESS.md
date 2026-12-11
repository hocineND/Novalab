# R1 — Dossier maître
- Completed (source candidate): NV.6b explicit PNG/JPEG UV texture for a single local OBJ, bounded decoder, per-corner UV seams, lazy GPU upload and show/hide/remove. Existing geometry path preserved.
- Validation: last verified Windows compile/tests df1bf53 (48852644935); all newer candidates uncompiled. Added UV and texture validation tests.
- Next: validate current dev, then NV.6c sample-based spline/DCM investigation and NV.7 mesh diagnostics.
- Blockers: no local Windows compiler or dispatch; shader/runtime and real lab texture samples needed; no automatic MTL or multi-texture support. No release.
