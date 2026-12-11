# 1.4 — Feature-first completion / hybrid navigation
- Completed (source candidate): Atelier expanded by default, top/bottom navigation, shared master-detail selectors for Gestion/NovaStock/NovaDoro/Paramètres, cheque and delivered-history destinations, À classer drawer reusing the existing import inbox and dossier resume.
- Validation: source-level navigation mapping and role tests added; last Windows pass #183 3437856 (48878932630); UI and viewer changes still uncompiled.
- Next: Windows validation; verify sidebar at different heights, compact/narrow workspaces, dirty editors, role access, stock categories, shelf import/preview/association and dossier resume; then viewer runtime/shell acceptance.
- Blockers: no Windows compiler/runtime or workflow dispatch; stock purchases/movements remain article/lot-scoped, shelf uses existing single-file association. No schema, merge or release.
