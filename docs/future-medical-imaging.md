# Deferred: medical DICOM / CBCT inspection

## Reference: DCMfx
- Repository: https://github.com/dcmfx/dcmfx
- Documentation: https://dcmfx.github.io/libraries/overview
- Rust crates: dcmfx_core (metadata), dcmfx_p10 (streaming), dcmfx_pixel_data (frames/codecs), dcmfx_deidentify (confidentiality profiles), dcmfx_json (interchange).
- Potential later scope: read-only CBCT axial/coronal/sagittal inspection, anonymized exports, and separately validated alignment of CBCT volumes with surface models. Not a diagnostic workstation or automatic implant planning.
- License: AGPL-3.0; assess compatibility and distribution obligations before incorporating any code. The optional pixel path brings extra codecs and native build requirements; assess size and performance.
- Medical DICOM is not 3Shape HPS XML DCM. Keep its file association separate and require content identification. Do not treat DICOM as a mesh or infer registration.
- Decision: deferred until core NovaViewer acceptance and explicit product approval. No dependency added, no code imported, no work scheduled.
