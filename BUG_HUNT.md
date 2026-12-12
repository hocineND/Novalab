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
| BH-001 | Dossiers / À classer | Usability and scalability | High | Partial local implementation reported |
| BH-002 | Dossiers / À classer | Missing visible action | High | Local fix reported; verification pending |
| BH-003 | Dossiers / À classer | Workspace layout and contextual preview | High | Open |
| BH-004 | Application-wide | Action placement and information density | Medium | Open |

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

### Implementation history

- 2026-12-12: Work reports local commit `1c03b80` replaces the dropdown with compact scrollable selectable result rows and shares the selector with reviewed imports. Multi-term search, ranking, pagination and large-dataset acceptance remain open. Local source is unpublished and unverified; reconcile rather than duplicate this work.

## BH-002 — Add a clear removal action to À classer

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

## BH-003 — Use the available À classer workspace and contextual preview

**Observed in 1.4.187 (12 December 2026):** In a maximized Windows window, the inbox is constrained to the right-hand half of the content area while the center-left is blank. The inbox displays five pending files with tall file cards and an inline association panel. File types include PNG, STL and PDF. This is a layout/usability defect; its source-level cause has not yet been established.

**Reproduction:** Open À classer with several mixed-format pending files at a wide window size; start an association and inspect the occupied workspace. Repeat with no file selected, after cancelling, and after returning from another page.

### Requested interaction

- Inspect the inbox's workspace/container sizing and any split-layout state. Remove the unexplained reserved blank area. Do not solve it simply by stretching the existing oversized cards across the whole window.
- At wide sizes, use a compact master-detail file browser: searchable/filterable file list on the left of the content workspace (after the main navigation), contextual file preview and relevant details on the right. Use compact rows with file type icon, filename, category, useful metadata and selection state. Reuse shared digital-file preview components where appropriate.
- Selecting a file should show its preview when supported: image, PDF and native 3D viewer for supported mesh formats. Unsupported/unavailable files show an honest metadata/preview-unavailable state with safe relevant actions. Do not render every file simultaneously. Preserve a clear route to standalone NovaViewer where applicable.
- Before a file is selected, provide a restrained selection hint in the detail pane or let the file list fill available space. Do not leave an unexplained empty column. On narrow windows, use a responsive list/detail transition with a clear way back; do not require horizontal scrolling.
- Keep file selection, preview, category changes, removal (BH-002), and destination association (BH-001) coherent. The explicit destination selector must not replace the file list with a giant card or silently associate a selected preview.
- Independently scroll only the regions that need it. Keep search and context actions accessible. Reuse theme-aware SVG icons and existing layout primitives.

### Acceptance criteria

- [ ] Wide-window inbox uses the content area intentionally; no unexplained blank half remains when a file is selected or association is open.
- [ ] Selecting different authorized image, PDF and supported mesh files updates the correct preview; unsupported files and failed loads have a clear fallback.
- [ ] A slow previous preview cannot overwrite the currently selected file's preview; respect existing session, ownership and permission checks and release preview resources when switching/closing.
- [ ] File search, category filter, selection, cancellation, association and removal still work with the list/detail presentation. Pending count and selection stay consistent when a file leaves the inbox.
- [ ] Narrow, normal and maximized windows remain usable without permanent unnecessary scrollbars; long names do not push actions offscreen.
- [ ] Preview does not modify source files or create a new asset or viewer session unrelated to the selected file. Existing file safety and performance limits remain intact.

**Status:** Open; proposed master-detail design based on manual observation. No source fix or runtime validation claimed.

## BH-004 — Align actions by function and reduce oversized UI cards

**Observed in 1.4.187 (12 December 2026):** À classer file cards stack type/category selectors and preview/association buttons at the far left while most of each card is empty. The preview action uses a folder-like icon and the association action an information-like icon in the observed view, rather than clearly communicating their functions. The operator reports the same left-concentrated action placement throughout the application; the precise extent outside the inbox remains to be verified.

**Problem:** Repeated tall cards, poorly differentiated action placement, and excessive empty space reduce information density, increase scanning and scrolling, and obscure which controls operate on a record versus the current workspace.

### Requested interaction

- Establish a consistent, reusable action-placement convention using existing shared row, toolbar, form and detail components; avoid a separate global UI rewrite.
- In compact list rows, align identifying information toward the leading edge and short contextual actions toward the trailing edge when space permits. Keep category/status controls with related metadata, not on arbitrarily separate full-width rows.
- Place primary task-completion actions (e.g. save/confirm) at the natural end of their form/dialog, with cancel and secondary actions grouped consistently. Keep navigation, search and filtering in their appropriate leading/context regions. Do not blindly right-align every control or force a fixed footer/header across every screen.
- Use semantically appropriate, theme-aware SVG icons (e.g. eye/preview, link/association, trash/removal), concise French labels or accessible tooltips, clear keyboard focus, and sufficient target size. Group infrequent actions in an overflow menu only when that improves comprehension. Keep destructive actions distinguishable and protected.
- Prefer content-sized rows and bounded readable forms; reserve spacious cards for genuinely meaningful summaries or complex details. At narrow widths, wrap or collapse secondary actions intentionally rather than clipping text or creating horizontal overflow.
- Review affected screens incrementally as they are touched in 1.4, beginning with À classer and representative repeated-list/detail/form screens in Dossiers, Atelier, NovaStock and NovaDoro. Record concrete additional screen-specific findings as needed.

### Acceptance criteria

- [ ] Inbox file rows display filename, relevant metadata and category clearly, with appropriately grouped contextual actions and substantially less unnecessary vertical whitespace than the reported cards.
- [ ] Preview, association and removal are discoverable, use meaningful icons/labels and act on the correct record. Keyboard access and destructive-action confirmation remain intact.
- [ ] Representative wide and narrow list/detail/form screens use coherent action grouping and alignment without arbitrary gaps, clipping, duplicated action bars or unnecessary permanent scrollbars.
- [ ] Shared styling/layout changes preserve existing permissions, actions, save guards, responsiveness and theme behavior. No feature or control is removed merely for visual tidiness.

**Status:** Open; inbox observation confirmed visually, broader application-wide extent reported by user and not yet audited.

<!-- Append BH-005 here. -->
