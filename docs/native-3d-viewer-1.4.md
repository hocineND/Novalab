# Native 3D viewer — 1.4
Branch derived from 1.3 source checkpoint c914ed4; stable release acceptance remains separate.

## Architecture decision
Reuse Iced 0.13's shader widget and its re-exported wgpu backend. No independent GPU device, game engine, WebView or embedded Blender. A single on-demand viewer uses existing digital-file authorization and immutable stored payloads. Parsing runs off the UI thread; GPU upload and rendering remain inside Iced's rendering lifecycle. No continuous animation loop when idle.

## Geometry contract
STL, PLY and OBJ only; BLEND remains external. Bounded input 128 MiB, 2 million vertices and 2 million triangles initially, subject to Windows benchmarks. Parser-specific limits must be enforced before allocation, including text length, header counts and polygon triangulation expansion. No external material/texture paths, network or scripts. Keep source coordinates in f64, derive normalized f32 display buffers and preserve original files. No implicit millimetre assumption; measurements require explicit verified units. No geometry equivalence inferred from identical filenames or displayed alignment.

## Delivery sequence
1.4.1 verified input, bounded geometry contract and architecture (source foundation).
1.4.2 evaluate maintained FOSS parsers (stl_io, ply-rs, tobj); confirm licenses, versions and preallocation safety; implement adapters with synthetic fixtures.
1.4.3 Iced shader widget, depth-tested indexed rendering, GPU resource lifecycle.
1.4.4 camera orbit/pan/zoom, fit and standard views.
1.4.5 multiple meshes, independent visibility, preserve assembly coordinates.
1.4.6 verified-unit measurements.
1.4.7 revision comparison; registration/coordinate evidence required for deviation analysis.
1.4.8 clinical photography alongside mesh.
1.4.9 Windows benchmarks and bounded memory validation.
1.4.10 regression and release gates.

Parser licenses and API compatibility are acceptance tasks, not verified claims. No dependencies added in the foundation. The 1.4.1 source module does not yet expose a rendered viewport.

## 1.4.2a — STL adapter
Pinned MIT stl_io 0.11.0, using its streaming TriangleIterator rather than collecting an unbounded indexed mesh. Exact binary size check, bounded ASCII lines, finite coordinate and count checks; exact coordinate deduplication (no tolerance welding), source triangle winding preserved. ASCII STL coordinates follow the library's f32 decoding precision before conversion to f64; original bytes remain unchanged. Degenerate repeated-index triangles are rejected by the geometry contract. Unitless, no repair or external resources. API and license references: https://docs.rs/stl_io/0.11.0/stl_io/fn.create_stl_reader.html and https://github.com/hmeyer/stl_io. Synthetic tests added, not run; OBJ and PLY adapters pending.

## 1.4.2b — PLY adapter
Reviewed ply-rs 0.1.3 whole-element parsing; chose a narrow local streaming adapter instead of a generic allocating parser for untrusted variable-length list properties. Standard PLY 1.0 ASCII, little-endian and big-endian triangle meshes; scalar vertex coordinates and optional complete uchar RGB; normals/other scalar fields validated but not retained. Strict header/property/count limits, exact payload consumption and triangle indices. Polygon faces, point clouds, other elements/list properties and non-uchar colors explicitly unsupported, no silent triangulation or geometry repair. Source coordinates retain declared numeric precision; RGB is uncalibrated. No added dependency. Format reference: https://paulbourke.org/dataformats/ply/ ; candidate API https://docs.rs/ply-rs/0.1.3/ply_rs/parser/struct.Parser.html . Synthetic tests added, not run.

## Revised functional target — standalone dental inspection (R1)
Agreed reference: 3Shape 3D Viewer-style inspection, not CAD design. The existing sequence above remains historical; the following is the current delivery order. Keep all geometry offline, immutable, bounded and native to Iced/wgpu.

- V3D.1 — Foundation: existing verified STL/PLY/OBJ parsers; retain format limitations and regression tests.
- V3D.2 — Rendering: depth-tested indexed GPU surfaces and cached buffers (candidate); smooth normals, original supported scan colors, solid/wireframe modes, safe resource lifetime and Windows GPU validation remaining.
- V3D.3 — Navigation: right-button drag rotates, left or middle drag pans, wheel zooms; six file-coordinate views, fit/reset and expandable viewport (candidate). Orientation cube, touch/pinch, perspective/orthographic toggle and camera restoration remaining.
- V3D.4 — Multi-model scene: shared source coordinate frame and explicit aggregate fit; independent visibility, color, transparency and isolation; remove from scene without deleting asset. Enforce aggregate resource budget and current case authorization, no inferred registration.
- V3D.5 — Inspection: verified-unit point-to-point measurement, movable section plane, screenshot export. Thickness and advanced deviation maps deferred; no clinical accuracy claim without validation.
- V3D.6 — Dossier integration: restore scene and camera per case within session, native file/document pane, clinical photos alongside model; avoid unnecessary external launches.
- V3D.7 — Compatibility: assess DCM using lawful documented formats or supported vendor paths; no promise of proprietary native import. Existing BLEND remains external. Existing PLY and OBJ restrictions remain until tested.
- V3D.8 — Validation: Windows integrated GPU and real lab scans, memory/idle/resource lifetime tests, mouse/touch acceptance, regression suite. No release without explicit approval.

