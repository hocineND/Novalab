# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): nonblocking native file pickers for Open/Add/texture, single-picker guard and cancellation handling; models toggle in dock, grouped camera icon/text controls.
- Validation: last Windows pass #181 cfea408 (48866994782); current UI batches uncompiled. User reports freeze on Open icon, blocking dialog call removed; cancellation/stale-intent tests added.
- Next: validate dev and test Open, cancel, independent window, Add, texture and shutdown on affected PC before more features.
- Blockers: no local Windows runtime/compiler/dispatch; freeze root cause and resolution not verified; saved dock preference and projected box labels pending. No release.
