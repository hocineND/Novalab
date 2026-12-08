use rusqlite::{params,OptionalExtension,Transaction};
use super::validation::valid_date;

pub(super) fn agenda(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let done=match fields[4]{"0"=>false,"1"=>true,_=>return Err("État agenda : 0 ou 1 requis".into())};
                if fields[1].is_empty()||!valid_date(fields[2])||!crate::valid_time(fields[3]){return Err(format!("Événement invalide : {id}"));}
                let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM agenda WHERE title=?1 AND event_date=?2 AND event_time=?3)",params![fields[1],fields[2],fields[3]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if duplicate{return Ok(false);}
                tx.execute("INSERT INTO agenda(title,event_date,event_time,done) VALUES(?1,?2,?3,?4)",params![fields[1],fields[2],fields[3],done]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}
