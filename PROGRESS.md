# NovaLab — validated baseline d5480c0 (#187)
- Inbox now remembers list scroll across preview/detail return and resets it for search/filter/page changes. Prior touch replay and preview cleanup: 3133917.
- Source only; no compilation, tests or runtime acceptance. Iced scroll restoration and touch require Windows verification.
- Next: viewer touch arbitration and shared workbench interaction gaps from Revision 5.
- Local cycle remains synchronized at d2c38f9; no remote reads until submission, no pushes/releases. Preserve recovery.
