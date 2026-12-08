use rusqlite::{params,OptionalExtension,Transaction};
use super::validation::valid_date;
use super::validation::parse_id;

pub(super) fn products(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let price=crate::database::parse_price(fields[3]).ok_or("Prix DA invalide")?;
                if fields[1].is_empty(){return Err("Type de prestation vide".into());}
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM catalogue WHERE kind=?1 AND material=?2)",params![fields[1],fields[2]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{return Ok(false);}
                tx.execute("INSERT INTO catalogue(kind,material,price_minor) VALUES(?1,?2,?3)",params![fields[1],fields[2],price]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}

pub(super) fn orders(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str,units:&mut usize)->Result<bool,String>{
                let client=parse_id(fields[1])?;
                let product=parse_id(fields[2])?;
                let quantity=fields[5].parse::<usize>().ok().filter(|n|*n>0&&*n<=1000).ok_or("Quantité entière de 1 à 1000 requise")?;
                *units=units.checked_add(quantity).ok_or("Quantité excessive")?;
                if *units>100000{return Err("Limite de 100 000 prothèses dépassée".into());}
                if !valid_date(fields[3])||(!fields[4].is_empty()&&!valid_date(fields[4]))||!crate::database::STAGES.contains(&fields[6]){return Err(format!("Date ou état non reconnu, commande {id}"));}
                let dentist:Option<i64>=tx.query_row("SELECT dentist_id FROM legacy_client_map WHERE source=?1 AND legacy_id=?2",params![source,client],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
                let item:Option<(String,String)>=tx.query_row("SELECT c.kind,c.material FROM legacy_product_map m JOIN catalogue c ON c.id=m.catalogue_id WHERE m.source=?1 AND m.legacy_id=?2",params![source,product],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let (Some(dentist),Some((kind,material)))=(dentist,item) else{return Ok(false);};
                let reference=format!("LEGACY-{source}-{id}");
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE reference=?1)",[&reference],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{return Ok(false);}
                tx.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes) VALUES(?1,?2,?3,NULLIF(?4,''),'Import ProLab : vérifier avant facturation')",params![reference,dentist,fields[3],fields[4]]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                for _ in 0..quantity{
                    tx.execute("INSERT INTO prostheses(order_id,kind,material,stage) VALUES(?1,?2,?3,?4)",params![dest,kind,material,fields[6]]).map_err(|e|e.to_string())?;
                    // No invented historical transitions or quality-control records.
                }
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}

pub(super) fn prostheses(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let order=parse_id(fields[1])?;
                let index=parse_id(fields[2])?;
                if index>1000||!crate::database::fdi_valid(fields[3]){return Err(format!("Indice ou dents FDI invalides : {id}"));}
                let target:Option<(i64,String,String,String,String,Option<i64>)>=tx.query_row("SELECT p.id,p.tooth_numbers,p.shade,p.technician,p.batch,p.personnel_id FROM legacy_order_map m JOIN prostheses p ON p.order_id=m.order_id WHERE m.source=?1 AND m.legacy_id=?2 ORDER BY p.id LIMIT 1 OFFSET ?3",params![source,order,index-1],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
                let Some((dest,teeth,shade,tech,batch,person))=target else{return Ok(false);};
                let mapped:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_prosthesis_map WHERE prosthesis_id=?1)",[dest],|r|r.get(0)).map_err(|e|e.to_string())?;
                let touched:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM stage_history WHERE prosthesis_id=?1) OR EXISTS(SELECT 1 FROM trace_history WHERE prosthesis_id=?1)",[dest],|r|r.get(0)).map_err(|e|e.to_string())?;
                if mapped||touched||person.is_some()||!teeth.is_empty()||!shade.is_empty()||!tech.is_empty()||!batch.is_empty(){return Ok(false);}
                tx.execute("UPDATE prostheses SET tooth_numbers=?1,shade=?2,technician=?3,batch=?4 WHERE id=?5",params![fields[3],fields[4],fields[5],fields[6],dest]).map_err(|e|e.to_string())?;
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}
