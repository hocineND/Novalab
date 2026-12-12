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
| BH-005 | Embedded viewer / NovaViewer | Inconsistent viewer interaction and chrome | High | Open |
| BH-006 | Digital previews | Excessive permanent technical/help text | Medium | Open |
| BH-007 | À classer / linked files | Preview disrupts list position | High | Open |
| BH-008 | À classer / PDF | Missing PDF rendering | High | Partial source correction — validation pending |
| BH-009 | NovaViewer / embedded viewer | Dock grouping, sizing and preferences | Medium | Open |
| BH-010 | NovaViewer / embedded viewer | Floating menus and delayed tooltips | Medium | Open |
| BH-011 | Viewer model panel | Dynamic show/hide all | Medium | Open |
| BH-012 | 3D viewport | Bounding box contrast and axis legibility | Medium | Open |
| BH-013 | Measurement tools | Contextual layout and overlay collision | High | Open |
| BH-014 | Application-wide theme | Flat, border-dependent surface hierarchy | Medium | Partial source implementation |
| BH-015 | Appearance / NovaViewer | Automatic Windows theme does not update live | Medium | Open |
| BH-016 | Dossier / Atelier | Duplicate expanded case UI and vertical space waste | High | Open |
| BH-017 | Windows touch input | Buttons intermittently fail to activate | High | Open — user reported |
| BH-018 | NovaViewer / Windows Explorer | 3D preview unavailable | High | Open — registration gate identified |
| BH-019 | 3D viewer / two-finger input | Pan displacement exceeds finger travel | High | Open — user reported |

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

## BH-005 — Unify embedded 3D viewer and standalone NovaViewer interaction

**Observed in 1.4.187 (12 December 2026):** The embedded mesh viewer in À classer has a separate heading, duplicate close controls, permanent toolbar/dropdown rows above the canvas and mouse/touch instructions below it. The standalone utility has a different presentation with a floating dock and menus.

**Source evidence at baseline:** `src/ui/view.rs::mesh_controls` builds the shared dossier/inbox presentation using `mesh_viewer::toolbar::controls`, a fixed 400-unit non-expanded viewport, separate header and permanent help. `src/viewer_utility.rs::view` builds its own floating dock, contextual menus and model/settings overlays using `mesh_viewer::toolbar::dock_items`, shared GPU ModelView and related primitives. `src/mesh_viewer/toolbar.rs` already contains shared tool/event/viewport functions. Thus the rendering engine and some tool primitives are shared, but presentation and interaction layout are not identical.

### Requested correction

- Reuse the standalone NovaViewer interaction design in the embedded context: floating compact dock, view/projection/rotation menus, contextual tools, expandable viewport and on-demand model/options panels as appropriate. Adapt control density to the available pane width rather than copying the entire standalone window.
- Extract/reuse a common viewer presentation component and tool semantics incrementally from the existing modules, with host-specific messages, callbacks and capability options. Do not fork the renderer, create another crate, rewrite the GPU subsystem or duplicate standalone file opening inside the inbox.
- Keep host-specific features distinct: standalone Open/Add model/settings as applicable; embedded viewer only authorized selected asset(s), expansion and explicit permitted open-in-NovaViewer handoff. Preserve stable owner/asset/session IDs, asynchronous completion guards and immutable original assets. Do not expand role access or permit arbitrary external file selection within an order merely for UI parity.
- Keep one meaningful close action per preview, one expand control, consistent camera/gesture behavior, semantic icons and adaptive floating controls. Remove the redundant viewer heading if the host already identifies the preview.

### Acceptance criteria

- [ ] The same supported mesh displays equivalent core controls and interaction semantics in standalone, À classer, linked files and expanded mode, with intentional host-specific capability differences.
- [ ] Floating controls and menus remain accessible at narrow and wide sizes and do not obscure important model areas unnecessarily; viewport uses available space.
- [ ] Existing rotation, projection, zoom, fit, orientation cube, display modes, sections, measurement, integrity inspection, supported textures/curves and authorized multi-model workflows remain functional.
- [ ] Close/expand, navigation and switching models preserve session/owner checks and clear stale work correctly; no duplicate model load or changed source files.
- [ ] Standalone Open/Add and floating model/settings workflows remain intact.

**Status:** Open; structural inconsistency confirmed in remote baseline source. Fix not implemented.

## BH-006 — Move technical metadata and help out of permanent preview chrome

**Observed in 1.4.187:** Mesh preview shows a long paragraph combining classification suggestion, limitations on inferred identity/prescription, vertex/triangle counts, unknown units and indicative rendering, plus three permanent lines of mouse/touch and measurement help. This takes valuable viewport space; operator reports the text is unlikely to be read.

**Source evidence:** `src/digital_storage.rs::preview_asset` constructs a verbose generic detail string and `preview_with_mesh` appends mesh statistics/units. `src/ui/view.rs::digital_inbox` and `src/ui/pages/workspace.rs` display that detail as caption text; `src/ui/view.rs::mesh_controls` appends permanent gesture and non-metrological notices.

### Requested correction

