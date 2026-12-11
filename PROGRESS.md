# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): own NovaViewer icon/name/AppUserModelID and installer icon; remaining viewer action SVG buttons; bounded CPU PNG preview worker with angle support.
- Validation: last verified Windows pass #181 cfea408 (48866994782); current batches uncompiled. Added brand and preview tests.
- Next: validate dev including async Open/close, then isolated Explorer thumbnail and preview COM bridge; interactive pane only after static acceptance.
- Blockers: no local Windows runtime/compiler/dispatch; Explorer handlers not implemented/registered; freeze fix unverified. No release.
