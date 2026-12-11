# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): stream-only Rust IThumbnailProvider COM DLL, bounded raw BGRA worker, workspace validation and installer identity-key correction.
- Validation: last verified Windows pass #181 cfea408 (48866994782); current batches uncompiled. Added COM factory, init, concurrency and stream parser tests.
- Next: validate workspace, test thumbnail DLL in isolated Windows host, then opt-in installer registration; preview pane after static thumbnail acceptance.
- Blockers: no local Windows runtime/compiler/dispatch; no shell registration yet; blocking external stream I/O not forcibly cancellable; Open freeze fix unverified. No release.
