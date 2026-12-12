# NovaLab development

## Git synchronization

- Work only on dev in hocineND/Novalab. At session start and before each batch, confirm the origin URL, current branch and working tree with `git remote get-url origin` and `git status -sb`. Preserve all existing edits and commits.
- Run `git fetch --no-tags origin dev` and inspect `git rev-list --left-right --count HEAD...origin/dev` (local only, remote only). If fetch fails, resolve connectivity before editing. Never resume from an old bundle or snapshot.
- If only behind and clean, run `git pull --ff-only origin dev`. If equal or only ahead, retain local commits. Confirm `git merge-base --is-ancestor origin/dev HEAD` succeeds and review incoming stabilization commits before continuing. On divergence or conflicting local edits, stop and report both tips and the blocker. Never discard changes, reset, rewrite history, force-push or create parallel branches.
- Before an explicitly authorized push, fetch again and verify ancestry. Push only dev normally and verify the remote tip. Never modify main. Retain recovery/novalab-dev through manual Windows acceptance. Any merge or branch deletion needs explicit approval.

## Source batches

Read PROGRESS.md, BUG_HUNT.md and the active ROADMAP.md section after synchronization. Check for newly reported bugs each session. Preserve issue histories, record fixing commits/files/functions, and distinguish source fixes from tested and manually accepted fixes. Consult ARCHITECTURE.md for structural decisions. Use relevant source and specifications only. Preserve existing behavior, permissions, data integrity and migration compatibility.
Once implementation is authorized, continue autonomously through the remaining roadmap. Commit each coherent batch locally with a replacement 3–5 line PROGRESS.md checkpoint covering completion, validation, next work and blockers.
Compilation, tests, CI, pushes and releases each require explicit authorization. Distinguish source changes, reported build results and manual acceptance.
