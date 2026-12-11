# 1.4 — Feature-first completion / NovaViewer
- Completed (source candidate): package shell DLL; gated, unchecked test-only Explorer registration on own ProgIDs; unregistered synthetic COM smoke script.
- Validation: last verified Windows pass #181 cfea408 (48866994782); current viewer/shell batches uncompiled; smoke/installer tests not run.
- Next: Windows compile/tests, disposable smoke and experimental installer acceptance; interactive rotation only after static acceptance.
- Blockers: no local Windows runtime/compiler/dispatch; standard installer does not activate handlers; experimental test requires NovaViewer default, uninstall before ordinary upgrade. Open freeze unverified. No release.
