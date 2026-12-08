# Novalab v0.10.0 — Refactoring and UX
Baseline: Windows build 93, SQLite schema 22, native Rust/Iced/wgpu. Existing functionality and user data must be preserved. No production certification implied.

## Ordered work
1. Establish reusable design tokens and components (spacing, typography, compact buttons, fields, surfaces, status indicators; light/dark and accent).
2. Refactor app shell: stable collapsible navigation, consistent page header, contextual actions, status feedback.
3. Rebuild reception workspace: searchable compact order table, selection/detail panel, dedicated new-order view, shared administrative fields, technical prescription queue, visible total and documents. Preserve notes, calendars, FDI selection, all prices and permissions.
4. Production workspace: compact selection, coherent stage timeline, contextual trace/quality controls and case files; no new Kanban feature until after refactor.
5. Apply components across dentists, catalogue, stock, personnel, finance, agenda and settings. Hide legacy import from active workflow without removing stored data or compatibility.
6. Split oversized update handlers and state into domain modules; maintain authorization and session checks. Avoid database work for pure UI changes. Reduce unnecessary rendering and queries.
7. Test existing workflows, schema migration, cancellation guards, price snapshots, updater, backup and installer. Manual Windows testing of keyboard, mouse, DPI, narrow/wide windows, dark/light and real workflow before release.

## Constraints
No new dependencies unless explicitly justified, no webview, no database rewrite, no automatic record deletion, no real patient data, no stable release until validated. Persistent drafts, direct label printing, complete case backups, Kanban and CAD remain future feature work. Keep main as development baseline; do not merge automatically.

## Batch 1 — shared visual foundation
Neutral light/dark palette, shared spacing and typography tokens, compact sidebar and table actions, semantic order statuses, fixed page header and independent status footer. Existing messages and database schema unchanged. This is the first slice of the design system, not a complete restyling of every form. Validate CI and physical Windows layout before continuing.

## Batch 2 — reception workspaces
Separate registry, order inspection and new-order/edit views. Inspection caches prescriptions and groups administrative data, financial total, technical information and document/lifecycle actions. Secretary access stays in reception; production is admin-only from this view. The approved read-only graphical preview will enhance inspection: FDI chart with unit roles, shade indicators, schematic bridge connections only for explicitly prescribed units; no inferred anatomy or diagnostic use. Actual STL remains future CAD work.

## Batch 3 — saved prescription visualization
Read-only FDI overview and schematic bridge segments on existing order inspection only. Connections shown for adjacent explicitly assigned bridge units in the same prescription, never across missing units or arches. Individual role, shade and notes displayed from saved records. Unknown anatomy remains unknown; shade swatches are illustrative, not calibrated. No CAD or schema changes.

## Batch 4 — production workspace
Separate production registry and selected order view; per-prosthesis panels with workflow stages (past positions, current, upcoming), shared read-only schematic, contextual trace, quality, rework and history panels. File actions and deadline editing remain available. No change to stage transitions, authorization, schema or dependencies. Stage positions are not proof that all prior quality checks passed; histories remain authoritative.

## Batch 4a — preview usability correction
After Windows feedback: compact intrinsic-width preview, aligned native tooth/FDI cells, separate localization and cropped restoration levels; only nonredundant individual details are shown. Existing role data remains authoritative. No invented implant sites or bridge connectors. Validate at narrow and wide Windows DPI settings.

## Batch 4b — persistent update channel
Native toggle for development updates; local preference outside SQLite and installation directory. Development binaries default to development if no explicit preference exists. Switching channel invalidates previous update candidates; disabled while checking/downloading. Explicit stable preference survives restart, logout and normal reinstall. No downgrade or automatic installation added.

## Financial redesign — batch 1 (uncompiled)
Standard tariffs editable in Tarifs clients, explicit per-restoration or per-FDI-element unit, material/labour per chosen unit plus fixed cost, checked centime estimates and new-prescription snapshots. Existing catalogue prices retain per-restoration semantics. Existing agreed prices are untouched. No real rates seeded. Schema 23 additive migration; backup restore currently requires matching schema. Manual compilation only. Invoice eligibility, legacy missing prices, negotiated tariff changes and finance UI still need follow-up.

