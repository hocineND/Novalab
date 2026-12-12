# NovaLab development

## Git synchronization

Work only in the existing hocineND/Novalab dev checkout. The current local development cycle is already synchronized with origin/dev at d2c38f9. Preserve every local commit and edit.
Fetch once and reconcile at most once only after the user explicitly confirms submission of accumulated changes, or explicitly requests exceptional synchronization. Ordinary prompts, commits, restarts and context continuations do not open a new cycle. Do not query remote status during local development. A report of remote changes alone is not authorization.
At an authorized boundary inspect the local branch, origin URL and working tree, fetch origin/dev once, and integrate non-destructively while preserving both histories. Do not retry failed synchronization automatically. On failure report the exact blocker. No reset, history rewriting, force-push, fresh clone or automatic overwrite.
Only the user submits changes. Pushes and publication need separate authorization. Never modify main or create/delete branches. Keep recovery until manual Windows acceptance.

## Source batches

Read PROGRESS.md, BUG_HUNT.md and the active ROADMAP.md section after synchronization. Check for newly reported bugs each session. Preserve issue histories, record fixing commits/files/functions, and distinguish source fixes from tested and manually accepted fixes. Consult ARCHITECTURE.md for structural decisions. Use relevant source and specifications only. Preserve existing behavior, permissions, data integrity and migration compatibility.
Once implementation is authorized, continue autonomously through the remaining roadmap. Commit each coherent batch locally with a replacement 3–5 line PROGRESS.md checkpoint covering completion, validation, next work and blockers.
Compilation, tests, CI, pushes and releases each require explicit authorization. Distinguish source changes, reported build results and manual acceptance.

## Continuous execution

A commit is a checkpoint, never a stopping condition. Continue immediately with the next independent authorized batch. Do not ask for routine approval or wait for Next. Stop only when scope is complete, a genuine blocker prevents meaningful work, the user pauses, or actual execution limits intervene. Record exact pending work and resume locally without another fetch.
Revision 5 sets the sequence to the documented bug hunt, commercial identity, remaining P/F work, then approved R/M/H foundations. Do not repeat completed source work or claim runtime acceptance. Preserve approved artwork and native architecture. External legal, vendor and device requirements block only their dependent operations.

## Icon design

The project vendors the MIT-licensed [Icon Design skill](.agents/skills/icon-design/SKILL.md), pinned to an upstream revision. For new, modified or reviewed icons, first read [.agents/skills/icon-design/NOVALAB.md](.agents/skills/icon-design/NOVALAB.md), then SKILL.md and the relevant reference it identifies.

Match NovaLab's existing Rust SVG family, semantic icon choices, theme-aware paint and raster cache. Reuse before drawing. Check optical weight, alignment and actual use-size appearance in both themes when validation is authorized. Do not replace the icon system wholesale, introduce runtime dependencies or execute optional tooling without authorization. The project-specific rules and source-only protocol take precedence over upstream verification instructions.
