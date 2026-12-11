//! Structured commercial identity; independent of physical inventory.
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;
use crate::auth::{Account, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind { Text, PositiveMicrometres, PositiveInteger }
#[derive(Debug, Clone, Copy)]
pub struct AttributeSpec { pub key: &'static str, pub label: &'static str, pub kind: ValueKind }
#[derive(Debug, Clone, Copy)]
pub struct Family { pub key: &'static str, pub label: &'static str, pub units: &'static [&'static str], pub attributes: &'static [AttributeSpec] }
const fn t(key: &'static str, label: &'static str) -> AttributeSpec { AttributeSpec { key, label, kind: ValueKind::Text } }
const fn dim(key: &'static str, label: &'static str) -> AttributeSpec { AttributeSpec { key, label, kind: ValueKind::PositiveMicrometres } }
const fn count(key: &'static str, label: &'static str) -> AttributeSpec { AttributeSpec { key, label, kind: ValueKind::PositiveInteger } }
pub const FAMILIES: &[Family] = &[
    Family { key:"prosthetic_teeth", label:"Dents prothétiques", units:&["carte","ensemble","pièce"], attributes:&[t("material","Matériau"),t("position","Antérieures / postérieures"),t("arch","Arcade"),t("mould","Moule"),t("shade_system","Système de teinte"),t("shade","Teinte"),count("set_count","Nombre de dents")] },
    Family { key:"cad_disc", label:"Disques CFAO", units:&["disque"], attributes:&[t("material","Matériau"),dim("diameter","Diamètre"),dim("thickness","Épaisseur"),t("holder","Support"),t("shade_system","Système de teinte"),t("shade","Teinte"),t("translucency","Translucidité"),t("layers","Stratification")] },
    Family { key:"cad_block", label:"Blocs CFAO", units:&["bloc"], attributes:&[t("material","Matériau"),t("size","Taille fabricant"),dim("length","Longueur"),dim("width","Largeur"),dim("height","Hauteur"),t("holder","Support"),t("shade","Teinte"),t("translucency","Translucidité")] },
    Family { key:"press_ingot", label:"Lingots à presser", units:&["lingot"], attributes:&[t("material","Matériau"),t("size","Taille"),t("shade","Teinte"),t("translucency","Translucidité"),t("layers","Stratification")] },
    Family { key:"layering_ceramic", label:"Céramiques de stratification", units:&["g","mL"], attributes:&[t("system","Système"),t("substrate","Support compatible"),t("role","Dentine / émail / effet"),t("shade","Teinte"),t("form","Forme")] },
    Family { key:"conventional_resin", label:"Résines conventionnelles", units:&["g","mL","kit"], attributes:&[t("application","Application"),t("cure","Polymérisation"),t("component","Composant"),t("shade","Teinte")] },
    Family { key:"print_resin", label:"Résines d’impression 3D", units:&["g","mL","cartouche"], attributes:&[t("application","Application"),t("shade","Teinte"),t("printer","Imprimante compatible"),t("format","Format")] },
    Family { key:"casting_alloy", label:"Alliages de coulée", units:&["g"], attributes:&[t("composition","Composition"),t("application","Application"),t("form","Forme")] },
    Family { key:"gypsum", label:"Plâtres", units:&["g"], attributes:&[t("grade","Type"),t("application","Application"),t("color","Couleur"),t("expansion","Expansion déclarée")] },
    Family { key:"silicone", label:"Silicones de laboratoire", units:&["g","mL","kit"], attributes:&[t("application","Application"),t("chemistry","Chimie"),t("hardness","Dureté et échelle"),t("component","Composant"),t("setting","Prise")] },
    Family { key:"wax", label:"Cires", units:&["g","feuille","pièce"], attributes:&[t("application","Application"),t("hardness","Dureté"),t("form","Forme"),t("color","Couleur")] },
    Family { key:"rotary_tool", label:"Fraises et polissoirs", units:&["pièce"], attributes:&[t("tool","Type"),t("application","Matériau travaillé"),dim("diameter","Diamètre"),t("shank","Tige"),t("geometry","Géométrie"),t("grit","Grain"),t("machine","Machine compatible")] },
    Family { key:"implant_component", label:"Composants implantaires", units:&["pièce"], attributes:&[t("component","Type"),t("system","Système"),t("platform","Plateforme"),t("connection","Connexion"),t("dimensions","Dimensions déclarées"),t("compatibility","Source de compatibilité")] },
    Family { key:"investment", label:"Revêtements", units:&["g","mL"], attributes:&[t("binder","Liant"),t("process","Procédé"),t("component","Composant"),t("heating","Profil thermique")] },
    Family { key:"orthodontic_wire", label:"Fils orthodontiques", units:&["mm","m","pièce"], attributes:&[t("alloy","Alliage"),t("section","Section"),dim("diameter","Diamètre"),dim("width","Largeur"),dim("height","Hauteur"),t("hardness","Dureté"),dim("spool_length","Longueur de bobine")] },
    Family { key:"other", label:"Autres fournitures", units:&["g","mL","mm","m","pièce","kit","ensemble"], attributes:&[t("application","Application"),t("details","Caractéristiques")] },
];
pub fn family(key: &str) -> Option<&'static Family> { FAMILIES.iter().find(|f| f.key == key) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValue { Text(String), Number(i64) }
pub struct ProductDraft<'a> {
    pub family: &'a str, pub name: &'a str, pub manufacturer: &'a str,
    pub brand: &'a str, pub line: &'a str, pub reference: &'a str,
    pub attributes: &'a [(&'a str, AttributeValue)],
}
pub struct ProductVariant {
    pub id: i64, pub family: String, pub name: String, pub manufacturer: String,
    pub brand: String, pub line: String, pub reference: String,
}
fn valid_text(s: &str, max: usize) -> bool { s.chars().count() <= max && !s.chars().any(char::is_control) }
pub fn validate_product(d: &ProductDraft<'_>) -> Result<(), String> {
    let f = family(d.family).ok_or("Famille inconnue.")?;
    if d.name.trim().is_empty() || [d.name,d.manufacturer,d.brand,d.line,d.reference].iter().any(|s| !valid_text(s,160)) { return Err("Identité produit invalide.".into()); }
    let mut keys = std::collections::HashSet::new();
    for (key,value) in d.attributes {
        let spec = f.attributes.iter().find(|a| a.key == *key).ok_or("Caractéristique non autorisée.")?;
        if !keys.insert(*key) { return Err("Caractéristique en double.".into()); }
        match (spec.kind,value) {
            (ValueKind::Text,AttributeValue::Text(s)) if !s.trim().is_empty() && valid_text(s,250) => (),
            (ValueKind::PositiveMicrometres | ValueKind::PositiveInteger,AttributeValue::Number(n)) if *n > 0 => (),
            _ => return Err("Valeur de caractéristique invalide.".into()),
        }
    }
    Ok(())
}
pub fn validate_structured_quantity(family_key:&str, unit:&str, quantity:i64) -> bool {
    family(family_key).is_some_and(|f| f.units.contains(&unit)) && quantity>0 &&
        (matches!(unit,"g"|"mL"|"mm"|"m") || quantity%1000==0)
}
pub(super) fn migrate(c:&Connection) -> rusqlite::Result<()> {
    c.execute_batch("CREATE TABLE product_variants(
        id INTEGER PRIMARY KEY, family TEXT NOT NULL, name TEXT NOT NULL CHECK(length(trim(name))>0),
        manufacturer TEXT NOT NULL DEFAULT '', brand TEXT NOT NULL DEFAULT '',
        product_line TEXT NOT NULL DEFAULT '', manufacturer_ref TEXT NOT NULL DEFAULT '',
        active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
    );
    CREATE INDEX product_variant_ref ON product_variants(manufacturer,manufacturer_ref);
    CREATE TABLE product_variant_attributes(
        variant_id INTEGER NOT NULL REFERENCES product_variants(id), attribute_key TEXT NOT NULL,
        text_value TEXT, number_value INTEGER CHECK(number_value>0),
        PRIMARY KEY(variant_id,attribute_key), CHECK((text_value IS NULL)<>(number_value IS NULL))
    );
    ALTER TABLE stock_items ADD COLUMN variant_id INTEGER REFERENCES product_variants(id);
    CREATE INDEX stock_item_variant ON stock_items(variant_id);
    CREATE TABLE product_sources(
        id INTEGER PRIMARY KEY, variant_id INTEGER NOT NULL REFERENCES product_variants(id),
        source_kind TEXT NOT NULL, record_id TEXT NOT NULL DEFAULT '', source_url TEXT NOT NULL DEFAULT '',
        retrieved_at TEXT NOT NULL, reuse_note TEXT NOT NULL DEFAULT '',
        confirmed INTEGER NOT NULL DEFAULT 0 CHECK(confirmed IN (0,1))
    );")
}
pub(super) fn migrate_cad_mapping(c:&Connection)->rusqlite::Result<()>{
    c.execute_batch("CREATE TABLE cad_stock_mappings(
        id INTEGER PRIMARY KEY,
        catalogue_sha256 TEXT NOT NULL CHECK(length(catalogue_sha256)=64),
        work_code TEXT NOT NULL, material_code TEXT NOT NULL,
        stock_item_id INTEGER NOT NULL REFERENCES stock_items(id),
        variant_id INTEGER NOT NULL REFERENCES product_variants(id),
        reviewed_by INTEGER NOT NULL REFERENCES accounts(id),
        evidence TEXT NOT NULL,
        reviewed_at TEXT NOT NULL DEFAULT(datetime('now')),
        UNIQUE(catalogue_sha256,work_code,material_code,stock_item_id)
    );")
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CadStockChoice{pub item:i64,pub label:String}
impl std::fmt::Display for CadStockChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}
pub(crate) fn cad_stock_choices(path:&Path,actor:&Account)->Result<Vec<CadStockChoice>,String>{
    let c=super::open(path).map_err(|e|e.to_string())?;admin(&c,actor)?;
    let mut q=c.prepare("SELECT i.id,i.name,i.unit FROM stock_items i JOIN product_variants v ON v.id=i.variant_id WHERE v.active=1 ORDER BY i.name,i.id").map_err(|e|e.to_string())?;
    let rows=q.query_map([],|r|Ok(CadStockChoice{item:r.get(0)?,label:format!("{} · {} (# {})",r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(0)?)})).map_err(|e|e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())
}
pub(crate) fn save_cad_stock_mapping(path:&Path,actor:&Account,bytes:&[u8],work:&str,material:&str,item:i64,evidence:&str)->Result<(),String>{
    use crate::integrations::catalogue::inventory_mapping as m;
    let snapshot=m::imported_snapshot(bytes)?;
    let key=m::TechnicalKey{provenance:snapshot.provenance().clone(),work:work.into(),material:material.into(),shade:None};
    let digest=snapshot.catalogue().revision.bytes().iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    let err=|e:rusqlite::Error|e.to_string();
    let mut c=super::open(path).map_err(err)?;let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    admin(&tx,actor)?;
    let (variant,unit)=tx.query_row("SELECT v.id,v.family,v.manufacturer,v.manufacturer_ref,i.unit FROM stock_items i JOIN product_variants v ON v.id=i.variant_id WHERE i.id=?1 AND v.active=1",[item],|r|Ok((m::ProductCandidate{variant_id:r.get(0)?,active:true,family:r.get(1)?,manufacturer:r.get(2)?,reference:r.get(3)?,shade:None},r.get::<_,String>(4)?))).map_err(err)?;
    if !family(&variant.family).is_some_and(|f|f.units.contains(&unit.as_str())){return Err("Unité de stock incompatible.".into());}
    m::record_review(key,&snapshot,&variant,m::Review{actor_id:actor.id,evidence:evidence.trim().into()}).map_err(|e|format!("Correspondance refusée : {e:?}."))?;
    let changed=tx.execute("INSERT OR IGNORE INTO cad_stock_mappings(catalogue_sha256,work_code,material_code,stock_item_id,variant_id,reviewed_by,evidence) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![digest,work,material,item,variant.variant_id,actor.id,evidence.trim()]).map_err(err)?;
    if changed==0{return Err("Correspondance déjà enregistrée pour cette révision.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Correspondance CAO / stock',?2)",params![actor.username,format!("{work}/{material} → article #{item}, SHA-256 {digest}")]).map_err(err)?;
    tx.commit().map_err(err)
}
pub(crate) fn cad_mapping_labels(path:&Path,actor:&Account,digest:&str,work:&str,material:&str)->Result<Vec<String>,String>{
    let err=|e:rusqlite::Error|e.to_string();
    let c=super::open(path).map_err(err)?;admin(&c,actor)?;
    let mut q=c.prepare("SELECT i.name,i.id,CASE WHEN v.active=1 AND i.variant_id=m.variant_id THEN 'à sélectionner manuellement' ELSE 'à revoir' END FROM cad_stock_mappings m JOIN stock_items i ON i.id=m.stock_item_id JOIN product_variants v ON v.id=m.variant_id WHERE m.catalogue_sha256=?1 AND m.work_code=?2 AND m.material_code=?3 ORDER BY i.name,i.id").map_err(err)?;
    let rows=q.query_map(params![digest,work,material],|r|Ok(format!("{} (# {}) · {}",r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?))).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CadRecipeCandidate{pub mapping_id:i64,pub item:i64,pub label:String}
pub(crate) fn cad_recipe_candidates(path:&Path,actor:&Account,query:&str)->Result<Vec<CadRecipeCandidate>,String>{
    let c=super::open(path).map_err(|e|e.to_string())?;admin(&c,actor)?;
    if query.trim().is_empty(){return Ok(vec![]);}
    let mut q=c.prepare("SELECT m.id,i.id,i.name,i.unit,m.work_code,m.material_code,m.catalogue_sha256,v.family FROM cad_stock_mappings m JOIN stock_items i ON i.id=m.stock_item_id JOIN product_variants v ON v.id=m.variant_id AND v.id=i.variant_id WHERE v.active=1 AND instr(lower(i.name||' '||m.work_code||' '||m.material_code),lower(?1))>0 ORDER BY m.id DESC LIMIT 50").map_err(|e|e.to_string())?;
    let rows=q.query_map([query.trim()],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,String>(5)?,r.get::<_,String>(6)?,r.get::<_,String>(7)?))).map_err(|e|e.to_string())?;
    let mut result=Vec::new();
    for row in rows{
        let (mapping_id,item,name,unit,work,material,digest,key)=row.map_err(|e|e.to_string())?;
        if family(&key).is_some_and(|f|f.units.contains(&unit.as_str())){
            result.push(CadRecipeCandidate{mapping_id,item,label:format!("{name} · {unit} · {work} / {material} · SHA-256 {}",digest.get(..12).unwrap_or(&digest))});
        }
    }
    Ok(result)
}
pub(crate) fn cad_recipe_candidate_valid(path:&Path,actor:&Account,mapping_id:i64,item:i64)->Result<bool,String>{
    let c=super::open(path).map_err(|e|e.to_string())?;admin(&c,actor)?;
    cad_recipe_candidate_valid_on(&c,mapping_id,item)
}
pub(super) fn cad_recipe_candidate_valid_on(c:&Connection,mapping_id:i64,item:i64)->Result<bool,String>{
    let value=c.query_row("SELECT v.family,i.unit FROM cad_stock_mappings m JOIN stock_items i ON i.id=m.stock_item_id JOIN product_variants v ON v.id=m.variant_id AND v.id=i.variant_id WHERE m.id=?1 AND i.id=?2 AND v.active=1",params![mapping_id,item],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional().map_err(|e|e.to_string())?;
    Ok(value.is_some_and(|(key,unit)|family(&key).is_some_and(|f|f.units.contains(&unit.as_str()))))
}
fn admin(c:&Connection, actor:&Account) -> Result<(),String> {
    if actor.role != Role::Admin || !c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())? { return Err("Accès refusé.".into()); }
    Ok(())
}
pub fn create_product_variant(path:&Path, actor:&Account, d:&ProductDraft<'_>) -> Result<i64,String> {
    validate_product(d)?;
    let err=|e:rusqlite::Error|e.to_string();
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    admin(&tx,actor)?;
    let id=insert_variant(&tx,actor,d)?;
    tx.commit().map_err(err)?;
    Ok(id)
}
pub(super) fn insert_variant(tx:&Connection,actor:&Account,d:&ProductDraft<'_>)->Result<i64,String>{
    validate_product(d)?;
    let err=|e:rusqlite::Error|e.to_string();
    tx.execute("INSERT INTO product_variants(family,name,manufacturer,brand,product_line,manufacturer_ref) VALUES(?1,?2,?3,?4,?5,?6)",params![d.family,d.name.trim(),d.manufacturer.trim(),d.brand.trim(),d.line.trim(),d.reference.trim()]).map_err(err)?;
    let id=tx.last_insert_rowid();
    for (key,value) in d.attributes {
        let (text,number)=match value { AttributeValue::Text(s)=>(Some(s.as_str()),None), AttributeValue::Number(n)=>(None,Some(*n)) };
        tx.execute("INSERT INTO product_variant_attributes(variant_id,attribute_key,text_value,number_value) VALUES(?1,?2,?3,?4)",params![id,key,text,number]).map_err(err)?;
    }
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Produit catalogue créé',?2)",params![actor.username,id.to_string()]).map_err(err)?;
    Ok(id)
}
/// Create a distinct product and zero-balance local stock article atomically.
pub fn create_structured_stock(path:&Path,actor:&Account,d:&ProductDraft<'_>,unit:&str,threshold:i64,template:Option<&str>)->Result<i64,String>{
    create_structured_stock_with_initial(path,actor,d,unit,threshold,template,None)
}
/// A confirmed opening balance and its lot are committed with the new article.
pub fn create_structured_stock_with_initial(path:&Path,actor:&Account,d:&ProductDraft<'_>,unit:&str,threshold:i64,template:Option<&str>,initial:Option<(i64,&str,&str)>)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if let Some((quantity,batch,expiry))=initial{
        if !validate_structured_quantity(d.family,unit,quantity)||batch.trim().is_empty()||batch.chars().count()>160||!crate::date_valid(expiry){return Err("Quantité, lot ou date d’expiration invalide.".into());}
    }
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    admin(&tx,actor)?;
    let id=insert_structured_stock(&tx,actor,d,unit,threshold)?;
    if let Some(key)=template{record_template_source(&tx,id,d,key)?;}
    if let Some((quantity,batch,expiry))=initial{super::inventory::initial_stock_tx(&tx,id,quantity,batch,expiry)?;}
    tx.commit().map_err(err)?;
    Ok(id)
}
pub(super) fn insert_structured_stock(tx:&Connection,actor:&Account,d:&ProductDraft<'_>,unit:&str,threshold:i64)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if !family(d.family).is_some_and(|f|f.units.contains(&unit)) || threshold<0 || (threshold>0&&!validate_structured_quantity(d.family,unit,threshold)){return Err("Unité ou seuil incompatible.".into());}
    let id=insert_variant(tx,actor,d)?;
    let mut label=d.name.trim().to_string();
    for value in [d.manufacturer,d.reference]{if !value.trim().is_empty(){label.push_str(" · ");label.push_str(value.trim());}}
    if label.chars().count()>160{label=label.chars().take(140).collect();}
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_items WHERE name=?1 COLLATE NOCASE AND unit=?2 COLLATE NOCASE)",params![label,unit],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Article similaire déjà présent : précisez un nom distinct (teinte, moule ou référence), ou sélectionnez l’article existant.".into());}
    tx.execute("INSERT INTO stock_items(name,unit,threshold,manufacturer,variant_id) VALUES(?1,?2,?3,?4,?5)",params![label,unit,threshold,d.manufacturer.trim(),id]).map_err(err)?;
    let item=tx.last_insert_rowid();
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Article structuré créé',?2)",params![actor.username,item.to_string()]).map_err(err)?;
    Ok(item)
}
pub(super) fn record_openfda_source(tx:&Connection,item:i64,source:&crate::product_lookup::Candidate)->Result<(),String>{
    tx.execute("INSERT INTO product_sources(variant_id,source_kind,record_id,source_url,retrieved_at,reuse_note,confirmed) SELECT variant_id,?1,?2,?3,datetime(?4,'unixepoch'),?5,1 FROM stock_items WHERE id=?6",params![source.provider.label(),source.id,source.provider.url(),source.retrieved,"Public UDI identity reviewed by operator; no restricted fields retained",item]).map_err(|e|e.to_string())?;
    Ok(())
}
pub(super) fn record_template_source(tx:&Connection,item:i64,d:&ProductDraft<'_>,key:&str)->Result<(),String>{
    let t=crate::product_templates::get(key).filter(|t|t.family==d.family).ok_or("Gamme incompatible.")?;
    tx.execute("INSERT INTO product_sources(variant_id,source_kind,record_id,source_url,retrieved_at,reuse_note,confirmed) SELECT variant_id,'manufacturer_line',?1,?2,datetime('now'),'Product line suggestion; variant attributes entered by operator',1 FROM stock_items WHERE id=?3",params![key,t.source,item]).map_err(|e|e.to_string())?;Ok(())
}
pub fn product_variants(path:&Path) -> rusqlite::Result<Vec<ProductVariant>> {
    let c=super::open(path)?;
    let mut q=c.prepare("SELECT id,family,name,manufacturer,brand,product_line,manufacturer_ref FROM product_variants WHERE active=1 ORDER BY name,id")?;
    let rows=q.query_map([],|r|Ok(ProductVariant{id:r.get(0)?,family:r.get(1)?,name:r.get(2)?,manufacturer:r.get(3)?,brand:r.get(4)?,line:r.get(5)?,reference:r.get(6)?}))?;
    rows.collect()
}
pub fn product_attributes(path:&Path,id:i64) -> rusqlite::Result<Vec<(String,AttributeValue)>> {
    let c=super::open(path)?;
    let mut q=c.prepare("SELECT attribute_key,text_value,number_value FROM product_variant_attributes WHERE variant_id=?1 ORDER BY attribute_key")?;
    let rows=q.query_map([id],|r| {
        let text:Option<String>=r.get(1)?;
        let value=match text {Some(s)=>AttributeValue::Text(s),None=>AttributeValue::Number(r.get(2)?)};
        Ok((r.get(0)?,value))
    })?;
    rows.collect()
}
/// Explicit association; never changes quantities, costs, or previous receipts.
pub fn link_stock_variant(path:&Path,actor:&Account,item:i64,variant:i64)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();
    let mut c=super::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    admin(&tx,actor)?;
    let (unit,current):(String,Option<i64>)=tx.query_row("SELECT unit,variant_id FROM stock_items WHERE id=?1",[item],|r|Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
    let key:String=tx.query_row("SELECT family FROM product_variants WHERE id=?1 AND active=1",[variant],|r|r.get(0)).optional().map_err(err)?.ok_or("Produit introuvable.")?;
    if !family(&key).is_some_and(|f|f.units.contains(&unit.as_str())) || current.is_some_and(|v|v!=variant) {return Err("Unité incompatible ou association existante.".into());}
    if current.is_none(){
        tx.execute("UPDATE stock_items SET variant_id=?1 WHERE id=?2",params![variant,item]).map_err(err)?;
        tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Article associé au produit',?2)",params![actor.username,format!("{item}/{variant}")]).map_err(err)?;
    }
    tx.commit().map_err(err)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn opening_inventory_is_atomic(){
        let root=std::env::temp_dir().join(format!("novalab-opening-stock-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let path=root.join("novalab.db");
        super::super::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let admin=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let draft=ProductDraft{family:"gypsum",name:"Plâtre du laboratoire",manufacturer:"",brand:"",line:"",reference:"",attributes:&[]};
        assert!(create_structured_stock_with_initial(&path,&admin,&draft,"g",0,None,Some((2500,"", ""))).is_err());
        assert!(super::super::stock_items(&path).unwrap().is_empty());
        let id=create_structured_stock_with_initial(&path,&admin,&draft,"g",0,None,Some((2500,"INV-01",""))).unwrap();
        assert_eq!(super::super::stock_items(&path).unwrap()[0].balance,2500);
        let lot=super::super::stock_lots(&path,id).unwrap();
        assert_eq!(lot.len(),1);
        assert_eq!(super::super::stock_movements(&path,lot[0].id).unwrap()[0].reason,"Inventaire initial confirmé");
        assert!(create_structured_stock_with_initial(&path,&admin,&draft,"g",0,None,Some((1000,"INV-02",""))).is_err());
        assert_eq!(super::super::stock_items(&path).unwrap().len(),1);
        let _=std::fs::remove_dir_all(root);
    }
    #[test] fn profile_validation(){
        assert_eq!(FAMILIES.len(),16);
        assert!(validate_structured_quantity("cad_disc","disque",2000));
        assert!(!validate_structured_quantity("cad_disc","disque",125));
        assert!(validate_structured_quantity("gypsum","g",125));
        assert!(!validate_structured_quantity("gypsum","mL",1000));
        let attrs=[("shade",AttributeValue::Text("A2".into())),("diameter",AttributeValue::Number(98000))];
        let mut d=ProductDraft{family:"cad_disc",name:"Test",manufacturer:"",brand:"",line:"",reference:"001",attributes:&attrs};
        assert!(validate_product(&d).is_ok());
        d.family="gypsum"; assert!(validate_product(&d).is_err());
    }
    #[test] fn migration_keeps_legacy_stock(){
        let mut c=Connection::open_in_memory().unwrap();
        super::super::initialize_connection(&mut c).unwrap();
        super::super::synthetic_legacy(&c,44);
        c.execute_batch("INSERT INTO stock_items(id,name,unit,threshold) VALUES(81,'Legacy','g',1000);
            INSERT INTO stock_lots(id,item_id,batch,balance,unit_cost_minor) VALUES(82,81,'LOT',25000,123);
            INSERT INTO stock_movements(lot_id,delta,reason) VALUES(82,25000,'Test');
            INSERT INTO stock_barcodes(code,item_id,package_quantity) VALUES('001',81,25000);").unwrap();
        super::super::initialize_connection(&mut c).unwrap();
        super::super::initialize_connection(&mut c).unwrap();
        assert_eq!(c.query_row("SELECT version FROM schema_version",[],|r|r.get::<_,i64>(0)).unwrap(),super::super::SCHEMA_VERSION);
        assert_eq!(c.query_row("SELECT variant_id FROM stock_items WHERE id=81",[],|r|r.get::<_,Option<i64>>(0)).unwrap(),None);
        assert_eq!(c.query_row("SELECT balance,unit_cost_minor FROM stock_lots WHERE id=82",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).unwrap(),(25000,123));
        assert_eq!(c.query_row("SELECT package_quantity FROM stock_barcodes WHERE code='001'",[],|r|r.get::<_,i64>(0)).unwrap(),25000);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }
    #[test] fn repository_creation_and_link(){
        let path=std::env::temp_dir().join(format!("novalab-product-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let attrs=[("shade",AttributeValue::Text("A2".into()))];
        let mut draft=ProductDraft{family:"cad_disc",name:"Test disc",manufacturer:"Test",brand:"",line:"",reference:"001",attributes:&attrs};
        let first=create_product_variant(&path,&actor,&draft).unwrap();
        draft.reference="002";
        let second=create_product_variant(&path,&actor,&draft).unwrap();
        assert_ne!(first,second);
        assert_eq!(product_variants(&path).unwrap().len(),2);
        assert_eq!(product_attributes(&path,first).unwrap()[0].1,attrs[0].1);
        assert!(super::super::stock_items(&path).unwrap().is_empty());
        super::super::add_stock_item(&path,"Test disc","disque",0).unwrap();
        let item=super::super::stock_items(&path).unwrap()[0].id;
        link_stock_variant(&path,&actor,item,first).unwrap();
        assert!(link_stock_variant(&path,&actor,item,second).is_err());
        let mut stale=actor.clone(); stale.session_version+=1;
        assert!(create_product_variant(&path,&stale,&draft).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