## Financial redesign — batch 2 (uncompiled)
Invoice candidates use the same pricing engine as registration. Delivered orders are separated into ready and blocked, with line-level preview and current-rate warnings for unsnapshotted legacy prices. Issuance revalidates the preview under an immediate transaction, rejects duplicate numbers and changed totals, and records the confirmed price. One invoice per order retained. No fiscal validation or compilation yet.

## Financial redesign — batch 3 (uncompiled)
Automatic annual FAC-YYYY-NNNNNN numbers allocated at issuance inside the existing immediate transaction; manual unique numbers retained. Invoice opens after creation. Finance dashboard separates invoice-period cash metrics, current billing queue and matched estimated margin with coverage. No schema change. Consolidated invoices deferred: current invoices.order_id is unique and many order lifecycle/import/authorization checks assume one invoice per order; a junction-table migration and cross-module review are necessary before implementation. Number format is a prototype, not fiscal certification. Added numbering tests, not run.

## Consolidated billing — database foundation (uncompiled)
Schema 24 adds invoice_orders membership, backfills existing invoice anchors and automatically registers future invoice anchors (including imports). Existing invoice and payment IDs remain unchanged. Transactional group issuance validates same dentist, unique orders, delivery, price preview, numbering and membership. Lifecycle and tariff guards use membership. UI selection remains single-order until next batch. Restore requires schema 24; legacy backup migration remains deferred.

## Consolidated billing — selection interface (uncompiled)
Group eligible delivered orders by dentist ID, select one or several orders (maximum 100), select all eligible orders for a dentist, inspect blocked orders, review line-by-line totals, and issue through the transactional group backend. Clear unavailable selections and keep existing invoice export/payment workflow. No automatic monthly issuance or fiscal certification. Added input validation tests, not run.

## Production costing — recorded costs (uncompiled)
Schema 25 stores prospective lot purchase cost snapshots per linked stock consumption, explicit labour minutes/hourly rate and other cost entries, audit-backed voiding, administrator review after delivery, and separately matched verified cost margins. Missing historical material valuation remains unknown and blocks complete-cost review. No automatic payroll integration, retroactive valuation, time clock or invented rates. Cost review invalidates on new consumption or cost changes. Backup restore currently requires matching schema 25. Arithmetic tests added, not run.

## Production profitability — matched analysis (uncompiled)
Invoice-period native prosthesis lines show recorded partial costs separately from verified costs, historical estimates, signed variance and verified margins. Grouped by dentist and order with matched-cohort coverage and checked integer arithmetic. Aggregates each stock and manual cost source separately to avoid join duplication; no new dependencies or schema changes. Historical invoice details without a prosthesis link remain excluded. No automatic payroll, net profit or invented cost assumptions. Added cohort arithmetic tests, not run; Windows layout and SQL integration still require validation.

## Management UI — shared registry foundation (uncompiled)
Reusable management panels, result headings, semantic status labels, compact rows and multi-field local search. Applied to dentists, agenda, personnel and stock, preserving existing messages, admin controls, stock costing, calendar and record confirmation workflows. Search resets through existing navigation; selected stock item stays visible. Catalogue, tariffs and expenses follow in the next slice. No schema or dependency changes. Search tests added, not run; Windows layout pending.

## Management UI — tariffs, catalogue and expenses (uncompiled)
Shared panels and compact searchable registries now cover standard and negotiated tariffs, reference values, production circuits and expenses. Standard tariffs expose all three cost inputs and missing-cost status without changing calculation rules. Expense totals follow the visible search results and use checked arithmetic. Existing workflow ordering guards, reference archival, historical snapshots and negotiated tariff actions remain unchanged. No schema or dependency changes. Compilation and layout validation pending.

