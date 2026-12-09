# I8.1 — Dental laboratory material taxonomy
Research baseline: 2026-12-09. Status: first manufacturer-backed pass, not an exhaustive catalogue. French UI labels; stable internal identifiers to be designed in I8.3.

## Evidence and proposed attribute profiles
These are original design recommendations derived from commercial product pages, not a copied catalogue. Optional fields remain unknown unless confirmed by the label or source. Examples do not establish Algerian market availability.

| Profile | Fields specific to family | Stock/consumption candidate | Manufacturer evidence |
|---|---|---|---|
| Dents prothétiques | product family, material, anterior/posterior, upper/lower, mould code, shade system, shade code, set composition | card or set, individual teeth only if tracked by position | [Ivoclar SR Vivodent DCL](https://www.ivoclar.com/en_us/shop/p/teeth/srvivodentdclsetof6ad/p/564852), [VITA VITAPAN](https://www.vita-zahnfabrik.com/en/VITAPAN-Anterior-47938.html) |
| Disques CFAO | composition, diameter, thickness, holder/system, shade system/code, translucency, layer structure | disc; optional individually identified partially used blank | [KATANA YML](https://www.kuraraynoritake.eu/en/labside/katana-zirconia-discs/katana-zirconia-yml), [KATANA FAQ](https://www.kuraraynoritake.com/katana/eu/faq/) |
| Blocs CFAO | material, manufacturer size code, dimensions if supplied, holder/system, shade, translucency | block; pack of blocks | [IPS e.max CAD](https://www.ivoclar.com/en_ca/products/digital-processes/ips-e.max-cad), [system compatibility](https://www.ivoclar.com/de-de/trust-ips-emax-cad) |
| Lingot à presser | material, size code, shade, translucency/opacity, layer structure | ingot | [IPS e.max Press](https://www.ivoclar.com/en_eme/products/metal-free-ceramics/ips-e.max-press-lab) |
| Céramique de stratification | ceramic system, substrate compatibility, role (dentine, enamel, effect, opaque), shade/code, physical form | g for powder; product-specific unit for liquid/paste | [VITA VM 9](https://www.vita-zahnfabrik.com/pdb_bb1b25_en%2C27568%2C95426.html_us) |
| Résine conventionnelle | application, cure method, powder/liquid/component, shade | g or mL; separate components or kit | [Kulzer Palapress](https://www.kulzer.com/int2/en/products/palapress.html), [commercial variants](https://shop.kulzer.co.uk/palapressr.html) |
| Résine impression 3D | application, shade, printer/process compatibility, package format | mL or g as labelled; cartridge | [Formlabs dental materials](https://dental.formlabs.com/materials/), [Denture Base Resin](https://dental.formlabs.com/products/denture-base-resin/) |
| Alliage de coulée | composition, application, physical format, mass | g | [BEGO Wiron 99](https://usa.bego.com/product/wiron-99/) |
| Plâtre | type/grade where supplied, application, color, expansion where supplied | g | [Whip Mix gypsum](https://whipmix.com/our-products/gypsum/), [Silky-Rock](https://whipmix.com/products/silky-rock/) |
| Silicone de laboratoire | application, chemistry, hardness (scale and value), component, setting variant | g or mL by label; kit components distinct | [Zhermack Elite Double 32](https://www.zhermack.com/en/product/elite-double-32/), [Elite Double 8](https://www.zhermack.com/en/product/elite-double-8/) |
| Cire | use, hardness/form, color, dimensions if relevant | g, sheet or piece | [Renfert GEO Classic](https://www.renfert.com/en/products/materials/crown-and-bridge-waxes/geo-classic) |
| Fraises, abrasifs, polissoirs | tool type, application material, diameter, shank, geometry, grit, machine compatibility where applicable | piece, optional tracked service life | [Komet laboratory ordering guide](https://www.kometdental.com/doc/bestellhilfe-labor-ordering-guide-laboratory/) |
| Composants implantaires | system, platform, connection, component type, dimensions, compatibility | piece | provisional; dedicated manufacturer evidence still required |
| Autres | structured generic identity, optional attributes | labelled unit | fallback, not forced classification |

## Cross-cutting decisions
- Separate product family, commercial variant, package identifier, local stock item and physical lot. A catalogue match is not a purchase or stock receipt.
- Keep manufacturer/brand and supplier distinct. Never invent references, GTINs or combinations from Cartesian products of available options. Manufacturer-specific mould and shade namespaces; preserve case and leading zeros in identifiers. Do not equate FDI with mould code.
- Package quantity and unit conversions must be explicit, verified and dimensionally valid. No g/mL conversion without verified density and context. Kits with different components cannot be represented by one scalar conversion. Individual tooth consumption requires component identity/position or whole-card consumption; do not assume interchangeability.
- Store source URL, retrieval date, original value and review status for imported attributes. Allow unknown values. Keep regulatory classification separate from the UX taxonomy; [EMDN](https://health.ec.europa.eu/medical-devices-topics-interest/european-medical-devices-nomenclature-emdn_en) is a regulatory nomenclature, not a product variant model.
- Local lookup first, online exact identifier lookup second, user-confirmed guided manual registration as fallback. No automatic inventory creation or purchase from external results. No paid AI dependency. Do not send customer, patient or purchase data to public APIs.
- Costs: measured consumption where possible; distinguish estimated, actual and waste. Remaining milling capacity requires geometry/nesting or explicit human estimates, not fixed crowns per disc. Tool lifetime and kit component consumption need later validation.
- No arbitrary 500-product cap, no synthetic SKU expansion, no unlicensed bulk copying of manufacturer catalogues or images. Source licensing and actual public API coverage are I8.2 work.

## Open research
Validate implant compatibility profiles, investment materials, bonding/characterization consumables, orthodontic materials, hygiene and ordinary supplies, and packaging of actual locally purchased products. Verify available Algerian brands through local invoices/labels or supplier evidence if provided. No claim that all families are used in this laboratory.
I8.3 must inspect existing inventory schema, units, barcode handling, lot/purchase and cost history, then propose backward-compatible migration. No schema or runtime code change in this research step.

## I8.1 — Second research pass (2026-12-09)
- Implant components: [Medentika prefabricated CAD/CAM components](https://www.straumann.com/medentika/us/en/professional/digital-solutions/prefabricated-cadcam-components.html) distinguishes laboratory implants, scanbodies and multi-unit abutments. Proposed fields: component type, manufacturer, system, platform, connection, dimensions, declared compatibility source. Do not infer interchangeability from diameter or name. Compatibility requires manufacturer evidence.
- Investment materials: [BEGO investment](https://usa.bego.com/investment/) and [Bellavest SH](https://eshop.bego.com/en/products/den_70060) support binder, intended casting/pressing process and heating profile as distinct properties. Powder and liquid may be separate stock items; recipes require verified instructions.
- Orthodontic wires: [Dentaurum commercial wire catalogue](https://www.dentaurum.com/stat/98978100/page_210.html) distinguishes alloy, cross-section, dimensions, hardness, spool length and REF. Add length dimension (mm/m) to future unit model; preserve labelled spool quantity. Do not infer length from mass.
- Bonding and hygiene profiles remain preliminary (no verified commercial schema in this pass). Generic configurable attributes suffice initially.
- Algerian [Kompass dental laboratory supplier directory](https://dz.kompass.com/a/materiel-et-fournitures-de-laboratoires-dentaires/23290/) identifies local supplier categories, not an actual SKU catalogue. [ZirconPro Lab](https://zirconprolab.com/) confirms local zirconia/implant work, not the products used by Novalab's target laboratory. No verified representative Algerian SKU sample or market-share ranking yet.

## I8.2 — Source assessment
Decision: openFDA preferred for discovery and redistributable seed candidates; AccessGUDID for exact identification, subject to source terms. EMDN optional regulatory mapping, not UX taxonomy. No universal product database or claim of complete Algerian coverage.

| Source | Interface | Reuse/constraints |
|---|---|---|
| [openFDA UDI](https://open.fda.gov/apis/device/udi/) | HTTPS JSON search and bulk downloads | [License](https://open.fda.gov/license/): generally CC0 unless otherwise stated; trademarks/third-party rights unaffected; no implied endorsement. [Limits](https://open.fda.gov/apis/authentication/): documented no-key 1000/day/IP and 240/min/IP; key optional for normal low-volume use per stated limits. |
| [AccessGUDID lookup](https://accessgudid.nlm.nih.gov/resources/developers/device_lookup_api) | GET /api/v2/devices/lookup.json?di=...; record_key or udi also supported | [HHS dataset listing](https://catalog.data.gov/dataset/accessgudid) identifies ODbL. [Terms](https://accessgudid-beta.nlm.nih.gov/terms) prohibit systematic website harvesting; use documented APIs/downloads, review current production terms before release; preserve source attribution and assess obligations for redistribution. Do not treat all GUDID-derived data as automatically CC0. |
| [EMDN](https://health.ec.europa.eu/medical-devices-topics-interest/european-medical-devices-nomenclature-emdn_en) | Downloadable nomenclature | Regulatory categories, not commercial products. Check reuse terms before bundling full taxonomy. |
| Manufacturer pages | User-opened source links/manual confirmation | No bulk scraping or images redistribution assumed permitted. |
| Local suppliers | Label, invoice or user-provided catalogue | No public comprehensive Algerian SKU source verified; guided creation essential. |

### Implementation acceptance criteria for I8.3/I9
- Local product identity and package barcode lookup always first. Parse GS1 locally; send DI only, not lot/serial/expiry, customer, supplier or purchase data to public services.
- Distinguish exact match, multiple candidates, no result, invalid identifier, timeout, rate limit and service failure. Never interpret service failure as no product. No automatic inventory insertion.
- HTTPS fixed allowlisted endpoints; percent encode query input, bounded response size and timeouts, asynchronous lookup, cancellation/stale result handling, rate limiting, no API key requirement by default. Local positive cache with provenance; short-lived negative cache only for definitive no result.
- Preserve source record ID, URL, retrieval timestamp and source-specific licensing. User review before creating variant; local overrides never silently replaced. Unknown properties remain unknown. Generic manual route must work offline or when lookup fails.
- Validate exact response fields and run representative barcode lookups before selecting seed catalogue. Do not download the full database in the application. No hard product limit; curate only actual verified variants. Separate external source cache/seed from private operational records logically; choose physical storage after inspecting existing schema. No live API benchmark or coverage measurement completed yet.
- Next: I8.3 inspect inventory schema, units, GS1 parser, purchasing, cost traceability and UI; design additive migration and test fixtures before coding.
