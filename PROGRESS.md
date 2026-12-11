# R1 — Dossier maître
- Completed (corrective source batch): Iced 0.14 numeric UI tokens, icon dimensions, labeled checkbox API, remaining rule/space calls and custom theme name. Existing viewer changes preserved.
- Validation: run 48849185673 on b871f4f failed cargo check (854 diagnostics, overwhelmingly repeated u16 incompatibilities); tests skipped. Corrective batch addresses all reported diagnostic categories; revalidation required.
- Next: rerun Windows validation on this new dev commit before continuing V3D.5 materials (Polyscope asset blobs imported but not attached), screenshot and V3D.6 session restoration.
- Blockers: no local compiler or workflow dispatch; runtime GPU and measurement tests pending. No release.
