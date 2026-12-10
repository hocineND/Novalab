//! Read-only DentalDB schema adapter. No local import, vendor SQL writes or PII output.
use rusqlite::{Connection,OpenFlags};
use std::{path::Path,time::Duration};
use super::{discovery,external_identity::{ExternalKey,EntityKey}};
mod organisations;
mod people;
mod treatments;
mod tooth_work;
mod validation;
mod import_plan;
pub use import_plan::{ImportPlan,PlanItem,Disposition,PlanBlocker,PlanCounts};
pub use validation::{Validation,CaseIssue,CaseReview,Orphans};
pub use tooth_work::{ToothWork,ToothPosition,WorkRole,MaterialParameter};
pub use treatments::{Treatment,Reference,GuidState,Parameter,RawDate};
pub use people::{PatientReference,TechnicianReference,PatientDetails};
pub use organisations::{Laboratory,Practice,Page};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { UnsafePath, Open, UnsupportedSchema, InvalidIdentity, Query, InvalidPage, InvalidRecord }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Schema { V3Candidate }
/// Store raw identity bytes, not a guessed UUID byte order. No Debug or display.
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub struct DatabaseIdentity([u8;16]);
impl DatabaseIdentity {
    pub fn from_bytes(bytes:[u8;16])->Option<Self>{if bytes==[0;16]{None}else{Some(Self(bytes))}}
    pub fn bytes(self)->[u8;16]{self.0}
}
pub struct Snapshot { conn:Connection, identity:DatabaseIdentity }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Summary {
    pub laboratories:u64,pub clients:u64,pub patients:u64,pub technicians:u64,
    pub projects:u64,pub tooth_work_rows:u64,pub missing_project_guids:u64,
    pub duplicate_guid_groups:u64,
}
// Only fixed identifiers from the observed V3 candidate schema. Require ordinary
// tables and expected primary key columns; additional vendor columns allowed.
const REQUIRED:&[(&str,&[(&str,i64)])]=&[
    ("databaseInformation",&[("id",1)]),
    ("laboratories",&[("id",1),("name",0),("language",0),("country",0),("city",0),("zip",0),("street",0)]),
    ("clients",&[("lab_id",1),("practice_id",2),("name",0),("language",0),("country",0),("city",0),("zip",0),("street",0),("email",0)]),
    ("patients",&[("lab_id",1),("practice_id",2),("patient_id",3),("fname",0),("lname",0),("dateOfBirth",0)]),
    ("technicians",&[("lab_id",1),("tech_id",2)]),
    ("Treatment",&[("treatment_id",1),("projectGUID",0),("practice_lab_id",0),("practice_pr_id",0),("patient_lab_id",0),("patient_practice_id",0),("patient_patient_id",0),("workParamInfoId",0),("tech_lab_id",0),("tech_tech_id",0),("t_date",0),("t_duedate",0),("t_Notes",0)]),
    ("ToothWork",&[("id",1),("treatment_id",0),("ToothId",0),("WorkTypeSN",0),("MaterialSN",0),("flags",0),("WorkParamsFile",0)]),
    ("TreatmentValuedParameters",&[("id",1),("treatment_id",0),("PARAM_TYPE",0),("ParamSN",0),("ValueSN",0)]),
    ("ValuedMaterialParameters",&[("id",1),("toothwork_id",0),("PARAM_TYPE",0),("MaterialSN",0),("MaterialPropertySN",0),("ValueSN",0)]),
    ("WorkParamsInfo",&[("id",1),("workParamsDataHash",0)]),
    ("WorkParamsData",&[("hash",1),("content",0)]),
];
fn recognize(c:&Connection)->Result<Schema,Error>{
    for (name,required) in REQUIRED{
        // pragma_table_list rejects views, shadow tables and virtual tables.
        let ordinary:i64=c.query_row("SELECT count(*) FROM pragma_table_list WHERE schema='main' AND name=?1 COLLATE NOCASE AND type='table'",[name],|r|r.get(0)).map_err(|_|Error::Query)?;
        if ordinary!=1{return Err(Error::UnsupportedSchema);}
        let mut stmt=c.prepare("SELECT name,pk FROM pragma_table_info(?1,'main')").map_err(|_|Error::Query)?;
        let rows=stmt.query_map([name],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?))).map_err(|_|Error::Query)?;
        let actual=rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|_|Error::Query)?;
        if actual.iter().filter(|(_,pk)|*pk>0).count()!=required.iter().filter(|(_,pk)|*pk>0).count(){return Err(Error::UnsupportedSchema);}
        if !required.iter().all(|(column,pk)|actual.iter().any(|(n,p)|n.eq_ignore_ascii_case(column)&&p==pk)){return Err(Error::UnsupportedSchema);}
    }
    Ok(Schema::V3Candidate)
}
fn identity(c:&Connection)->Result<DatabaseIdentity,Error>{
    let mut stmt=c.prepare("SELECT id FROM main.databaseInformation LIMIT 2").map_err(|_|Error::Query)?;
    let mut rows=stmt.query([]).map_err(|_|Error::Query)?;
    let row=rows.next().map_err(|_|Error::Query)?.ok_or(Error::InvalidIdentity)?;
    let bytes:Vec<u8>=row.get(0).map_err(|_|Error::InvalidIdentity)?;
    let id:[u8;16]=bytes.try_into().map_err(|_|Error::InvalidIdentity)?;
    if id==[0;16]||rows.next().map_err(|_|Error::Query)?.is_some(){return Err(Error::InvalidIdentity);}
    Ok(DatabaseIdentity(id))
}
/// Bounded, read-only technical review; never a local prescription.
#[derive(Debug,Clone)]
pub struct TechnicalReview{
    pub case_id:i64,pub rows:Vec<TechnicalRow>,pub truncated:bool,
}
#[derive(Debug,Clone)]
pub struct TechnicalRow{
    pub position:String,pub work:String,pub material:String,pub shades:String,pub reference:bool,
}
impl Snapshot{
    pub fn review_case(&self,id:i64)->Result<TechnicalReview,Error>{
        let exists:bool=self.conn.query_row("SELECT EXISTS(SELECT 1 FROM main.Treatment WHERE treatment_id=?1)",[id],|r|r.get(0)).map_err(|_|Error::Query)?;
        if !exists{return Err(Error::InvalidRecord);}
        let page=self.tooth_work(id,None,250)?;
        let mut rows=Vec::new();let mut truncated=page.next.is_some();
        for row in page.rows{
            let position=match row.position{ToothPosition::Missing=>"—".into(),ToothPosition::Integer(n)=>n.to_string(),ToothPosition::Text(s)=>s};
            let params=self.material_parameters(id,row.source_row,None,50)?;
            truncated|=params.next.is_some();
            let mut shades=params.rows.iter().filter_map(|p|p.shade_candidate().map(str::to_owned)).collect::<Vec<_>>();
            shades.sort();shades.dedup();
            rows.push(TechnicalRow{position,work:row.work_type.unwrap_or_else(||"—".into()),material:row.material.unwrap_or_else(||"—".into()),shades:shades.join(" / "),reference:row.role!=WorkRole::RequiresCatalogueReview});
        }
        Ok(TechnicalReview{case_id:id,rows,truncated})
    }
    pub fn case_ids(&self,after:Option<i64>)->Result<(Vec<i64>,Option<i64>),Error>{
        let mut stmt=self.conn.prepare("SELECT treatment_id FROM main.Treatment WHERE (?1 IS NULL OR treatment_id>?1) ORDER BY treatment_id LIMIT 51").map_err(|_|Error::Query)?;
        let mut ids=stmt.query_map([after],|r|r.get::<_,i64>(0)).map_err(|_|Error::Query)?.collect::<rusqlite::Result<Vec<_>>>().map_err(|_|Error::InvalidRecord)?;
        let more=ids.len()>50;ids.truncate(50);
        let next=if more{ids.last().copied()}else{None};
        Ok((ids,next))
    }

