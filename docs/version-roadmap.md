# Novalab — version roadmap

1.1.0: stable-channel pilot, maintenance only on release/1.1; actual laboratory acceptance pending. main remains baseline/integration; publish/1.1 is the explicit hosted packaging and stable-channel publication trigger. No experimental feature merges into release/1.1. Future branches initially share the 1.1 baseline; integrate prerequisite changes in order before implementing dependent features, not independent incompatible forks.

- feature/1.2: digital inbox, asset registry, global drag-and-drop, contextual classification and association (D1–D3).
- feature/1.3: self-configuring digital integrations (software discovery, safe configuration/rollback, DentalDB/DentalCAD, smart optics dental Scan, Blender, bilateral project and metadata exchange, initial data migration and identity mapping), digital file management, revisions, permissions and traceability (D4,D6). See [integration specification](digital-integrations-1.3.md).
- feature/1.4: native 3D scan/restoration preview, STL/PLY/OBJ first; CAM project inspection where supported (D5).
- feature/1.5: advanced backup/recovery, experimental opt-in cloud backup and synchronization; DriveCraft/rclone reference, encryption and recovery before actual patient uploads, no active SQLite sync.
- feature/1.6: exocam/CAM exchange, multi-order manufacturing jobs, explicit cost allocation, watched folders, secure local iPhone access (D7–D9). Scope subject to pilot feedback, no commitment to all features at once.

See post-1.0-digital-laboratory-roadmap.md and post-1.0-cloud-roadmap.md. Branches are planning baselines, not completed features. Stable-channel release is a pilot, not completed user acceptance. S7 validation 48511069289 passed before version bump. Hosted package workflow rechecks all targets and tests before release.

## Mandatory sequential integration policy
Develop one feature version at a time: 1.2 → 1.3 → 1.4 → 1.5 → 1.6. Before starting each successor, finish the predecessor's scope, pass appropriate regression and migration tests, resolve blocking defects, merge the verified implementation into main through a reviewed PR or equivalent verified integration, and validate the resulting main commit. Fast-forward or merge the current main baseline into the next reserved feature branch before work starts; never reset or force-push a branch with independent changes. Delete completed feature branches only after verifying all intended changes are integrated and the historical release/tag is preserved where applicable. Keep release/1.1 for pilot maintenance while supported; bring applicable fixes forward to main and the active feature branch. Publication branches are not feature branches and must not be deleted or advanced while a packaging run depends on them. Do not start the next feature version merely because the preceding code is committed. A failed merge or validation blocks progression. Future branch reservations remain inactive until their predecessor clears these gates.

## Approved DentalCAD integration
1.2: preserve full project directory hierarchy and dependencies. 1.3: prioritize documented exocad DentalCAD exchange, version-specific .dentalProject import/export, explicit prescription and FDI mapping, configured executable launch, return of completed design files and revision traceability. Validate against the laboratory's installed version, licensed modules and material configuration using fictitious cases; never silently infer patient association or overwrite original projects. 1.4: native mesh preview. 1.6: CAM exchange and manufacturing queue integration where supported. No embedded proprietary UI, no license circumvention, no implementation of 1.3 before successful 1.2 integration and validation.

## Approved Blender integration alongside DentalCAD
1.3 shall provide first-class Blender and exocad DentalCAD connectors through a shared external application adapter layer: explicit executable configuration and version checks, order-linked project preparation and launch, import of completed outputs and revision provenance. Blender: preserve .blend projects, linked libraries, textures and relative paths; support documented command-line invocation and optional trusted Python adapter for controlled metadata/model exchange. Never automatically execute embedded project scripts or untrusted add-ons; do not enable auto-execution. Validate model formats and units, require explicit patient/order association, and test with fictitious cases and the installed Blender version. No assumption of a specific dental add-on. Native mesh preview remains 1.4; manufacturing integration remains 1.6. Finish and validate 1.2 before coding either connector.

## 1.2 integration checkpoint
1.2.5f interrupted imports and 1.2.5g bundle compatibility implemented; not compiled. Next: consolidated regression/migration and Windows UI tests, resolve failures, verify full recovery with a schema-51 fixture and current CAD folders, then integrate and validate main. Only then activate 1.3.

## Approved 1.3 implementation sequence
- 1.3.1: automatic Windows software discovery, version/capability detection and manual fallback.
- 1.3.2: version-specific configuration profiles, safe XML patching, backup, rollback, scoped Windows UAC and diagnostics.
- 1.3.3: initial DentalDB data import, external identity registry, dentist/patient-reference/technician/material mapping and duplicate review.
- 1.3.4: bilateral DentalDB/DentalCAD project exchange, supported Send to Novalab button, .dentalProject and .constructionInfo metadata parsing, explicit FDI mapping, prescription prefill and revision provenance.
- 1.3.5: smart optics dental Scan and Model Creator workflow integration where supported.
- 1.3.6: Blender connector and controlled model/revision exchange.
- 1.3.7: idempotent synchronization, conflict resolution, permissions, diagnostics and consolidated integration testing.
No code editing by the laboratory operator. No unattended third-party configuration changes. Native Windows, on-demand discovery and no mandatory background service. 1.2 integration gate remains unchanged.

Approved synchronization architecture: [bilateral exocad exchange specification](exocad-bilateral-exchange-1.3.md). No direct SQL writes into DentalDB; exact supported interfaces and release compatibility are acceptance gates.

1.2 validation preparation: schema-51 synthetic bundle and digital project roundtrip/registry mismatch regression fixtures added; legacy verification now uses a temporary disk snapshot instead of RAM. Execute the full validation gate before merge; no pass claimed.
