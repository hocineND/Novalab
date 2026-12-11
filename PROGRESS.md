# R1 — Dossier maître
- Completed (source candidate): NV.6d native unencrypted CA/CC HPS DCM mesh parser, bounded frontier and XML/base64 validation, optional vertex RGB, local DCM open.
- Validation: upstream CA sample decoded in independent JS algorithm (7,755 vertices / 15,510 faces); exact PLY comparison passed. Rust compilation pending; last verified df1bf53.
- Next: validate current dev, then DCM optional attributes/schema coverage and NV.7 mesh diagnostics.
- Blockers: no local Windows compiler or dispatch; CB/CE and DCM textures/splines unsupported, no DICOM association. No release.
