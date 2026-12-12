# NovaLab — validated baseline d5480c0 (#187)
- BH-001 now prepares query normalization once, materializes candidate scores, rejects invalid terms and reauthorizes asynchronous results before display.
- Source only, including added search regression assertions; no compilation/tests/performance validation. Prior viewer touch routing: 74891fc.
- Next: remaining Revision 5 viewer/workbench gaps; search scale acceptance remains explicitly pending.
- Current cycle synchronized at d2c38f9; no remote reads until submission, no pushes/releases. Preserve recovery and legal/device gates.
