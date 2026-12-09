# Phase 3 — Evidence-based UI/UX redesign

## Authority and scope
Design autonomy delegated to the implementing assistant: choose layout, hierarchy, control semantics, navigation and interaction patterns based on evidence, rather than asking the owner to approve individual aesthetic decisions. The laboratory operator provides workflow requirements and evaluates task success; domain facts are not invented. Native Windows Rust/Iced, French UI, SQLite, role boundaries and lightweight execution remain fixed. No feature expansion, new UI framework, dependencies or schema changes without separate justification. Scan-driven inventory is deferred until after Phase 5.

## References
- Microsoft Windows app design: https://learn.microsoft.com/en-gb/windows/apps/design/
- Windows best practices: https://learn.microsoft.com/en-us/windows/apps/get-started/best-practices
- Inclusive design: https://learn.microsoft.com/en-us/windows/apps/design/accessibility/designing-inclusive-software
- Forms and labels: https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/forms
- Compact single selection: https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/combo-box
- ISO 9241-110:2020: https://www.iso.org/standard/75258.html
- ISO 9241-210:2019: https://www.iso.org/standard/77520.html
- Nielsen usability heuristics: https://www.nngroup.com/articles/ten-usability-heuristics/
ISO public abstracts reviewed, not licensed full text; no compliance claim. Apply task suitability, predictability, feedback, error prevention, control, recognition, accessibility and iterative evaluation. Microsoft guidance adapted to Iced; no Mica requirement.

## Source audit (baseline 1f296608e3be8dda249a897d1ea03b68ab89c176)
Reviewed view, theme, controls, workspace, management, system, prescription, messages and permission policy. Four principal screen files contain 58 direct button constructions, 88 text-input constructions, 315 explicit size calls and 146 padding calls (lexical counts, not visible controls). Main navigation contains 13 destinations plus settings/account actions. Common shell uses one scrolling body, generic refresh header and global message footer. Settings adds a fixed-width secondary navigation. Existing theme/controls and production contextual actions are useful foundations.
- Orders: registry and detail replace one another; selected order actions are below potentially long prescriptions, with multiple document/action controls. Search and scan occupy separate rows. Repeated title and mixed button styling.
- Reception: administrative and technical forms side by side with fixed proportions, nested panels, optional technical fields and save footer at end of scrolling content. Technical selection should remain central, essential administrative fields first, totals and draft context visible; avoid hidden required inputs.
- Production: repeated order registry, each prosthesis renders its own full horizontal timeline and commands. Existing next-stage and contextual actions useful; reduce repeated detail and keep current work and blockers visible.
- Role policy: administrator all pages; secretary orders/dentists/deliveries/invoices/payments/agenda; technician production/stock. Navigation grouping must preserve those routes and authorization. No hidden privilege escalation.
- Cross-cutting: assess focus order, keyboard use, DPI/resize, contrast, feedback locality, error recovery, empty states. Source review cannot verify actual rendered usability or UI Automation support.

## Implementation order
3.1 Shared UI primitives and design tokens: semantic action hierarchy, labelled fields, focus/disabled styles, page header with actions, selection/record rows, status, empty state, contextual feedback. Reuse existing controls; avoid elaborate generic abstractions.
3.2 Navigation and shell: proposed top-level Accueil, Commandes, Production, Livraisons, Facturation, Gestion; settings separate. Reception is a primary action in Commandes, not a duplicate registry. Group supporting pages within Gestion; payments within Facturation; preserve direct contextual routes and role-aware landing pages. Keep stable navigation and avoid excessive nesting. Decide exact hierarchy during implementation based on role policy.
3.3 Commandes: compact searchable registry with status/date/dentist/patient reference, clear selection and primary new/resume action, contextual detail with key information and relevant actions near top. Prefer list/detail on wide windows and a single detail view with back on narrow windows where feasible. Preserve cancellation/duplicate/document workflows.
3.4 Reception: clear administrative section and technical editor; FDI and material selection prominent, progressive optional details, explicit pending drafts, consistent validation, predictable save/cancel and always reachable primary action. Preserve commercial integrity.
3.5 Production and deliveries: prioritize pending work and deadlines, current step and responsible technician; details on demand, direct next valid action, quality/rework/traceability reachable. Keep delivery confirmation and traceability safeguards.
3.6 Facturation/Gestion/Settings: consistent list/detail/forms; distinguish irreversible issue/payment confirmation from ordinary edits, preserve preview and pricing; management subnavigation and explicit empty/error states.
3.7 Evaluation: static consistency sweep, then Windows build/test and actual operator workflow checks. Record task success, error counts, clicks/time for representative tasks, layout at narrow and wide sizes and 100/150/200% scaling, light/dark contrast, keyboard focus, accessibility limitations, performance baseline comparison. No unmeasured improvement claims.

## Acceptance criteria
- Primary tasks discoverable without memorizing page locations; one visually dominant action per task context.
- Identical controls behave consistently; labels remain visible; status not color-only; disabled operations explain relevant blockers.
- No silent loss of drafts, incorrect payment, unauthorized action or bypassed quality/traceability gate.
- No redundant database-table-oriented navigation; contextual links preserve role rules.
- French domain terminology, native responsive controls and no unnecessary decorative effects.
- Keyboard and scaling evaluation recorded; formal certification not claimed.
- Keep existing schema and feature scope; no automatic build per batch. Final validation is mandatory before release.

