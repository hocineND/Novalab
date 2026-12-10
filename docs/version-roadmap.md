# Novalab — version roadmap

1.1.0: stable-channel pilot, maintenance only on release/1.1; actual laboratory acceptance pending. main remains baseline/integration; publish/1.1 is the explicit hosted packaging and stable-channel publication trigger. No experimental feature merges into release/1.1. Future branches initially share the 1.1 baseline; integrate prerequisite changes in order before implementing dependent features, not independent incompatible forks.

- feature/1.2: digital inbox, asset registry, global drag-and-drop, contextual classification and association (D1–D3).
- feature/1.3: digital file management, revisions, permissions, CAD/CAM integration, traceability (D4,D6).
- feature/1.4: native 3D scan/restoration preview, STL/PLY/OBJ first; CAM project inspection where supported (D5).
- feature/1.5: advanced backup/recovery, experimental opt-in cloud backup and synchronization; DriveCraft/rclone reference, encryption and recovery before actual patient uploads, no active SQLite sync.
- feature/1.6: multi-order manufacturing jobs, explicit cost allocation, watched folders, secure local iPhone access (D7–D9). Scope subject to pilot feedback, no commitment to all features at once.

See post-1.0-digital-laboratory-roadmap.md and post-1.0-cloud-roadmap.md. Branches are planning baselines, not completed features. Stable-channel release is a pilot, not completed user acceptance. S7 validation 48511069289 passed before version bump. Hosted package workflow rechecks all targets and tests before release.

## Mandatory sequential integration policy
Develop one feature version at a time: 1.2 → 1.3 → 1.4 → 1.5 → 1.6. Before starting each successor, finish the predecessor's scope, pass appropriate regression and migration tests, resolve blocking defects, merge the verified implementation into main through a reviewed PR or equivalent verified integration, and validate the resulting main commit. Fast-forward or merge the current main baseline into the next reserved feature branch before work starts; never reset or force-push a branch with independent changes. Delete completed feature branches only after verifying all intended changes are integrated and the historical release/tag is preserved where applicable. Keep release/1.1 for pilot maintenance while supported; bring applicable fixes forward to main and the active feature branch. Publication branches are not feature branches and must not be deleted or advanced while a packaging run depends on them. Do not start the next feature version merely because the preceding code is committed. A failed merge or validation blocks progression. Future branch reservations remain inactive until their predecessor clears these gates.
