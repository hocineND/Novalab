# Novalab v0.11.0 — Stabilization

Baseline: main at 7c9a2a3b36043b8c09c9420176209cf98b29aca4. Windows workflow 48173389683 succeeded. This is a validated build baseline, not a production-ready release.

## Principles
Correctness → simplification → unification → optimization.
Workflow first. Automate predictable tasks; expose exceptional actions. Keep native Rust/Iced/SQLite and the existing feature set. No new features, dependencies or schema changes unless needed to correct defects. Prefer deleting duplication over adding abstractions.

## Sequence
- [x] Establish baseline, preserve history, create stabilization branch.
- [x] P1 implementation (tests pending): prescription changes versus agreed price snapshots; payment allocation; role checks; navigation and draft lifecycle; safe backup restoration.
- [x] P2 architecture (implementation complete, Windows validation pending): group state by domain, replace contradictory flags with typed states, separate update handlers by responsibility, consolidate redundant entry points. Preserve public behavior and test each coherent batch.
- [x] P3 UI (first implementation and static consistency pass complete, operator evaluation pending in P5): shared input/action/tab/list/detail/confirmation/notification components; consistent spacing, typography, icons, focus, empty/error states. Simplify daily navigation around reception, production, delivery, billing. Preserve access to management functions and roles.
- [ ] P4 reduction (in progress): retire unused ProLab import code after tracing references; keep native case file imports, historical Novalab upgrades and backup safety. Measure and reduce redundant database refreshes, startup and idle memory. Benchmark before renderer/dependency changes.
- [ ] P5 validation: end-to-end laboratory flow, financial regression tests, Windows light/dark and narrow window checks, native PDF rendering/printing, installer and updates, performance measurements.

## Development discipline
Work only on stabilization/v0.11.0; main remains the baseline until validation. Manual Windows builds, no automatic compilation on each commit. No stable release or real patient data until workflow, security, fiscal and backup validation. Keep changes reviewable and document outstanding limitations. Report measurements rather than inventing performance improvements.

## P1 — prescription financial consistency
- Reception edits that change restoration, material or selected FDI set require explicit administrator reconfirmation of the new total. Technical edits and reordered FDI tokens preserve original pricing. Database rejects unconfirmed commercial edits; updated total, billing snapshot (manual lump sum), cost estimate, audit and changed restoration workflow are transactional. Existing production/invoice restrictions remain. Added regression test. No build yet; payment, navigation, permissions and backup review still pending.

## P1 — payment consistency
- Single-invoice and customer-account payments share one allocation/validation/transaction path, receipt and audit model, and one form. Both require preview and reject stale balances. Changed amount/method/reference and navigation invalidate the preview. Legacy reconciliation guard shared by both instead of blanket rejection for reconciled legacy invoices. Regression assertions cover invalid method, stale single and grouped previews and receipt counts. Existing compatibility wrappers retained for tests. No migration or build.

## P1 — authorization context
- Added centralized workspace checks for persistent operations, selected prosthesis guards for production operations, selected case guards for document browsing/import/opening, and invoice export scope validation. Session role changes now invalidate existing state; technician prescription saves reject explicit prices. Role model unchanged. Added permission regression tests. This is application-level authorization, not protection against direct access to local SQLite/files by a Windows user. No database or dependency changes. Windows tests pending.

## P1 — navigation and draft lifecycle
- Shared workspace transition cleanup replaces duplicated navigation resets for direct navigation, barcode lookup, production selection and contextual financial links. Unsaved new-order drafts remain in session; production edits, metadata edits and ongoing case imports must finish or be explicitly cancelled before leaving. Logout blocked with unsaved prescription/metadata drafts. Clear stale selections, PDF, production editor, costing, invoice/payment and tariff state. New order cancellation clears administrative fields; resuming a parked draft is visible. Added state regression test. Session-only drafts, no disk persistence; Windows validation pending.

