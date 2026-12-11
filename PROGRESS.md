# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): static Explorer IPreviewHandler class, native child bitmap pane, asynchronous worker/cancellation, cached resize and Unload cleanup; thumbnail class retained.
- Validation: last verified Windows pass #181 cfea408 (48866994782); current viewer/shell batches uncompiled. Added preview lifecycle and rectangle tests.
- Next: validate workspace, isolated Windows thumbnail/preview smoke tests, then opt-in installer registration; interactive rotation only after static acceptance.
- Blockers: no local Windows runtime/compiler/dispatch; no shell activation, external COM stream I/O may block; Open freeze fix unverified. No release.
