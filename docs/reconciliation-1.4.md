# 1.4 reconciliation record

> Historical reconciliation record, not an active roadmap. Branch retirement decisions, current source status and work instructions are governed by [ROADMAP.md](../ROADMAP.md), [ARCHITECTURE.md](../ARCHITECTURE.md) and [PROGRESS.md](../PROGRESS.md). The table below describes the earlier reconciliation, not current UI or release acceptance. Later development introduced shared native viewer controls, conditional À classer and hybrid navigation; the shared case consolidation is still pending. The new-order UI registers one restoration at a time; historical grouped orders and the existing database API remain supported.

## Branch ancestry and source audit (11 December 2026)

The remote heads at the start were `main` d1f8628, `feature/1.3` 8a6473b and `feature/1.4` 78cedae. Both feature heads shared the earlier 1.3 foundation but had diverged: 29 commits were unique to 1.3 and seven to 1.4. `release/1.1` was already deleted remotely; its historical commit f970e72 remains in Git history. `main` had nine unique workflow/version commits. The published `dev` merge dc5707f retains all three branch heads as ancestors; fd75ae8 fixes responsive layout handling. Branch deletion is deliberately deferred until remote archival tags and interactive acceptance exist.

| Area | Finding | Reconciliation / remaining gate |
| --- | --- | --- |
| Product catalogue | 1.3 had 243 suggestions and provenance metadata; 1.4 had 14 entries. | Restored the sourced list, manufacturer/line/series lookup and guided stock search. Seed entries remain marked for label/IFU review. No invented stock or availability. |
| Prescription | Schema 58 and product line, series, structure, custom choice UI, DentalDB prefill were unique to 1.3. | Restored migrations, model, persistence, load, documents and application messages. Product identity choices appear during technical entry. Windows migration and UI acceptance remain pending. |
| Order composition | 1.3 restricted new orders to one prosthesis, conflicting with current multi-prosthesis requirement. | Reopened distinct prosthesis records within an order, retaining individual stage/history IDs and the invoice/delivery guards. Existing historical orders are not rewritten. |
| Digital files | 1.3 unified direct imports, legacy-copy migration, classification and retry safety; 1.4 introduced on-demand mesh preview. | Kept both: a single order dossier shows registered files and older folders, with verified copy into registry. Source files remain untouched. Folder import and drag/drop require interactive acceptance. |
| Native viewer | 1.4 parses bounded STL/PLY/OBJ off the UI thread, then renders an on-demand image. | Preserved parsers and made the order action explicit, with shared rotation, pan, zoom, fit and file-axis views. This is a fixed-size CPU wireframe preview, not the planned shader widget. Fullscreen, mesh groups and validated comparison remain open. |
| Integrations | 1.3 import policy was absent from 1.4; acceptance tests were moved to `tests/`. | Restored import policy and its module wiring; retained the 1.4 test module placement. Blender handoff is contextual in the order dossier. Direct exocad transfer remains unverified; technical JSON is explicitly a Novalab reference. |
| Costing | Local recipes, stock mappings, production estimates and price recommendations exist, with incomplete inputs explicitly unknown. | Preserved the editors and added reception context. Actual consumption remains separately confirmed. Do not equate catalogue/CAD identity with physical stock. |
| Accounts, permissions, backup | Both branches share local accounts, role checks and backup modules. | No schema reset. Tests and interactive Windows acceptance still required for regression claims. |
| Updates and release | Run 161 built the installer, then release creation received HTTP 403. Retrying publication tried an artifact suffixed `.2` though the build uploaded `.1`. | The new workflow carries the actual artifact name from the build job to publication. It limits releases to `dev` and `main`, uses Cargo major/minor, and checks branch before Windows compilation. Run 164 successfully published the 1.4.164 development installer and SHA-256 manifest. Updater installation still needs testing on Windows. |

## Workflow acceptance checklist

For every feature, verify UI entry → message → permission check → business logic → SQLite or external action → feedback, then repeat against a migrated database and a fictitious order. Source inspection confirms the indicated paths exist; it does not certify installed-vendor behavior. The following remain laboratory acceptance gates: Windows window-size review, actual scanner/label printing, exocad DentalDB and DentalCAD builds, Blender installation and return files, backup restore, updater download/verification/install, touch scrolling and role-based use. No vendor database writes are enabled.

## Release and branch gate

Run 163 passed Windows `cargo check --all-targets` and automated tests on fd75ae8. Run 164 passed tests, release compilation, Inno Setup packaging, checksum verification and GitHub publication. The development prerelease is `dev-build-164` with `Novalab-Setup-1.4.164-x64.exe` and `SHA256SUMS.txt`. This confirms build and publication, not real laboratory operation or vendor interoperability.

The subsequent viewer-control change on `dev` is source code only until a later consolidated Windows validation and release. Build 164 does not contain its pan or file-axis controls.

The original archival/branch-retirement instructions are superseded. Current policy is dev only for development and main for validated stable code. No branch creation, deletion, merge, force-push or release without explicit approval. Historical releases and evidence remain preserved.
