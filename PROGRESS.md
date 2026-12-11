# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): NV.6f content-aware dental DCM recognition in verified dossier/inbox and explicit Scan import; new canonical 1.4–1.6 functional roadmap; final refactor deferred until feature acceptance.
- Validation: CA algorithm exact upstream PLY comparison; last Windows compile/tests df1bf53. Newer Rust/GPU/installer batches not validated; recognition/import tests added.
- Next: validate current dev, finish NV.7 on-demand mesh integrity, NV.8/9 real Windows acceptance; CB compatibility only with verified sample, then remaining 1.4 functionality.
- Blockers: no local Windows compiler or dispatch; CB/CE and medical DICOM unsupported; real textured scans and GPU/installer acceptance pending. No release.
