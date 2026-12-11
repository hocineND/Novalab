# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): single-row horizontal dock with responsive label hiding; vertical dock remains icon-only. Async file dialogs preserved.
- Validation: last Windows pass #181 cfea408 (48866994782); current UI batches uncompiled. Added width-budget regression test.
- Next: validate dev and test dock resize, Open/Add/cancel and shutdown on affected PC.
- Blockers: no local Windows runtime/compiler/dispatch; freeze fix unverified; saved preferences and box labels pending. No release.
