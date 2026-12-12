> Synchronization follows AGENTS.md and Revision 5. This local cycle is already synchronized. Fetch only after user-confirmed submission or an explicit exceptional sync request. Commits are checkpoints and development continues across batches.

# NovaLab 1.4 — Bug Hunt

**Baseline:** Development build 1.4.187 · `d5480c0` · 12 December 2026  
**Validation:** 304 automated tests passed, 0 failed, 2 ignored. Manual Windows acceptance ongoing.  
**Purpose:** Permanent living acceptance log for real-use defects and usability improvements, alongside the active ROADMAP.md.

Preserve the working baseline, existing business logic, permissions and database integrity. Use fictitious test data. This public repository must not contain real patient information.

## Maintenance protocol

- Keep stable BH identifiers and all original observations and acceptance criteria. Never delete resolved entries.
- Strike through each issue title when its full source correction is established; explicitly label it **Source-fixed — validation pending**. Strike the corresponding issue title in the index too. Partial fixes or unverified reports do not establish full source completion.
- Record affected repository-relative source paths and functions, a concise explanation of the fix, and the fixing commit hash (or a link). Update the log with the source change; record its commit hash in the next documentation/checkpoint commit, since a commit cannot contain its own final hash. For older fixes, record the existing hash directly.
- Distinguish Open, Partial/reported, Source-fixed, Automated-test-validated and Manually accepted. Check acceptance criteria only when actually verified; record build number, commit and relevant test or manual evidence. Do not equate source completion with runtime acceptance.
- If a regression occurs, reopen the same issue, remove its strikethrough, and append dated regression evidence without erasing prior history.
- Keep this log concise and use it alongside ROADMAP.md and PROGRESS.md; it is not a separate feature roadmap. Fix related issues in coherent batches and continue developing rather than stopping to report each correction.

## Issue index

| ID | Area | Type | Priority | Status |
|---|---|---|---|---|
| BH-001 | Dossiers / À classer | Usability and scalability | High | Partial source implementation |
| BH-002 | Dossiers / À classer | Missing visible action | High | Source-fixed — validation pending |

## BH-001 — Replace the order association dropdown

**Observed in 1.4.187:** Selecting a destination for an unassociated file opens a long dropdown containing concatenated order references, dentist/patient information and prosthesis details. Orders with multiple prostheses produce repeated order references. There is already a search field, but the result presentation remains a dropdown; long entries are difficult to read or clipped.

**Problem:** The operator must visually scan dense, similar entries. This becomes increasingly impractical with hundreds or thousands of orders and prostheses. A large dropdown is not an appropriate destination browser.

### Requested interaction

- Replace the destination dropdown with a compact searchable selection dialog or panel. Reuse the same destination selector for inbox association and reviewed drag-and-drop imports where practical.
- Provide one universal search field rather than requiring users to choose a search category first. Accept multiple words or identifiers in any order; each term can match a different searchable field of the same candidate.
- Search authorized patient names and aliases, dentist/practice names, order references, restoration type, material and FDI tooth positions. Preserve dentist-scoped aliases and distinct patient identities. Never infer identity solely from matching names.
- Use case-insensitive, accent-insensitive matching, with appropriate normalization of identifiers and exact FDI token matching. Prefer exact reference and strong identity matches; use recency as a secondary ranking signal.
- Show a small set of recent eligible orders when the query is empty. Optional filters (e.g. dentist, restoration type, status, date) appear only when useful; do not make filters compulsory or create many permanent input fields.
- Present compact result rows with clear visual hierarchy: patient or authorized reference, dentist, order number, restoration/material, FDI positions and relevant status. Handle unknown patient names honestly. Group multiple prostheses under their order; expose whole-order versus specific-prosthesis destinations only where supported and meaningful.
- Provide a file preview or preview action where supported, explicit destination selection and confirmation, and a clear cancel action. No automatic association based on search ranking.
- Keep the result list independently scrollable only when needed. Support keyboard navigation and readable text at narrow window sizes. Avoid redundant headers, cards and permanent instructions.

