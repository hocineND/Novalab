//! Workflow snapshots preserve the sequence assigned at prescription creation.
use rusqlite::{params,Connection,OptionalExtension,Result as SqlResult};
use std::path::Path;
use super::open;
pub const OPTIONAL:&[(&str,&str)]=&[("scan","Numérisation"),("cad","Conception CAO"),("cam","Préparation FAO"),("milling","Usinage"),("printing","Impression 3D"),("sintering","Frittage"),("casting","Coulée"),("layering","Stratification"),("polymerisation","Polymérisation"),("fabrication","Fabrication"),("essayage","Essayage")];
#[derive(Debug,Clone)]
pub struct Workflow{pub kind:String,pub steps:Vec<String>}
pub fn valid_steps(steps:&[String])->bool{
    steps.len()>=6&&steps.len()<=16&&steps.first().is_some_and(|s|s=="reception")&&steps.get(1).is_some_and(|s|s=="preparation")&&steps[steps.len()-3..].iter().map(String::as_str).eq(["finition","prete","livree"])&&steps[2..steps.len()-3].iter().all(|s|OPTIONAL.iter().any(|(k,_)|*k==s))&&steps.iter().collect::<std::collections::BTreeSet<_>>().len()==steps.len()
}
pub fn standard()->Vec<String>{super::STAGES.iter().map(|s|s.to_string()).collect()}
pub fn templates(path:&Path)->SqlResult<Vec<Workflow>>{
    let c=open(path)?;let mut s=c.prepare("SELECT kind,steps FROM workflow_templates ORDER BY kind")?;
    let rows=s.query_map([],|r|{let raw:String=r.get(1)?;Ok(Workflow{kind:r.get(0)?,steps:raw.split('|').map(str::to_owned).collect()})})?;
    rows.collect()
}
pub fn save_template(path:&Path,kind:&str,steps:&[String])->SqlResult<()>{
    if kind.trim().is_empty()||kind.chars().count()>120||!valid_steps(steps){return Err(rusqlite::Error::InvalidQuery);}
    open(path)?.execute("INSERT INTO workflow_templates(kind,steps) VALUES(?1,?2) ON CONFLICT(kind) DO UPDATE SET steps=excluded.steps",params![kind.trim(),steps.join("|")])?;Ok(())
}
pub fn snapshot(c:&Connection,id:i64,kind:&str)->SqlResult<()>{
    let raw=c.query_row("SELECT steps FROM workflow_templates WHERE kind=?1",[kind],|r|r.get::<_,String>(0));
    let steps=match raw{Ok(s)=>s.split('|').map(str::to_owned).collect(),Err(rusqlite::Error::QueryReturnedNoRows)=>standard(),Err(e)=>return Err(e)};
    if !valid_steps(&steps){return Err(rusqlite::Error::InvalidQuery);}
    c.execute("INSERT INTO prosthesis_workflows(prosthesis_id,steps) VALUES(?1,?2)",params![id,steps.join("|")])?;Ok(())
}
pub(super) fn decode_steps(raw: Option<String>) -> SqlResult<Vec<String>> {
    let Some(raw) = raw else { return Ok(standard()) };
    let steps: Vec<String> = raw.split('|').map(str::to_owned).collect();
    if valid_steps(&steps) {
        Ok(steps)
    } else {
        Err(rusqlite::Error::InvalidQuery)
    }
}

pub fn steps_for(c: &Connection, id: i64) -> SqlResult<Vec<String>> {
    let raw = c.query_row("SELECT steps FROM prosthesis_workflows WHERE prosthesis_id=?1", [id], |r| r.get(0))
        .optional()?;
    decode_steps(raw)
}
#[cfg(test)]mod tests{use super::*;#[test]fn mandatory_gates(){assert!(valid_steps(&standard()));let mut x=standard();x.remove(4);assert!(!valid_steps(&x));let mut x=standard();x.insert(2,"cad".into());assert!(valid_steps(&x));x.insert(3,"cad".into());assert!(!valid_steps(&x));}}