    /// Explicit local selection, no immutable flag (live WAL must be honored).
    /// A read transaction pins a consistent SQLite snapshot; drop promptly so
    /// rollback-journal writers/WAL checkpointing are not delayed unnecessarily.
    /// No copy of the source DB and no mutable connection is exposed.
    pub fn open(path:&Path)->Result<Self,Error>{
        if !discovery::safe_ancestors(path)||!discovery::safe_metadata(path).is_some_and(|m|m.is_file()){return Err(Error::UnsafePath);}
        let conn=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY|OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(|_|Error::Open)?;
        conn.busy_timeout(Duration::from_secs(2)).map_err(|_|Error::Open)?;
        conn.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; BEGIN DEFERRED;").map_err(|_|Error::Open)?;
        recognize(&conn)?;
        let identity=identity(&conn)?;
        Ok(Self{conn,identity})
    }
    pub fn schema(&self)->Schema{Schema::V3Candidate}
    pub fn identity(&self)->DatabaseIdentity{self.identity}
    pub fn summary(&self)->Result<Summary,Error>{
        let count=|sql:&str|self.conn.query_row(sql,[],|r|r.get::<_,u64>(0)).map_err(|_|Error::Query);
        Ok(Summary{
            laboratories:count("SELECT count(*) FROM main.laboratories")?,
            clients:count("SELECT count(*) FROM main.clients")?,
            patients:count("SELECT count(*) FROM main.patients")?,
            technicians:count("SELECT count(*) FROM main.technicians")?,
            projects:count("SELECT count(*) FROM main.Treatment")?,
            tooth_work_rows:count("SELECT count(*) FROM main.ToothWork")?,
            missing_project_guids:count("SELECT count(*) FROM main.Treatment WHERE projectGUID IS NULL OR typeof(projectGUID)!='text' OR trim(projectGUID)=''")?,
            duplicate_guid_groups:count("SELECT count(*) FROM (SELECT lower(trim(projectGUID)) FROM main.Treatment WHERE typeof(projectGUID)='text' AND trim(projectGUID)!='' GROUP BY lower(trim(projectGUID)) HAVING count(*)>1)")?,
        })
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    pub(super) fn fixture()->Connection{
        let c=Connection::open_in_memory().unwrap();
        for (table,cols) in REQUIRED{
            let definitions=cols.iter().map(|(n,_)|format!("\"{n}\" BLOB")).collect::<Vec<_>>().join(",");
            let mut keys=cols.iter().filter(|(_,pk)|*pk>0).collect::<Vec<_>>();
            keys.sort_by_key(|(_,pk)|*pk);
            let keys=keys.iter().map(|(n,_)|format!("\"{n}\"")).collect::<Vec<_>>().join(",");
            c.execute_batch(&format!("CREATE TABLE \"{table}\" ({definitions}, PRIMARY KEY ({keys}));")).unwrap();
        }
        c.execute("INSERT INTO databaseInformation(id) VALUES (?1)",[&[7u8;16][..]]).unwrap();
        c
    }
    #[test]fn schema_and_identity(){
        let c=fixture();
        assert_eq!(recognize(&c),Ok(Schema::V3Candidate));
        assert!(identity(&c).is_ok());
        c.execute("INSERT INTO databaseInformation(id) VALUES (?1)",[&[8u8;16][..]]).unwrap();
        assert!(matches!(identity(&c),Err(Error::InvalidIdentity)));
        c.execute_batch("DROP TABLE ToothWork; CREATE VIEW ToothWork AS SELECT 1 AS id;").unwrap();
        assert_eq!(recognize(&c),Err(Error::UnsupportedSchema));
    }
    #[test]fn read_only_snapshot(){
        let mut random=[0u8;16];use rand_core::{OsRng,RngCore};OsRng.fill_bytes(&mut random);
        let dir=std::env::temp_dir().join(format!("novalab-db-fixture-{:032x}",u128::from_le_bytes(random)));
        std::fs::create_dir(&dir).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(dir.clone());
        let path=dir.join("fixture.sqlite");
        let c=fixture();
        c.execute_batch("INSERT INTO Treatment(treatment_id,projectGUID) VALUES(1,'sample'),(2,'SAMPLE'),(3,NULL);").unwrap();
        {let mut dest=Connection::open(&path).unwrap();let backup=rusqlite::backup::Backup::new(&c,&mut dest).unwrap();backup.run_to_completion(32,Duration::from_millis(1),None).unwrap();}
        let path=path.canonicalize().unwrap();
        let before=std::fs::read(&path).unwrap();
        let snap=Snapshot::open(&path).unwrap();
        let summary=snap.summary().unwrap();
        assert_eq!(summary.projects,3);
        assert_eq!(summary.missing_project_guids,1);
        assert_eq!(summary.duplicate_guid_groups,1);
        assert!(snap.conn.execute("DELETE FROM Treatment",[]).is_err());
        drop(snap);
        assert_eq!(std::fs::read(&path).unwrap(),before);
    }
}