## P1 — backup and restore safety
- Schema compatibility derives from one current-version constant. Restore copies to staging, migrates there, checks required tables, columns and triggers against a fresh schema, and only then creates a safety backup and copies into the live database using SQLite's transactional backup API. No migration runs after replacing live contents. Copies have a bounded deadline. Restore refuses unfinished drafts or active imports/update/PDF I/O. Tests cover malformed schema, failed staged migration and successful recovery. Backup scope remains SQLite only; case files require separate backups. No new schema or dependencies. P1 implementation complete, regression and Windows testing pending.

## P2 — first extraction
- Extract existing PDF scheduling, case import, navigation cleanup, prescription draft/FDI logic and commercial helpers into five application modules. No behavior changes intended; existing tests move with their logic. Dispatch remains in update.rs. Next group related state and replace primitive flags with enums. No new dependencies or schema changes.

## P2 — grouped billing and document state
- Moved 19 billing fields and eight document/preview fields into `BillingState` and `DocumentState`. Updated application and UI references explicitly; no aliasing through Deref, duplicated state, or heap allocation. Default values unchanged. This is a structural refactor, not a measured runtime improvement. Remaining domains and typed editor states follow in subsequent batches. No build triggered.

## P2 — operational state grouping
- Grouped 84 existing fields into reception/prescription, production, catalogue and inventory state. Explicit field ownership; no duplicated state or new allocations. Existing defaults and workflows retained. Typed editor modes and handler extraction remain next. Windows compilation pending.

## P2 — typed production editor
- Replaced numeric editor mode and optional selected ID with one `ProductionEditor` enum (`Closed`, `Trace(id)`, `Quality(id)`, `Rework(id)`). Centralized form clearing when switching/closing editors; UI and save guards use typed variants. Added state regression test. No build triggered. Prescription editor flags remain for the next focused batch.

## P2 — typed prescription editor
- Replaced four independent lifecycle fields with `PrescriptionEditor` (`Closed`, `Editing(task)`, `Reviewing(task)`) and `PrescriptionTask` (new order, add prosthesis, edit existing ID). Review/back preserve the task, closing removes it. Existing draft parking/restoration policy retained; optional form visibility flags remain independent. Added lifecycle regression test. Windows compilation still pending.

## P2 — billing event dispatch extraction
- Moved 21 invoice, payment and financial navigation message variants into the existing commercial module. Central dispatch retains session, role, workspace and record authorization before delegation. Existing handlers and database transactions retained; module owns a cloned database path so it can refresh state without borrowing the path field. No new dependencies or schema changes. Build/tests pending.

## P2 — prescription event dispatch extraction
- Routed 36 prescription, draft, technical input and FDI event variants to the prescription module after existing centralized authorization. Existing save and pricing logic retained. Fixed module documentation placement in prescription.rs. Build/tests pending; no schema or dependency changes.

## P2 — production event dispatch extraction
- Routed 29 production, traceability, quality, assignment, deadline and recorded-cost event variants to a dedicated application module. Existing database operations, editor guards, audit and refresh behavior retained. Stock lot costing remains in inventory context. No new dependencies or schema changes; build/tests pending.

## P2 — catalogue and inventory event extraction
- Routed 33 catalogue/tariff/template/reference and 15 inventory/lot/movement event variants to dedicated modules. Existing validations, audit, refresh and authorization retained. No schema or dependency changes. Compilation pending.

## Deferred feature — revisit after refactoring and UI unification
- Remind the project owner to review scan-driven inventory before starting new features. Concept only, not approved for implementation: USB/Bluetooth 2D HID scanner, offline product barcode registry, GS1 GTIN/LOT/expiry parsing, internal package labels, scan-based stock reception and production consumption, batch-to-prosthesis reverse traceability, material-specific quantities and confirmed cost allocation. Verify actual supplier labels and workflows first. Do not implement during stabilization.

