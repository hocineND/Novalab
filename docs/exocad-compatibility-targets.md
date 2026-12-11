# exocad compatibility and research matrix

Status: approved design targets, not certification. Target exact installed builds and OEM variants, not marketing version alone. Shared adapter engine, version-specific capabilities and fail-closed handling for unknown versions. 3.2 is the reported laboratory version; original/FR and exact build still unknown. 3.0 is a second target. No vendor files, confidential documents, screenshots, sample code or libraries are redistributed.

| Capability / work item | Galway 3.0 | Elefsina 3.2 original / FR | Novalab milestone |
|---|---|---|---|
| Detection and build/version identification | Target | Target; distinguish FR | 1.3.1 |
| Effective configuration and reversible override | Verify exact installed configuration | Verify exact installed configuration | 1.3.2 |
| Configured project and database path discovery | Target | Target | 1.3.2–3 |
| Customer/patient-reference/project import and material catalogue mapping | Target, read-only or supported export | Target, read-only or supported export | 1.3.3–4 |
| Originating database and project identity | Validate metadata and persistence | Validate metadata and persistence | 1.3.3–5 |
| External project action / supported launch | Target, test parameter handling | Target, test parameter handling | 1.3.5 |
| Project and construction metadata | Build-specific parser | Build-specific parser | 1.3.5 |
| Optional protocol launch | Not assumed | FR investigation only; not verified | 1.3.5 |
| Model Creator and scanner exchange | Licensed modules and documented outputs only | Same | 1.3.6 |
| Optional external scene viewer | Verify invocation | Verify invocation | 1.3–1.4 |
| Native STL/PLY/OBJ preview | Independent of CAD version | Independent of CAD version | 1.4 |
| Manufacturing queue, exoprint/exocam, material blanks | Investigate supported exchange | Investigate supported exchange | 1.6 |

## Research-derived engineering decisions
- Preserve manufacturer defaults; prefer supported configuration overrides. Resolve effective settings, preserve unrelated customization and verify list replacement/merge behavior. Backup, explicit approval, scoped UAC, rollback. Do not copy examples verbatim or change unrelated CAD algorithms, UI branding, licensing or production parameters.
- Locate actual case storage and database through supported configuration; do not hardcode a single CAD-Data directory or assume all backends are SQLite. Relative paths require a validated base; non-SQLite or network backends require explicit compatibility and authorization. No direct SQL writes.
- DentalDB external launch actions are an integration candidate. Validate argument quoting, project file delivery, paths with spaces/Unicode, session authentication and multiple installations. A protocol handler is an additional FR research candidate, not an accepted interface until official syntax and semantics are verified.
- Material and indication definitions should be imported as read-only catalogue mappings; retain source configuration identity and variant, not proprietary library payloads. Confirm exact material family, code and shade system separately from real stock item and lot. Preserve unknown codes.
- Distinguish prescription from design-stage and manufacturing metadata, including denture tooth, gingival and monoblock colour. Never infer shade from rendered RGB or STL. Confirm actual field names and fallback rules against authorized fixtures; no implicit colour inference without validated convention.
- Use database-origin identity plus project identity where available. Galway research indicates database-origin identification and project identifiers are available in some outputs; verify missing values, cloned databases, copied cases and differing installations. Preserve mapping and conflict review.
- Preserve CAD scenes, previews, open mesh outputs, textures, referenced files and coordinate transforms as distinct assets. Optional external viewer may reduce need to load proprietary scenes natively. Model Creator output classes include models, removable dies, waxups and gingiva components; do not assume a generic STL is a finished restoration. Printer presets and CAM material blanks remain manufacturing-domain data, not physical stock evidence.
- Galway release presentation describes automatic scan/prescription receipt and return workflow in an existing vendor connector. Adopt the general user-reviewed import/return pattern, not its proprietary API. Dentalshare, ChairsideCAD, exoplan, library manager and other modules remain research candidates only.
- Legacy Activity 880 and modern dental Scan must be detected and validated separately. Preserve calibration and driver files unchanged; no hardware control or undocumented scanner launch. Blender 3.5 target, no automatic script execution.

## Evidence and limits
Public references: https://wiki.exocad.com/wiki/index.php/DentalDB_Application ; https://wiki.exocad.com/wiki/index.php/Adjusting_DentalDB_database_path ; https://exocad.com/our-products/dentalcad-elefsina ; https://exocad.com/news-1/press-area-1/press-release/exocad-announces-new-feature-release-for-dentalcad-32-elefsina ; https://support.smartoptics.de/hc/en-us/articles/4404431073042-How-to-link-dental-Scan-with-exocad-DentalDB .
User-provided historical configuration guide (2015), Galway release presentation (December 2020) and Galway changelog (December 23, 2020) informed internal research. Historical/OEM evidence is not a guarantee of modern build support; obtain authorized specifications and fixtures before shipping. The user-supplied Elefsina FR changelog link could not be retrieved in full; protocol and exact FR metadata details remain unverified. Public announcement confirms the October 14, 2024 FR, not its detailed API.
Acceptance: test original Galway, original Elefsina and Elefsina FR separately when available, including OEM variants, scanner workflows, repeated exchanges, database migration, conflicting metadata, rollback, permissions and unsupported builds. Use fictional cases and sanitized configuration samples only. No claims of completed support until passed.

## Primary pilot update — 2026-12-11
User confirms exocad 3.3 as primary installed version. Exact build, schema, launch and exchange interfaces require verification. Retain Galway and Elefsina profiles. Ceramill Match 2 and Motion shortcuts establish CAM candidates, not verified interoperability.
