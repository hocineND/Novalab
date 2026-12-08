use rusqlite::{params,OptionalExtension,Transaction};
use super::validation::valid_date;

pub(super) fn stock(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let threshold=crate::quantity(fields[3]).ok_or("Seuil invalide")?;
                let quantity=crate::quantity(fields[6]).ok_or("Quantité invalide")?;
                if fields[1].is_empty()||fields[2].is_empty()||fields[4].is_empty()||(!fields[5].is_empty()&&!valid_date(fields[5])){return Err(format!("Stock invalide : {id} ; lot réel requis"));}
                let existing:Option<(i64,i64)>=tx.query_row("SELECT id,threshold FROM stock_items WHERE name=?1 AND unit=?2",params![fields[1],fields[2]],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let item=if let Some((item,old_threshold))=existing {
                    if old_threshold!=threshold{return Ok(false);}
                    item
                }else{
                    tx.execute("INSERT INTO stock_items(name,unit,threshold) VALUES(?1,?2,?3)",params![fields[1],fields[2],threshold]).map_err(|e|e.to_string())?;
                    tx.last_insert_rowid()
                };
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_lots WHERE item_id=?1 AND batch=?2)",params![item,fields[4]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{return Ok(false);}
                tx.execute("INSERT INTO stock_lots(item_id,batch,expiry,balance) VALUES(?1,?2,?3,?4)",params![item,fields[4],fields[5],quantity]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                if quantity>0{tx.execute("INSERT INTO stock_movements(lot_id,delta,reason) VALUES(?1,?2,'Solde initial importé de ProLab')",params![dest,quantity]).map_err(|e|e.to_string())?;}
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}