## P2 — shared mutation completion
- Consolidated four repeated save/audit/refresh completion blocks into one helper, keeping domain-specific cleanup and order folder creation. Both audit and refresh warnings are now preserved when both fail. Removed unreachable fallback cleanup for already-routed invoice and payment events. Fixed navigation module documentation placement. No schema or dependency changes; compilation pending. Further dead-code removal requires verified call-site review.

## P2 — obsolete payment and prescription entry points
- Removed unused `AddProsthesis` and `RecordPayment` application events; the active UI uses the validated SavePrescription and shared RecordCustomerPayment paths. Removed redundant database payment wrappers, updated existing tests to use the unified preview/checked transaction API. Kept historical database compatibility and legacy migration module for separate verified removal. No build triggered.

## P2 — remove retired ProLab importer
- Deleted the nine retired Rust migration source files (including importer-specific tests), removed module registration and the direct CSV dependency. No active call sites found in reviewed application/database/UI paths. Historical documentation retained and marked obsolete. Existing SQLite migrations, legacy table definitions, reconciliation guards and digital case file import remain unchanged. No schema change. Windows compilation and remaining regressions pending. Deferred barcode inventory proposal remains untouched.

## P2 — shared prescription validation
- UI and persistence handlers now share commercial-change, draft-started, validity, date and empty-order predicates. Empty-order save is disabled if technical-only input or personnel selection exists; avoids silent loss of partially entered prescription. Added regression test. Verified estimated cost field/column names and unified payment API during static review. Phase 2 implementation ready for UI unification; compilation and full regression review pending.

## Phase 3 — revised mandate
Evidence-based UI/UX redesign with delegated design decisions, not cosmetic unification alone. See [Phase 3 source audit and implementation plan](ui-ux-phase3.md). Analysis recorded before UI code changes; Phase 2 build validation pending.

## P4 — loading a laboratory order

Opening an order in Commandes or Production loads prescriptions, their saved workflows and per-tooth details. The previous loader issued one SELECT for the order’s prostheses and two more per prosthesis. The revised loader reads them in one statement, keeping prostheses with no tooth details and the standard workflow for older records without a snapshot. An invalid saved workflow still raises an error.

A SQLite statement trace using the schema 29 migrations and fictional orders with 0, 1, 3, 8 and 32 prostheses counted 1, 3, 7, 17 and 65 SELECTs respectively in the original loader queries and one in each revised query. The two query paths returned the same fields, saved workflows and ordered tooth details. A Rust regression test covers grouping, order isolation, missing and malformed workflows. Execution of the Rust tests and Windows latency measurements are pending.

Next, trace the full workspace refresh triggered by opening production history. Record Windows startup time and idle memory against the validated baseline before considering renderer changes.

## P4 — targeted production detail reads
The production history toggle no longer refreshes the entire workspace. Opening history invokes only load_history and load_assignments; closing history performs no database reads. Selection is checked against the loaded order, and both datasets must load successfully before changing the displayed record. Opening recorded costing invokes only recorded_cost after existing admin/selection checks. Read failures preserve the previous consistent selection. Writes, manual refresh and navigation still use the full refresh path. These are source-level call reductions, not measured SQL statement counts, latency or RAM savings. Rust compilation and Windows profiling remain pending. No new dependencies or schema changes.

## P4 — targeted mutation refresh (conservative first pass)
The shared mutation completion handler now reloads only the affected dataset after agenda additions, expenses, personnel changes, workflow template saves and dental reference changes in their own workspaces. Personnel and workload are read before replacing either dataset. All other actions default to full refresh, including stock, financial and production mutations. Existing authorization, audit and committed-save warning semantics remain unchanged. Added a dispatch regression test; not executed. No measured latency claims, new dependencies or schema changes.

