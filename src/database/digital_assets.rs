//! Central metadata registry. Physical storage/import UI will be added in subsequent 1.2 stages.
use rusqlite::{Connection,OptionalExtension,params};
use std::path::Path;
pub(super) fn migrate(c:&Connection)->rusqlite::Result<()>{
    c.execute_batch("CREATE TABLE digital_assets(
        id INTEGER PRIMARY KEY,
        storage_key TEXT NOT NULL UNIQUE CHECK(length(storage_key)=64 AND storage_key NOT GLOB '*[^0-9a-f]*'),
        original_name TEXT NOT NULL CHECK(length(original_name) BETWEEN 1 AND 255),
        bytes INTEGER NOT NULL CHECK(bytes>=0),
        sha256 TEXT NOT NULL CHECK(length(sha256)=64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
        category TEXT NOT NULL DEFAULT 'unclassified' CHECK(category IN ('unclassified','prescription','scan','cad','cam','photo','document','archive','quality','delivery','certificate','other')),
        imported_by INTEGER NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
        imported_at TEXT NOT NULL DEFAULT(datetime('now')),
        state TEXT NOT NULL DEFAULT 'staged' CHECK(state IN ('staged','ready','failed'))
    );
    CREATE INDEX digital_assets_hash ON digital_assets(sha256,bytes);
    CREATE INDEX digital_assets_state ON digital_assets(state,id);
    CREATE TABLE digital_asset_links(
        id INTEGER PRIMARY KEY,
        asset_id INTEGER NOT NULL REFERENCES digital_assets(id) ON DELETE RESTRICT,
        order_id INTEGER NOT NULL REFERENCES orders(id) ON DELETE RESTRICT,
        prosthesis_id INTEGER REFERENCES prostheses(id) ON DELETE RESTRICT,
        linked_by INTEGER NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
        linked_at TEXT NOT NULL DEFAULT(datetime('now'))
    );
    CREATE UNIQUE INDEX digital_asset_order_link ON digital_asset_links(asset_id,order_id) WHERE prosthesis_id IS NULL;
    CREATE UNIQUE INDEX digital_asset_prosthesis_link ON digital_asset_links(asset_id,prosthesis_id) WHERE prosthesis_id IS NOT NULL;
    CREATE INDEX digital_asset_links_order ON digital_asset_links(order_id,asset_id);
    CREATE TRIGGER digital_asset_link_insert BEFORE INSERT ON digital_asset_links
    BEGIN
      SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM digital_assets WHERE id=NEW.asset_id AND state='ready') THEN RAISE(ABORT,'Asset not ready') END;
      SELECT CASE WHEN NEW.prosthesis_id IS NOT NULL AND NOT EXISTS(SELECT 1 FROM prostheses WHERE id=NEW.prosthesis_id AND order_id=NEW.order_id) THEN RAISE(ABORT,'Prosthesis belongs to another order') END;
    END;
    CREATE TRIGGER digital_asset_link_update BEFORE UPDATE ON digital_asset_links
    BEGIN SELECT RAISE(ABORT,'Asset associations are immutable'); END;")
}
/// Immutable ancestry between associations, not globally between file names.
pub(super) fn migrate_revisions(c:&Connection)->rusqlite::Result<()>{
    c.execute_batch("CREATE TABLE digital_asset_revisions(
        child_link_id INTEGER PRIMARY KEY REFERENCES digital_asset_links(id) ON DELETE RESTRICT,
        parent_link_id INTEGER NOT NULL REFERENCES digital_asset_links(id) ON DELETE RESTRICT,
        CHECK(child_link_id>parent_link_id)
    );
    CREATE INDEX digital_asset_revision_parent ON digital_asset_revisions(parent_link_id);
    CREATE TRIGGER digital_asset_revision_scope BEFORE INSERT ON digital_asset_revisions
    BEGIN
        SELECT CASE WHEN NOT EXISTS(
            SELECT 1 FROM digital_asset_links p JOIN digital_asset_links n
            ON p.order_id=n.order_id AND p.prosthesis_id IS n.prosthesis_id
            JOIN digital_assets pa ON pa.id=p.asset_id
            JOIN digital_assets na ON na.id=n.asset_id
            WHERE p.id=NEW.parent_link_id AND n.id=NEW.child_link_id
            AND p.asset_id<>n.asset_id AND pa.state='ready' AND na.state='ready'
            AND pa.category=na.category AND (pa.bytes<>na.bytes OR pa.sha256<>na.sha256)
        ) THEN RAISE(ABORT,'Invalid revision ancestry') END;
    END;
    CREATE TRIGGER digital_asset_revision_no_update BEFORE UPDATE ON digital_asset_revisions
    BEGIN SELECT RAISE(ABORT,'Revision ancestry is immutable'); END;
    CREATE TRIGGER digital_asset_revision_no_delete BEFORE DELETE ON digital_asset_revisions
    BEGIN SELECT RAISE(ABORT,'Revision ancestry is immutable'); END;")
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum AssetCategory{Unclassified,Prescription,Scan,Cad,Cam,Photo,Document,Archive,Quality,Delivery,Certificate,Other}
impl AssetCategory{
    pub fn key(self)->&'static str{match self{
        Self::Unclassified=>"unclassified",Self::Prescription=>"prescription",Self::Scan=>"scan",Self::Cad=>"cad",Self::Cam=>"cam",Self::Photo=>"photo",Self::Document=>"document",Self::Archive=>"archive",Self::Quality=>"quality",Self::Delivery=>"delivery",Self::Certificate=>"certificate",Self::Other=>"other"}}
    pub const ALL:[Self;12]=[Self::Unclassified,Self::Prescription,Self::Scan,Self::Cad,Self::Cam,Self::Photo,Self::Document,Self::Archive,Self::Quality,Self::Delivery,Self::Certificate,Self::Other];
    /// Editable format-based suggestions, not proof of clinical role.
    pub fn suggested(name:&str)->Self{crate::integrations::import_policy::suggested(name)}
}
#[derive(Debug,Clone)]
pub struct DigitalAsset{pub id:i64,pub storage_key:String,pub original_name:String,pub bytes:i64,pub sha256:String,pub category:String,pub state:String,pub imported_at:String}
fn error(e:rusqlite::Error)->String{e.to_string()}
fn digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))}
fn authorize(c:&Connection,actor:&crate::auth::Account)->Result<(),String>{
    let active:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND session_version=?2 AND role=?3)",params![actor.id,actor.session_version,actor.role.key()],|r|r.get(0)).map_err(error)?;
    if active{Ok(())}else{Err("Session indisponible.".into())}
}
/// Reserve metadata before copying. The caller must publish bytes and verify them
/// before transitioning to ready; staged records never appear in the inbox.
pub(crate) fn stage_asset(db:&Path,actor:&crate::auth::Account,key:&str,name:&str,bytes:u64,hash:&str,category:AssetCategory,allow_duplicate:bool)->Result<i64,String>{
    if !digest(key)||!digest(hash)||name.is_empty()||name.chars().count()>255||name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'))||matches!(name,"."|"..")||bytes>i64::MAX as u64{return Err("Métadonnées de fichier invalides.".into());}
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    if !allow_duplicate && visible_duplicate(&tx,actor,bytes,hash)?{return Err(DUPLICATE_MESSAGE.into());}
    tx.execute("INSERT INTO digital_assets(storage_key,original_name,bytes,sha256,category,imported_by) VALUES(?1,?2,?3,?4,?5,?6)",params![key,name,bytes as i64,hash,category.key(),actor.id]).map_err(error)?;
    let id=tx.last_insert_rowid();tx.commit().map_err(error)?;Ok(id)
}
/// Administrators see the shared inbox; other accounts see only their own unassociated imports.
/// Resolve only a currently visible, unassociated asset.
pub(crate) fn inbox_payload(db:&Path,actor:&crate::auth::Account,asset:i64)->Result<(String,String,u64,String),String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    c.query_row("SELECT storage_key,original_name,bytes,sha256 FROM digital_assets a WHERE id=?1 AND state='ready' AND discarded_at IS NULL AND NOT EXISTS(SELECT 1 FROM digital_asset_links l WHERE l.asset_id=a.id) AND (?2 OR imported_by=?3)",params![asset,actor.role==crate::auth::Role::Admin,actor.id],|r|Ok((r.get(0)?,r.get(1)?,r.get::<_,i64>(2)? as u64,r.get(3)?))).map_err(error)
}
pub(crate) fn digital_inbox(db:&Path,actor:&crate::auth::Account)->Result<Vec<DigitalAsset>,String>{
    digital_inbox_page(db,actor,"",None,0,500).map(|(rows,_)|rows)
}
pub(crate) fn digital_inbox_page(db:&Path,actor:&crate::auth::Account,search:&str,category:Option<AssetCategory>,offset:usize,limit:usize)->Result<(Vec<DigitalAsset>,usize),String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    let pattern=search.trim().to_lowercase();let category=category.map(|c|c.key());
    let condition=" FROM digital_assets a WHERE state='ready' AND discarded_at IS NULL AND NOT EXISTS(SELECT 1 FROM digital_asset_links l WHERE l.asset_id=a.id) AND instr(lower(original_name),?1)>0 AND (?2 IS NULL OR category=?2) AND (?3 OR imported_by=?4)";
    let admin=actor.role==crate::auth::Role::Admin;
    let total:i64=c.query_row(&format!("SELECT COUNT(*){condition}"),params![pattern,category,admin,actor.id],|r|r.get(0)).map_err(error)?;
    let mut q=c.prepare(&format!("SELECT id,storage_key,original_name,bytes,sha256,category,state,imported_at{condition} ORDER BY id DESC LIMIT ?5 OFFSET ?6")).map_err(error)?;
    let rows=q.query_map(params![pattern,category,admin,actor.id,limit.clamp(1,500) as i64,offset.min(i64::MAX as usize) as i64],|r|Ok(DigitalAsset{id:r.get(0)?,storage_key:r.get(1)?,original_name:r.get(2)?,bytes:r.get(3)?,sha256:r.get(4)?,category:r.get(5)?,state:r.get(6)?,imported_at:r.get(7)?})).map_err(error)?;
    Ok((rows.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?,total as usize))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn registry_constraints_and_explicit_links(){
        let mut c=Connection::open_in_memory().unwrap();super::super::initialize_connection(&mut c).unwrap();
        c.execute_batch("INSERT INTO accounts(id,username,password_hash,role) VALUES(1,'test','fixture','admin');
        INSERT INTO dentists(id,name) VALUES(1,'Fixture');
        INSERT INTO orders(id,reference,dentist_id,received_on) VALUES(1,'A',1,'2026-01-01'),(2,'B',1,'2026-01-01');
        INSERT INTO prostheses(id,order_id,kind) VALUES(1,1,'Couronne');").unwrap();
        let key="a".repeat(64);let hash="b".repeat(64);
        c.execute("INSERT INTO digital_assets(id,storage_key,original_name,bytes,sha256,imported_by) VALUES(1,?1,'model.stl',10,?2,1)",params![key,hash]).unwrap();
        assert!(c.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(1,1,1,1)",[]).is_err());
        c.execute("UPDATE digital_assets SET state='ready' WHERE id=1",[]).unwrap();
        assert!(c.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(1,2,1,1)",[]).is_err());
        c.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(1,1,1,1)",[]).unwrap();
        assert!(c.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(1,1,1,1)",[]).is_err());
        // Same order/prosthesis and distinct content are mandatory; ancestry is append-only.
        c.execute("INSERT INTO digital_assets(id,storage_key,original_name,bytes,sha256,imported_by,state) VALUES(2,?1,'revision.stl',11,?2,1,'ready')",params!["c".repeat(64),"d".repeat(64)]).unwrap();
        c.execute("INSERT INTO digital_asset_links(id,asset_id,order_id,prosthesis_id,linked_by) VALUES(2,2,2,NULL,1),(3,2,1,1,1)",[]).unwrap();
        assert!(c.execute("INSERT INTO digital_asset_revisions VALUES(2,1)",[]).is_err());
        c.execute("INSERT INTO digital_asset_revisions VALUES(3,1)",[]).unwrap();
        assert_eq!(revision_children(&c,1,1).unwrap(),vec![3]);
        assert!(revision_duplicate(&c,1,Some(1),11,&"d".repeat(64)).unwrap());
        assert!(!revision_duplicate(&c,1,None,11,&"d".repeat(64)).unwrap());
        assert!(!revision_duplicate(&c,2,None,10,&"b".repeat(64)).unwrap());
        assert!(c.execute("INSERT INTO digital_asset_revisions VALUES(1,3)",[]).is_err());
        assert!(c.execute("UPDATE digital_asset_revisions SET parent_link_id=2 WHERE child_link_id=3",[]).is_err());
        assert!(c.execute("DELETE FROM digital_asset_revisions WHERE child_link_id=3",[]).is_err());
        assert!(c.execute("DELETE FROM digital_asset_links WHERE id=1",[]).is_err());
        assert_eq!(AssetCategory::suggested("model.STL"),AssetCategory::Scan);
        assert_eq!(AssetCategory::suggested("invoice.PDF"),AssetCategory::Document);
    }
}

pub(crate) fn finish_asset(db:&Path,actor:&crate::auth::Account,id:i64,key:&str)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    if tx.execute("UPDATE digital_assets SET state='ready' WHERE id=?1 AND storage_key=?2 AND imported_by=?3 AND state='staged'",params![id,key,actor.id]).map_err(error)?!=1{return Err("Import non disponible.".into());}
    tx.commit().map_err(error)
}

impl std::fmt::Display for AssetCategory{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self{
        Self::Unclassified=>"À classer",Self::Prescription=>"Prescription",Self::Scan=>"Scan",Self::Cad=>"Conception CAD",Self::Cam=>"Fabrication CAM",Self::Photo=>"Photo",Self::Document=>"Document",Self::Archive=>"Archive",Self::Quality=>"Contrôle qualité",Self::Delivery=>"Livraison",Self::Certificate=>"Certificat",Self::Other=>"Autre"})}
}

