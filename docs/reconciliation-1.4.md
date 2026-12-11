# 1.4 reconciliation record

## Branch ancestry and source audit (11 December 2026)

The remote heads at the start were `main` d1f8628, `feature/1.3` 8a6473b and `feature/1.4` 78cedae. Both feature heads shared the earlier 1.3 foundation but had diverged: 29 commits were unique to 1.3 and seven to 1.4. `release/1.1` was already deleted remotely; its historical commit f970e72 remains in Git history. `main` had nine unique workflow/version commits. The 1.3 history has been merged into the local 1.4-based `dev` line with both parents retained; the current main workflow changes were already propagated into both feature heads. Branch deletion is deliberately deferred until archival tags and a validated release exist.

| Area | Finding | Reconciliation / remaining gate |
| --- | --- | --- |
| Product catalogue | 1.3 had 243 suggestions and provenance metadata; 1.4 had 14 entries. | Restored the sourced list, manufacturer/line/series lookup and guided stock search. Seed entries remain marked for label/IFU review. No invented stock or availability. |
| Prescription | Schema 58 and product line, series, structure, custom choice UI, DentalDB prefill were unique to 1.3. | Restored migrations, model, persistence, load, documents and application messages. Product identity choices appear during technical entry. Windows migration and UI acceptance remain pending. |
| Order composition | 1.3 restricted new orders to one prosthesis, conflicting with current multi-prosthesis requirement. | Reopened distinct prosthesis records within an order, retaining individual stage/history IDs and the invoice/delivery guards. Existing historical orders are not rewritten. |
| Digital files | 1.3 unified direct imports, legacy-copy migration, classification and retry safety; 1.4 introduced on-demand mesh preview. | Kept both: a single order dossier shows registered files and older folders, with verified copy into registry. Source files remain untouched. Folder import and drag/drop require interactive acceptance. |
| Native viewer | 1.4 parses bounded STL/PLY/OBJ off the UI thread, then renders an on-demand image. | Preserved parsers and made the order action explicit, with rotation, zoom and reset. This is a fixed-size CPU wireframe preview, not the planned shader widget. Pan, standard views, fullscreen, mesh groups and validated comparison remain open. |
| Integrations | 1.3 import policy was absent from 1.4; acceptance tests were moved to `tests/`. | Restored import policy and its module wiring; retained the 1.4 test module placement. Blender handoff is contextual in the order dossier. Direct exocad transfer remains unverified; technical JSON is explicitly a Novalab reference. |
| Costing | Local recipes, stock mappings, production estimates and price recommendations exist, with incomplete inputs explicitly unknown. | Preserved the editors and added reception context. Actual consumption remains separately confirmed. Do not equate catalogue/CAD identity with physical stock. |
| Accounts, permissions, backup | Both branches share local accounts, role checks and backup modules. | No schema reset. Tests and interactive Windows acceptance still required for regression claims. |
| Updates and release | Run 161 built the installer, then release creation received HTTP 403. Retrying publication tried an artifact suffixed `.2` though the build uploaded `.1`. | The new workflow carries the actual artifact name from the build job to publication. It limits releases to `dev` and `main`, uses Cargo major/minor, and checks branch before Windows compilation. Repository token/release permissions still need a successful publication run. |

## Workflow acceptance checklist

For every feature, verify UI entry → message → permission check → business logic → SQLite or external action → feedback, then repeat against a migrated database and a fictitious order. Source inspection confirms the indicated paths exist; it does not certify installed-vendor behavior. The following remain laboratory acceptance gates: Windows window-size review, actual scanner/label printing, exocad DentalDB and DentalCAD builds, Blender installation and return files, backup restore, updater download/verification/install, touch scrolling and role-based use. No vendor database writes are enabled.

## Release and branch gate

Keep `feature/1.3` and `feature/1.4` until each head is protected by a remote archival tag and the `dev` merge has passed consolidated Windows checks. Keep historical Releases. `main` remains stable. Only after these gates, retire obsolete branches; never force-push `main` over development work.