## P4 — rendering allocations
Standard navigation glyphs now use a lazy cache keyed by static glyph path and five known UI colors, avoiding per-hit SVG formatting and general raster cache key allocation. Unknown colors retain the previous generic path. Cache cardinality is bounded by the fixed glyph/color combinations; actual memory tradeoff remains to be measured. Tooth handles were already cached; retained that implementation. Invoice rows borrow client names instead of cloning; prosthesis preview reuses its parsed FDI set across drawing spans. No UI changes intended, no dependencies or schema changes, no build triggered. Runtime rendering and memory validation pending.

## P4 — backup responsiveness
Manual verified backup and the post-login daily backup check/copy run on a dedicated worker using the existing oneshot/Task pattern. An exclusive progress view prevents concurrent application mutations, restore, logout or installer launch while the backup is active. Manual backup checks current administrator authorization and rejects overlapping PDF/import/update jobs. Completion is token- and session-checked. Existing SQLite copy/validation, timeout and restore safeguards remain unchanged. The UI event loop is not blocked by backup work, but normal workspace actions intentionally wait; daily backup check may briefly show the progress view even when no copy is due. Login hashing, startup migration and destructive restore remain synchronous pending measurements and further safety review. No build triggered; runtime verification pending.

## P4 — benchmark preparation
Added an opt-in Windows portable-executable comparison script and [benchmark protocol](windows-performance-benchmark.md). Measures approximate window readiness, pre-login idle working set/private bytes/CPU and executable size; authenticated workflow timings are separate. No workflow triggered. P4 implementation first pass complete, measurements remain pending. Proceed to P5 consolidated Windows build and regression validation before claiming performance improvement or releasing.

## P5 — first Windows compiler repair
Run 48327726367 failed before tests could execute: six unresolved controls/ActionKind references in payment_form, one ScanOrder path borrow conflict, and one order_status lifetime mismatch. Added the missing imports, took an owned database path before editor guard, and tied the widget lifetime to the order reference. Rebuild required; test success not yet established. No automatic workflow dispatch.

## P5 — first compiled regression run
Hosted run 48332453624 compiled the test binary and passed 43/44 tests. The failing empty-order test used ISO YYYY-MM-DD in the reception UI state, which expects DD/MM/YYYY (see order_tools::iso_date). Corrected fixture to match the actual editor initialization, including default shade system. Added checks for earlier due date, valid subsequent due date, and rejection of ISO UI input. Production validation unchanged; technical-only and personnel-only input rejection assertions retained. Release build and all-green test run still pending. No workflow triggered.

## P5 — first manual feedback
Reported crash on PDF print, download icon for opening a PDF, and blocked production advancement/technician assignment. Temporarily route print to external PDF viewer with explicit Ctrl+P/100% instructions; native printing remains disabled in the dispatch path until a crash trace and Windows reproduction are available. Change invoice PDF preview icon to eye. Provide explicit assignment button when exactly one active technician is available, actionable personnel setup for admin when none are available, and explain blocked stage advancement before the action. Preserve active-assignment database gate. Actual crash cause and user's exact assignment state remain unverified. Windows compile and manual retest required.

## P5 — identity and account linkage
Schema 30 adds nullable unique accounts.personnel_id FK. Existing records remain unlinked until explicitly associated; no inferred merges. Admin-only audited transactional link and create-personnel-from-account operations. Team registry and account list expose both directions; compact role-aware sidebar. Existing account creation and personnel activation remain independent; a unified single-step account creation form and production eligibility separate from active status are deferred. Compilation and migration tests pending.

## P5 — professional-function choices
Team creation uses active Référentiel entries under Fonction professionnelle plus an explicit Autre… custom field. Seven defaults are inserted once using a preference marker; existing personnel specialty strings are retained. Rename/archive affects future choices only. No schema change beyond existing v30; no dependency added. Build and runtime verification pending.

## P5 — date defaults
Fresh order reception/delivery dates and reference now initialized on opening a new editor, not on earlier navigation or previous save. Restored drafts and saved records retain their dates. Empty agenda date resolves to current local date at save; expense date clears after save. Explicit selected dates retained until save. Added date fallback test; Windows validation pending.