**Partial source implementation.** `src/ui/view.rs` (`digital_target_selector`) now uses bounded scrolling result rows with an explicit selection. Commit `1c03b80` introduced the result panel. Current source adds `asset_target_page` and `search_score` in `src/database/digital_assets.rs`, explicit search submission and pagination in `src/app/update.rs`, and page controls in `digital_target_selector`. Results contain at most 20 destinations plus one lookahead. French accented Latin characters and decomposed accents are folded; digit-only FDI terms match whole tooth tokens in the dental field. Exact references rank first, exact identity fields next, then recent orders. Dentist-scoped aliases are searched only for authorized registry roles. `529852d` adds Unicode normalization, exact numeric token handling, order grouping and background submitted queries with stale-response tokens. Focused test source is in `destination_search_tests`. Current source adds Alt+Up/Down selection in `src/main.rs` and `src/app/update.rs` (`MoveDigitalTarget`), retaining explicit confirmation. Keyboard and representative dataset acceptance remain pending. The implementation uses bounded result pages, but SQL ranking still scans eligible records, so large-dataset scalability is not yet established. BH-001 remains partial.

### Performance and safety

Reuse existing query and association logic where possible. Use bounded, paginated database queries with suitable indexes or another measured search strategy. Do not load all orders/prostheses into a dropdown or rebuild a complete catalogue for every keystroke. Debounce asynchronous queries if needed and discard stale responses. Enforce role and order access both during search and at confirmation; never expose restricted patient or finance data. Keep exact destination IDs and existing immutable file/revision protections.

### Acceptance criteria

- [ ] One search accepts combinations such as `martin bridge`, `zircone 12`, or an exact order reference using synthetic fixtures.
- [ ] Reordered words, case and accents do not prevent appropriate matches; FDI 12 does not match 112 merely as a substring.
- [ ] A multi-prosthesis order is clearly distinguishable from its individual restorations; the selected association is unambiguous.
- [ ] The user can preview, search, select, cancel and confirm without losing the source file or previously saved work.
- [ ] Representative synthetic datasets of 1,000 and 10,000 prostheses remain usable; results are bounded and additional matches are reachable. Record observed performance rather than claiming an unmeasured threshold.
- [ ] Unauthorized/cancelled or otherwise ineligible destinations are handled according to existing rules. A stale selection cannot create a wrong association.
- [ ] Existing order-based and inbox import/retry behavior remains intact.

**Design direction (proposed):** Make the multi-term search pattern reusable in Dossiers, Commandes, Production, NovaStock and NovaDoro over time, with domain-specific fields and permissions. This ticket prioritizes the association selector; it does not authorize a global search rewrite.

## BH-002 — ~~Add a clear removal action to À classer~~

**Observed in 1.4.187:** No obvious delete/remove action is visible for an unassociated file in the reported inbox interface.

**Problem:** An accidental import or unwanted file cannot be easily removed through the visible workflow. The inbox should not become a permanent collection of unwanted imports.

### Requested interaction

- Provide an accessible trash icon/action on each eligible unassociated file, with tooltip/label `Supprimer de la boîte` or equivalent clear French wording.
- Support selection and bulk removal if multiple files are present, without cluttering the normal single-file workflow.
- Ask for confirmation showing the affected file name or count. Explain that this removes the file from the inbox, not the original external source. Be explicit whether the managed content is retained for recovery or physically removed under the established retention rules.
- Cancel leaves the file and selection unchanged. Show a concise success/error message and refresh the pending count and visible results after success.

### Data integrity and permissions

Inspect existing deletion, retention, recovery and audit capabilities before implementing. Reuse safe operations where available; do not assume that deleting a SQLite row is sufficient. Revalidate session, ownership, authorization and unassociated state at execution time. Prevent deletion of linked assets, shared content still referenced elsewhere, historical revisions or active import jobs. Preserve original external files and handle filesystem/database failures without orphaning or silently losing data. Use existing recovery/retention mechanisms if supported; do not introduce a permanent-delete policy that conflicts with them.

### Acceptance criteria