- Use concise file name/type/status and essential context in the normal preview. Put vertex/triangle counts, technical recognition rationale, file size, units and similar metadata in an optional information/details panel or contextual tooltip. Reuse shared details presentation rather than duplicate strings across hosts.
- Move mouse/touch interaction instructions into an accessible help action, tooltips or a dismissible first-use hint. Avoid repeating help on every model.
- Retain meaningful safety and error information at the point of action. Unknown units/measurement limitations must be conspicuous when measuring or interpreting dimensions; unverified alignment when comparing models; unsupported features, format/texture failures and uncertain routing when relevant. Explicit identity/association confirmation remains required. Do not suppress warnings merely to make the view cleaner.
- Use concise French copy and progressive disclosure, prioritizing the document/image/model itself over explanatory paragraphs.

### Acceptance criteria

- [ ] Normal mesh preview is substantially cleaner and the canvas uses the freed space.
- [ ] Technical details and interaction help remain discoverable without leaving the preview; keyboard/accessibility behavior remains intact.
- [ ] Unverified identity/units/alignment, unsupported data and meaningful failures remain accurately communicated in context, with no misleading clinical or metrological claims.

**Status:** Open; observed usability improvement, source locations confirmed.

## BH-007 — Preview selection must not move files or interrupt browsing

**Observed in 1.4.187:** Clicking Aperçu appears to move the chosen file to the first position of À classer. Operator loses the original browsing context.

**Source evidence:** `src/ui/view.rs::digital_inbox` inserts the selected preview card into the column before iterating through `a.digital_assets`. The actual file iteration order is unchanged by that rendering block; the selected preview is displayed above the existing list. The visual jump is therefore explained by prepending the preview, not by confirmed database reordering. Linked-file presentation in `src/ui/pages/workspace.rs` also prepends a preview panel before file rows; verify whether the same behavior is disruptive there.

### Requested correction

- Integrate with BH-003: selecting a file updates the adjacent contextual preview, never inserts a duplicate oversized preview card ahead of the rows.
- Preserve the file list's stable sort order, filters, selected row, pagination and scroll position when previewing/switching/closing files. Only intentional sort/filter changes or file mutations should change order/membership.
- Clear stale selections when the selected asset is removed or no longer accessible; guard async preview completions by asset, session and selection identity. Avoid jumping to the top except when explicitly requested or required by a new list context.

### Acceptance criteria

- [ ] With at least five mixed-format files, scroll to a non-first row and preview it; the list remains in the same order and position, with that row selected.
- [ ] Switching between previews or closing the preview does not prepend duplicate entries, shift the list or reset filters/pagination unnecessarily.
- [ ] Association/removal and role/session changes update list membership correctly without displaying stale or unauthorized content.

**Status:** Open; presentation-level cause confirmed in baseline source. Actual database reordering not established. Address together with BH-003 rather than duplicate implementation.

## BH-008 — Render imported PDF documents inside À classer

**Observed in 1.4.187:** Operator reports that PDF preview in À classer does not work. Exact runtime failure mode has not been supplied; do not assume a corrupt PDF or a broken Windows renderer.

**Source evidence:** `src/app/update.rs` handles PreviewDigitalAsset/PreviewLinkedAsset by calling `digital_storage::preview_inbox` or `preview_linked`. The resulting AssetPreview has image/mesh presentation; `src/ui/view.rs::digital_inbox` renders only metadata, images and meshes, not a PDF pane. A separate native Windows PDF subsystem already exists in `src/pdf_viewer.rs`, `src/ui/pdf_pane.rs` and `src/app/pdf.rs`. This indicates missing integration of PDF rendering in the digital-preview path rather than evidence that the underlying WinRT PDF renderer is defective. Check linked-file preview for the same missing wiring.

### Requested correction

- Integrate authorized imported PDF assets into the contextual preview pane proposed in BH-003, reusing the existing native PDF rendering and appropriate shared controls instead of a new PDF engine or mandatory external viewer.
- Resolve the managed payload through existing authenticated inbox/linked payload resolution, path/integrity checks and explicit asset identity. Managed payload paths may lack a PDF suffix; verify native loading compatibility and use a safe bounded session-owned copy only if necessary. Do not pass an arbitrary source path or bypass storage validation.
- Render asynchronously with loading state, first page, page navigation, fit/zoom and appropriate expand/open-in-default-app fallback. Avoid showing unrelated generated-document controls (e.g. label print sizing) in a simple imported-document preview unless relevant and authorized.
- Retain native PDF size/page/render limits and session/owner checks; guard stale rendering and cleanup any temporary copies. Do not persist rendered thumbnails or export patient data without existing authorization. Provide clear errors for malformed, protected, missing or unsupported PDFs.

### Acceptance criteria

- [ ] Import a valid fictitious single-page PDF into À classer; selection displays its actual page in the right preview pane.
- [ ] Multi-page PDFs support page navigation and fit/zoom; switching to another file or closing the pane cannot reveal stale pages.
- [ ] Corrupt, password-protected, oversized and unavailable PDFs fail gracefully with actionable feedback and permitted fallback.
- [ ] Repeat with linked dossier PDFs; generated invoices/labels and existing print/export workflows remain unchanged.
- [ ] Permission changes, removal and association during an outstanding render cannot disclose unauthorized content or leave unmanaged sensitive copies. Original file and managed asset remain unchanged.

