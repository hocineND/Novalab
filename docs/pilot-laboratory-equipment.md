# Pilot laboratory — confirmed equipment and material preferences

User-confirmed 2026-12-11. This document supersedes earlier assumptions about the primary pilot targets, not the general compatibility roadmap.

## Default zirconia (priority)
Amann Girrbach Ceramill Zolid Bion is the pilot laboratory's preferred zirconia until the operator changes it. Implement as a configurable laboratory-level preference, not a universal hardcoded default. Prefill eligible zirconia prescriptions with the preferred commercial product, allow explicit override, preserve saved historical prescriptions. Manufacturer Amann Girrbach; gamme Ceramill Zolid; product Zolid Bion; CAD/CAM milling. Multilayer structure is the intended profile; verify exact manufacturer attributes and reference before marking verified. Shade, thickness, lot, serial, shrinkage factor, price and stock availability remain separate, never inferred from the preference. No automatic stock deduction. Verify product catalogue identity before linking a stock SKU.

## Actual ecosystem
- exocad 3.3: user-confirmed primary CAD version; exact build and exchange capabilities pending. Retain 3.0/3.2 compatibility targets.
- Ceramill Match 2 and Ceramill Motion: observed desktop shortcuts; primary CAM/control integration candidates for 1.6.
- Ceramill Motion 2 milling machine, Ivoclar Programat P310 ceramic furnace, Anycubic Photon Mono M7 Pro resin printer: observed equipment.
- B4D and Anycubic Photon software shortcuts: exact products/builds to verify.
- 3Shape 3D Viewer: observed external viewer. Investigate supported launch and file formats; retain native lightweight Rust/Iced/wgpu viewer as primary 1.4 goal. Proprietary DCM support is not established.
- Prioritize verified file exchange and manual job tracking before machine communication. No unsupported control protocols or clinical/material compatibility claims.

## Acceptance
Configurable preference survives restart, can be changed/cleared, applies only to appropriate new prescriptions, never rewrites existing orders or invents stock. Verify catalogue identity and migration/regression behavior. Documentation only at this checkpoint; implementation and testing pending.
