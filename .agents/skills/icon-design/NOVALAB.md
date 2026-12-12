# Icon Design — NovaLab development skill

Vendored from [Jaksenc/icon-design](https://github.com/Jaksenc/icon-design) at upstream commit [da41f91f2d72e467571eb4332a8c0d113279b795](https://github.com/Jaksenc/icon-design/tree/da41f91f2d72e467571eb4332a8c0d113279b795). The complete upstream `skills/icon-design/` directory is retained under this project-local skill path, with its MIT license. This is agent/developer material, not part of the Rust application, installer or runtime.

Read [SKILL.md](SKILL.md) and its relevant reference before changing an icon. NovaLab's existing icon family and repository constraints take precedence over generic greenfield defaults.

## Native Rust integration

- Inspect the existing SVG paths and the wrapper/cache in `src/nav_icons.rs`, `src/raster_icons.rs`, and the appropriate domain family (`material_icons.rs`, `profession_icons.rs`, `restoration_icons.rs`, `workflow_icons.rs`). Inspect actual call sites such as `src/ui/controls.rs` and `src/mesh_viewer/toolbar.rs` when needed. Do not introduce a web icon component or a second icon library.
- Reuse existing icons for standard meanings. Draw custom SVG geometry only for missing concepts, matching neighboring icon geometry, stroke, optical weight and alignment. Preserve current icon identifiers and theme-aware paint/cache behavior; no hardcoded background-colored cutouts.
- In the planned icon-only viewer dock (BH-009/BH-010), use existing sun/moon icons and create matching directional dock-placement icons as needed. Keep accessible French tooltips/labels, active/disabled contrast and the approved two-second hover delay. Do not implement these backlog items merely by installing the skill.
- Review at the actual native rendered sizes (e.g. 16 px general actions, 20 px viewer dock glyphs, larger domain illustrations), on both light and dark themes, beside neighboring icons. Preserve semantic color where meaningful.
- The upstream checker accepts SVG files and some inline SVG markup, not arbitrary Rust path tables. For Rust-defined icons, use representative rendered/exported SVG specimens in a temporary development directory when authorized; a clean scan of unrelated example files is not proof of NovaLab coverage.
- The bundled Python scripts and HTML gallery are optional development tools. Review the scripts before executing them. Under the current source-only development protocol, do not run audits, rendering scripts, compilation, tests or CI without explicit authorization. Record visual/structural verification as pending when not performed.
- Do not install global packages, add Rust/npm/Python runtime dependencies, change CI or modify build/installer configuration for this skill. No patient data in review specimens.

Agents that support project-local skills may discover this directory automatically; other agents (including Work) should explicitly read this file and SKILL.md when doing icon work. No assumption of automatic skill registration or execution is made.

Upstream updates must be deliberate, pinned and reviewed. Preserve the MIT notice and record the new revision. Do not fetch or execute remote scripts automatically.

## Approved family update (12 December 2026)

The owner approved the Nova Precision interface family and NovaSuite Review 04 revisions. Use [the current design contract](../../../docs/icon-system.md) when extending the new art. This specific approval supersedes the previous geometry baseline, not the native rendering, theme, source-only, or scope constraints above. Keep the approved separate semantic families and product marks; do not introduce a new runtime icon library or change catalogue data solely for artwork.