**Status:** Partial source correction — validation pending. Shared inbox/linked preview now routes verified managed PDF bytes through existing Windows.Data.Pdf stream rendering, with page navigation and native image zoom/pan; no temporary clinical files. Exact revision and visible case/asset checked again on result acceptance. Dedicated non-prepended preview pane, numeric-key fit/reset and expansion now added; explicit permitted external fallback, narrow return-scroll and actual Windows/touch acceptance remain pending.

## BH-009 — Compact icon-only dock with three functional groups

**Observed in 1.4.187 (12 December 2026):** The horizontal floating dock extends beyond its actual controls, leaving a conspicuous blank area at the right. Mixed icon/text controls look unevenly centered. The vertical dock already uses icon-only controls. The settings popup requires extra interaction for two principal preferences (theme and dock position). The operator explicitly likes the floating rounded NovaViewer interface and wants to retain it.

**Source evidence:** `src/viewer_utility.rs::dock_labels` and `view` calculate a fixed dock width from estimated item and label widths. `DockPlacement` defaults to Bottom. `view` builds a settings popup containing dock position, theme, help and technical details; `src/mesh_viewer/toolbar.rs::icon` and `setting` implement shared tool buttons. Exact measured layout cause requires runtime confirmation.

### Requested correction

- Use icon-only, uniformly sized, centered dock buttons in both orientations. Keep the existing recognizable SVG vocabulary and active/disabled states. Remove text-width estimation and size the floating dock to actual contents, subject to available viewport size.
- Group controls into three functional groups separated by small, subtle rules, with the separator orientation following the dock: (1) scene/files and preferences — Open, Add model, Models, theme toggle, dock position; (2) camera/navigation — view, projection, rotation, fit, zoom, orientation cube; (3) display and inspection — bounds, axes, backfaces, wireframe, scan colors, available textures/curves, mesh integrity, section and measure. Exact order within each group may be refined for existing tool semantics.
- Remove the redundant general settings gear/popup. Provide one direct sun/moon theme toggle and one dock-position icon opening a floating menu (right, left, top, bottom). Preserve any genuinely necessary technical details/help and external UV texture controls currently reachable via settings by relocating them to relevant contextual information/texture actions; do not silently remove functionality.
- Default standalone NovaViewer dock to the **right**; default embedded viewer dock to the **bottom**. Preserve explicit user placement preferences if already supported; do not change unrelated application theme when toggling the standalone theme. Embedded controls remain subject to host permissions and theme policy (BH-005).
- Preserve floating rounded chrome, natural spacing, shadows and viewport-first layout. Avoid permanent scrollbars or overflow at normal sizes; use deliberate compact overflow/scrolling when the available width/height is genuinely too small.

### Acceptance criteria

- [ ] Horizontal and vertical docks have no unexplained trailing empty space and consistent icon centering.
- [ ] Three groups are visually distinguishable with subtle separators in all four positions.
- [ ] Theme and position can be changed directly without a settings gear; no existing help, technical details or texture capability is lost.
- [ ] Fresh standalone and embedded sessions use the requested respective defaults; resizing and repositioning preserve usable controls and model interaction.
- [ ] Open and Add remain separate standalone actions; embedded viewer exposes only appropriate authorized actions.

**Status:** Open; user design decisions recorded, baseline implementation locations identified.

## BH-010 — Consistent rounded floating menus and non-obstructive tooltips

**Observed in 1.4.187:** Immediate hover tooltips appear over nearby dock icons, particularly in the vertical dock. The Models popup contains a rectangular tinted drop-down inconsistent with the rounded floating UI. Existing view/projection/rotation menus are otherwise liked, but the menu title is visually insufficiently separated from its choices.

**Source evidence:** `src/mesh_viewer/toolbar.rs::icon` and `setting` construct top-positioned tooltips with no explicit delay in the inspected code. `src/viewer_utility.rs::models_panel` uses a default pick_list for Tint; `view` constructs floating view/projection/rotation menu choices without a header separator.

### Requested correction

- Apply a **2-second (2000 ms) hover delay** to viewer tooltips in both hosts. Prefer placement away from adjacent dock buttons and within viewport bounds, adapting to dock side. Dismiss promptly when hover ends, menu opens or the pointer moves to another control. Use existing Iced capabilities or a bounded reusable mechanism if needed; no background polling merely for tooltips. Preserve keyboard focus/accessibility and meaningful control names.
- Style tint/color selection and other viewer dropdowns consistently with the rounded, theme-aware floating panels and menus; preserve selection semantics and keyboard behavior. Prefer existing NovaViewer popup patterns over a second visual language.
- Add a subtle separator immediately after the concise menu heading (Vue, Projection, Rotation, Position du dock), visibly distinguishing heading from choices. Mark current selection clearly. Preserve the existing view menu's compact appearance.
- Menus and tooltips must not mask unrelated controls unnecessarily or leave invisible input-blocking areas over the 3D canvas.

