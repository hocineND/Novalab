# NovaLab icon system — approved design integration

Owner approval: 12 December 2026, following the Nova Precision interface proposal and NovaSuite Review 04. This is a source-only development checkpoint, not a validated release.

## Families and paint

- `src/nav_icons.rs`: finite 24-unit artwork, filled landmark shapes and open action strokes, with trusted theme colors and existing lazy native handle cache. Preserve all prior identifiers and aliases. The viewer-specific art distinguishes fit, view, projection, wireframe, section, measure, integrity, add model and model controls. Dock-top is a mirrored companion to the approved dock-bottom geometry.
- `src/material_icons.rs`, `src/workflow_icons.rs`, `src/profession_icons.rs`: 24-unit layered artwork; continue using the existing accent and inactive workflow colors, existing material classification and semantic stage/role bindings.
- `src/restoration_icons.rs`: 48-unit anatomy-based category illustrations, with light/dark palettes. Ivory represents remaining natural tooth, turquoise represents restoration, slate represents metal, muted rose represents denture acrylic. These are stylized category examples, not anatomy diagrams or diagnostic representations. Inlay / Onlay remains a single built-in category (inlay specimen); distinct Onlay artwork is available for that exact custom label, without creating a catalogue category or migrating data. Provisional restoration art depicts one possible morphology. Retain the text labels. These examples remain subject to clinical and native visual acceptance.
- `src/integrations/file_art.rs`: new 48-unit file family, subdued document shell, explicit type markers. Project connectors meet their nodes, XML chevrons share a baseline/height, conception is a dimensioned part profile, archive is a zipped package. Default teal uses the approved palette; other accents derive tonal mixes from the trusted accent. Warning stays amber. File recognition/routing and labels are unchanged.
- `docs/brand/novastock.svg`, `docs/brand/novadoro.svg`: independent product marks using the shared dark shell. NovaStock has organized compartments; NovaDoro has two coins and a check. `src/product_icons.rs` embeds these at compile time for existing workspace navigation; these workspaces are not new executables. Retain generic stock/wallet symbols for individual actions and tabs.
- FDI tooth selector, NovaLab and NovaViewer Windows icon geometry, installer, file associations and rendering implementation are deliberately unchanged.

## Runtime integration

Continue to use Iced image handles and the existing resvg/tiny-skia native raster cache. SVG artwork is finite and trusted; do not interpolate external text or file metadata into it. No additional runtime dependencies. The icon pass does not introduce new viewer behavior or alter database schema.

## Validation boundary

Visual review packages were rendered offline in both themes at representative 16–64 px sizes. The reviewed package was structurally checked with an independent SVG parser/rasterizer. Source integration has not been compiled or run. Added regression test source for aliases, distinct restoration and file art, SVG XML validity and product marks, but no tests have been executed. Native acceptance must check Windows DPI, alignment and all configured accents/active/disabled states, clinical legibility at actual sizes, and viewer actions/placement. Do not mark the UI or roadmap as accepted until these checks are completed. Do not dispatch CI or publish without authorization.