- [ ] Authorized operator can identify and remove an unwanted unassociated file after confirmation.
- [ ] Cancelling has no side effects; original external file remains byte-identical after removal.
- [ ] Linked, protected, unauthorized or concurrently associated files cannot be removed through this action.
- [ ] Removed files cannot be linked or reclassified through stale selections or pending actions.
- [ ] Pending count and file list update correctly, including removal of the last pending file.
- [ ] Bulk removal, if implemented, reports individual failures accurately and never removes unselected files.
- [ ] Relevant audit/recovery behavior and error handling are preserved.

### Implementation history

**Source-fixed — validation pending.** `781b7c0` introduced compact rows in `src/ui/view.rs` (`digital_inbox`). `636a78a` added the per-file removal action and confirmation in `digital_inbox`, `src/app/update.rs` (`RequestDigitalDiscard` / `ConfirmDigitalDiscard`), `src/database/digital_assets.rs` (`discard_inbox_asset`) and schema 65 in `src/database/connection.rs` (`initialize_connection`). The managed bytes remain available to backups, and the original external file is untouched. `e61cd0b` tightened stale-link and classification checks in `link_inbox_asset` and `classify_inbox_asset`. `8e692c6` additionally guards active import and preview jobs. The current batch also excludes discarded assets in `link_existing_target_import`, closing the reviewed-import retry path. Single-item flow is source-complete. Bulk removal is optional and was not implemented. Automated and manual acceptance remain pending.

- 2026-12-12: Work reports local commit `e61cd0b` protects the new removal flow against linking/reclassifying removed files through stale selections and retains the original file. This is a reported local source fix, not yet available for independent inspection on GitHub. Work should confirm the exact files/functions and scope from its local history, reconcile with this issue, strike the title if the full source correction is established, and retain pending validation status. Do not reimplement an existing fix.

## Development instructions for Work

1. Treat the above as a consolidated 1.4 acceptance-correction stream, not a parallel architecture or a new roadmap milestone. Continue the remaining active 1.4 feature roadmap in parallel with related correction batches, using one local development branch and one writer.
2. Fetch and synchronize local `dev` with current `origin/dev` before implementation. Preserve all existing local commits and reconcile divergence before coding; never overwrite another agent's work or start from an old bundle. Read AGENTS.md, ROADMAP.md, PROGRESS.md and this log.
3. Inspect only relevant source and reuse existing handlers, storage, permissions, widgets and theme-aware SVG icons. Keep French UI labels concise.
4. Commit coherent source changes locally and update PROGRESS.md and relevant bug records. Add relevant regression test source without weakening existing assertions. Continue immediately to the next implementable item; do not stop after every bug or commit.
5. Do not compile, execute tests, push, trigger CI, release or change `main` without explicit authorization. Retain the recovery branch until manual acceptance is complete.
6. Record implementation decisions and blockers. Mark source-complete separately from automated validation and manual Windows acceptance. Only stop at completion of authorized implementable scope, a blocker preventing all meaningful progress, or resource limits.

## Additional observations

Append new findings below using the same structure: **ID · area · observed behavior · expected behavior · reproduction · priority · acceptance criteria · status · fix history (commit, paths/functions, validation)**. Keep observed defects separate from proposed improvements and unverified suspicions.

<!-- Append BH-003 here. -->

## Revision 5 source checkpoint

BH-001 has an opt-in synthetic 1,000/10,000-restoration fixture in `src/database/digital_assets.rs::destination_volume_tests::paginated_destinations_at_laboratory_scale`. It checks page bounds, reachable destinations, duplicate-free traversal and exact-reference ranking, and prints elapsed observations. It has not been executed. SQL ranking still scans eligible records, so performance acceptance remains open. `50a12d0` added keyboard selection. Revision 5 describes additional BH-003–016 priorities; preserve their original remote histories at the next authorized synchronization rather than replacing them with reconstructed reports.

### Revision 5 inbox layout implementation