Gate: compile and test the current single-model GPU and camera batch before adding multi-model rendering. Source implementation does not prove runtime rendering or vendor compatibility.

V3D.2 candidate refinement: area-weighted vertex normals on original indexed geometry, two-light shading, optional stored vertex RGB (not calibrated), and lazy indexed line-list wireframe without optional polygon-mode GPU features. No external textures. GPU validation and smooth-shading visual acceptance remain required.

V3D.4a candidate: select two to eight explicitly linked same-case models and open together. Single combined indexed buffer with preserved source coordinates, aggregate fit, distinct palette for uncolored meshes, original stored RGB otherwise. No inferred alignment. Aggregate 128 MiB source and existing vertex/triangle caps. Next V3D.4b replaces combined display with independently visible GPU members and per-member opacity/color; current checkboxes select inputs for rebuilding the scene rather than live visibility. No persistent asset changes.

V3D.4b candidate: contiguous indexed model ranges in the shared GPU buffer, live visibility, original/preset tint, opacity, isolation and show-all. Styles are session-only. Opaque depth pass followed by approximate back-to-front transparent model pass (center-sorted, no per-triangle sorting or exact order-independent transparency). No geometry reload on style changes; no CAD edits. Windows GPU and transparency acceptance pending.

V3D.3b candidate: one-finger orbit; two-finger pan and pinch with bounded deltas and finger-loss cleanup; orthographic or fixed-eye-distance perspective projection, preserving the center-plane scale. Camera orientation labels remain derived from angles. Touch hardware testing, clickable orientation cube and per-dossier camera restoration remain pending.

V3D.3c candidate: native clickable orientation cube follows actual yaw/pitch, projects visible file-coordinate faces and selects the existing six views on click/tap. Small cached raster widget alongside viewport, no separate GPU pipeline, new dependency or camera state. Existing orientation dropdown retained for access to all faces (including currently hidden faces). Geometry/coordinate hit tests added. Compile and Windows visual/interaction acceptance pending.


## NovaViewer utility and graphics upgrade
User decision: NovaViewer is a small Novalab lab tool, not a second maintained application. Source candidate: `novalab.exe --viewer [model]` opens a database-free local inspection window with the existing shader and bounded STL/PLY/OBJ parsers; the dossier adapts shared viewer events to its existing authorization checks. Local source digests do not establish case provenance. Installer shortcut/Windows associations remain pending. Validate the existing source batch, then migrate Iced 0.14 (wgpu 27) as a dedicated compatibility batch before adopting selected MIT-licensed Polyscope-rs algorithms or shaders; preserve license notices and upstream provenance. No second UI framework, duplicate GPU stack, or wgpu 30 development dependency. Windows acceptance and compilation pending.


V3D.5a source candidate: one movable axis-aligned clipping plane shared by the dossier and local NovaViewer. Axis X/Y/Z, position, flip and reset; normalized source-space clipping stays fixed on geometry during camera motion, applies to solid and wireframe modes and does not modify mesh data. Adapted fragment clipping from MIT Polyscope-rs, attribution in THIRD_PARTY_POLYSCOPE.md. No cap geometry or physical-unit claim. Compilation/Windows visual validation pending. Next: picking and verified-unit measurement, screenshot export.


V3D.5b source candidate: single-model, solid/scan-color two-point picking with a two-sided CPU ray/triangle intersection matching the current shader projection and clipping plane. Reconstruct original f64 source coordinates from triangle barycentric weights; report straight-line distance in file units unless the operator explicitly confirms millimetres. Two contrasting surface marks (A cyan, B amber); section changes clear picks, wireframe disables measurement, new asset or scene clears picks and unit confirmation. No inter-model measurements, inferred units, source edits, persistent calibration, touch picking, or per-frame CPU search. Existing triangle cap bounds work; latency on actual scans and GPU marker rendering need Windows validation. GPU picking/BVH acceleration can follow if needed. No upstream code copied for this method; Polyscope's separate GPU picking architecture is not needed for this first bounded implementation.


## Lightweight 3Shape parity — revised priority
Validated baseline df1bf53: Windows cargo check and automated tests succeeded (run 48850610745); GPU runtime still unverified. Skip ceramic/wax matcaps, advanced shadows and additional transparency passes unless a measured need emerges. NV.2 candidate adds optional aggregate bounding box (12 edges), centered positive XYZ guides (3 lines, not file origin), backface visibility in filled modes with consistent CPU picking, and horizontal/vertical drag-orbit lock (pan and presets unaffected). Shared controls and renderer in both hosts. One tiny 840-byte vertex buffer allocated lazily per mesh; no additional dependencies, assets, recurring work or persistent edits. NV.3 next: reuse scene assembly in local utility for multiple models, individual style and removal; then compact toolbar, 2D sections/dimensions, supported textures/curves, on-demand integrity checks and installer integration. DCM compatibility remains investigative. Runtime Windows acceptance and compilation of this candidate pending.