### Acceptance criteria

- [ ] Brief hover under two seconds does not display tooltip; sustained hover does, in each dock orientation.
- [ ] Moving between adjacent icons does not leave stale tooltip content covering them; placement stays within the viewer.
- [ ] Floating menu and tint dropdown corner radii, colors, typography, spacing and selection states are consistent in light and dark modes.
- [ ] Menu headings have subtle separators; all menu choices remain reachable and functional.

**Status:** Open; observed and source-supported UI improvements.

## BH-011 — Context-sensitive Tout afficher / Tout masquer

**Observed in 1.4.187:** The floating Models panel always shows a Tout afficher eye action even when every model is already visible. The operator requests the inverse action in this state.

**Source evidence:** `src/viewer_utility.rs::models_panel` constructs a fixed eye icon with Message::ShowAll; update handles ShowAll. Reuse shared model visibility semantics in embedded multi-model scenes where applicable.

### Requested correction and acceptance criteria

- [ ] If all nonempty scene models are visible, show a crossed-eye icon with tooltip **Tout masquer**; clicking hides every model without removing it.
- [ ] If at least one model is hidden (including all hidden), show an eye icon with tooltip **Tout afficher**; clicking makes every model visible.
- [ ] Derive this action from actual per-model visibility after individual toggles, isolation, removal and scene changes. Disable or omit it in an empty scene.
- [ ] Preserve individual visibility checkboxes, tint, opacity, model order, camera, source paths and original geometry. Keep the panel/dock usable when all models are hidden and allow immediate restoration. Hide-all is not delete-all or close-scene.
- [ ] Apply equivalent behavior to supported embedded multi-model scenes without changing authorization or shared asset identities. Existing measurement availability guards remain intact.

**Status:** Open; no fix claimed.

## BH-012 — Visible bounding box and readable XYZ axes in both themes

**Observed in 1.4.187:** The bounding box is extremely faint on the light viewport background. XYZ axes are hairline-thin and have no directional arrowheads in the supplied dark-mode screenshot. This makes orientation/inspection aids difficult to read.

**Relevant source:** `src/mesh_viewer/gpu.rs` creates a LineList guide pipeline; inspect guide geometry, colors, depth behavior and `src/mesh_viewer/surface.wgsl` before changing the implementation. Exact color/line contrast root cause is not yet isolated.

### Requested correction

- Use theme-appropriate bounding-box stroke colors with clear contrast against light/dark backgrounds and the model. Preserve the distinction from mesh wireframe and section geometry.
- Render clearly legible, modestly thicker XYZ guides with directional arrowheads on the positive ends and optional unobtrusive axis labels if helpful. Preserve the established X red, Y green, Z blue mapping. Avoid relying on native wide-line support where unavailable; choose a measured lightweight representation consistent with the existing wgpu backend.
- Preserve coordinate meaning, raw bounds, projection, depth policy and model scale; arrows indicate existing coordinate directions rather than inferred anatomical orientation. Do not edit imported geometry or change physical dimensions.
- Maintain reasonable visibility at different zoom levels, display scaling and window sizes without excessive visual clutter or a substantial rendering cost.

### Acceptance criteria

- [ ] Bounding box is clearly visible in both themes across representative scan colors and viewing angles.
- [ ] Axes are distinguishable, directional and readable at normal zoom and Windows DPI scaling; arrowheads track the existing correct coordinate system.
- [ ] Bounds/axes toggles, dimensions, sectioning, orientation and camera behavior remain correct.
- [ ] No changes to raw geometry, measurement values or original files; verify practical GPU performance rather than assuming it.

**Status:** Open; observed contrast and affordance issues, exact rendering correction pending.

## BH-013 — Compact measurement panel that never obscures orientation controls

**Observed in 1.4.187:** Measurement mode displays a broad floating card containing a long millimetre-confirmation checkbox, text-labeled Clear button and multiple instruction lines. Operator reports the measurement tool can obscure the orientation cube. The screenshot confirms the oversized measurement panel; reproduce the reported collision in different dock positions.

**Source evidence:** `src/mesh_viewer/measurement.rs::controls` builds the checkbox, clear action, state-dependent instruction/result and permanent disclaimer. `src/viewer_utility.rs::view` places contextual options in a fixed-width floating card near a top corner; the orientation cube is also placed in a top corner independently. Layout collision is plausible from the code; exact runtime reproduction remains pending.

### Requested correction

- Use a compact measurement-specific floating panel with a prominent distance/result or concise next-step prompt, clear/reset icon and explicit unit confirmation control. Keep help accessible without several permanent instruction lines (BH-006).
- Preserve essential uncertainty: file units must not be inferred; display unconfirmed file units until the operator explicitly confirms millimetres. Keep the indicative/non-metrological limitation visible in measurement context, using concise French copy. Do not imply clinical accuracy or alter numerical precision/measurement math for aesthetics.
- Position/size contextual panels with awareness of the dock, orientation cube, model list and other tool overlays. Reserve nonoverlapping zones or adaptively relocate/collapse panels; the orientation cube remains visible and clickable when enabled, rather than automatically hiding it to accommodate measurement.
- Keep the 3D canvas available for selecting A and B. Use meaningful feedback for first/second point, misses, measured result and clearing. Preserve right-button camera rotation and existing authorized single-model/opacity/display restrictions.