## P5 — dentist professional titles
Schema 31 adds a constrained separate title (Dr, Pr, or none). New UI forms default to Dr; editing loads the persisted title. Existing names remain untouched during migration, including any manually entered titles; no automatic case normalization or title inference. Live display name is composed at save, preserving existing consumers of dentists.name and historic invoice snapshots. Secretary access retained. Compilation and migration verification pending.

## P5 — French civilité / title
Schema 32 expands the single title field to Dr, Pr, M., Mme or none, preserving stored titles and names through migration. No stacked title selection. New forms still default to Dr. Build and migration tests pending.

## P5 — restoration illustration library
Original twelve approved SVG category pictograms plus neutral fallback. Shared theme-aware 192px cached raster rendering via existing infrastructure. Integrated into reception selection preview, prescription review and draft queue, order detail, production cards and standard tariff list. Labels retained; no patient anatomy inferred. Registry/stepper redesign and PDF/statistics integration remain pending; no invented type for multi-restoration orders. No new dependencies or schema changes. Compilation pending.

## P5 — restoration-first registry
Orders and deliveries share restoration cards from one bulk summary query, with true saved circuits and explicit per-stage inspection in Orders. One expanded order; existing administrative controls and production routing retained. Multiple prostheses show a grouped summary and separate circuits on expansion. Stage inspection is read-only and loads actual history, not inferred dates; no production transition permission changes. Delivery stepper read-only. Horizontal scrolling supports extended circuits. Build/runtime validation pending.

## P5 — shared production stepper
One native horizontal workflow component for Commandes, Production and Livraisons. Production registry uses the same restoration-first cards; production detail has clickable stage history and existing explicit transition actions. Full history and assignment history remain available separately. Completed delivery is marked complete. Read-only delivery circuit uses noninteractive tiles. No new dependencies, schema or permission expansion. Compilation and visual testing pending.

## P5 — approved shell and professional identity (first pass)
Native window title shortened, integrated workspace headings without chrome banner, contextual editor title, accent-aware navigation, retained native restoration/material dropdowns and two-column prescription. Dentist uses filtered native ID-based dropdown; reference demoted, selector checkmark rendered as SVG. Central profession pictograms linked by actual personnel function, generic unlinked profile; dentist icon in reception and directory. No inferred dental specialties or changes to permissions. Remaining: visual consistency review, orthodontist specialty model if required, additional customer/financial integrations, PDFs, Windows scaling and consolidated compile.

## P5 — customer and financial integration
Shared compact filtered selectors replace the old tariff lists and reception-specific dentist picker. Labels include cabinet, duplicate names are disambiguated by ID, and filtering preserves the current selection without choosing another record. Negotiated tariffs display the actual prestation pictogram, standard amount and billing unit; invalid/incomplete tariff saves are disabled with a visible reason. Dentist identities are consistent across invoice preparation/detail, customer payments and profitability groups, retaining saved invoice names. No new dependencies, database reads, schema or permission changes. Added selection regression case; execution and Windows visual/keyboard validation pending. No compilation or Actions dispatch. Remaining: PDF integration review and consolidated Windows validation.


## P5 — remembered workstation accounts
Opt-in identity-only preference in LOCALAPPDATA/Novalab/remembered-accounts.txt, most recent first, bounded to 16. Login uses current active records and existing professional SVGs; no passwords, password hashes, sessions, tokens or biometrics saved. First/manual login keeps username/password, one or more remembered identities offer password-only selection, other-account and forget actions. Existing Argon2id and retry delay retained; switching clears password and confirmation. Disabled/missing accounts pruned on startup/logout; forgotten identities do not affect database accounts. Tests added for bounded parsing, order, disabled accounts and forget behavior. No dependencies or schema changes. Windows compilation and visual/keyboard validation pending. Preference is per Windows user profile, not shared across Windows accounts.