## Build infrastructure — self-hosted Windows (unvalidated)
Manual workflow uses self-hosted Windows X64 labels for build and publication; no push or PR trigger. Requires Rust stable/MSVC toolchain, PowerShell 7, GitHub CLI and Inno Setup 6 accessible to the runner account. No automatic system package installation and no installer execution/uninstall on the persistent runner. Installer preservation smoke test must be run separately in a disposable Windows environment. Runner registration/status cannot be verified through the available GitHub connector, and first dispatch must be initiated by the user. Restrict runner access to trusted private repositories and branches.

## Fluent control foundation (uncompiled)
Central neutral Windows-inspired surfaces, 4px control corners and common primary/secondary/quiet button styles. Shared icon-plus-label action helper uses original vector symbols through existing raster cache (no new dependency); applied to 50 common action call sites across existing pages and case/prescription controls. Daily backup becomes a switch. Existing messages and permissions retained. Official Fluent icon assets, full dropdown/radio styling, icon-only tooltips and remaining contextual controls are follow-up work. Manual self-hosted Windows compilation only; no main changes.

## Fluent forms (uncompiled)
Shared field and ComboBox styling applied to 89 text inputs and 13 dropdowns, with consistent padding and theme-aware borders. Settings role, currency, appearance and accent choices use real radio widgets instead of simulated button selections. Existing backup and update switches share dimensions. Existing input and selection messages unchanged. No new dependencies or database migrations. Local compilation pending.

## Fluent compact actions (uncompiled)
Shared 32px icon-only control with tooltip and disabled appearance, applied to non-destructive navigation, refresh, edit, inspection, file and workflow reorder actions. Invoice membership uses actual checkbox controls; payment method uses radio widgets. Destructive and final confirmation actions retain visible labels. No changes to database, dependencies or authorization. Contextual overflow menus and keyboard accessibility verification remain pending. Self-hosted manual compilation only.

## Fluent navigation and confirmations (uncompiled)
Shared NavigationView-inspired row with narrow accent selection indicator, neutral selection background, icons and collapsed-navigation tooltips; applied to main navigation, footer and settings. Shared record-action confirmation screen with explicit destructive styling and bounded width, preserving original guard messages. Reception PDF commands grouped in an action dropdown; digital case folder and duplication use labelled icons. This dropdown is an Iced pick list with no retained selection, not a native WinUI menu flyout. Remaining contextual menus, official icons and Windows accessibility/layout validation pending. No new dependencies or schema changes.

## Fluent consistency pass (uncompiled)
Use installed Segoe UI as the application default font and a 14px default text size; retain Iced fallback fonts. Refine compact navigation spacing, registry row actions, headings and counts, login action, calendar controls, stock movement actions and tariff-unit radio controls. Archive/cancelled list visibility uses switches with unchanged toggle messages. No data, permissions, dependencies or build workflow changes. This is a source consistency pass, not pixel or accessibility certification; official icon assets and further contextual menus remain open. Compile on the user's Windows runner before expanding the redesign.

## Production workflow UX — first slice (uncompiled)
Continuous horizontally scrollable stepper follows the saved circuit, with completed/current/upcoming markers. A single compact FDI position chart replaces the duplicate production preview; detailed restoration remains in reception inspection. Visible responsible-technician selector uses existing audited assignment and active personnel IDs. Delivery deadline and contextual next action moved into the prosthesis card. Traceability, quality and rework labels clarified; existing backend transitions and authorization unchanged. Creation-time structured assignment, mandatory assignment gate, persisted type-specific quality checklist and fully independent rework editor remain separate backend work. No schema or dependency changes. Local build pending.

## Production ownership — creation-time assignment (uncompiled)
New prescription forms show a responsible-technician selector before technical fields. Reception loads personnel; active personnel IDs persist in queued prescriptions and in-memory drafts. Registration and standalone prescription creation link personnel and append assignment history inside the same SQLite transaction; inactive or missing IDs roll back creation. Existing prescription edits retain assigned staff and use production reassignment separately. Duplicated orders clear responsibility. No schema change; mandatory preparation gate and structured quality controls deferred. Manual Windows build pending.