impl AssetCategory{
    pub fn from_key(key:&str)->Option<Self>{Self::ALL.into_iter().find(|c|c.key()==key)}
}
pub(crate) fn classify_inbox_asset(db:&Path,actor:&crate::auth::Account,id:i64,category:AssetCategory)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    if tx.execute("UPDATE digital_assets SET category=?2 WHERE id=?1 AND state='ready' AND discarded_at IS NULL AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=?1) AND (?3 OR imported_by=?4)",params![id,category.key(),actor.role==crate::auth::Role::Admin,actor.id]).map_err(error)?!=1{return Err("Fichier indisponible.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Classement numérique',?2)",params![actor.username,format!("fichier #{id} : {}",category.key())]).map_err(error)?;
    tx.commit().map_err(error)
}

pub(crate) fn discard_inbox_asset(db:&Path,actor:&crate::auth::Account,id:i64)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    let updated=tx.execute("UPDATE digital_assets SET discarded_at=datetime('now') WHERE id=?1 AND state='ready' AND discarded_at IS NULL AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=?1) AND (?2 OR imported_by=?3)",params![id,actor.role==crate::auth::Role::Admin,actor.id]).map_err(error)?;
    if updated!=1{return Err("Fichier indisponible ou déjà associé.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Fichier écarté de À classer',?2)",params![actor.username,format!("fichier #{id}")]).map_err(error)?;
    tx.commit().map_err(error)
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AssetTarget{pub order:i64,pub prosthesis:Option<i64>,pub label:String}
impl std::fmt::Display for AssetTarget{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}
fn search_fold(value:&str)->String{
    use unicode_normalization::{UnicodeNormalization,char::is_combining_mark};
    value.nfkd().filter(|c|!is_combining_mark(*c)).flat_map(char::to_lowercase)
        .collect::<String>().replace('œ',"oe").replace('æ',"ae").replace('ß',"ss")
}
fn compact_search(value:&str)->String{value.chars().filter(|c|c.is_alphanumeric()).collect()}
struct DestinationQuery{folded:String,compact:String,terms:Vec<(String,bool)>}
impl DestinationQuery{
    fn new(query:&str)->Self{
        let folded=search_fold(query.trim());
        let compact=compact_search(&folded);
        let terms=folded.split_whitespace().map(|term|{
            let fdi=term.len()==2&&term.parse::<u8>().is_ok_and(|n|(11..=48).contains(&n)&&n%10>=1&&n%10<=8);
            (term.to_owned(),fdi)
        }).collect();
        Self{folded,compact,terms}
    }
    fn score(&self,reference:&str,identity:&str,description:&str,teeth:&str)->i64{
        // Recent destinations need no Unicode normalization per candidate.
        if self.folded.is_empty(){return 0;}
        if self.terms.len()>12||self.compact.is_empty(){return -1;}
        let reference=search_fold(reference);
        if self.compact==compact_search(&reference){return 100;}
        let identity=search_fold(identity);let description=search_fold(description);
        for (term,fdi) in &self.terms{
            let dental=if *fdi{teeth.split(|c:char|!c.is_ascii_digit()).any(|n|n==term)}else{description.contains(term.as_str())};
            let ordinary=if *fdi{reference.split(|c:char|!c.is_alphanumeric()).any(|t|t==term)||identity.split(|c:char|!c.is_alphanumeric()).any(|t|t==term)}else{reference.contains(term.as_str())||identity.contains(term.as_str())};
            if !ordinary&&!dental{return -1;}
        }
        if identity.split('|').any(|v|v.trim()==self.folded){50}else{0}
    }
}
#[cfg(test)]
fn search_score(query:&str,reference:&str,identity:&str,description:&str,teeth:&str)->i64{
    DestinationQuery::new(query).score(reference,identity,description,teeth)
}
pub(crate) fn asset_targets(db:&Path,actor:&crate::auth::Account,query:&str)->Result<Vec<AssetTarget>,String>{
    asset_target_page(db,actor,query,0).map(|p|p.0)
}
pub(crate) fn asset_target_page(db:&Path,actor:&crate::auth::Account,query:&str,page:usize)->Result<(Vec<AssetTarget>,bool),String>{
    if query.chars().count()>120{return Err("Recherche limitée à 120 caractères.".into());}
    let query_plan=DestinationQuery::new(query);
    if query_plan.terms.len()>12{return Err("Recherche limitée à 12 termes.".into());}
    if !query_plan.folded.is_empty()&&query_plan.compact.is_empty(){return Err("Saisissez un nom, une référence ou une dent FDI.".into());}
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    c.create_scalar_function("target_score",5,rusqlite::functions::FunctionFlags::SQLITE_UTF8|rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,move |ctx|{
        Ok(query_plan.score(&ctx.get::<String>(1)?,&ctx.get::<String>(2)?,&ctx.get::<String>(3)?,&ctx.get::<String>(4)?))
    }).map_err(error)?;
    let registry=matches!(actor.role,crate::auth::Role::Admin|crate::auth::Role::Secretary);
    let mut statement=c.prepare("WITH candidates AS (
        SELECT o.id AS oid,p.id AS pid,o.reference,d.name AS dentist,
        CASE WHEN ?2 THEN COALESCE(NULLIF(patient.name,''),o.patient_ref) ELSE o.patient_ref END AS patient,
        d.name||'|'||d.practice||'|'||o.patient_ref||CASE WHEN ?2 THEN '|'||COALESCE(patient.name,'')||'|'||COALESCE((SELECT group_concat(reference,'|') FROM patient_aliases WHERE patient_id=o.patient_id AND dentist_id=o.dentist_id),'') ELSE '' END AS identity,
        COALESCE(p.kind,'') AS kind,COALESCE(p.material,'') AS material,COALESCE(p.tooth_numbers,'') AS teeth
        FROM orders o JOIN dentists d ON d.id=o.dentist_id LEFT JOIN patients patient ON patient.id=o.patient_id LEFT JOIN prostheses p ON p.order_id=o.id WHERE o.cancelled=0
    ) , destinations AS (
        SELECT * FROM candidates UNION ALL
        SELECT oid,NULL,reference,dentist,patient,identity,'Commande entière','', '' FROM candidates WHERE pid IS NOT NULL GROUP BY oid HAVING count(*)>1
    ), ranked AS MATERIALIZED (SELECT *,target_score(?1,reference,identity,kind||' '||material,teeth) AS score FROM destinations)
    SELECT oid,pid,reference,dentist,patient,kind,material,teeth FROM ranked WHERE score>=0 ORDER BY max(score) OVER (PARTITION BY oid) DESC,oid DESC,pid LIMIT 21 OFFSET ?3").map_err(error)?;
    let offset=page.checked_mul(20).and_then(|v|i64::try_from(v).ok()).ok_or("Page incorrecte")?;
    let rows=statement.query_map(params![query,registry,offset],|r|{
        let patient:String=r.get(4)?;let kind:String=r.get(5)?;let material:String=r.get(6)?;let teeth:String=r.get(7)?;
        Ok(AssetTarget{order:r.get(0)?,prosthesis:r.get(1)?,label:format!("{} · {}\n{} · {}\n{} · {} · FDI {}",r.get::<_,String>(2)?,r.get::<_,String>(3)?,if patient.is_empty(){"Patient non renseigné"}else{&patient},kind,material,if r.get::<_,Option<i64>>(1)?.is_none(){"Commande entière"}else{"Prothèse"},crate::dental_catalogue::format_fdi(&teeth))})
    }).map_err(error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?;
    let more=rows.len()>20;Ok((rows.into_iter().take(20).collect(),more))
}
pub(crate) fn link_inbox_asset(db:&Path,actor:&crate::auth::Account,asset:i64,target:&AssetTarget)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    require_order_access(&tx,actor,target.order)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND cancelled=0)",[target.order],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Commande indisponible.".into());}
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM digital_assets WHERE id=?1 AND state='ready' AND discarded_at IS NULL AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=?1) AND (?2 OR imported_by=?3))",params![asset,actor.role==crate::auth::Role::Admin,actor.id],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Fichier indisponible.".into());}
    tx.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(?1,?2,?3,?4)",params![asset,target.order,target.prosthesis,actor.id]).map_err(error)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Association numérique',?2)",params![actor.username,format!("fichier #{asset}, commande #{}, prothèse {:?}",target.order,target.prosthesis)]).map_err(error)?;
    tx.commit().map_err(error)
}
/// Retry an explicitly reviewed import target without copying identical bytes
/// twice. The exact order/prosthesis pair is part of the idempotency key.
pub(crate) fn link_existing_target_import(db:&Path,actor:&crate::auth::Account,target:&AssetTarget,bytes:u64,digest:&str,category:AssetCategory)->Result<Option<i64>,String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;require_order_access(&tx,actor,target.order)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND cancelled=0)",[target.order],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Commande indisponible.".into());}
    if let Some(prosthesis)=target.prosthesis{if !tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses WHERE id=?1 AND order_id=?2)",params![prosthesis,target.order],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Prothèse indisponible.".into());}}
    let linked:Option<i64>=tx.query_row("SELECT a.id FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND l.prosthesis_id IS ?2 AND a.state='ready' AND a.bytes=?3 AND a.sha256=?4 ORDER BY a.id LIMIT 1",params![target.order,target.prosthesis,bytes as i64,digest],|r|r.get(0)).optional().map_err(error)?;
    if let Some(id)=linked{tx.commit().map_err(error)?;return Ok(Some(id));}
    let existing:Option<i64>=tx.query_row("SELECT id FROM digital_assets a WHERE state='ready' AND discarded_at IS NULL AND imported_by=?1 AND bytes=?2 AND sha256=?3 AND NOT EXISTS(SELECT 1 FROM digital_asset_links l WHERE l.asset_id=a.id) ORDER BY id LIMIT 1",params![actor.id,bytes as i64,digest],|r|r.get(0)).optional().map_err(error)?;
    let Some(asset)=existing else{tx.commit().map_err(error)?;return Ok(None);};
    tx.execute("UPDATE digital_assets SET category=?1 WHERE id=?2 AND state='ready'",params![category.key(),asset]).map_err(error)?;
    tx.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(?1,?2,?3,?4)",params![asset,target.order,target.prosthesis,actor.id]).map_err(error)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Reprise import revu',?2)",params![actor.username,format!("fichier #{asset}, commande #{}, prothèse {:?}",target.order,target.prosthesis)]).map_err(error)?;
    tx.commit().map_err(error)?;Ok(Some(asset))
}
/// Direct import binds a newly verified asset to the exact selected order.
pub(crate) fn link_order_import(db:&Path,actor:&crate::auth::Account,asset:i64,order:i64,reference:&str)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;require_order_access(&tx,actor,order)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND reference=?2 AND cancelled=0)",params![order,reference],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Commande modifiée ou indisponible.".into());}
    let (size,digest):(i64,String)=tx.query_row("SELECT bytes,sha256 FROM digital_assets a WHERE id=?1 AND state='ready' AND imported_by=?2 AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=a.id)",params![asset,actor.id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(error)?;
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND a.state='ready' AND a.bytes=?2 AND a.sha256=?3)",params![order,size,digest],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Ce contenu est déjà associé à la commande.".into());}
    tx.execute("INSERT INTO digital_asset_links(asset_id,order_id,linked_by) VALUES(?1,?2,?3)",params![asset,order,actor.id]).map_err(error)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Import direct commande',?2)",params![actor.username,format!("fichier #{asset}, commande #{order}")]).map_err(error)?;
    tx.commit().map_err(error)
}
/// Reuse an already verified inbox asset after a previous order-link failure.
/// The update, order check, and association share one immediate transaction.
pub(crate) fn link_existing_order_import(
    db:&Path,
    actor:&crate::auth::Account,
    order:i64,
    reference:&str,
    bytes:u64,
    digest:&str,
    category:AssetCategory,
)->Result<Option<i64>,String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;
    require_order_access(&tx,actor,order)?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND reference=?2 AND cancelled=0)",
        params![order,reference],|r|r.get::<_,bool>(0)
    ).map_err(error)?{
        return Err("Commande modifiée ou indisponible.".into());
    }
    let existing:Option<i64>=tx.query_row(
        "SELECT id FROM digital_assets WHERE state='ready' AND discarded_at IS NULL AND imported_by=?1 AND bytes=?2 AND sha256=?3
         AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=digital_assets.id)
         ORDER BY id LIMIT 1",
        params![actor.id,bytes as i64,digest],|r|r.get(0)
    ).optional().map_err(error)?;
    let Some(asset)=existing else {tx.commit().map_err(error)?;return Ok(None);};
    tx.execute("UPDATE digital_assets SET category=?1 WHERE id=?2 AND state='ready'",
        params![category.key(),asset]).map_err(error)?;
    tx.execute("INSERT INTO digital_asset_links(asset_id,order_id,linked_by) VALUES(?1,?2,?3)",
        params![asset,order,actor.id]).map_err(error)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Reprise import direct',?2)",
        params![actor.username,format!("fichier #{asset}, commande #{order}")]).map_err(error)?;
    tx.commit().map_err(error)?;
    Ok(Some(asset))
}

