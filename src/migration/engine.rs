use std::{path::Path,collections::BTreeSet};
use rusqlite::{params,OptionalExtension,TransactionBehavior};
use super::{Dataset,Report,clients,production,finance,inventory,agenda};
use super::validation::parse_id;
fn process(db:&Path,file:&Path,source:&str,actor:&str,dataset:Dataset,apply:bool)->Result<Report,String>{
    if dataset==Dataset::Clients{return clients::run(db,file,source,actor,apply);}
    if source.is_empty() || source.len()>64 || !source.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){return Err("Source invalide".into());}
    let f=std::fs::File::open(file).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>20*1024*1024{return Err("CSV trop volumineux".into());}
    let mut reader=csv::ReaderBuilder::new().delimiter(b';').from_reader(f);
    if reader.headers().map_err(|e|e.to_string())?.iter().ne(dataset.header().split(';')){return Err(format!("En-tête requis : {}",dataset.header()));}
    let mut c=crate::database::open(db).map_err(|e|e.to_string())?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
    let mut report=Report::default();
    let mut seen=BTreeSet::new();
    let mut units=0usize;
    for (index,row) in reader.records().enumerate(){
        if index>=100000{return Err("Limite de lignes dépassée".into());}
        let row=row.map_err(|_|format!("CSV invalide, ligne {}",index+2))?;
        let fields:Vec<&str>=row.iter().map(str::trim).collect();
        if fields.iter().any(|s|s.chars().count()>250||s.chars().any(|c|c.is_control())){return Err(format!("Champ invalide, ligne {}",index+2));}
        let id=parse_id(fields[0])?;
        if !seen.insert(id){return Err(format!("ID en double : {id}"));}
        // Length-prefixed values avoid ambiguous snapshots when values contain separators.
        let snapshot=fields.iter().map(|s|format!("{}:{}",s.len(),s)).collect::<Vec<_>>().join("");
        let (lookup,insert)=match dataset{
            Dataset::Products=>("SELECT snapshot FROM legacy_product_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_product_map(source,legacy_id,catalogue_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Orders=>("SELECT snapshot FROM legacy_order_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_order_map(source,legacy_id,order_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Invoices=>("SELECT snapshot FROM legacy_invoice_map WHERE source=?1 AND legacy_id=?2",""),
            Dataset::Payments=>("SELECT snapshot FROM legacy_payment_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_payment_map(source,legacy_id,payment_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Expenses=>("SELECT snapshot FROM legacy_expense_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_expense_map(source,legacy_id,expense_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Stock=>("SELECT snapshot FROM legacy_stock_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_stock_map(source,legacy_id,lot_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Prostheses=>("SELECT snapshot FROM legacy_prosthesis_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_prosthesis_map(source,legacy_id,prosthesis_id,snapshot) VALUES(?1,?2,?3,?4)"),
            Dataset::Agenda=>("SELECT snapshot FROM legacy_agenda_map WHERE source=?1 AND legacy_id=?2","INSERT INTO legacy_agenda_map(source,legacy_id,agenda_id,snapshot) VALUES(?1,?2,?3,?4)"),
            _=>unreachable!()
        };
        let existing:Option<String>=tx.query_row(lookup,params![source,id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        if let Some(old)=existing{if old==snapshot{report.unchanged+=1;}else{report.conflicts+=1;}continue;}
        let inserted=match dataset{
            Dataset::Products=>production::products(&tx,&fields,source,id,&snapshot,insert)?,
            Dataset::Orders=>production::orders(&tx,&fields,source,id,&snapshot,insert,&mut units)?,
            Dataset::Prostheses=>production::prostheses(&tx,&fields,source,id,&snapshot,insert)?,
            Dataset::Invoices=>finance::invoices(&tx,&fields,source,id,&snapshot)?,
            Dataset::Payments=>finance::payments(&tx,&fields,source,id,&snapshot,insert)?,
            Dataset::Expenses=>finance::expenses(&tx,&fields,source,id,&snapshot,insert)?,
            Dataset::Stock=>inventory::stock(&tx,&fields,source,id,&snapshot,insert)?,
            Dataset::Agenda=>agenda::agenda(&tx,&fields,source,id,&snapshot,insert)?,
            _=>unreachable!()
        };
        if !inserted{report.conflicts+=1;continue;}
        report.new+=1;
    }
    if seen.is_empty(){return Err("CSV vide".into());}
    if apply{
        if report.conflicts>0{return Err(format!("Import annulé : {}",report.summary()));}
        tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![actor,format!("Import ProLab : {}",dataset.label()),report.summary()]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e|e.to_string())?;
    }else{tx.rollback().map_err(|e|e.to_string())?;}
    Ok(report)
}
pub fn preview_dataset(db:&Path,file:&Path,source:&str,dataset:Dataset)->Result<Report,String>{process(db,file,source,"",dataset,false)}
pub fn import_dataset(db:&Path,file:&Path,source:&str,actor:&str,dataset:Dataset)->Result<Report,String>{
    if dataset==Dataset::Clients{return clients::import(db,file,source,actor);}
    let report=preview_dataset(db,file,source,dataset)?;
    if report.conflicts>0{return Err(format!("Import annulé : {}",report.summary()));}
    crate::backup::create(db,&crate::backup::directory(db)?)?;
    process(db,file,source,actor,dataset,true)
}