## Preparation ownership gate (uncompiled)
Reception remains optional for assignment, but leaving reception requires a linked active personnel record. Enforced in the same immediate SQLite transaction as the stage transition, and reflected in the disabled next-stage action and explanatory text. Existing in-progress and delivered cases are not retroactively blocked. Workflow regression test covers missing assignment, inactive assignment and successful transition after reactivation; rejected transitions leave history unchanged. Manual local Windows build pending.

## Separate production operations (uncompiled)
Dedicated material traceability, finishing-stage quality approval, and retouch editors with mutually exclusive editor state, mandatory reason for quality/retouch, and explicit previous-stage dropdown. Existing SQLite transition/history rules retained. UI approval and rework messages restricted to matching editor mode and prosthesis. Quality criteria are guidance only; persisted type-specific checklist remains pending. No new dependencies or schema changes. Manual local Windows build pending.

## Configurable quality and retouch templates (uncompiled)
The existing dental_reference table now contains scoped quality/retouch categories. Idempotent seed marker in preferences preserves archived/edited templates; backup restoration initializes older schema-25 snapshots. Catalogue exposes the categories for CRUD/archive. Production displays applicable active templates by restoration family, explicit conform/not-applicable answers and bulk conform, optional notes (mandatory for N/A or empty checklist), and multi-select retouch reasons or custom text. Validation rereads applicable templates inside the transition transaction; labels, answers, notes and actor are snapshotted into existing stage_history.reason, not linked to editable templates. Existing history is unchanged. No schema or dependency changes. Local build pending.

## Production progressive disclosure (uncompiled)
Primary next-stage action remains visible near the timeline. Material traceability is direct in fabrication; retouch is direct in finishing. Other stage-appropriate actions, history, reception prescription editing/deletion and administrator-only costing are grouped in a single contextual dropdown. No duplicate technician name when a valid personnel selection is visible; legacy/inactive assignments remain explicitly shown. Existing permissions and confirmation safeguards retained. No schema or dependency changes. Local build pending.

## Silent installed-app update (uncompiled)
After hash verification and SQLite backup, the updater compares the running executable with the registered per-user Inno Setup installation path. A match enables /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOVALABUPDATE=1 with an installer log beside the downloaded file. Portable/unrecognized installations retain the normal wizard. Installer explicitly remembers previous task and directory choices, and launches Novalab only from the successful silent installer Run phase for the update flag. Existing draft/import guards remain. Older installers lacking the flag handler may install silently without reopening. No dependency or schema changes; local Windows installer/update test pending. Silent installer errors are logged, not reported in-app after exit.

## Integrated native PDF pane (uncompiled)
Reusable third-column preview for generated invoices, work orders, barcode labels and validated PDF case files. Existing exports remain saved; selecting a new PDF replaces the displayed document, and switching invoices while the pane is open generates the new invoice export. Iced pane-grid offers draggable divider and full-workspace expand/restore. Windows.Data.Pdf renders one page on a background worker; outdated results ignored, bounded input/raster size, zoom 25–300%, fit page/width and page navigation. Print dialog and GDI spooler print the original page layout rasterized up to 300 dpi; barcode filename defaults to 100% physical scale with paper-size checks, printer hardware margins still apply. Save copy via existing file dialog; share/export saves a copy and reveals it in Explorer (not Windows share sheet). ShellExecute opens the Windows default PDF application. Session/role checks and safe case path validation retained. Windows-only windows-rs binding dependency added; no bundled PDF engine, webview, schema changes or lockfile committed. Native API compilation, print scaling, narrow layout and Windows testing pending.

PDF API compatibility source review: removed unsupported Iced 0.13 pane-grid min_size method; toolbar rows scroll horizontally in narrow panes; pure zoom/resize avoids database queries. Native print dialog ownership uses the foreground Novalab window when available; action status appears inside expanded viewer. Invoice auto-preview reuses byte-identical exports, retaining split size and avoiding duplicate identical files. External Windows share remains an explicit export/reveal operation. This is a static API review, not a compiled or runtime-tested build.

