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
pub enum Dataset {#[default] Clients, Products, Orders, Invoices, Payments, Expenses, Stock, Prostheses, Agenda}
impl Dataset{
    pub fn label(self)->&'static str{match self{Self::Clients=>"Clients",Self::Products=>"Catalogue",Self::Orders=>"Commandes",Self::Invoices=>"Factures historiques",Self::Payments=>"Règlements historiques",Self::Expenses=>"Dépenses historiques",Self::Stock=>"Stock historique",Self::Prostheses=>"Détails prothèses",Self::Agenda=>"Agenda"}}
    pub fn header(self)->&'static str{match self{Self::Clients=>"legacy_id;name",Self::Products=>"legacy_id;kind;material;price_dzd",Self::Orders=>"legacy_id;client_id;product_id;received_on;due_on;quantity;stage",Self::Invoices=>"legacy_id;order_id;number;issued_on;total_dzd;balance_dzd",Self::Payments=>"legacy_id;invoice_id;paid_on;amount_dzd;method;reference",Self::Expenses=>"legacy_id;category;description;spent_on;amount_dzd",Self::Stock=>"legacy_id;name;unit;threshold;batch;expiry;quantity",Self::Prostheses=>"legacy_id;order_id;unit_index;teeth;shade;technician;batch",Self::Agenda=>"legacy_id;title;date;time;done"}}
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
            Dataset::Invoices=>{
                let order=parse_id(fields[1])?;
                let total=crate::database::parse_price(fields[4]).ok_or("Total invalide")?;
                let balance=crate::database::parse_price(fields[5]).ok_or("Solde invalide")?;
                if fields[2].is_empty()||!valid_date(fields[3])||balance>total{return Err(format!("Facture invalide : {id}"));}
                let target:Option<(i64,String,String)>=tx.query_row("SELECT o.id,o.reference,d.name FROM legacy_order_map m JOIN orders o ON o.id=m.order_id JOIN dentists d ON d.id=o.dentist_id WHERE m.source=?1 AND m.legacy_id=?2",params![source,order],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
                let Some((order_id,reference,client))=target else{report.conflicts+=1;continue;};
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM invoices WHERE number=?1 OR order_id=?2)",params![fields[2],order_id],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO invoices(order_id,number,client_name,order_reference,issued_on,total_minor) VALUES(?1,?2,?3,?4,?5,?6)",params![order_id,fields[2],client,reference,fields[3],total]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute("INSERT INTO legacy_invoice_map(source,legacy_id,invoice_id,snapshot,expected_balance) VALUES(?1,?2,?3,?4,?5)",params![source,id,dest,snapshot,balance]).map_err(|e|e.to_string())?;
                tx.execute("INSERT INTO legacy_invoice_details(invoice_id,description,amount_minor) VALUES(?1,'Total historique importé — détails originaux à conserver',?2)",params![dest,total]).map_err(|e|e.to_string())?;
            },
            Dataset::Payments=>{
                let invoice=parse_id(fields[1])?;
                let amount=crate::database::parse_price(fields[3]).filter(|n|*n>0).ok_or("Montant de règlement invalide")?;
                if !valid_date(fields[2])||!["Espèces","Virement","Chèque","Autre"].contains(&fields[4]){return Err(format!("Date ou mode de règlement invalide : {id}"));}
                let target:Option<(i64,i64)>=tx.query_row("SELECT i.id,i.total_minor-m.expected_balance-COALESCE((SELECT SUM(p.amount_minor) FROM payments p JOIN legacy_payment_map l ON l.payment_id=p.id WHERE p.invoice_id=i.id),0) FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id WHERE m.source=?1 AND m.legacy_id=?2 AND NOT EXISTS(SELECT 1 FROM payments p WHERE p.invoice_id=i.id AND NOT EXISTS(SELECT 1 FROM legacy_payment_map l WHERE l.payment_id=p.id))",params![source,invoice],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let Some((invoice_id,remaining))=target else{report.conflicts+=1;continue;};
                if amount>remaining{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,paid_on) VALUES(?1,?2,?3,?4,?5)",params![invoice_id,amount,fields[4],fields[5],fields[2]]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            Dataset::Expenses=>{
                let amount=crate::database::parse_price(fields[4]).filter(|n|*n>0).ok_or("Montant de dépense invalide")?;
                if fields[1].is_empty()||fields[2].is_empty()||!valid_date(fields[3]){return Err(format!("Dépense invalide : {id}"));}
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM expenses WHERE category=?1 AND description=?2 AND spent_on=?3 AND amount_minor=?4)",params![fields[1],fields[2],fields[3],amount],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO expenses(category,description,spent_on,amount_minor) VALUES(?1,?2,?3,?4)",params![fields[1],fields[2],fields[3],amount]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            Dataset::Stock=>{
                let threshold=crate::quantity(fields[3]).ok_or("Seuil invalide")?;
                let quantity=crate::quantity(fields[6]).ok_or("Quantité invalide")?;
                if fields[1].is_empty()||fields[2].is_empty()||fields[4].is_empty()||(!fields[5].is_empty()&&!valid_date(fields[5])){return Err(format!("Stock invalide : {id} ; lot réel requis"));}
                let existing:Option<(i64,i64)>=tx.query_row("SELECT id,threshold FROM stock_items WHERE name=?1 AND unit=?2",params![fields[1],fields[2]],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
                let item=if let Some((item,old_threshold))=existing {
                    if old_threshold!=threshold{report.conflicts+=1;continue;}
                    item
                }else{
                    tx.execute("INSERT INTO stock_items(name,unit,threshold) VALUES(?1,?2,?3)",params![fields[1],fields[2],threshold]).map_err(|e|e.to_string())?;
                    tx.last_insert_rowid()
                };
                let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_lots WHERE item_id=?1 AND batch=?2)",params![item,fields[4]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if exists{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO stock_lots(item_id,batch,expiry,balance) VALUES(?1,?2,?3,?4)",params![item,fields[4],fields[5],quantity]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
                if quantity>0{tx.execute("INSERT INTO stock_movements(lot_id,delta,reason) VALUES(?1,?2,'Solde initial importé de ProLab')",params![dest,quantity]).map_err(|e|e.to_string())?;}
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            Dataset::Prostheses=>{
                let order=parse_id(fields[1])?;
                let index=parse_id(fields[2])?;
                if index>1000||!crate::database::fdi_valid(fields[3]){return Err(format!("Indice ou dents FDI invalides : {id}"));}
                let target:Option<(i64,String,String,String,String,Option<i64>)>=tx.query_row("SELECT p.id,p.tooth_numbers,p.shade,p.technician,p.batch,p.personnel_id FROM legacy_order_map m JOIN prostheses p ON p.order_id=m.order_id WHERE m.source=?1 AND m.legacy_id=?2 ORDER BY p.id LIMIT 1 OFFSET ?3",params![source,order,index-1],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|e|e.to_string())?;
                let Some((dest,teeth,shade,tech,batch,person))=target else{report.conflicts+=1;continue;};
                let mapped:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_prosthesis_map WHERE prosthesis_id=?1)",[dest],|r|r.get(0)).map_err(|e|e.to_string())?;
                let touched:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM stage_history WHERE prosthesis_id=?1) OR EXISTS(SELECT 1 FROM trace_history WHERE prosthesis_id=?1)",[dest],|r|r.get(0)).map_err(|e|e.to_string())?;
                if mapped||touched||person.is_some()||!teeth.is_empty()||!shade.is_empty()||!tech.is_empty()||!batch.is_empty(){report.conflicts+=1;continue;}
                tx.execute("UPDATE prostheses SET tooth_numbers=?1,shade=?2,technician=?3,batch=?4 WHERE id=?5",params![fields[3],fields[4],fields[5],fields[6],dest]).map_err(|e|e.to_string())?;
                tx.execute(insert,params![source,id,dest,snapshot]).map_err(|e|e.to_string())?;
            },
            Dataset::Agenda=>{
                let done=match fields[4]{"0"=>false,"1"=>true,_=>return Err("État agenda : 0 ou 1 requis".into())};
                if fields[1].is_empty()||!valid_date(fields[2])||!crate::valid_time(fields[3]){return Err(format!("Événement invalide : {id}"));}
                let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM agenda WHERE title=?1 AND event_date=?2 AND event_time=?3)",params![fields[1],fields[2],fields[3]],|r|r.get(0)).map_err(|e|e.to_string())?;
                if duplicate{report.conflicts+=1;continue;}
                tx.execute("INSERT INTO agenda(title,event_date,event_time,done) VALUES(?1,?2,?3,?4)",params![fields[1],fields[2],fields[3],done]).map_err(|e|e.to_string())?;
                let dest=tx.last_insert_rowid();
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
        std::fs::write(&f,"legacy_id;order_id;number;issued_on;total_dzd;balance_dzd\n20;8;OLD-20;2020-01-11;20000;5000\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Invoices).unwrap();
        let invoice=crate::database::load_invoices(&db).unwrap().remove(0);
        assert_eq!(invoice.total,2000000);
        assert!(crate::database::record_payment(&db,invoice.id,100,"Espèces","").is_err());
        assert!(reconciliation(&db).unwrap()[0].contains("ÉCART"));
        std::fs::write(&f,"legacy_id;invoice_id;paid_on;amount_dzd;method;reference\n30;20;2020-01-12;15000;Espèces;OLD-P\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Payments).unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Payments).unwrap().unchanged,1);
        assert!(reconciliation(&db).unwrap()[0].ends_with("OK"));
        crate::database::record_payment(&db,invoice.id,100,"Espèces","").unwrap();
        std::fs::write(&f,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n9;99;5;2020-01-01;;1;reception\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Orders).unwrap().conflicts,1);
        assert_eq!(crate::database::load_orders(&db).unwrap().len(),1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

pub fn reconciliation(db:&Path)->Result<Vec<String>,String>{
    let c=crate::database::open(db).map_err(|e|e.to_string())?;
    let mut s=c.prepare("SELECT i.number,m.expected_balance,i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p JOIN legacy_payment_map l ON l.payment_id=p.id WHERE p.invoice_id=i.id),0) FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id ORDER BY i.id").map_err(|e|e.to_string())?;
    let rows=s.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))).map_err(|e|e.to_string())?;
    rows.map(|row|{let (number,expected,actual)=row.map_err(|e|e.to_string())?;Ok(format!("{} | Solde historique attendu : {} | Reconstitué : {} | {}",number,crate::database::money(expected,"dzd"),crate::database::money(actual,"dzd"),if expected==actual{"OK"}else{"ÉCART"}))}).collect()
}

#[cfg(test)]
mod stock_expense_tests {
    use super::*;
    #[test]fn stock_expense_import(){
        let dir=std::env::temp_dir().join(format!("novalab-stock-import-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("import.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(&f,"legacy_id;category;description;spent_on;amount_dzd\n1;Matériaux;Résine;2020-05-01;1200,50\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Expenses).unwrap().new,1);
        assert!(crate::database::load_expenses(&db).unwrap().is_empty());
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Expenses).unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Expenses).unwrap().unchanged,1);
        std::fs::write(&f,"legacy_id;name;unit;threshold;batch;expiry;quantity\n1;Zircone;g;2;LOT-A;;10,125\n2;Zircone;g;2;LOT-B;2000-01-01;5\n").unwrap();
        import_dataset(&db,&f,"prolab","testadmin",Dataset::Stock).unwrap();
        let items=crate::database::stock_items(&db).unwrap();
        assert_eq!(items.len(),1);assert_eq!(items[0].balance,10125);
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Stock).unwrap().unchanged,2);
        std::fs::write(&f,"legacy_id;name;unit;threshold;batch;expiry;quantity\n3;Zircone;g;2;LOT-A;;8\n").unwrap();
        assert_eq!(preview_dataset(&db,&f,"prolab",Dataset::Stock).unwrap().conflicts,1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod detail_agenda_tests{
    use super::*;
    #[test]fn detail_and_agenda(){
        let dir=std::env::temp_dir().join(format!("novalab-details-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let db=dir.join("data/test.sqlite");let f=dir.join("import.csv");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        for (dataset,content) in [
            (Dataset::Clients,"legacy_id;name\n1;Dr Exemple\n"),
            (Dataset::Products,"legacy_id;kind;material;price_dzd\n1;Couronne;Zircone;1000\n"),
            (Dataset::Orders,"legacy_id;client_id;product_id;received_on;due_on;quantity;stage\n1;1;1;2020-01-01;;2;livree\n"),
            (Dataset::Prostheses,"legacy_id;order_id;unit_index;teeth;shade;technician;batch\n5;1;2;21;A2;Technicien A;LOT-A\n"),
            (Dataset::Agenda,"legacy_id;title;date;time;done\n1;Livraison laboratoire;2020-01-02;09:30;1\n")
        ]{
            std::fs::write(&f,content).unwrap();
            assert_eq!(preview_dataset(&db,&f,"prolab",dataset).unwrap().new,1);
            import_dataset(&db,&f,"prolab","testadmin",dataset).unwrap();
            assert_eq!(preview_dataset(&db,&f,"prolab",dataset).unwrap().unchanged,1);
        }
        let order=crate::database::load_orders(&db).unwrap().remove(0);
        let p=crate::database::load_prostheses(&db,order.id).unwrap();
        assert_eq!(p.len(),2);assert_eq!(p.iter().filter(|x|x.teeth=="21").count(),1);
        assert!(crate::database::load_agenda(&db).unwrap()[0].done);
        std::fs::write(&f,"legacy_id;order_id;unit_index;teeth;shade;technician;batch\n6;1;2;22;;;;\n").unwrap();
        assert!(preview_dataset(&db,&f,"prolab",Dataset::Prostheses).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