pub(crate) fn order_import_duplicate(db:&Path,actor:&crate::auth::Account,order:i64,reference:&str,bytes:u64,digest:&str)->Result<bool,String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;require_order_access(&c,actor,order)?;
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND reference=?2 AND cancelled=0)",params![order,reference],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Commande modifiée ou indisponible.".into());}
    c.query_row("SELECT EXISTS(SELECT 1 FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND a.state='ready' AND a.bytes=?2 AND a.sha256=?3)",params![order,bytes as i64,digest],|r|r.get(0)).map_err(error)
}
/// Snapshot the exact direct descendants of an unambiguous association.
fn revision_children(c:&Connection,order:i64,asset:i64)->Result<Vec<i64>,String>{
    let mut q=c.prepare("SELECT id FROM digital_asset_links WHERE order_id=?1 AND asset_id=?2 LIMIT 2").map_err(error)?;
    let parents=q.query_map(params![order,asset],|r|r.get::<_,i64>(0)).map_err(error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?;
    let [parent]=parents.as_slice()else{return Err("Association d’origine ambiguë ou indisponible.".into());};
    let mut q=c.prepare("SELECT child_link_id FROM digital_asset_revisions WHERE parent_link_id=?1 ORDER BY child_link_id").map_err(error)?;
    let rows=q.query_map([parent],|r|r.get::<_,i64>(0)).map_err(error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(error)
}
pub(crate) fn reviewed_revision_children(db:&Path,actor:&crate::auth::Account,order:i64,asset:i64)->Result<Vec<i64>,String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;require_order_access(&c,actor,order)?;
    revision_children(&c,order,asset)
}
/// Compare only within the exact order/prosthesis association. Do not expose
/// duplicate information from unrelated orders or other users' inboxes.
fn revision_duplicate(c:&Connection,order:i64,prosthesis:Option<i64>,bytes:u64,digest:&str)->Result<bool,String>{
    c.query_row("SELECT EXISTS(SELECT 1 FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND l.prosthesis_id IS ?2 AND a.state='ready' AND a.bytes=?3 AND a.sha256=?4)",params![order,prosthesis,bytes as i64,digest],|r|r.get(0)).map_err(error)
}
pub(crate) fn linked_revision_duplicate(db:&Path,actor:&crate::auth::Account,order:i64,previous:i64,bytes:u64,digest:&str)->Result<bool,String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;require_order_access(&c,actor,order)?;
    let mut q=c.prepare("SELECT l.prosthesis_id FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND l.asset_id=?2 AND a.state='ready' LIMIT 2").map_err(error)?;
    let targets=q.query_map(params![order,previous],|r|r.get::<_,Option<i64>>(0)).map_err(error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?;
    let [prosthesis]=targets.as_slice()else{return Err("Association d’origine ambiguë ou indisponible.".into());};
    revision_duplicate(&c,order,*prosthesis,bytes,digest)
}
pub(crate) const REVISION_CONFLICT:&str="Les révisions associées ont changé. Comparez à nouveau avant de poursuivre.";
/// Register a separately imported, immutable revision with the same explicit association.
pub(crate) fn link_revision(db:&Path,actor:&crate::auth::Account,order:i64,previous:i64,new:i64,reviewed_children:&[i64],allow_parallel:bool)->Result<(),String>{
    let mut c=super::open(db).map_err(error)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(error)?;
    authorize(&tx,actor)?;require_order_access(&tx,actor,order)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND cancelled=0)",[order],|r|r.get::<_,bool>(0)).map_err(error)?{return Err("Commande indisponible.".into());}
    let mut q=tx.prepare("SELECT l.prosthesis_id,a.category,l.id FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id WHERE l.order_id=?1 AND l.asset_id=?2 AND a.state='ready' LIMIT 2").map_err(error)?;
    let targets=q.query_map(params![order,previous],|r|Ok((r.get::<_,Option<i64>>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).map_err(error)?.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?;
    drop(q);
    let [(prosthesis,category,parent_link)]=targets.as_slice()else{return Err("Association d’origine ambiguë ou indisponible.".into());};
    let children=revision_children(&tx,order,previous)?;
    if children!=reviewed_children||(!children.is_empty()&&!allow_parallel){return Err(REVISION_CONFLICT.into());}
    let (size,digest): (i64,String)=tx.query_row("SELECT bytes,sha256 FROM digital_assets a WHERE id=?1 AND state='ready' AND imported_by=?2 AND category=?3 AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=a.id)",params![new,actor.id,category],|r|Ok((r.get(0)?,r.get(1)?))).map_err(error)?;
    if revision_duplicate(&tx,order,*prosthesis,size as u64,&digest)?{return Err("Cette révision est déjà associée.".into());}
    tx.execute("INSERT INTO digital_asset_links(asset_id,order_id,prosthesis_id,linked_by) VALUES(?1,?2,?3,?4)",params![new,order,prosthesis,actor.id]).map_err(error)?;
    let child_link=tx.last_insert_rowid();
    tx.execute("INSERT INTO digital_asset_revisions(child_link_id,parent_link_id) VALUES(?1,?2)",params![child_link,parent_link]).map_err(error)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![actor.username,if children.is_empty(){"Révision numérique"}else{"Révision numérique parallèle"},format!("commande #{order}, fichier #{previous} → #{new}")]).map_err(error)?;
    tx.commit().map_err(error)
}
#[derive(Debug,Clone)]
pub struct LinkedAsset{pub id:i64,pub name:String,pub category:String,pub prosthesis:Option<i64>,pub bytes:i64,pub parent_asset:Option<i64>,pub child_count:i64}
pub(crate) fn linked_assets(db:&Path,actor:&crate::auth::Account,order:i64)->Result<Vec<LinkedAsset>,String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    require_order_access(&c,actor,order)?;
    let mut q=c.prepare("SELECT a.id,a.original_name,a.category,l.prosthesis_id,a.bytes,p.asset_id,(SELECT COUNT(*) FROM digital_asset_revisions child WHERE child.parent_link_id=l.id) FROM digital_asset_links l JOIN digital_assets a ON a.id=l.asset_id LEFT JOIN digital_asset_revisions r ON r.child_link_id=l.id LEFT JOIN digital_asset_links p ON p.id=r.parent_link_id WHERE l.order_id=?1 AND a.state='ready' ORDER BY l.id DESC").map_err(error)?;
    let rows=q.query_map([order],|r|Ok(LinkedAsset{id:r.get(0)?,name:r.get(1)?,category:r.get(2)?,prosthesis:r.get(3)?,bytes:r.get(4)?,parent_asset:r.get(5)?,child_count:r.get(6)?})).map_err(error)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(error)
}

