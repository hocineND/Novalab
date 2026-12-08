use std::path::Path;
use rusqlite::{params,OptionalExtension,Transaction};
use super::validation::valid_date;
use super::validation::parse_id;

pub(super) fn invoices(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str)->Result<bool,String>{
                let order=parse_id(fields[1])?;
                let total=crate::database::parse_price(fields[4]).ok_or("Total invalide")?;
                let balance=crate::database::parse_price(fields[5]).ok_or("Solde invalide")?;
                if fields[2].is_empty()||!valid_date(fields[3])||balance>total{return Err(format!("Facture invalide : {id}"));}
                let target:Option<(i64,String,String)>=tx.query_row("SELECT o.id,o.reference,d.name FROM legacy_order_map m JOIN orders o ON o.id=m.order_id JOIN dentists d ON d.id=o.dentist_id WHERE m.source=?1 AND m.legacy_id=?2",params![source,order],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
                let Some((order_id,reference,client))=target else{return Ok(false);};
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM invoices WHERE number=?1 UNION ALL SELECT 1 FROM invoice_orders WHERE order_id=?2)",params![fields[2],order_id],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{return Ok(false);}
                tx.execute("INSERT INTO invoices(order_id,number,client_name,order_reference,issued_on,total_minor) VALUES(?1,?2,?3,?4,?5,?6)",params![order_id,fields[2],client,reference,fields[3],total]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute("INSERT INTO legacy_invoice_map(source,legacy_id,invoice_id,snapshot,expected_balance) VALUES(?1,?2,?3,?4,?5)",params![source,id,dest,snapshot,balance]).map_err(|e|e.to_string())?;
                tx.execute("INSERT INTO legacy_invoice_details(invoice_id,description,amount_minor) VALUES(?1,'Total historique importé — détails originaux à conserver',?2)",params![dest,total]).map_err(|e|e.to_string())?;
    Ok(true)
}

pub(super) fn payments(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let invoice=parse_id(fields[1])?;
                let amount=crate::database::parse_price(fields[3]).filter(|n|*n>0).ok_or("Montant de règlement invalide")?;
                if !valid_date(fields[2])||!["Espèces","Virement","Chèque","Autre"].contains(&fields[4]){return Err(format!("Date ou mode de règlement invalide : {id}"));}
                let target:Option<(i64,i64)>=tx.query_row("SELECT i.id,i.total_minor-m.expected_balance-COALESCE((SELECT SUM(p.amount_minor) FROM payments p JOIN legacy_payment_map l ON l.payment_id=p.id WHERE p.invoice_id=i.id),0) FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id WHERE m.source=?1 AND m.legacy_id=?2 AND NOT EXISTS(SELECT 1 FROM payments p WHERE p.invoice_id=i.id AND NOT EXISTS(SELECT 1 FROM legacy_payment_map l WHERE l.payment_id=p.id))",params![source,invoice],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let Some((invoice_id,remaining))=target else{return Ok(false);};
                if amount>remaining{return Ok(false);}
                tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,paid_on) VALUES(?1,?2,?3,?4,?5)",params![invoice_id,amount,fields[4],fields[5],fields[2]]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}

pub(super) fn expenses(tx:&Transaction<'_>,fields:&[&str],source:&str,id:i64,snapshot:&str,insert:&str)->Result<bool,String>{
                let amount=crate::database::parse_price(fields[4]).filter(|n|*n>0).ok_or("Montant de dépense invalide")?;
                if fields[1].is_empty()||fields[2].is_empty()||!valid_date(fields[3]){return Err(format!("Dépense invalide : {id}"));}
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM expenses WHERE category=?1 AND description=?2 AND spent_on=?3 AND amount_minor=?4)",params![fields[1],fields[2],fields[3],amount],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{return Ok(false);}
                tx.execute("INSERT INTO expenses(category,description,spent_on,amount_minor) VALUES(?1,?2,?3,?4)",params![fields[1],fields[2],fields[3],amount]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
    Ok(true)
}

pub fn reconciliation(db:&Path)->Result<Vec<String>,String>{
    let c=crate::database::open(db).map_err(|e|e.to_string())?;
    let mut s=c.prepare("SELECT i.number,m.expected_balance,i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p JOIN legacy_payment_map l ON l.payment_id=p.id WHERE p.invoice_id=i.id),0) FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id ORDER BY i.id").map_err(|e|e.to_string())?;
    let rows=s.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))).map_err(|e|e.to_string())?;
    rows.map(|row|{let (number,expected,actual)=row.map_err(|e|e.to_string())?;Ok(format!("{} | Solde historique attendu : {} | Reconstitué : {} | {}",number,crate::database::money(expected,"dzd"),crate::database::money(actual,"dzd"),if expected==actual{"OK"}else{"ÉCART"}))}).collect()
}