## P5 — unified professional account creation
Administrators now create a new professional identity and login together, or explicitly select an existing active unlinked staff member. New identities require given name, surname and an active catalogue function or explicit custom function; the current personnel schema stores the combined name. Access role must be explicitly selected and is independent from profession. Password confirmation, existing Argon2id validation, current administrator check and one immediate transaction for staff/account/audit prevent orphan staff on failure. Existing accounts and standalone personnel remain unchanged; no automatic merges. Account form clears secrets on save/cancel/navigation. Professional SVG preview and shared form controls reused. No dependency or schema changes. Production eligibility remains the existing personnel policy; separate eligibility and mandatory first-login password change are deferred. Added regression coverage for linking, duplicate login rollback and administrator authorization. No build triggered.


## P5 — Mon compte: professional identity and contact details
Schema 33 adds two optional account contact columns, leaving existing accounts and personnel identity unchanged. Mon compte displays professional SVG, name, function, login and access role separately, editable email/phone, and the existing password change workflow. Contact reads/writes scoped to the current active account, role and session version; transactional audit stores only the action, not contact values. Empty values permitted; format validation is local, not verification of ownership. All roles may edit their own contacts only from Mon compte. Draft fields reset on navigation or cancel; refresh reloads saved contacts. Existing staged restore migrates older supported backups. Contacts are included in unencrypted SQLite backups; protect the files. Custom photos, name/profession requests, approvals and notification centre remain separate follow-up batches. No dependencies or build triggered. Regression tests added, not run.


## P5 — profile photo, identity requests and notification centre
Schema 34 adds bounded normalized 128x128 RGBA thumbnails, identity_requests and recipient-scoped notifications. JPEG/PNG decoding uses image 0.24.9 with restricted formats, file/dimension/allocation bounds and metadata-free normalized pixels; photos are optional, stored in SQLite and included in backup. Current profile, sidebar and remembered selector reuse a cached Iced handle and professional SVG fallback. Profile photo import uses a synchronous native dialog and bounded decode. Requests change only linked personnel name/function, use a pending uniqueness constraint and original identity snapshot; another active administrator is required, including for administrators themselves. Reject requires reason; approve/reject and notification/audit commit together. No role changes, historical snapshot rewrites or inferred staff merges. All roles see their own inbox, unread count and mark-read actions; admin-only pending review queue is independent of notification read state. Updates load on login/navigation/manual refresh, not background polling or external delivery. Request text permits custom functions; catalogue entries unchanged. New image dependency, no build dispatch. Regression test added but not executed. Validate migration, photo loading and Windows keyboard/visual behavior in consolidated build.


## P5 — operator feedback: inline production and dedicated dispatch
Production cards now expand in the existing list using the selected order, not a replacement page; collapse reloads the registry while retaining search. Single-restoration collapsed stepper opens the selected order and history inline. Prescription editors remain dedicated forms. Production defaults to active/empty orders; explicitly opened completed/ready orders remain inspectable. Livraisons has its own compact dispatch rows, defaults to ready items including partially ready orders, and offers history; click expands locally, never routes to Commandes or Production. Admin confirms one actual ready prosthesis in the expanded delivery order with atomic stage/audit transaction. Existing technician confirmation permission retained in Production; secretary remains read-only. No synthetic prescriptions or delivery dates. Linked profession and photo take precedence over a distinct role fallback (admin shield); existing unlinked admins no longer use generic person icon. No schema or dependency changes. Source-only correction, Windows manual validation pending.


## P5 — unified search and scanner interaction
One live search field with search glyph and separate barcode icon; scanner capture expands only on demand and receives keyboard focus. HID readers sending Enter perform exact reference lookup; no scanner hardware discovery implied. Scan preserves current Orders, Production or Deliveries workspace and expands selected record; Home routes by existing role policy. Cancelled or ineligible delivery records are rejected. Closing/navigation clears scan input. Delivery All includes partial dispatch history. No schema/dependency change; manual Windows validation pending.