pub(crate) fn linked_payload(db:&Path,actor:&crate::auth::Account,order:i64,asset:i64)->Result<(String,String,u64,String),String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    require_order_access(&c,actor,order)?;
    c.query_row("SELECT a.storage_key,a.original_name,a.bytes,a.sha256 FROM digital_assets a WHERE a.id=?1 AND a.state='ready' AND EXISTS(SELECT 1 FROM digital_asset_links l WHERE l.asset_id=a.id AND l.order_id=?2)",params![asset,order],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)? as u64,r.get::<_,String>(3)?))).map_err(error)
}

fn require_order_access(c:&Connection,actor:&crate::auth::Account,order:i64)->Result<(),String>{
    // Existing Orders/Production access is laboratory-wide, not personnel-assignment
    // scoped. Preserve that policy; technicians cannot retrieve cancelled cases.
    let permitted:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1 AND (cancelled=0 OR ?2))",params![order,actor.role!=crate::auth::Role::Technician],|r|r.get(0)).map_err(error)?;
    if permitted{Ok(())}else{Err("Commande indisponible.".into())}
}

pub(crate) const DUPLICATE_MESSAGE:&str="Contenu identique déjà présent dans votre boîte numérique. Retirez cet élément ou autorisez explicitement une copie distincte.";
fn visible_duplicate(c:&Connection,actor:&crate::auth::Account,bytes:u64,hash:&str)->Result<bool,String>{
    c.query_row("SELECT EXISTS(SELECT 1 FROM digital_assets a WHERE a.sha256=?1 AND a.bytes=?2 AND a.state='ready' AND (?3 OR a.imported_by=?4) AND NOT EXISTS(SELECT 1 FROM digital_asset_links l WHERE l.asset_id=a.id))",params![hash,bytes as i64,actor.role==crate::auth::Role::Admin,actor.id],|r|r.get(0)).map_err(error)
}
pub(crate) fn check_duplicate(db:&Path,actor:&crate::auth::Account,bytes:u64,hash:&str)->Result<(),String>{
    let c=super::open(db).map_err(error)?;authorize(&c,actor)?;
    if visible_duplicate(&c,actor,bytes,hash)?{Err(DUPLICATE_MESSAGE.into())}else{Ok(())}
}

