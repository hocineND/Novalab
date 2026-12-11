# R1 — Dossier maître
- Completed (source candidate): NV.8b current-user/all-users installer choice, scope-aware shortcuts/file associations and updater preserving registered scope; no database relocation. NV.2–NV.5 and NV.8a preserved.
- Validation: df1bf53 Windows compile/tests passed (48850610745); subsequent source batches and Inno Setup changes require validation.
- Next: return to NV.6 texture/curve format investigation after validating current dev; test both installer modes and upgrades before release.
- Blockers: no local Windows compiler or installer/dispatch; machine-wide install does not share the database; UAC/Explorer acceptance pending. No release.
