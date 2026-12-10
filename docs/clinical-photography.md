# Clinical photography — approved workflow extension

Approved 2026-12-10. Laboratory workflow reported by the project owner: the dental technician uses photographs of actual patients' mouths taken on an iPhone. Treat clinical photos as first-class assets of the corresponding order, with optional prosthesis association. Reuse digital storage, identity, authorization, auditing and backup; no parallel photo database or mandatory cloud service.

## 1.3.5e — recognition and preview
- Recognize JPEG/PNG and HEIC/HEIF extension/signature candidates; distinguish container brand evidence from decodability, image count and clinical meaning. Investigate existing Windows imaging capabilities and available codecs before selecting a decoder. Prefer on-demand native decoding where supported; no mandatory heavyweight dependency, remote conversion or automatic codec installation.
- Bound source bytes, pixel dimensions, decoded allocation, item count and worker concurrency. Handle malformed files, unsupported variants, multi-image containers and orientation/mirroring. Use EXIF orientation and applicable container transforms without double rotation. Preserve original bytes and resolution, retain provenance and hashes. Produce small derived thumbnails, not replacements.
- Reuse the theme-aware image glyph when thumbnail is unavailable, loading or denied. Authorized local thumbnails only; cache bounded, isolated from other cases, cleared on logout and invalidated on revision changes. Never send image contents or metadata to telemetry, external AI or online services. Do not expose GPS, device identifiers or other irrelevant EXIF by default; derived exports omit unnecessary metadata, with explicit original-export review.
- Preserve color profile where supported; disclose uncertain display conversion. Never infer shade, exact material, patient identity or clinical diagnosis from a photograph.

## 1.3.5f — clinical gallery and association
- Dedicated Photographies cliniques section inside order details; thumbnails, on-demand full-resolution view with zoom and orientation correction, filename/date where useful, optional manually assigned view: frontale, latérale droite/gauche, occlusale maxillaire/mandibulaire, référence de teinte, autre/non classée.
- Import via existing manual selection and drag/drop; reuse contextual suggestion and explicit order/prosthesis confirmation. Optional notes and stage (before, trial, final) only when confirmed. No face recognition, filename-only linkage or inferred clinical view.
- Preserve role/session access controls, local audit, complete backup/restore and original asset integrity. Unauthorized users cannot access derived thumbnails or previews. Keep clinical photos out of public release fixtures, logs and support bundles.

## 1.4 — comparative viewing
Side-by-side photo and 3D model inspection, independent zoom, optional manual visual comparison; no claim of automatic registration or calibrated shade matching. No full 3D engine in 1.3.

## 1.6 — secure local iPhone capture/upload
Authenticated, authorized order-scoped browser upload from iPhone camera or photo library, explicit case confirmation, restricted local transport with encryption and verified pairing/session controls, bounded uploads, interruption recovery and duplicate review. Reuse the same inbox/storage pipeline; no public upload endpoint, camera access without consent, cloud dependency, or automatic association across patients. Validate actual Safari behavior and original/converted file handling; browser capture may not preserve the original HEIC format.

## Acceptance
Use fictitious or non-patient image fixtures: rotated/mirrored JPEG, PNG, iPhone HEIC/HEIF variants, missing codec, large and malformed inputs, metadata privacy, thumbnail cache isolation, denied role/session, wrong order, backup/restore, color profile handling, and actual iPhone upload in 1.6. Document supported formats and fallback behavior only after tests. Respect applicable patient consent and data protection requirements in the laboratory's jurisdiction; no compliance certification claimed.

Status: approved planning scope; no decoder, gallery or network feature implemented in this documentation commit. No additional dependencies or compilation.
