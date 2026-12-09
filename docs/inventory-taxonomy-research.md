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
