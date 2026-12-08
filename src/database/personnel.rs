use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct Personnel {pub id:i64,pub name:String,pub specialty:String,pub active:bool}
pub fn load_personnel(path:&Path)->SqlResult<Vec<Personnel>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,name,specialty,active FROM personnel ORDER BY active DESC,name,id")?;
    let rows=s.query_map([],|r|Ok(Personnel{id:r.get(0)?,name:r.get(1)?,specialty:r.get(2)?,active:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn add_personnel(path:&Path,name:&str,specialty:&str)->SqlResult<()> {
    if name.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO personnel(name,specialty) VALUES(?1,?2)",params![name.trim(),specialty.trim()])?;
    Ok(())
}
pub fn set_personnel_active(path:&Path,id:i64,active:bool)->SqlResult<()> {
    let c=open(path)?;
    if c.execute("UPDATE personnel SET active=?1 WHERE id=?2",params![active,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
/// Manual assignment is the default until the administrator explicitly enables automation.
#[derive(Debug,Clone,Default)]
pub struct LabOrganization{pub automatic:bool,pub default_person:Option<i64>}
pub(crate) fn organization_on(c:&rusqlite::Connection)->SqlResult<LabOrganization>{
    let automatic=c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='automatic_assignment'),'0')='1'",[],|r|r.get(0))?;
    let default_person=c.query_row("SELECT (SELECT id FROM personnel WHERE active=1 AND CAST(id AS TEXT)=(SELECT value FROM preferences WHERE key='default_technician'))",[],|r|r.get(0))?;
    Ok(LabOrganization{automatic,default_person})
}
pub fn lab_organization(path:&Path)->SqlResult<LabOrganization>{organization_on(&open(path)?)}
pub fn save_lab_organization(path:&Path,automatic:bool,person:Option<i64>)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if let Some(id)=person{if !tx.query_row("SELECT EXISTS(SELECT 1 FROM personnel WHERE id=?1 AND active=1)",[id],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}}
    if automatic&&person.is_none(){return Err(rusqlite::Error::InvalidQuery);}
    for (key,value) in [("automatic_assignment",if automatic{"1".into()}else{"0".into()}),("default_technician",person.map(|v|v.to_string()).unwrap_or_default())]{
        tx.execute("INSERT INTO preferences(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value])?;
    }
    tx.commit()
}
pub(super) fn assign_new(tx:&rusqlite::Transaction<'_>,prosthesis:i64,explicit:Option<i64>)->SqlResult<()>{
    let settings=organization_on(tx)?;
    let person=explicit.or_else(||if settings.automatic{settings.default_person}else{None});
    if let Some(person)=person{assign_in_transaction(tx,prosthesis,person)?;}
    Ok(())
}
#[derive(Debug,Clone)]
pub struct StaffWorkload{pub personnel_id:Option<i64>,pub pending:i64,pub reception:i64}
pub fn staff_workload(path:&Path)->SqlResult<Vec<StaffWorkload>>{
    let c=open(path)?;
    let mut q=c.prepare("SELECT CASE WHEN s.active=1 THEN s.id ELSE NULL END,COUNT(*),SUM(CASE WHEN p.stage='reception' THEN 1 ELSE 0 END) FROM prostheses p JOIN orders o ON o.id=p.order_id LEFT JOIN personnel s ON s.id=p.personnel_id WHERE o.cancelled=0 AND p.stage NOT IN ('prete','livree') GROUP BY CASE WHEN s.active=1 THEN s.id ELSE NULL END")?;
    let rows=q.query_map([],|r|Ok(StaffWorkload{personnel_id:r.get(0)?,pending:r.get(1)?,reception:r.get(2)?}))?;
    rows.collect()
}
pub fn assign_personnel(path:&Path,prosthesis:i64,person:i64)->SqlResult<()> {
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    assign_in_transaction(&tx,prosthesis,person)?;
    tx.commit()
}
pub(super) fn assign_in_transaction(tx:&rusqlite::Transaction<'_>,prosthesis:i64,person:i64)->SqlResult<()> {
    let name:String=tx.query_row("SELECT name FROM personnel WHERE id=?1 AND active=1",[person],|r|r.get(0))?;
    if tx.execute("UPDATE prostheses SET personnel_id=?1,technician=?2 WHERE id=?3 AND stage NOT IN ('prete','livree')",params![person,name,prosthesis])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO personnel_assignments(prosthesis_id,personnel_id,assigned_name) VALUES(?1,?2,?3)",params![prosthesis,person,name])?;
    Ok(())
}
#[derive(Debug,Clone)]
pub struct Assignment {pub name:String,pub date:String}
pub fn load_assignments(path:&Path,prosthesis:i64)->SqlResult<Vec<Assignment>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT assigned_name,datetime(changed_at,'localtime') FROM personnel_assignments WHERE prosthesis_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([prosthesis],|r|Ok(Assignment{name:r.get(0)?,date:r.get(1)?}))?;
    let result=rows.collect();result
}
