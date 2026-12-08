//! Explicit normalized CSV import. Never executes legacy SQL or connects to MySQL.
use std::path::Path;
use std::collections::BTreeSet;
use rusqlite::{params,OptionalExtension,TransactionBehavior};
#[derive(Debug)]
struct Client {id:i64,name:String}
#[derive(Debug,Default)]
pub struct Report {pub new:usize,pub unchanged:usize,pub conflicts:usize}
impl Report {
    pub fn summary(&self)->String{format!("Nouveaux : {} | Déjà importés : {} | Conflits : {}",self.new,self.unchanged,self.conflicts)}
}
fn read(file:&Path)->Result<Vec<Client>,String>{
    let f=std::fs::File::open(file).map_err(|e|e.to_string())?;
    if f.metadata().map_err(|e|e.to_string())?.len()>20*1024*1024{return Err("CSV trop volumineux (20 Mio maximum).".into());}
    let mut reader=csv::ReaderBuilder::new().delimiter(b';').from_reader(f);
    let headers=reader.headers().map_err(|e|e.to_string())?;
    if headers.len()!=2 || headers.get(0)!=Some("legacy_id") || headers.get(1)!=Some("name"){return Err("En-tête requis : legacy_id;name".into());}
    let mut seen=BTreeSet::new();
    let mut rows=Vec::new();
    for (i,row) in reader.records().enumerate(){
        let row=row.map_err(|_|format!("CSV invalide, ligne {}",i+2))?;
        let id=row[0].trim().parse::<i64>().ok().filter(|v|*v>0).ok_or_else(||format!("ID invalide, ligne {}",i+2))?;
        let name=row[1].trim();
        if name.is_empty() || name.chars().count()>250 || name.chars().any(|c|c.is_control()) || !seen.insert(id){return Err(format!("Nom invalide ou ID en double, ligne {}",i+2));}
        rows.push(Client{id,name:name.into()});
        if rows.len()>100000{return Err("Limite de 100 000 clients dépassée.".into());}
    }
    if rows.is_empty(){return Err("CSV vide.".into());}
    Ok(rows)
}
fn run(db:&Path,file:&Path,source:&str,actor:&str,apply:bool)->Result<Report,String>{
    if source.is_empty() || source.len()>64 || !source.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){return Err("Identifiant de source requis (lettres, chiffres, tiret, soulignement).".into());}
    let rows=read(file)?;
    let mut c=crate::database::open(db).map_err(|e|e.to_string())?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
    let mut report=Report::default();
    for row in rows {
        let mapped:Option<(String,String)>=tx.query_row("SELECT m.imported_name,d.name FROM legacy_client_map m JOIN dentists d ON d.id=m.dentist_id WHERE m.source=?1 AND m.legacy_id=?2",params![source,row.id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
        if let Some((original,current))=mapped {
            if original==row.name && current==row.name{report.unchanged+=1;}else{report.conflicts+=1;}
            continue;
        }
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM dentists WHERE lower(trim(name))=lower(?1))",[&row.name],|r|r.get(0)).map_err(|e|e.to_string())?;
        if exists {report.conflicts+=1;continue;}
        // Stage inserts even in preview, so duplicates within the input are detected identically.
        tx.execute("INSERT INTO dentists(name) VALUES(?1)",[&row.name]).map_err(|e|e.to_string())?;
        let id=tx.last_insert_rowid();
        tx.execute("INSERT INTO legacy_client_map(source,legacy_id,dentist_id,imported_name) VALUES(?1,?2,?3,?4)",params![source,row.id,id,row.name]).map_err(|e|e.to_string())?;
        report.new+=1;
    }
    if apply {
        if report.conflicts>0{return Err(format!("Import annulé : {}",report.summary()));}
        tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Import clients ProLab',?2)",params![actor,report.summary()]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e|e.to_string())?;
    }else{tx.rollback().map_err(|e|e.to_string())?;}
    Ok(report)
}
pub fn preview(db:&Path,file:&Path,source:&str)->Result<Report,String>{run(db,file,source,"",false)}
pub fn import(db:&Path,file:&Path,source:&str,actor:&str)->Result<Report,String>{
    let p=preview(db,file,source)?;
    if p.conflicts>0{return Err(format!("Import annulé : {}",p.summary()));}
    crate::backup::create(db,&crate::backup::directory(db)?)?;
    run(db,file,source,actor,true)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn preview_and_import(){
        let dir=std::env::temp_dir().join(format!("novalab-migration-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let file=dir.join("clients.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(&file,"legacy_id;name\n1;Dr Exemple\n2;\"Dr Test; Cabinet\"\n").unwrap();
        assert_eq!(preview(&db,&file,"prolab").unwrap().new,2);
        assert!(crate::database::load_dentists(&db).unwrap().is_empty());
        assert_eq!(import(&db,&file,"prolab","testadmin").unwrap().new,2);
        assert_eq!(preview(&db,&file,"prolab").unwrap().unchanged,2);
        std::fs::write(&file,"legacy_id;name\n1;Nom modifié\n3;Dr Nouveau\n").unwrap();
        assert!(import(&db,&file,"prolab","testadmin").is_err());
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
