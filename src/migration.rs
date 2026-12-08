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

#[derive(Debug,Clone,Copy,PartialEq,Eq,Default)]
pub enum Dataset {#[default] Clients, Products, Orders}
impl Dataset{
    pub fn label(self)->&'static str{match self{Self::Clients=>"Clients",Self::Products=>"Catalogue",Self::Orders=>"Commandes"}}
    pub fn header(self)->&'static str{match self{Self::Clients=>"legacy_id;name",Self::Products=>"legacy_id;kind;material;price_dzd",Self::Orders=>"legacy_id;client_id;product_id;received_on;due_on;quantity;stage"}}
}
fn parse_id(s:&str)->Result<i64,String>{s.parse::<i64>().ok().filter(|n|*n>0).ok_or("ID invalide".into())}
fn valid_date(s:&str)->bool{
    let b=s.as_bytes();
    if b.len()!=10 || b[4]!=b'-' || b[7]!=b'-' || !b.iter().enumerate().all(|(i,c)|i==4||i==7||c.is_ascii_digit()){return false;}
    let y=s[..4].parse::<u32>().unwrap_or(0);
    let m=s[5..7].parse::<u32>().unwrap_or(0);
    let d=s[8..].parse::<u32>().unwrap_or(0);
    let max=match m{1|3|5|7|8|10|12=>31,4|6|9|11=>30,2 if y%4==0&&(y%100!=0||y%400==0)=>29,2=>28,_=>0};
    y>0 && d>0 && d<=max
}
fn process(db:&Path,file:&Path,source:&str,actor:&str,dataset:Dataset,apply:bool)->Result<Report,String>{
    if dataset==Dataset::Clients{return run(db,file,source,actor,apply);}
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
            _=>unreachable!()
        };
        let existing:Option<String>=tx.query_row(lookup,params![source,id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        if let Some(old)=existing{if old==snapshot{report.unchanged+=1;}else{report.conflicts+=1;}continue;}
        match dataset{
            Dataset::Products=>{
                let price=crate::database::parse_price(fields[3]).ok_or("Prix DA invalide")?;
                if fields[1].is_empty(){return Err("Type de prestation vide".into());}
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM catalogue WHERE kind=?1 AND material=?2)",params![fields[1],fields[2]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO catalogue(kind,material,price_minor) VALUES(?1,?2,?3)",params![fields[1],fields[2],price]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            Dataset::Orders=>{
                let client=parse_id(fields[1])?;
                let product=parse_id(fields[2])?;
                let quantity=fields[5].parse::<usize>().ok().filter(|n|*n>0&&*n<=1000).ok_or("Quantité entière de 1 à 1000 requise")?;
                units=units.checked_add(quantity).ok_or("Quantité excessive")?;
                if units>100000{return Err("Limite de 100 000 prothèses dépassée".into());}
                if !valid_date(fields[3])||(!fields[4].is_empty()&&!valid_date(fields[4]))||!crate::database::STAGES.contains(&fields[6]){return Err(format!("Date ou état non reconnu, commande {id}"));}
                let dentist:Option<i64>=tx.query_row("SELECT dentist_id FROM legacy_client_map WHERE source=?1 AND legacy_id=?2",params![source,client],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
                let item:Option<(String,String)>=tx.query_row("SELECT c.kind,c.material FROM legacy_product_map m JOIN catalogue c ON c.id=m.catalogue_id WHERE m.source=?1 AND m.legacy_id=?2",params![source,product],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let (Some(dentist),Some((kind,material)))=(dentist,item) else{report.conflicts+=1;continue;};
                let reference=format!("LEGACY-{source}-{id}");
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM orders WHERE reference=?1)",[&reference],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO orders(reference,dentist_id,received_on,due_on,notes) VALUES(?1,?2,?3,NULLIF(?4,''),'Import ProLab : vérifier avant facturation')",params![reference,dentist,fields[3],fields[4]]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                for _ in 0..quantity{
                    tx.execute("INSERT INTO prostheses(order_id,kind,material,stage) VALUES(?1,?2,?3,?4)",params![dest,kind,material,fields[6]]).map_err(|e|e.to_string())?;
                    // No invented historical transitions or quality-control records.
                }
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            _=>unreachable!()
        }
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
    if dataset==Dataset::Clients{return import(db,file,source,actor);}
    let report=preview_dataset(db,file,source,dataset)?;
    if report.conflicts>0{return Err(format!("Import annulé : {}",report.summary()));}
    crate::backup::create(db,&crate::backup::directory(db)?)?;
    process(db,file,source,actor,dataset,true)
}
#[cfg(test)]
mod dataset_tests{
    use super::*;
    #[test]fn products_orders(){
        let dir=std::env::temp_dir().join(format!("novalab-orders-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("input.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(&f,"legacy_id;name\n1;Dr Exemple\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Clients).unwrap();
        std::fs::write(&f,"legacy_id;kind;material;price_dzd\n5;Couronne;Zircone;12000,50\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Products).unwrap().new,1);
        assert!(crate::database::load_catalogue(&db).unwrap().is_empty());
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Products).unwrap();
        assert_eq!(crate::database::load_catalogue(&db).unwrap()[0].price_minor,1200050);
        std::fs::write(&f,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n8;1;5;2020-01-01;2020-01-10;2;livree\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Orders).unwrap();
        let order=crate::database::load_orders(&db).unwrap().remove(0);
        assert_eq!(order.total,2);assert_eq!(order.status,"delivered");
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Orders).unwrap().unchanged,1);
        assert!(crate::database::issue_invoice(&db,order.id,"TEST").is_err());
        std::fs::write(&f,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n9;99;5;2020-01-01;;1;reception\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Orders).unwrap().conflicts,1);
        assert_eq!(crate::database::load_orders(&db).unwrap().len(),1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