### Acceptance criteria

- [ ] Measurement panel uses only necessary space, shows clear state/result and offers an accessible clear action.
- [ ] Cube remains visible and interactive when enabled during measurement in all four dock positions, both themes, and representative wide/narrow windows.
- [ ] Point picking, rotation, clearing, section interactions, projection, unit confirmation and distance calculation remain correct; no inferred units or false metrological claims.
- [ ] Switching tools/models, closing and resizing do not leave overlapping/stale panels or block canvas input; verify both standalone and embedded presentations.

**Status:** Open; source locations identified, cube collision reported but not independently reproduced on Windows.

## BH-014 — Establish meaningful surface hierarchy instead of nested outlines

**Observed in 1.4.187 (12 December 2026):** À classer displays large rounded file cards inside a similarly colored enclosing panel. Thin outlines define territories without making each meaningful group read as a distinct surface. The operator describes the result as looking like a country map: lines delineate boundaries but do not create recognizable entities. This is a visual hierarchy and grouping problem, not a request for thicker borders.

**Source evidence:** `src/ui/theme.rs::surface` provides a common panel fill (dark RGB 43,43,43; light RGB 255,255,255); `theme::panel` applies that fill and a one-unit outline. Reusing the same panel treatment at multiple nesting levels can produce same-color surfaces distinguished primarily by outlines. `src/ui/view.rs::digital_inbox` repeatedly wraps file cards in this style. Broader application-wide extent should be verified while touching representative screens.

### Requested design direction

- Establish a small semantic surface hierarchy in the existing theme: window/workspace background, grouped content surface, and genuinely elevated floating/dialog surface. Use subtle neutral tonal differences in both light and dark modes, spacing and typography to establish grouping. Preserve user-selected accent colors for selection/focus/primary actions rather than decorating every container.
- Prefer fewer, meaningful containers. For repeated homogeneous records (files, orders, stock, payments), prefer compact list/table rows within a shared surface, with restrained dividers and distinct hover, selected and focus states. Do not turn every record into a large raised card. Coordinate À classer with BH-003/BH-004/BH-007.
- Where a true card represents a separate object, summary or independent form, make its fill and spacing distinguish it from the surrounding workspace without relying exclusively on an outline. Avoid nested boxes with identical fills; omit decorative parent borders where content grouping is already clear.
- Keep borders where they convey affordance, control boundaries, focus, selection, resize handles or accessibility. Use shadow/elevation sparingly for genuinely floating content, preserving the NovaViewer floating dock/menu design. Do not replace every border with a shadow or make every surface a different color.
- Reuse semantic theme styles rather than hardcoding colors in individual pages. Preserve sufficient text, icon, control and focus contrast, active/disabled/error states and existing theme/accent behavior. No heavy visual effects or new rendering dependencies.
- Introduce the shared theme treatment incrementally in existing components and apply it to representative Dossiers, Atelier, NovaStock, NovaDoro and settings screens as related work is touched. Avoid a separate wholesale redesign or loss of useful data/actions.

### Acceptance criteria

- [ ] In both themes, workspace, meaningful content groups and floating surfaces can be distinguished through more than outlines alone; the reported nested-boundary appearance is reduced.
- [ ] À classer uses compact repeated rows and intentional preview grouping rather than a stack of oversized outlined cards.
- [ ] Independent cards/forms remain visually coherent; excessive nested/decorative borders are reduced without losing input affordances or accessible focus.
- [ ] Accent/theme changes, selection, hover, disabled and error states remain clearly distinguishable. Inspect actual Windows screenshots at representative widths and scaling.
- [ ] No changes to permissions, storage, workflow behavior or existing viewer rendering are required merely to establish this theme hierarchy.

### Implementation history

