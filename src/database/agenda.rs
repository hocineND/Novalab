use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct AgendaEntry {pub id:i64,pub title:String,pub date:String,pub time:String,pub done:bool}
pub fn load_agenda(path:&Path)->SqlResult<Vec<AgendaEntry>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,title,event_date,event_time,done FROM agenda ORDER BY done,event_date,event_time,id")?;
    let rows=s.query_map([],|r|Ok(AgendaEntry{id:r.get(0)?,title:r.get(1)?,date:r.get(2)?,time:r.get(3)?,done:r.get(4)?}))?;
    rows.collect()
}
pub fn add_agenda(path:&Path,title:&str,date:&str,time:&str)->SqlResult<()>{
    if title.trim().is_empty()||date.is_empty()||!crate::date_valid(date)||!crate::valid_time(time){return Err(rusqlite::Error::InvalidQuery);}
    open(path)?.execute("INSERT INTO agenda(title,event_date,event_time) VALUES(?1,?2,?3)",params![title.trim(),date,time])?;
    Ok(())
}
pub fn complete_agenda(path:&Path,id:i64,done:bool)->SqlResult<()>{
    if open(path)?.execute("UPDATE agenda SET done=?1 WHERE id=?2",params![done,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
