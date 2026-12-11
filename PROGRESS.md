# R1 — Dossier maître
- Completed (source candidate): NV.2 shared bounding box, centered XYZ guides, backface toggle with matching picking, rotation lock; lightweight 840-byte optional line buffer, no new dependencies. Ceramic/wax skipped.
- Validation: df1bf53 passed Windows compile and automated tests (run 48850610745); this new batch has not yet been compiled. Added guide, lock and backface regression tests.
- Next: validate NV.2, then NV.3 standalone multi-model management using existing scene logic; compact toolbar and 2D sections afterward.
- Blockers: no local compiler/workflow dispatch, Windows GPU runtime and real scans not yet tested. No release.