- 2026-12-12: Initial source batch establishes borderless content/card styles, a separate elevated surface, a more distinct light workspace background and stronger control-outline/focus contrast. `src/ui/theme.rs`: content_surface, card_surface, elevated_surface, panel, card, floating_panel, focus_color, palette, table_heading and semantic_surfaces_are_distinct_and_readable test source. `src/ui/view.rs::digital_inbox` distinguishes inbox record/form/preview cards from the enclosing drawer; notification uses floating_panel. `src/ui/components.rs` registry_panel and metric cards; `src/ui/controls.rs` confirmation/tooltips; `src/ui/pages/workspace.rs` linked preview; `src/ui/pages/system.rs::setting_card`; `src/ui/pages/management.rs` finance/registry cards; `src/viewer_utility.rs::floating_style` and `src/mesh_viewer/toolbar.rs` preserve elevated viewer surfaces. No interaction, data or layout architecture changes. Fix commit: [`a617eb2`](https://github.com/hocineND/Novalab/commit/a617eb21574d45c27bd09a7cb193bc70825fc67c).
- **Status:** Partial source implementation — compilation, tests and Windows appearance pending. Broader nested-panel review and compact inbox rows/master-detail (BH-003/004/007) remain open. No acceptance criterion is claimed verified.

## BH-015 — Follow Windows app theme changes without restarting

**Observed in 1.4.187 (12 December 2026):** Changing Windows between light and dark application mode while NovaLab is running does not update its appearance. Closing and reopening NovaLab applies the new theme. Verify with NovaLab set to Automatique; explicit Clair/Sombre overrides must intentionally remain independent of Windows.

**Source evidence:** `src/appearance.rs::is_dark` resolves explicit modes or queries the Windows HKCU Themes\\Personalize AppsUseLightTheme value using reg.exe. `src/app/update.rs` resolves automatic appearance when the AppearanceMode message is handled. `src/main.rs` subscribes to application events but has no live system-theme change subscription in the inspected baseline. `src/viewer_utility.rs` resolves stored appearance at startup and has a local ToggleTheme action, but no observed live system-theme watcher. This is missing runtime synchronization, not an issue with the palette colors themselves.

### Requested correction

- In Automatique, detect Windows application light/dark theme changes while running and update the effective theme promptly without restarting. Observe the application theme (AppsUseLightTheme), not merely the taskbar/system-shell theme.
- Prefer a lightweight native event-driven Windows theme notification or existing supported framework mechanism, with a safe native preference read. Do not repeatedly spawn reg.exe or run an aggressive polling loop. Handle unavailable settings and notification failures gracefully.
- Keep persisted appearance preference (auto/light/dark) distinct from effective dark/light state. System notifications must not overwrite auto with an explicit mode, alter the accent, or write redundant preference files.
- Respect explicit Clair and Sombre selections; changing back to Automatique immediately resolves the current system preference. Apply to login, application pages, dialogs, file previews and theme-aware SVGs, including shared semantic surfaces introduced by BH-014.
- Standalone NovaViewer follows Windows when automatic appearance is active and respects an explicit local override. Coordinate the direct sun/moon toggle and a discoverable return-to-system action with BH-009. Do not silently overwrite NovaLab preferences from the standalone viewer.
- Preserve open forms, unsaved edits, navigation, selected records, preview sessions, model visibility and camera state when the effective theme changes. Avoid duplicate subscriptions and unnecessary GPU/asset reloads.

### Acceptance criteria

- [ ] With Automatique selected, switch Windows application mode light -> dark -> light while NovaLab remains open; appearance updates without restart or manual refresh.
- [ ] Repeat at login, in an unsaved editor, in a dialog and with an embedded file/model preview open; no data or interaction state is lost.
- [ ] Explicit Clair/Sombre remain unchanged when Windows theme changes; selecting Automatique immediately matches the current Windows application theme.
- [ ] Theme-aware SVGs, surface colors, control contrast and active/disabled states update consistently without stale cached colors.
- [ ] Standalone NovaViewer follows system changes when automatic, respects explicit overrides, and offers a way to restore automatic following.
- [ ] No recurring child-process spawning, excessive CPU usage, unsafe registry writes or persistent background service is introduced.

**Status:** Open; user-reported runtime defect supported by source inspection. Fix and Windows acceptance pending.

## BH-016 — Replace nested expanded case screens with the shared workbench

**Observed in 1.4.187:** The selected order appears beneath an expanded registry header and full vertical production-stage list. The order number, status and restoration information repeat; large gaps and stacked complete prosthesis charts consume workspace height. The operator approved the interactive compact workbench with retained main navigation, horizontal selected-prosthesis timeline and master-detail prescription area, not the generated three-sidebar concept.

**Source evidence at remote checkpoint 5059ac7:** `src/ui/pages/workspace.rs::orders` constructs order detail and appends it to `registry_card` when expanded; `registry_card` invokes vertical `workflow_stepper` for expanded interactive rows. `production` similarly appends `production_detail` to an expanded registry card. `dossiers` separately constructs a case header, tabs and per-prosthesis panels and stacks full list/detail below 800 available width. `deliveries` constructs another expanded case presentation. `src/app/state.rs::CaseState` already contains order, restoration and CaseTab. `src/ui/view.rs::view` wraps ordinary pages in one vertical scroll. Shared state and some components exist, but the complete case layout is not yet unified.

### Correction

Implement the approved workbench in ROADMAP.md and ARCHITECTURE.md using existing state, permissions, editors and handlers. Keep queue selection/navigation separate from case presentation. Reuse horizontal workflow and restoration components, showing only the selected restoration's full details and actual saved stage sequence. Use direct authorized tabs and contextual controls, meaningful tonal surfaces and a responsive narrow fallback. Preserve price/notes, print, add/edit/repeat restoration, quality, traceability, rework, delivery, file association, history and explicit save/discard behavior. Do not hardcode the illustrative case or timeline.

### Acceptance criteria

- [ ] Opening the same order through authorized Dossiers, Commandes, Production, À livrer and Historique entry points uses one shared case presentation with appropriate initial tab and action permissions.
- [ ] No duplicate registry/detail header, full vertical workflow list or repeated order price/date blocks before the case content. On a normal desktop window, core case context and selected prescription are substantially easier to see without scrolling.
- [ ] Selecting between multiple restorations updates the correct details, FDI diagram and actual saved workflow; one restoration needs no unnecessarily large selector. Stage inspection does not change production status.
- [ ] Tabs and contextual actions remain reachable and authorized. No empty placeholder views, broadened technician/secretary finance or patient access, or lost existing workflows.
- [ ] Narrow/compact/PDF-split widths remain usable without horizontal clipping or concatenating entire browser and detail pages. Return restores queue query/filter/selection and scroll as appropriate.
- [ ] Unsaved editors, cancel confirmation, async preview ownership and role/session changes behave safely; no data migration or domain logic changes solely for the redesign.

**Status:** Open; confirmed structural layout findings and approved design direction. No implementation or validation claimed.

## BH-017 — Restore reliable touchscreen button activation

**Reported on 12 December 2026:** Touch input is unreliable; tapping buttons sometimes does not respond. The operator has not yet specified the exact page, control, device, build, frequency or whether mouse clicks behave normally. Treat this as a high-priority interaction defect, not as a confirmed application-wide failure or a proven Iced framework bug.

### Source inspection targets

At remote checkpoint `50e3914`, relevant shared controls include `src/ui/controls.rs::action_kind`, `icon_action`, `navigation`, `src/mesh_viewer/toolbar.rs::icon` and `setting`. The standalone viewer uses floating content and layered widgets in `src/viewer_utility.rs::floating` and `view`; inspect overlay hit testing, pointer/touch capture and scroll/gesture routing where relevant. Application and utility event subscriptions also merit targeted review. These are inspection leads, not established causes. Reconcile local Work changes before investigating; do not assume the old remote code reproduces the defect.

### Requested correction

- Trace touch press/release and cancellation through native Iced controls and custom wrappers, scroll containers, floating overlays, dialogs and viewer canvas where applicable. Identify whether the affected controls fail to receive input, are disabled, lose capture during movement or are covered by another widget. Correct only evidence-supported defects.
- Make ordinary enabled buttons and icon actions respond to a deliberate single tap, without requiring hover, a mouse click or a second tap. Keep meaningful touch targets and visible feedback without unnecessarily enlarging compact desktop layout.
- Preserve scrolling, drag gestures, multi-touch and viewer interactions; a cancelled gesture must not submit an action. Prevent duplicate activation from synthesized mouse events and touch events. Preserve disabled state, explicit confirmations, save/discard guards and permissions. Never bypass these guards to improve responsiveness.
- Reuse shared controls/native event routing; avoid introducing a second input framework, blanket synthetic mouse conversion or global event interception. Coordinate with BH-004, BH-005, BH-009/010 and BH-016 where relevant.

### Acceptance criteria

- [ ] On a real Windows touchscreen, enabled navigation, text buttons and icon-only controls activate once per deliberate tap.
- [ ] Taps work in ordinary pages, scrollable content, dialogs and applicable viewer floating controls; overlays do not intercept taps outside their intended bounds.
- [ ] Scrolling, dragging, pinch/rotation where supported, and cancelled touches do not accidentally trigger unrelated actions.
- [ ] Mouse and keyboard behavior, disabled controls, permissions and explicit confirmations remain correct; no double submission.
- [ ] Record affected build, device, steps and actual Windows evidence, including any remaining framework/platform limitations.

**Status:** Open — operator report; precise affected controls and root cause not yet established. Source-only correction may proceed where evidence supports it. Windows touch acceptance requires separate authorization. Start investigation at the next authorized bug-hunt checkpoint after the user's submission/synchronization boundary.

## BH-018 — Restore Windows Explorer thumbnails and preview pane for supported 3D files

**Reported on 12 December 2026:** NovaViewer preview in Windows Explorer does not work. The exact installed build, extension, thumbnail versus preview-pane symptom and Windows settings have not yet been established.

**Confirmed source evidence at `ba26916`:** `installer/novalab.iss` defaults `EnableExperimentalExplorer` to 0; the normal installer packages `novaviewer_shell.dll` but excludes COM registration and the optional unchecked explorerpreview task. The experimental registration is restricted to NovaViewer's own STL/PLY/OBJ ProgIDs and requires the operator to choose NovaViewer as default. `shell/novaviewer_shell/README.md` documents the candidate IThumbnailProvider / IPreviewHandler implementation, isolated stream worker and required disposable Windows validation. This registration gate can explain a missing preview on a normal installation, but is not proof of the specific runtime failure. `src/mesh_viewer/shell_preview.rs` deliberately excludes DCM/DICOM automatic preview.

### Requested correction

- Review installer/workflow flag wiring, COM registration and installation scope, DLL architecture/location, worker invocation, PreviewHandlers entries and own ProgID bindings. Distinguish missing registration from handler invocation or rendering failure. Preserve Windows choice of default applications and existing handlers.
- Reuse the native shell bridge in `shell/novaviewer_shell/src/{lib,preview}.rs` and bounded worker in `src/mesh_viewer/shell_preview.rs`. Keep Explorer isolated, no database access or GPU dependency inside the COM DLL; bounded streams/output/time, cancellation and safe malformed-file handling. Do not disable process isolation or bypass Windows security policies.
- Prepare any missing source/installer validation wiring, but do not switch on unvalidated registration by default, execute scripts, compile, register COM, change live Windows settings or publish during source-only development. After separately authorized Windows smoke and disposable Explorer acceptance, expose a clearly explained supported opt-in registration path and safe upgrade/uninstall handling. Interactive previews are not required to fix the existing static preview defect.
- Reference supplied by operator: [StellarVisor](https://github.com/estebanarosemena/StellarVisor). Its README documents PDF thumbnail support and a multi-format Rust/Tauri viewer; no evidence here establishes a reusable 3D Explorer handler. GPLv3; reference for concepts only, not permission to copy code or add dependencies.
- Keep the existing source-only workflow and submission-based synchronization boundary. Review at the next authorized bug-hunt checkpoint, not a reason to interrupt local development with another fetch.

### Acceptance criteria

- [ ] On a validated Windows installation with supported preview opt-in enabled, STL/PLY/OBJ thumbnails appear and selecting a valid file in the enabled Explorer preview pane produces a static model preview without launching the full application.
- [ ] Selection changes, resize, unload, malformed/oversized files and cancellation do not hang Explorer or leak worker processes; test both install scopes, upgrade and uninstall.
- [ ] No changes to unrelated default applications/handlers or automatic DCM/DICOM preview; no real patient files in tests/logs.
- [ ] Record build, configuration, file formats and real Windows acceptance evidence. Verify existing Open with behavior separately.

**Status:** Open — user reported; default registration gate confirmed in source, runtime cause and shell acceptance pending. Do not mark source-fixed solely because an installer flag exists.

## BH-019 — Two-finger 3D translation outruns the fingers

**Reported by operator:** When moving a 3D object with two fingers, the object moves faster than the fingers. Device type (touchscreen versus touchpad), build, viewport size, DPI and projection mode are not yet specified. Treat this as a direct-manipulation accuracy defect, not a request for faster orbit or pinch zoom.

**Source evidence at `b4e0c11`:** `src/mesh_viewer/gpu.rs::gesture` computes two-contact centroid displacement in logical viewport pixels, then forwards it through `Camera::gesture` to `Camera::drag`. The latter multiplies pan displacement by a fixed 0.002 per logical pixel on both axes. The viewport projection subsequently maps normalized pan to viewport extent, so resulting screen displacement can depend on viewport dimensions rather than track the centroid one-to-one. Inspect the render and measurement projection transforms together. This is a plausible source-level explanation, not a confirmed runtime diagnosis. Both standalone and embedded viewers consume the shared camera events. Precision touchpad scroll/gesture translation may follow a different input path; inspect it separately if relevant.

### Requested correction

- Reproduce a two-finger parallel drag at different viewport sizes/DPI and both projections. Derive camera translation from the actual logical viewport dimensions and projection mapping, with consistent coordinate units; a stationary scale gesture should not add artificial translation.
- Keep translation anchored to the finger centroid, with no acceleration, double counting, or viewport-size-dependent sensitivity. Avoid a magic global speed multiplier or arbitrary smoothing to mask the issue. Respect pan limits and distinguish legitimate pinch scaling from unwanted displacement.
- Check sequential contact updates, pinch ratio, touch capture, synthetic mouse suppression, finger addition/removal/cancellation and focus loss; no jumps or residual movement. Preserve one-finger orbit, existing mouse navigation, zoom limits, rotation constraints and measurement/picking alignment.
- Reuse the shared camera/input implementation in both viewers. Add focused regression test source for pixel-to-screen displacement at different viewport sizes and contact event sequences. Coordinate with BH-017 and any unpublished Work fixes; do not overwrite local changes.
- Source-only correction first; real device acceptance separately authorized. Do not fetch mid-batch, compile, dispatch CI or publish merely for this report.

### Acceptance criteria

- [ ] With two fingers moving together by approximately 100 logical pixels and unchanged separation, an on-screen model reference point follows approximately 100 pixels in the same direction, before pan limits, in both standalone and embedded views.
- [ ] Similar tracking at different viewport widths/heights, Windows scaling levels, zoom levels and supported projections; no accidental pinch zoom during a parallel drag.
- [ ] Pinch zoom and one-finger orbit remain functional; changing contact count, lifting/canceling fingers and switching files cause no jump or continued drift.
- [ ] Mouse controls, overlay buttons and measurement picking remain usable. Record device type, build and Windows acceptance evidence.

**Status:** Open — operator reported; fixed pan scaling is a candidate cause. No application fix or runtime verification yet.

<!-- Append BH-020 here. -->


## Local source reconciliation at b4e0c11

Local commits through c9b0ca7 retained as merge ancestry. Touch tap replay, mesh gesture routing, inbox scroll preservation, destination ranking/session guard and compact viewer actions were source-only. Remote preview and icon histories retained. Automated and Windows acceptance remain pending.