`src/ui/view.rs::digital_inbox` now separates the file list and selected preview/association/removal detail with independent scroll areas. The 640px drawer cap is removed. Below 1000px, selected detail replaces the list with an explicit return action (`InboxBackToList` in `src/app/update.rs`). Preview does not reorder files. These are source changes for the BH-003/004/007/008 group described in Revision 5; original issue histories await authorized synchronization. Native PDF ownership, exact scroll restoration and touch/Windows acceptance remain pending.

`810ec8e` native PDF preview source reuses `src/ui/pdf_pane.rs::pane` and `src/app/pdf.rs::schedule_pdf` in inbox detail. `src/digital_storage.rs::preview_asset` exposes only signature-checked, hash-verified PDFs within the existing 32 MiB preview bound. `digital_pdf_owner` ties rendering/actions to the selected asset and session. Closing detail or replacing preview invalidates the association. Windows PDF and stale-session acceptance have not run. Earlier full-width layout commit is `a45af72`.

Inbox selection now clears incompatible preview/association state in `src/app/update.rs::update_inner` and `update_state`. Selecting another file invalidates its previous preview job and PDF owner. File order is untouched. Removal confirmation clears the association target to avoid competing actions. Source-only correction; manual selection and asynchronous completion checks remain pending.

### Touch tap replay and inbox ownership correction

Source-only: `src/ui/touch_scroll.rs::TouchWorkspace::update` now gives replayed press and release separate Iced shells. A captured press must not leave the release already captured when child containers dispatch it. This addresses a source-level cause consistent with the reported unresponsive touch buttons; Windows touch acceptance is still required (buttons, text inputs, dropdowns, drag cancellation and nested scrolling).

`src/ui/view.rs::digital_inbox` gives filenames a direct preview action and places classification/actions on a separate compact line. Inbox expanded PDF/mesh previews now use the available workspace. `src/ui/pdf_pane.rs::pane` uses the inbox filename instead of the storage name `payload`. `src/app/update.rs` clears PDF ownership on removal/close and changes selection only after preview eligibility checks. No compilation or tests executed; async selection and Windows narrow-window acceptance remain pending. Preceding selection checkpoint: `ac47df6`.

Inbox navigation follow-up: after `3133917`, `src/ui/view.rs::digital_inbox` reports the file list's absolute scroll offset. `src/app/update.rs::update` restores it when returning from detail or changing pane width, resets it for new searches/filters/pages, and handles scroll notifications without SQLite/session polling on every frame. `src/app/navigation.rs::leave_workspace` clears the position at the workspace boundary. Source-only; no automated or manual scroll acceptance performed.

Viewer gesture routing: `src/ui/view.rs::view` bypasses workspace tap replay while a native mesh preview is present, leaving gesture dispatch to Iced and the existing renderer. `src/mesh_viewer/gpu.rs::ModelView::update` clears mouse/touch state on focus loss; `src/main.rs` ends tooth-drag selection on touch release/loss as well as mouse release. Source-only. Acceptance: embedded and standalone rotation/pinch, controls above the viewport, losing focus mid-gesture, then clicking another control. Inbox scroll checkpoint: `8571b9f`.

BH-001 follow-up: `src/database/digital_assets.rs::DestinationQuery` prepares Unicode folding, compact reference and FDI terms once per request; empty recent searches skip candidate folding, and a materialized ranked CTE avoids repeated scoring during filtering/window ordering. Punctuation-only and over-12-term queries return understandable errors. `src/app/update.rs::update_inner` reauthorizes the current session before accepting asynchronous destination results. Added source assertions for whitespace, invalid punctuation and excessive terms. No tests or performance fixture executed; eligible-record scan and measured 1,000/10,000-record acceptance remain open. Previous viewer routing checkpoint: `74891fc`.

Viewer controls source checkpoint: `src/viewer_utility.rs::view` keeps the floating dock icon-only at all widths, with existing menus retaining values. `src/mesh_viewer/toolbar.rs::{icon,setting}` delays tooltips two seconds. Embedded and standalone model panels now alternate Tout masquer / Tout afficher from actual visibility, preserving mesh data, opacity and tint. Added standalone bulk-visibility regression test source; removed obsolete adaptive-text-label assertions. No tests or Windows validation performed. Prior search optimization/session guard: `76b5d11`.
