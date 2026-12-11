# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): compact viewer, cube overlay, collapsible models list, bottom/top dock, separate Open/Add and shared theme. No dedicated refactor.
- Validation: build #181 cfea408 passed (48866994782); newer UI batch uncompiled. User's 184k-vertex / 368k-face STL opened but Windows froze.
- Next: reproduce/fix freeze and shutdown before more features; validate UI, add projected dimension labels and saved dock placement in Novalab Settings.
- Blockers: freeze cause unknown; no Windows runtime/compiler/dispatch here; true gum/tooth colors require colored scan or explicitly approximate segmentation. No release.
