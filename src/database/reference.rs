//! Laboratory-specific suggestions, independent of priced services and historical records.
use std::path::Path;
use rusqlite::{params,Result as SqlResult};
use super::open;
#[derive(Debug,Clone)]
pub struct ReferenceEntry{pub id:i64,pub category:String,pub label:String,pub active:bool}
pub const CATEGORIES:&[&str]=&["Type de restauration","Matériau","Marque","Fabricant","Translucidité","Méthode"];
fn validate(category:&str,label:&str)->bool{
    CATEGORIES.contains(&category)&&!label.trim().is_empty()&&label.chars().count()<=120&&!label.chars().any(char::is_control)
}
pub fn reference_entries(path:&Path)->SqlResult<Vec<ReferenceEntry>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,category,label,active FROM dental_reference ORDER BY category,label COLLATE NOCASE,id")?;
    let rows=s.query_map([],|r|Ok(ReferenceEntry{id:r.get(0)?,category:r.get(1)?,label:r.get(2)?,active:r.get(3)?}))?;
    rows.collect()
}
pub fn save_reference(path:&Path,id:Option<i64>,category:&str,label:&str)->SqlResult<()>{
    if !validate(category,label){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    if let Some(id)=id{
        if c.execute("UPDATE dental_reference SET category=?1,label=?2 WHERE id=?3",params![category,label.trim(),id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    }else{c.execute("INSERT INTO dental_reference(category,label) VALUES(?1,?2)",params![category,label.trim()])?;}
    Ok(())
}
pub fn set_reference_active(path:&Path,id:i64,active:bool)->SqlResult<()>{
    if open(path)?.execute("UPDATE dental_reference SET active=?1 WHERE id=?2",params![active,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
pub fn merge_reference(entries:&[ReferenceEntry],category:&str,builtins:&[&str])->Vec<String>{
    let mut values:Vec<String>=builtins.iter().filter(|v|!entries.iter().any(|e|e.category==category&&!e.active&&e.label.eq_ignore_ascii_case(v))).map(|v|v.to_string()).collect();
    for e in entries.iter().filter(|e|e.category==category&&e.active){if !values.iter().any(|v|v.eq_ignore_ascii_case(&e.label)){values.push(e.label.clone());}}
    values
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn merge_respects_archived_and_custom_values(){
        let entries=vec![ReferenceEntry{id:1,category:"Matériau".into(),label:"PMMA".into(),active:false},ReferenceEntry{id:2,category:"Matériau".into(),label:"Résine X".into(),active:true}];
        assert_eq!(merge_reference(&entries,"Matériau",&["PMMA","Zircone"]),vec!["Zircone","Résine X"]);
        assert!(!validate("unknown","test"));assert!(!validate("Matériau"," "));
    }
}
