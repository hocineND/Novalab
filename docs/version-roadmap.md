# Novalab — version roadmap

1.1.0: stable-channel pilot, maintenance only on release/1.1; actual laboratory acceptance pending. main remains baseline/integration; publish/1.1 is the explicit hosted packaging and stable-channel publication trigger. No experimental feature merges into release/1.1. Future branches initially share the 1.1 baseline; integrate prerequisite changes in order before implementing dependent features, not independent incompatible forks.

- feature/1.2: digital inbox, asset registry, global drag-and-drop, contextual classification and association (D1–D3).
- feature/1.3: digital file management, revisions, permissions, CAD/CAM integration, traceability (D4,D6).
- feature/1.4: native 3D scan/restoration preview, STL/PLY/OBJ first; CAM project inspection where supported (D5).
- feature/1.5: advanced backup/recovery, experimental opt-in cloud backup and synchronization; DriveCraft/rclone reference, encryption and recovery before actual patient uploads, no active SQLite sync.
- feature/1.6: multi-order manufacturing jobs, explicit cost allocation, watched folders, secure local iPhone access (D7–D9). Scope subject to pilot feedback, no commitment to all features at once.

See post-1.0-digital-laboratory-roadmap.md and post-1.0-cloud-roadmap.md. Branches are planning baselines, not completed features. Stable-channel release is a pilot, not completed user acceptance. S7 validation 48511069289 passed before version bump. Hosted package workflow rechecks all targets and tests before release.