NV.3 candidate: NovaViewer accepts up to eight local STL/PLY/OBJ files via multi-select, drop queue or --viewer arguments; shared Assembly preserves source coordinates and aggregate bounds with no inferred registration. Individual visibility, opacity, tint, isolate, show all and removal; removing a model only affects the local scene. Atomic background scene changes retain the old scene on errors. Total source inputs capped at 128 MiB, vertices/triangles at existing aggregate limits. Individual parsed meshes retained for reliable removal/reassembly without rereading altered files; the combined scene duplicates CPU geometry for multi-model mode within the aggregate limits (measure real RAM in NV.8). Single file shares its Arc. Style changes do not rebuild geometry or upload a new mesh. Measurements remain limited to one visible opaque model, no inter-model accuracy claim. No new dependencies, assets, source edits or release. Runtime and compile validation pending.


NV.4 candidate: shared compact themed SVG toolbar with fit, zoom, bounds, XYZ, backfaces, wireframe, scan colors, section and measurement controls. Reuse nav_icons/raster_icons caches and existing button styling, tooltips and selected state; no added packages or artwork files. View/projection/rotation dropdowns remain accessible. Section and measurement details appear only while active. Standalone local model list uses matching SVG actions; orientation cube now publishes a host-neutral view event and is available in both hosts. Horizontal overflow handled by existing shared scrolling helper. No extra rendering features or material textures. Compilation and actual Windows UI acceptance pending.


NV.5 candidate: shared on-demand 2D cross-section using actual triangle/plane intersections, equal-scale grid and cached tiny-skia raster; visible members only, 100,000-segment cap, coplanar triangles explicitly omitted, no contour stitching/area or 2D distance claims. A plane move closes the 2D result until the operator explicitly recalculates; camera orbit does not invalidate the cache. First rasterization runs synchronously on the UI thread; profile large scans and move to a worker if needed. Bounding box now displays original source X/Y/Z extents; single-model mm confirmation shares measurement state, aggregate extents remain file units. Shared horizontal helper made message-generic for the toolbar. No dependencies or source edits. Compile/runtime validation pending.


NV.8a (user-prioritized Windows integration, source candidate): existing per-user installer remains under LocalAppData Programs Novalab by default, using previous install path on upgrade. Add NovaViewer Start-menu shortcut and HKCU-only OpenWithProgids, application SupportedTypes and Default Apps capability registration for STL/PLY/OBJ. Add named classic Explorer context verb under SystemFileAssociations and refresh associations on install/uninstall. All commands pass --viewer with quoted path; direct supported model arguments also bypass login. No forced extension default or UserChoice edits; users choose their own default, and uninstall removes only our keys/values. One executable, no additional service or dependency. Windows installer build and Shell acceptance not yet tested. NV.6 textures/curves remains next after validation.


NV.8b candidate: Inno Setup offers native current-user or all-users mode on fresh installs (current-user recommended; previous scope retained for upgrades). {autopf} selects the appropriate Programs directory; HKA follows scope for Open With, capabilities and classic Explorer verbs. Existing {autoprograms}/{autodesktop} shortcuts follow scope. Registered per-user updates retain explicit /CURRENTUSER silent mode; registered machine updates use /ALLUSERS with visible installer/UAC; unknown or ambiguous installations keep the wizard. Scope changes do not migrate or share application data: the SQLite database remains in each Windows profile, and uninstall does not remove it. For intentional scope changes, remove the old installation then choose the desired scope; no automatic deletion of other installations or registry hives. Windows installer and upgrade acceptance pending.


NV.6a candidate: retain explicit OBJ polyline records (l, including relative vertex indices) and normalized embedded OBJ RGB vertex colors. Optional amber curve overlay shares GPU vertex buffer, camera, section clipping, depth and per-model visibility/opacity; index data lazily allocated (maximum 800 kB, 100,000 segments per scene), no geometry duplication beyond the existing scene assembly and no extra dependency. Existing themed SVG curve toggle appears only on models containing polylines. These are polylines, not evaluated Bezier/NURBS splines. External OBJ MTL/UV image textures and DCM decoding remain unimplemented; no arbitrary sidecar file reads or invented proprietary format. Texture/curve format acceptance must use actual lab samples. Source candidate pending compile and Windows runtime validation.


NV.6b candidate: real optional image textures for a single local OBJ with complete face UV coordinates (up to 500,000 triangles, PNG/JPEG explicitly selected by the operator, up to 2048×2048 and 16 MiB encoded). Preserve per-corner UV seams without modifying indexed geometry or measurement coordinates. Decode on a worker; lazy separate GPU pipeline, texture and expanded corner stream, bounded at 54 MB vertex data and 16 MiB RGBA. No overhead from additional GPU texture resources on plain meshes. Show/hide and remove texture actions; existing opacity, clipping and measurement preserved. No automatic MTL resolution, no external references in dossier, no multiple textured models, no alpha-mask or mipmap support yet. On-demand UV metadata only for OBJ files with complete bounded UVs. Existing source geometry and images never modified. Windows compile/shader/runtime validation pending.