#[cfg(test)]mod destination_search_tests{
    use super::search_score;
    #[test]fn terms_cross_fields_and_ignore_case_accents(){
        assert_eq!(search_score("MARTIN zircone","NOV-2026-001","Martín|Cabinet A","Couronne zircone","12"),0);
        assert_eq!(search_score("zircone martin","NOV-2026-001","Martín|Cabinet A","Couronne zircone","12"),0);
        assert_eq!(search_score("martin bridge","N1","Martin","Couronne zircone","12"),-1);
    }
    #[test]fn whitespace_recent_and_punctuation_are_distinct(){
        assert_eq!(search_score("   ","NOV-1","Dentiste","Zircone","12"),0);
        assert_eq!(search_score("---","","","",""),-1);
        assert_eq!(search_score("  René  ","NOV-1","René","",""),50);
        assert_eq!(search_score("a b c d e f g h i j k l m","same","a b c d e f g h i j k l m","",""),-1);
    }
    #[test]fn fdi_is_a_token_and_reference_punctuation_is_normalized(){
        assert_eq!(search_score("zircone 12","N112","Cabinet 112","zircone","112"),-1);
        assert_eq!(search_score("zircone 12","N112","Cabinet 112","zircone","12,13"),0);
        assert_eq!(search_score("NOV2026001","NOV-2026-001","","",""),100);
        assert_eq!(search_score("René","N1","Rene\u{301}","",""),50);
    }
}

