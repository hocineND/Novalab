use rusqlite::{params, Result as SqlResult, Transaction};
use std::path::Path;
use super::open;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patient {
    pub id: i64,
    pub name: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatientAlias {
    pub patient_id: i64,
    pub dentist_id: i64,
    pub dentist: String,
    pub reference: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalIdentityTarget { Patient(i64), Order(i64) }

/// Create independent patient identities from exact, nonblank dentist-scoped
/// reference keys; the old reference is never treated as a patient name.
pub(super) fn migrate(tx: &Transaction<'_>) -> SqlResult<()> {
    tx.execute_batch(
        "CREATE TABLE patients (
            id INTEGER PRIMARY KEY,
            name TEXT CHECK(name IS NULL OR length(trim(name)) BETWEEN 1 AND 200),
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE patient_aliases (
            id INTEGER PRIMARY KEY,
            patient_id INTEGER NOT NULL REFERENCES patients(id) ON DELETE RESTRICT,
            dentist_id INTEGER NOT NULL REFERENCES dentists(id) ON DELETE RESTRICT,
            reference TEXT NOT NULL CHECK(length(trim(reference))>0),
            source TEXT NOT NULL CHECK(source IN ('legacy_reference','manual')),
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(dentist_id,reference)
        );
        CREATE TABLE external_identity_mappings (
            id INTEGER PRIMARY KEY,
            source_identity BLOB NOT NULL CHECK(length(source_identity)=16),
            entity_type TEXT NOT NULL CHECK(entity_type IN ('patient','project')),
            external_key BLOB NOT NULL CHECK(length(external_key) IN (16,24)),
            patient_id INTEGER REFERENCES patients(id) ON DELETE RESTRICT,
            order_id INTEGER REFERENCES orders(id) ON DELETE RESTRICT,
            reviewed_by TEXT NOT NULL CHECK(length(trim(reviewed_by))>0),
            reviewed_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(source_identity,entity_type,external_key),
            CHECK((entity_type='patient' AND patient_id IS NOT NULL AND order_id IS NULL AND length(external_key)=24)
               OR (entity_type='project' AND patient_id IS NULL AND order_id IS NOT NULL AND length(external_key)=16))
        );
        ALTER TABLE orders ADD COLUMN patient_id INTEGER REFERENCES patients(id) ON DELETE RESTRICT;
        CREATE INDEX orders_patient ON orders(patient_id,id);
        CREATE INDEX patient_alias_patient ON patient_aliases(patient_id,dentist_id);"
    )?;

    let legacy: Vec<(i64, String)> = {
        let mut stmt = tx.prepare(
            "SELECT dentist_id,trim(patient_ref) FROM orders
             WHERE length(trim(patient_ref))>0
             GROUP BY dentist_id,trim(patient_ref)
             ORDER BY dentist_id,trim(patient_ref)"
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<SqlResult<Vec<_>>>()?;
        rows
    };
    for (dentist_id, reference) in legacy {
        // A legacy cabinet reference is an alias, not a verified patient name.
        tx.execute("INSERT INTO patients DEFAULT VALUES", [])?;
        let patient_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO patient_aliases(patient_id,dentist_id,reference,source)
             VALUES(?1,?2,?3,'legacy_reference')",
            params![patient_id, dentist_id, reference],
        )?;
    }
    tx.execute_batch(
        "UPDATE orders SET patient_id=(
            SELECT a.patient_id FROM patient_aliases a
            WHERE a.dentist_id=orders.dentist_id AND a.reference=trim(orders.patient_ref)
         ) WHERE length(trim(patient_ref))>0;"
    )?;
    Ok(())
}

pub fn load_patients(path: &Path) -> SqlResult<Vec<Patient>> {
    let c = open(path)?;
    let mut stmt = c.prepare("SELECT id,name,created_at FROM patients ORDER BY name COLLATE NOCASE,id")?;
    let rows=stmt.query_map([], |r| Ok(Patient { id:r.get(0)?, name:r.get(1)?, created_at:r.get(2)? }))?;
    rows.collect()
}

pub fn load_patient_aliases(path: &Path, patient_id: Option<i64>) -> SqlResult<Vec<PatientAlias>> {
    let c = open(path)?;
    let mut stmt = c.prepare(
        "SELECT a.patient_id,a.dentist_id,d.name,a.reference,a.source
         FROM patient_aliases a JOIN dentists d ON d.id=a.dentist_id
         WHERE (?1 IS NULL OR a.patient_id=?1)
         ORDER BY d.name COLLATE NOCASE,a.reference COLLATE NOCASE,a.id"
    )?;
    let rows=stmt.query_map([patient_id], |r| Ok(PatientAlias {
        patient_id:r.get(0)?, dentist_id:r.get(1)?, dentist:r.get(2)?,
        reference:r.get(3)?, source:r.get(4)?,
    }))?;
    rows.collect()
}

pub fn patient_for_dentist_reference(path:&Path,dentist_id:i64,reference:&str)->SqlResult<Option<i64>>{
    let reference=reference.trim();
    if reference.is_empty(){return Ok(None);}
    open(path)?.query_row(
        "SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2",
        params![dentist_id,reference],|r|r.get(0)
    ).optional()
}

fn external_key_parts(key:crate::integrations::external_identity::ExternalKey)->SqlResult<(&'static str,Vec<u8>)>{
    use crate::integrations::external_identity::EntityKey;
    let encoded=match key.entity{
        EntityKey::Patient{lab,practice,patient} if lab>0&&practice>0&&patient>0=>{
            let mut bytes=Vec::with_capacity(24);bytes.extend_from_slice(&lab.to_be_bytes());
            bytes.extend_from_slice(&practice.to_be_bytes());bytes.extend_from_slice(&patient.to_be_bytes());
            ("patient",bytes)
        }
        EntityKey::Project(guid)=>("project",guid.bytes().to_vec()),
        _=>return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(encoded)
}

/// Persist only reviewed, source-scoped patient and project identities. A
/// mapping to another local record is a conflict and is never overwritten.
pub fn save_reviewed_external_identity(path:&Path,key:crate::integrations::external_identity::ExternalKey,target:ExternalIdentityTarget,actor:&str)->SqlResult<()>{
    if actor.trim().is_empty()||actor.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    let (entity_type,external_key)=external_key_parts(key)?;
    match (entity_type,target){
        ("patient",ExternalIdentityTarget::Patient(_))|("project",ExternalIdentityTarget::Order(_))=>{},
        _=>return Err(rusqlite::Error::InvalidQuery),
    }
    let source=key.source.bytes();
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (patient_id,order_id)=match target{
        ExternalIdentityTarget::Patient(id)=>{
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",[id],|r|r.get(0))?;
            if !exists{return Err(rusqlite::Error::QueryReturnedNoRows);}(Some(id),None)
        }
        ExternalIdentityTarget::Order(id)=>{
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE id=?1)",[id],|r|r.get(0))?;
            if !exists{return Err(rusqlite::Error::QueryReturnedNoRows);}(None,Some(id))
        }
    };
    let existing:Option<(Option<i64>,Option<i64>)>=tx.query_row(
        "SELECT patient_id,order_id FROM external_identity_mappings
         WHERE source_identity=?1 AND entity_type=?2 AND external_key=?3",
        params![source.as_slice(),entity_type,external_key],|r|Ok((r.get(0)?,r.get(1)?))
    ).optional()?;
    if let Some((old_patient,old_order))=existing{
        return if old_patient==patient_id&&old_order==order_id{Ok(())}else{Err(rusqlite::Error::InvalidQuery)};
    }
    tx.execute(
        "INSERT INTO external_identity_mappings(source_identity,entity_type,external_key,patient_id,order_id,reviewed_by)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![source.as_slice(),entity_type,external_key,patient_id,order_id,actor.trim()]
    )?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Identité externe vérifiée',?2)",params![actor.trim(),format!("{entity_type}; cible {:?}",target)])?;
    tx.commit()
}

pub fn reviewed_external_identity(path:&Path,key:crate::integrations::external_identity::ExternalKey)->SqlResult<Option<ExternalIdentityTarget>>{
    let (entity_type,external_key)=external_key_parts(key)?;
    let row:Option<(Option<i64>,Option<i64>)>=open(path)?.query_row(
        "SELECT patient_id,order_id FROM external_identity_mappings
         WHERE source_identity=?1 AND entity_type=?2 AND external_key=?3",
        params![key.source.bytes().as_slice(),entity_type,external_key],|r|Ok((r.get(0)?,r.get(1)?))
    ).optional()?;
    Ok(row.and_then(|(patient,order)|patient.map(ExternalIdentityTarget::Patient).or_else(||order.map(ExternalIdentityTarget::Order))))
}

pub fn create_patient(path:&Path,name:&str,actor:&str)->SqlResult<i64>{
    let name=name.trim();
    if name.is_empty()||name.chars().count()>200||name.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute("INSERT INTO patients(name) VALUES(?1)",[name])?;
    let id=tx.last_insert_rowid();
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Patient créé',?2)",params![actor,id.to_string()])?;
    tx.commit()?;Ok(id)
}

pub fn rename_patient(path:&Path,id:i64,name:&str,actor:&str)->SqlResult<()>{
    let name=name.trim();
    if name.is_empty()||name.chars().count()>200||name.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if tx.execute("UPDATE patients SET name=?1,updated_at=datetime('now') WHERE id=?2",params![name,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Identité patient modifiée',?2)",params![actor,id.to_string()])?;
    tx.commit()
}

/// Explicitly reviewed association. Existing dentist-scoped reference aliases
/// cannot be silently reassigned to another patient.
pub fn assign_order_patient_reviewed(path:&Path,order_id:i64,patient_id:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (dentist_id,reference):(i64,String)=tx.query_row(
        "SELECT dentist_id,trim(patient_ref) FROM orders WHERE id=?1",[order_id],
        |r|Ok((r.get(0)?,r.get(1)?))
    )?;
    let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM patients WHERE id=?1)",[patient_id],|r|r.get(0))?;
    if !exists{return Err(rusqlite::Error::QueryReturnedNoRows);}
    if !reference.is_empty(){
        let existing:Option<i64>=tx.query_row(
            "SELECT patient_id FROM patient_aliases WHERE dentist_id=?1 AND reference=?2",
            params![dentist_id,reference],|r|r.get(0)
        ).optional()?;
        match existing {
            Some(id) if id!=patient_id=>return Err(rusqlite::Error::InvalidQuery),
            Some(_)=>{},
            None=>{tx.execute(
                "INSERT INTO patient_aliases(patient_id,dentist_id,reference,source) VALUES(?1,?2,?3,'manual')",
                params![patient_id,dentist_id,reference]
            )?;}
        }
    }
    if tx.execute("UPDATE orders SET patient_id=?1 WHERE id=?2",params![patient_id,order_id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Commande associée à un patient',?2)",params![actor,format!("commande {order_id}; patient {patient_id}")])?;
    tx.commit()
}

#[cfg(test)]
mod tests{
    use super::*;
    fn setup()->(std::path::PathBuf,std::path::PathBuf){
        let root=std::env::temp_dir().join(format!("novalab-patient-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();let db=root.join("novalab.db");crate::database::initialize(&db).unwrap();
        open(&db).unwrap().execute_batch("INSERT INTO dentists(id,name) VALUES(1,'Cabinet A'),(2,'Cabinet B');").unwrap();(root,db)
    }
    fn draft()->crate::database::PrescriptionDraft{crate::database::PrescriptionDraft{kind:"Couronne".into(),material:"Zircone".into(),teeth:"11".into(),..Default::default()}}
    fn order(db:&Path,reference:&str,dentist:i64,patient_ref:&str,patient_id:Option<i64>)->i64{
        crate::database::register_order_with_patient(db,reference,dentist,"2026-12-11","",patient_ref,patient_id,None,"",&[draft()],"review-test").unwrap()
    }
    #[test]
    fn one_patient_can_have_distinct_aliases_for_two_dentists(){
        let(root,db)=setup();let patient=create_patient(&db,"Patient de test","review-test").unwrap();
        let first=order(&db,"CASE-A",1,"REF-A",Some(patient));let second=order(&db,"CASE-B",2,"REF-B",Some(patient));
        assert_eq!(crate::database::load_orders(&db).unwrap().iter().filter(|o|o.id==first||o.id==second).map(|o|o.patient_id).collect::<Vec<_>>(),vec![Some(patient),Some(patient)]);
        assert_eq!(crate::database::order_reference(&db,first).unwrap(),"CASE-A");
        assert_eq!(crate::database::order_reference(&db,second).unwrap(),"CASE-B");
        let aliases=load_patient_aliases(&db,Some(patient)).unwrap();assert_eq!(aliases.len(),2);
        assert_eq!(patient_for_dentist_reference(&db,1,"REF-B").unwrap(),None);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn alias_conflict_does_not_reassign_patient_or_create_partial_order(){
        let(root,db)=setup();let first_patient=create_patient(&db,"Patient A","review-test").unwrap();
        let first=order(&db,"CASE-A",1,"REF-SHARED",Some(first_patient));
        assert!(crate::database::register_order_with_patient(&db,"CASE-B",1,"2026-12-11","","REF-SHARED",None,Some("Patient B"),"",&[draft()],"review-test").is_err());
        assert_eq!(patient_for_dentist_reference(&db,1,"REF-SHARED").unwrap(),Some(first_patient));
        assert_eq!(crate::database::order_id_by_reference(&db,"CASE-A").unwrap(),first);
        assert!(crate::database::order_id_by_reference(&db,"CASE-B").is_err());
        assert_eq!(crate::database::load_patients(&db).unwrap().len(),1);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn reviewed_project_identity_is_source_scoped_and_conflicts_are_immutable(){
        use crate::integrations::{dentaldb::DatabaseIdentity,external_identity::{EntityKey,ExternalKey,ProjectGuid}};
        let(root,db)=setup();let first=order(&db,"CASE-A",1,"",None);let second=order(&db,"CASE-B",1,"",None);
        let guid=ProjectGuid::parse("12345678-1234-5678-90ab-123456789abc").unwrap();
        let key=|source|ExternalKey{source:DatabaseIdentity::from_bytes([source;16]).unwrap(),entity:EntityKey::Project(guid)};
        save_reviewed_external_identity(&db,key(1),ExternalIdentityTarget::Order(first),"review-test").unwrap();
        save_reviewed_external_identity(&db,key(2),ExternalIdentityTarget::Order(second),"review-test").unwrap();
        assert_eq!(reviewed_external_identity(&db,key(1)).unwrap(),Some(ExternalIdentityTarget::Order(first)));
        assert!(save_reviewed_external_identity(&db,key(1),ExternalIdentityTarget::Order(second),"review-test").is_err());
        assert!(save_reviewed_external_identity(&db,key(3),ExternalIdentityTarget::Order(i64::MAX),"review-test").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

use rusqlite::OptionalExtension;
