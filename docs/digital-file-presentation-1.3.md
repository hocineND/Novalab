# 1.3 — Context-aware digital file presentation

Approved 2026-12-10. Implementation scheduled in 1.3.5e/f, after technical prescription mapping and integration of the validated 1.2 baseline. Reuse the released digital inbox, import storage, permissions, theme and SVG illustration architecture. Do not introduce a competing file manager.

## Presentation model
- File format: compact extension label and dedicated theme-adaptive SVG fallback. Cover raw/unknown files, scanner-native candidates, STL/OBJ/PLY, project/construction XML, Blender, PDF, images, archives, manufacturing candidates and unknown/unsupported formats. Distinguish extension hints from signature/structure verification. Never imply support merely by displaying an icon.
- Semantic content: reuse existing prosthesis and material illustrations when supported by reviewed metadata or a confirmed local association. For example, show the existing Couronne glyph with Zircone and FDI 26 as adjacent text, plus STL format label. Use the existing material illustration when material is the primary object; do not generate a separate illustration for every restoration/material combination.
- Stage: distinguish raw scan, processed scan, CAD design, manufacturing input/output and final restoration only when evidence supports the classification. Generic mesh icon when stage is unknown. A scanner-native extension alone does not establish a clinical role.
- Explicit uncertainty: absent or conflicting metadata stays visible as unknown/review required. Extension/content mismatch is flagged. Never infer shade, exact material, patient or restoration from geometry, color or filename alone.
- Keep iconography coherent: existing theme color tokens, cached finite SVG variants where practical, original local assets, consistent sizes, accessible text labels, no dependence on color alone. No external SVG rendering from imported untrusted files.

## Quick inspection and routing
Use one shared recognition service for manual selection, drag-and-drop, existing inbox and external handoff. Inspect bounded metadata and signatures locally; no execution, network fetch, background crawler or silent association. Show filename, format, size, verification status, relevant project reference, tooth positions, technical fields, provenance and suggested destination as available and authorized. Use progressive disclosure with an on-demand preview panel; avoid repeated disk reads and eager decoding. PDF/image thumbnails only through verified safe bounded decoders; mesh structural facts only in 1.3. Full native 3D rendering remains 1.4. Archive listing only if bounded and safe, no automatic extraction. Raw unsupported formats retain original bytes and generic icon. Unknown metadata stays unknown. No patient metadata in logs or telemetry.

Suggest order documents, prescriptions, scan assets, CAD designs, manufacturing or unclassified inbox based on evidence and current context. Require explicit review and existing authorization before linking. Never route solely by a filename or automatically create a prescription, consume inventory or overwrite originals. Preserve imported original and provenance.

## Acceptance
Test extension/signature mismatches, unsupported raw formats, unknown metadata, mixed batches, malicious XML/archives, missing project references, wrong-patient conflict, dark/light/accent theme changes, narrow layouts, keyboard/touch, and bounded resource use. Review existing prosthesis/material art APIs before integration. Actual scanner and vendor metadata compatibility requires representative fictitious samples.

Status: approved design only; new icon assets, recognizers and preview UI not implemented by this documentation commit. No additional dependencies or builds.

## Approved clinical photography extension
The laboratory uses actual intraoral photographs taken with an iPhone. Treat these as first-class order/prosthesis assets with a dedicated clinical gallery, not generic attachments. Recognize JPEG, PNG and HEIC/HEIF candidates; see [clinical photography specification](clinical-photography.md). Add bounded orientation-aware thumbnails and metadata inspection in 1.3.5e, order association/gallery in 1.3.5f, comparative viewing in 1.4 and authenticated local iPhone photo upload in 1.6. Preserve originals; no automatic clinical shade or patient identification.