#[cfg(test)]mod destination_volume_tests{
    use super::*;
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}
    #[test]
    #[ignore="Explicit volume acceptance only; records observations without a timing promise"]
    fn paginated_destinations_at_laboratory_scale(){
        for count in [1_000i64,10_000]{
            let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let fixture=Fixture(std::env::temp_dir().join(format!("novalab-search-{}-{nonce}-{count}.db",std::process::id())));
            super::super::initialize(&fixture.0).unwrap();
            {
                let mut c=super::super::open(&fixture.0).unwrap();let tx=c.transaction().unwrap();
                tx.execute_batch("INSERT INTO accounts(id,username,password_hash,role) VALUES(1,'fixture-admin','fixture','admin'); INSERT INTO dentists(id,name) VALUES(1,'Fixture cabinet');").unwrap();
                for id in 1..=count{
                    tx.execute("INSERT INTO orders(id,reference,dentist_id,received_on,patient_ref) VALUES(?1,?2,1,'2026-01-01','Fixture')",params![id,format!("NOV-{id:06}")]).unwrap();
                    tx.execute("INSERT INTO prostheses(id,order_id,kind,material,tooth_numbers) VALUES(?1,?1,'Bridge','Zircone','12 13')",[id]).unwrap();
                }
                tx.commit().unwrap();
            }
            let actor=crate::auth::current(&fixture.0,1).unwrap();
            let started=std::time::Instant::now();let mut seen=std::collections::BTreeSet::new();let mut page=0;
            loop{
                let (rows,more)=asset_target_page(&fixture.0,&actor,"zircone 12",page).unwrap();
                assert!(rows.len()<=20);assert!(!more||rows.len()==20);
                for row in rows{assert!(seen.insert((row.order,row.prosthesis)));}
                if !more{break;}page+=1;assert!(page<=(count as usize/20));
            }
            assert_eq!(seen.len(),count as usize);
            eprintln!("{count} destinations, full traversal {:?}",started.elapsed());
            assert_eq!(asset_target_page(&fixture.0,&actor,"NOV000001",0).unwrap().0[0].order,1);
        }
    }
}