## Open limitations
No live screenshots, actual operator observation or Windows runtime testing performed in this audit. Phase 2 has not been compiled since baseline. Layout decisions remain hypotheses until tested. Baseline task timings and resource measurements unavailable. Major visual changes should be documented with their rationale, not individually pre-approved.

## 3.1 — first implementation: shared controls
Introduced semantic ActionKind, standard text input, labelled controls, reusable page header and empty-state primitive; standardized field and dropdown metrics in existing screens (62 exact input constructions replaced). Icon action hit target increased from 32 to 36 logical pixels, common action padding increased modestly. Existing action API remains as compatibility wrapper until screen-level redesign. Date control and shell header adopt the new primitives. No new dependencies, schema or behavior changes intended. Keyboard focus/accessibility, visual contrast and runtime layout require Windows testing; no claim of formal compliance. Empty states and quiet semantic actions will be adopted during screen redesign.

## 3.2 — task-oriented shell
Reduced main navigation to six task groups without introducing new Page variants or changing access rights. Billing and management use contextual horizontal subnavigation; settings uses the same pattern instead of a second fixed sidebar. All existing direct routes remain intact, with current group highlighted and role-appropriate destinations. Narrow compact rail widened to accommodate icon targets. Added role-routing regression test. Horizontal tabs and shell scaling require Windows validation. No CI triggered.

## 3.3 — Commandes first redesign
Registry uses multi-term search, existing order filters and explicit result count/empty state. Order details expose key actions before technical content; supporting PDF/duplicate/cancellation actions grouped in a contextual menu. Digital case panel moved before prescriptions. Metadata fields retain labels; patient reference visible in registry rows. Existing single-detail/back pattern retained rather than forcing split layout before DPI validation. Existing access policy and confirmation handlers remain unchanged. No build triggered.

## 3.4 — reception editor
Moved the primary save operation into a shared shell footer outside the scrollable workspace, with explicit blocking reason and draft count. Empty-order registration shares that same action position; multi-prosthesis queue is secondary. Essential prescription choices remain visible, dentist instructions no longer hidden under advanced details, administrative fields retain labels, and reference generation uses a named icon control. Kept two-column editor and existing review path; narrow-width/DPI adaptation and actual keyboard/runtime checks pending. No new dependencies or schema; no automatic build.

## 3.5 — production and deliveries
Replaced always-rendered full timelines with current step, next step and on-demand circuit/position detail. Kept instructions visible. Outstanding work sorted before delivered orders; actions disabled during an open production editor or case import. Delivery registry shares search, filters and empty-state controls; authorized users can open production from deliveries, secretary opens order inspection without expanded privileges. Existing database transitions and quality/rework/costing safeguards unchanged. Runtime, DPI and regression tests pending; no build triggered.

## 3.6a — billing workflow
Separated issued invoice detail from registry; visible outstanding balance and ready-to-invoice count; draft above selection registry; direct invoice-to-payment route with unchanged secretary/admin policy; payment detail separate from customer/invoice selection; explicit amount received, full-balance shortcut and allocation preview. Existing transactional invoice and payment checks unchanged. Remaining management/settings consistency sweep follows. Build pending.

## 3.6b — administration and settings
Inventory registry separated from selected material/lot workspace. Administrative creation/inbound controls hidden for technicians, whose existing permissions allow consumption only. Returning to inventory clears selected lots and unsaved stock inputs; selection changes clear stale cost/movement inputs and validate IDs. Settings grouped into monetary display, invoice identity, organization, backups and destructive restore; visible labels and active-technician validation. Existing backend permissions and SQLite safeguards retained. No new dependencies or schema. Broader catalogue, personnel and dentist visual consistency sweep remains part of final evaluation; no build triggered.

## 3.7 — consistency sweep (first pass)
Applied persistent labels to 19 remaining administrative inputs across staff, dentists, tariffs, references and expenses. Standardized empty states and required-name save guards; kept existing backend validation and record confirmations. This is a focused static pass, not a complete rendered accessibility audit. Windows compile, keyboard traversal, DPI, contrast and full workflow checks remain required before release. No CI triggered.

## 3.7 — customer and billing consistency
Reception and negotiated tariffs now share one ID-based, filtered Iced dropdown. Replaced the two always-open tariff lists with compact selectors; kept persistent labels, explicit no-result feedback and the current selection when a filter excludes it. Names include the cabinet when supplied; identical labels receive a record-ID suffix to distinguish them. No automatic selection of the first match. The selected prestation shows its actual restoration pictogram, standard price and billing unit. Tariff submission remains disabled until an active dentist, existing prestation and parseable price are present; backend validation is unchanged.

Customer payment accounts, invoice preparation/detail and profitability groups share a compact dentist identity with text and the existing pictogram. Invoice identities still use their stored client names; no new database reads or inferred specialties. Microsoft's compact single-selection and persistent-label guidance informed the layout; these remain Iced controls, not WinUI widgets or a claim of Windows accessibility compliance.

Added a regression case for duplicate names, multi-term search, selection retention and an unavailable selected ID. Static syntax and diff checks do not replace compilation or execution. Windows validation must cover selecting between duplicate names, changing a filter without losing the selection, zero search results, invalid tariffs, payment preview/confirmation, keyboard operation and narrow windows at 100/150/200% scaling. No automatic build.