## Inventory I1 — offline product barcode registry and receipt
Begin the approved inventory phase from the existing stock_items/lots/movements model. Schema 35 introduces exact product-code aliases, preserving leading zeros. Admin-only scan panel recognizes existing articles, or explicitly associates an unknown code with an existing/new article. One confirmed transaction registers code, creates/reuses lot, increments stock and records movement/audit; rejects stale mappings, incompatible expiry, expired lots, duplicate articles and overflow. Quantity is in the existing stock unit (thousandths); no assumed package conversion. Native HID scanner Enter or Identify; scanning alone never books stock. Manual reception remains available. GS1 structured parsing, supplier/package metadata, cost input, consumption scanning and reverse traceability are subsequent batches. No external lookup, dependencies or build dispatch. Regression test added, not run; supplier labels and physical reader behavior remain unverified.


## Inventory I2 — bounded GS1 element-string decoding
Uses GS1 AI reference https://ref.gs1.org/ai/ and GS1 2D retail guideline https://ref.gs1.org/guidelines/2d-in-retail/ . Supports AI 01 GTIN-14 (check digit), 10 batch, 17 expiry, 21 serial (display only). Human-readable parenthesized strings or scanner strings identified by ]d2, ]C1, ]Q3 or ASCII GS. Variable-length fields require GS separator when followed by another field. Reject unknown/repeated AIs and invalid dates, including day 00 (healthcare policy); dates interpreted in 2000–2099. GTIN-14 is the exact barcode alias, separate from opaque legacy codes; EAN/UPC equivalence not assumed. Scanner must preserve separators and identifying prefix for raw strings without separators; keyboard-wedge delivery of control characters requires physical testing. Decoded batch/date prefill and are locked; unencoded values remain editable. Quantity remains manual, no serial uniqueness tracking, Digital Link parsing or full GS1 conformance claim. No new dependency/schema or build. Parser and lookup regression tests added, not executed.


## Inventory I3 — suppliers, packaging and purchase costs
Schema 36 adds article manufacturer, optional per-barcode package quantity, supplier directory and purchase receipt snapshots linked to stock movements. Scan reception supports direct stock quantities or integer package count multiplied by a confirmed package size, reusable on subsequent scans. Optional supplier/manufacturer/total acquisition cost are captured atomically; supplier names are reused case-insensitively (SQLite NOCASE), conflicting manufacturer or package metadata is rejected. Purchase rate uses integer centimes per stock unit. Moving weighted average of remaining stock and new acquisition applies only when both costs are known; unknown input produces unknown future lot cost rather than silently assuming zero. Historical consumption snapshots remain unchanged. Admin-only purchasing UI and lot purchase history; existing manual inventory paths remain. No supplier contact editor, purchase orders, tax calculation, freight allocation or automatic expense booking. No dependency or build dispatch. Regression assertions added, not run; Windows validation pending.


## Operator feedback — responsive registry filters
Commandes and Livraisons now use a shared native full-width status dropdown instead of horizontally scrolling button strips. Cancelled orders are a dedicated choice, not a separate switch; selecting another status resets cancellation mode and stale detail context. Delivery labels remain specific to dispatch. Production workflow steppers remain unchanged. Notifications now use a named sidebar navigation entry with active state and unread count; compact mode remains icon-only. Build 117 was verified at 0a7e266, before notifications existed; build 118 targets 14075d6, not this correction. No database or dependency changes; Windows build/visual validation pending.


