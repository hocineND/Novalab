# 1.4 — Feature-first completion / NovaViewer
- Completed: corrective pass for build #180; exposed only the shared horizontal UI helper and fixed reverse DCM UV corner iteration while preserving order. NV.7a and deferred refactoring roadmap preserved.
- Validation: run 48865690090 failed compiling tests (four diagnostics, two root causes); both addressed in source. Revalidation pending; last verified Windows pass df1bf53.
- Next: revalidate latest dev before adding features; if unsuccessful, stop and report. Then Windows viewer/installer/performance acceptance.
- Blockers: no local Windows compiler or workflow dispatch; real scan/GPU acceptance, CB/CE and DCM sample coverage pending. No release.