### Commercial foundation — fresh-start laboratory
- ProLab import and reconciliation removed from Settings and application messages. Existing legacy storage remains readable; no production data is deleted. Case document imports remain.
- Standard prices and cost configuration now live in Catalogue; dentist-specific prices accessible from Dentistes. Schema 26 adds append-only tariff history, existing rates baselined without inventing prior dates. Price changes and client overrides/removals preserve confirmed snapshots and freeze resolvable legacy unpriced rows transactionally before changing rates.
- Immediate tariff changes with actor and optional reason; scheduled activation, richer catalogue layout, invoice workspace, payment allocations and final PDF still pending. Existing schema 25 backups accepted. Manual Windows build pending.

### Financial workspace — first pass
- Billing now separates delivered candidates, all invoices, unpaid and settled invoices, with search. Dentist accounts calculate billed and received amounts from invoices and payments, without counting historical debt as revenue. Customer receipts distribute oldest-first across unpaid invoices in one immediate transaction, with overpayment rejection and an audit entry; legacy imported invoices remain excluded from automatic allocation. Individual invoice payments retained. No schema change. Discounts, explicit allocation preview/receipt grouping, and final invoice document still pending.

### Financial integrity — discounts and receipts
- Schema 27: immutable-at-issuance discount amount, net line revenue allocated proportionally in integer centimes (cumulative rounding), gross agreed prosthesis price remains unchanged. Invoice totals and profitability use net revenue. Customer receipt preview must match transactional allocation before posting; split payments share one receipt ID and audit entry. Existing 25/26 backups accepted. PDF presentation of gross lines and discount still pending; current invoice details are net. No build triggered.

### Native invoice document — schema 28
- New navy/teal A4 PDF, issuer and customer identity snapshots, gross line amount, net subtotal/discount/payments and historical opening balance, repeated headers and pagination. Identity configured in Settings; missing legal identity marks document provisional. Old invoices without snapshots retain unknown fields; never reconstruct historical prices from live catalogue. Unit quantity/rate remains blank until reliable reception-time unit snapshots are implemented. Current invoice payments are live on export, previous account balance is fixed at issue. Exact prior sample unavailable; fiscal validation, logo and visual Windows testing pending. No new dependencies or build triggered.

### Documents and profitability — historical billing units
- Schema 29 snapshots actual quantity and unit rate when a prosthesis is priced, with manual lump sums recorded as quantity one. Invoice issuance copies the snapshot and validates multiplication against gross amount; old unknown quantities are not inferred. Legacy unpriced rows capture the rule when frozen. Added end-to-end commercial regression test for tariff changes, discount, opening balance, stale receipt preview, overpayment, net revenue and immutable history. Existing schema 25–28 backups accepted. Compilation and visual validation pending.

### Documents and profitability — presentation pass
- Statistics divided into overview, matched-cost profitability and expandable dentist/order/prosthesis detail, preserving existing financial definitions. PDF uses adaptive table height, distinct quantity and unit-price columns, alternating rows and highlighted net total; validates gross/net sums before rendering. Historic prior balance explicitly not added to invoice total. Existing Latin/WinAnsi font limitation remains. Windows compilation, visual and fiscal verification pending. No schema or dependency changes.

### Batch 4 — laboratory organization
- Fresh-start home checklist links to identity, first technician, dentist and catalogue. Manual team assignment remains default; administrator may opt into an active default technician in Settings. Explicit assignment overrides default, inactive defaults fall back to unassigned, existing dossiers never reassigned. Applied transactionally in register_order and add_assigned_prescription; other legacy entry points remain manual. Regression coverage added. Preferences reuse existing schema 29. No build triggered.

### Consolidation — catalogue and workload
- Catalogue opens directly on billable services with a contextual new/edit form, separate technical circuit and reference tabs. Negotiated price selection preloads existing rates. Personnel shows open workload and reception counts; inactive assignments count as requiring allocation. Home onboarding stays visible until catalogue is configured. No schema change. Legacy import UI is removed; legacy tables retained because invoice reconciliation and historical safeguards still reference them. Manual Windows validation remains required.