## Inventory I4 — inventory workspace and persistent alerts
Schema 37 adds stock targets to the existing notifications and recipient-specific alert episode state. Admin/technician stock alerts use available nonexpired stock <= threshold (zero = rupture) and positive-balance lots expiring in 30 days or already expired. Sync runs on normal authenticated refresh/login/navigation, not background polling; recurring conditions update the existing notice without resetting read state, recovery marks the previous notice read and removes its episode, later recurrence/escalation produces a new notice. Notification link validates recipient-visible record and role then opens the corresponding stock item/lot. Inventory retains search/filter/list during inline item expansion; native status dropdown, icon-only scanner/create controls, material-family SVGs cached by existing raster library, explicit collapse and lot expiry labels. Manual lot creation/movements and admin purchase history preserved. No new dependencies or build dispatch. Material-family illustration is heuristic, not product identification. Windows layout, alerts and migration remain unverified.


## Inventory I5 — consumption from production
Adds a contextual material consumption panel for active post-reception prostheses. Admin/technician can scan known product or structured GS1 code, or select an eligible physical lot manually. Positive nonexpired lots only, FEFO order, unique scanned lot may be preselected; no implicit allocation across lots. Barcode batch/expiry and exact current stage, order, active account/session, balance and quantity are revalidated in a single immediate transaction. Shared stock movement implementation records the actual negative quantity, prosthesis link, acquisition-cost snapshot, audit and invalidates cost review; no automatic stage advancement. Explicit confirmation closes the draft before refresh, and navigation requires closing it. Existing manual trace field preserved as a distinct legacy action. No schema/dependency change; source only, Windows validation pending. Also corrects I4 StockFilter visibility across modules. Historical material consumption shown within the panel; reverse traceability is I6.


## Inventory I6 — reverse traceability
Selected lot shows one row per prosthesis with actual linked negative movement totals, count, first/last consumption timestamps, order reference, cabinet, restoration type, FDI and current stage/cancellation state. Delivered/cancelled cases are retained. Unlinked stock exits explicitly excluded, not inferred from free-text batch labels. Administrators may open the corresponding order after revalidating the lot/prosthesis link; technicians retain read-only trace view. Uses existing indexed lot movements; schema unchanged. Added regression test for aggregation and cancelled history; not run. No automatic recall, external messaging or clinical conclusion. Windows validation pending.


## Workflow visual side step — compact list, expanded stage illustrations
Shared cached workflow glyph library covers all existing mandatory and optional configurable stage codes, plus separate quality/exception glyphs (no new state transitions). Collapsed single-restoration registry uses proportional clickable segments and a current-stage label, without fixed-width tiles or horizontal scrolling. Expanded Commandes/Production uses small uncircled SVGs in vertical full-width rows with explicit status text; selection continues opening existing history, never advances stage. Quality form and expanded deliveries reuse relevant glyphs. Existing multi-restoration collapsed summary preserved. No schema or dependency changes. Source and glyph coverage test added, not compiled; Windows narrow-window validation pending.


## Inventory I7 — evidence-based cost reference and missing-cost reconciliation
Existing agreed-price and estimated-cost snapshots, weighted acquisition cost, actual labour/overhead entries and reviewed invoice margins remain the single financial pipeline. Adds administrator-only historical cost reference at prescription and production: median of up to 30 most recent matching reviewed delivered cases (same exact kind/material and validated FDI element count; min 3; candidate pool latest 2000); range and sample count displayed, no automatic price or estimate overwrite. Excludes cancelled, unreviewed and unresolved material costs; selected production case excluded from its own comparison. Historical costs reflect recorded expenses, not today's replacement cost or net profit. Detailed consumption ledger shows immutable known amounts; an admin can explicitly document a previously unknown total with required evidence reference, active-session check, audit and review invalidation. Schema 38 records immutable resolutions and adds prosthesis movement index. Unpriced manual positive stock movements clear current unit cost instead of inheriting stale acquisition rate. Existing manual labour and allocated overhead entry retained; no automatic machine/time rates or margin-based price changes. Benchmark tests added; Windows build/migration validation not run.


## Consolidation 1.0.0
Source consolidation into main requested by repository owner. Cargo/installer version 1.0.0. Windows build, regression suite and upgrade validation remain pending; release workflow creates a draft only after tests and installer succeed. No professional, clinical or fiscal compliance claim.
