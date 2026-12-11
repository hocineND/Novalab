# R1 — Dossier maître
- Completed (candidate): native GPU viewer with smooth shading, vertex colors and wireframe; explicit database schema incompatibility messages and regression assertions, no downgrade or data deletion.
- Validation: #170 used schema 58; published #172 used schema 54 from a different SHA, a likely cause of reported startup InvalidQuery. Current dev schema 58; Windows compile/tests and actual user database version unverified.
- Next: validate a build from current dev (not an older SHA), confirm login with existing database, then resume V3D.4 multi-model and remaining R1 workflows.
- Blockers: no local Rust compiler, user database access or workflow dispatch action; GPU and login acceptance pending. No release requested.
