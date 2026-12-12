# NovaLab agent instructions

Work on the existing unified `dev` codebase. Read ROADMAP.md, ARCHITECTURE.md, PROGRESS.md and BUG_HUNT.md before continuing the active scope. This file complements the established synchronization and continuous-development protocol; preserve any unpublished local AGENTS.md rules when reconciling this commit.

## Development boundaries

- Fetch origin/dev before a session. Preserve all unpublished commits; reconcile divergent histories before new work. Never force-push or overwrite another agent's work. One writer and one local dev branch.
- Commit coherent implementation batches locally, update PROGRESS.md and applicable BUG_HUNT.md entries, then immediately continue the authorized scope. A commit is a checkpoint, not a stopping condition. Stop only for completed scope, a genuine blocker, resource limits or an explicit pause.
- No compilation, test execution, command-based audits, CI dispatch, push, release or main changes without explicit authorization. Add focused regression test source when relevant. Retain the recovery branch until manual acceptance. Distinguish source implementation from validated behavior.

## Icon design

The project vendors the MIT-licensed [Icon Design skill](.agents/skills/icon-design/SKILL.md), pinned to an upstream revision. For new, modified or reviewed icons, first read [.agents/skills/icon-design/NOVALAB.md](.agents/skills/icon-design/NOVALAB.md), then SKILL.md and the relevant reference it identifies.

Match NovaLab's existing Rust SVG family, semantic icon choices, theme-aware paint and raster cache. Reuse before drawing. Check optical weight, alignment and actual use-size appearance in both themes when validation is authorized. Do not replace the icon system wholesale, introduce runtime dependencies or execute optional tooling without authorization. The project-specific rules and source-only protocol take precedence over upstream verification instructions.
