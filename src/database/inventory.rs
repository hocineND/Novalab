use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct StockItem {pub id:i64,pub name:String,pub unit:String,pub threshold:i64,pub balance:i64}
#[derive(Debug,Clone)]
pub struct StockLot {pub id:i64,pub batch:String,pub expiry:String,pub balance:i64,pub expired:bool,pub unit_cost:Option<i64>}
#[derive(Debug,Clone)]
pub struct StockMovement {pub delta:i64,pub reason:String,pub date:String,pub prosthesis:Option<i64>}
pub fn stock_items(path:&Path)->SqlResult<Vec<StockItem>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT i.id,i.name,i.unit,i.threshold,COALESCE(SUM(CASE WHEN l.expiry='' OR l.expiry>=date('now','localtime') THEN l.balance ELSE 0 END),0) FROM stock_items i LEFT JOIN stock_lots l ON l.item_id=i.id GROUP BY i.id ORDER BY i.name")?;
    let rows=s.query_map([],|r|Ok(StockItem{id:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,threshold:r.get(3)?,balance:r.get(4)?}))?;
    let result=rows.collect();result
}
pub fn stock_lots(path:&Path,item:i64)->SqlResult<Vec<StockLot>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,item_id,batch,expiry,balance,expiry<>'' AND expiry<date('now','localtime'),unit_cost_minor FROM stock_lots WHERE item_id=?1 ORDER BY expiry='',expiry,id")?;
    let rows=s.query_map([item],|r|Ok(StockLot{id:r.get(0)?,batch:r.get(2)?,expiry:r.get(3)?,balance:r.get(4)?,expired:r.get(5)?,unit_cost:r.get(6)?}))?;
    let result=rows.collect();result
}
pub fn stock_movements(path:&Path,lot:i64)->SqlResult<Vec<StockMovement>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT delta,reason,datetime(changed_at,'localtime'),prosthesis_id FROM stock_movements WHERE lot_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([lot],|r|Ok(StockMovement{delta:r.get(0)?,reason:r.get(1)?,date:r.get(2)?,prosthesis:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn add_stock_item(path:&Path,name:&str,unit:&str,threshold:i64)->SqlResult<()>{
    if name.trim().is_empty() || unit.trim().is_empty() || threshold<0{return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO stock_items(name,unit,threshold) VALUES(?1,?2,?3)",params![name.trim(),unit.trim(),threshold])?;
    Ok(())
}
pub fn add_stock_lot(path:&Path,item:i64,batch:&str,expiry:&str)->SqlResult<()>{
    if batch.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO stock_lots(item_id,batch,expiry) VALUES(?1,?2,?3)",params![item,batch.trim(),expiry.trim()])?;
    Ok(())
}
pub fn move_stock(path:&Path,lot:i64,delta:i64,reason:&str,prosthesis:Option<i64>)->SqlResult<()>{
    if delta==0 || reason.trim().is_empty() || (delta>0 && prosthesis.is_some()){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (balance,expired,unit_cost):(i64,bool,Option<i64>)=tx.query_row("SELECT balance,expiry<>'' AND expiry<date('now','localtime'),unit_cost_minor FROM stock_lots WHERE id=?1",[lot],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let next=balance.checked_add(delta).filter(|n|*n>=0).ok_or(rusqlite::Error::InvalidQuery)?;
    if prosthesis.is_some() && expired{return Err(rusqlite::Error::InvalidQuery);}
    if let Some(id)=prosthesis {
        let eligible:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses WHERE id=?1 AND stage NOT IN ('prete','livree'))",[id],|r|r.get(0))?;
        if !eligible{return Err(rusqlite::Error::InvalidQuery);}
    }
    tx.execute("UPDATE stock_lots SET balance=?1 WHERE id=?2",params![next,lot])?;
    let cost=match (prosthesis,unit_cost){(Some(_),Some(rate))=>Some(super::proportional_cost(rate,delta.checked_neg().ok_or(rusqlite::Error::InvalidQuery)?,1000).ok_or(rusqlite::Error::InvalidQuery)?),_=>None};
    tx.execute("INSERT INTO stock_movements(lot_id,delta,reason,prosthesis_id,consumption_cost_minor) VALUES(?1,?2,?3,?4,?5)",params![lot,delta,reason.trim(),prosthesis,cost])?;
    if let Some(id)=prosthesis{super::costing::invalidate_cost_review(&tx,id)?;}
    tx.commit()
}

pub fn set_lot_cost(path:&Path,lot:i64,rate:i64,actor:&str)->SqlResult<()>{
    if rate<0{return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if tx.execute("UPDATE stock_lots SET unit_cost_minor=?1 WHERE id=?2",params![rate,lot])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût unitaire du lot modifié',?2)",params![actor,lot.to_string()])?;
    tx.commit()
}

#[derive(Debug,Clone)]
pub struct BarcodeMatch{pub code:String,pub item_id:Option<i64>,pub gs1:Option<Gs1Fields>}
#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Gs1Fields{pub gtin:String,pub batch:Option<String>,pub expiry:Option<String>,pub serial:Option<String>}
fn clean_code(code:&str)->Result<&str,String>{
    let code=code.trim();
    if code.is_empty()||code.len()>128||!code.bytes().all(|b|b.is_ascii_graphic()||b==b' '){
        return Err("Code-barres invalide ou non pris en charge.".into());
    }
    // Preserve leading zeros and case. A product identifier is not a quantity.
    Ok(code)
}
// Deliberately bounded subset of GS1 element strings. Unknown AIs are
// rejected rather than guessed. No network lookup or quantity inference.
fn gtin_valid(s:&str)->bool{
    if s.len()!=14||!s.bytes().all(|b|b.is_ascii_digit()){return false;}
    let sum:u32=s.bytes().rev().enumerate().map(|(i,b)|u32::from(b-b'0')*if i%2==0{1}else{3}).sum();
    sum%10==0
}
fn gs1_expiry(s:&str)->Result<String,String>{
    if s.len()!=6||!s.bytes().all(|b|b.is_ascii_digit()){return Err("Date GS1 invalide.".into());}
    // Supported operational century: 2000–2099. Day 00 is deliberately
    // rejected for healthcare stock; do not invent an expiry day.
    let date=format!("20{}-{}-{}",&s[..2],&s[2..4],&s[4..]);
    if !crate::date_valid(&date){return Err("Date GS1 invalide : jour exact requis.".into());}
    Ok(date)
}
fn variable_valid(s:&str)->bool{
    // GS1 character set 82: digits, letters and the allowed punctuation.
    !s.is_empty()&&s.len()<=20&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"!\"%&'()*+,-./:;<=>?_".contains(&b))
}
fn apply_ai(out:&mut Gs1Fields,ai:&str,value:&str)->Result<(),String>{
    match ai{
        "01" if out.gtin.is_empty()&&gtin_valid(value)=>out.gtin=value.into(),
        "10" if out.batch.is_none()&&variable_valid(value)=>out.batch=Some(value.into()),
        "17" if out.expiry.is_none()=>out.expiry=Some(gs1_expiry(value)?),
        "21" if out.serial.is_none()&&variable_valid(value)=>out.serial=Some(value.into()),
        "01"|"10"|"17"|"21"=>return Err(format!("Champ GS1 ({ai}) invalide ou répété.")),
        _=>return Err(format!("Identifiant GS1 ({ai}) non pris en charge.")),
    }
    Ok(())
}
pub fn decode_gs1(raw:&str)->Result<Option<Gs1Fields>,String>{
    let s=raw.trim_matches(|c:char|c==' '||c=='\r'||c=='\n'||c=='\t');
    let prefixed=s.starts_with("]d2")||s.starts_with("]C1")||s.starts_with("]Q3");
    let s=if prefixed{&s[3..]}else{s};
    let structured=prefixed||s.starts_with('(')||s.contains('\x1d');
    if !structured{return Ok(None);}
    if s.len()>256||!s.is_ascii(){return Err("Code GS1 invalide ou trop long.".into());}
    let mut out=Gs1Fields::default();
    if s.starts_with('('){
        // Human-readable element strings: parentheses delimit AIs.
        let mut rest=s;
        while !rest.is_empty(){
            let ai_end=rest.find(')').ok_or("Identifiant GS1 incomplet.")?;
            if !rest.starts_with('(')||ai_end!=3{return Err("Identifiant GS1 non pris en charge.".into());}
            let ai=&rest[1..3];
            rest=&rest[4..];
            let end=rest.find('(').unwrap_or(rest.len());
            apply_ai(&mut out,ai,&rest[..end])?;
            rest=&rest[end..];
        }
    }else{
        let mut rest=s;
        if let Some(t)=rest.strip_prefix('\x1d'){rest=t;}
        while !rest.is_empty(){
            let ai=rest.get(..2).ok_or("Identifiant GS1 incomplet.")?;
            rest=&rest[2..];
            let (end,variable)=match ai{
                "01"=>(14,false),"17"=>(6,false),
                "10"|"21"=>(rest.find('\x1d').unwrap_or(rest.len()),true),
                _=>return Err(format!("Identifiant GS1 ({ai}) non pris en charge.")),
            };
            let value=rest.get(..end).ok_or("Données GS1 incomplètes.")?;
            apply_ai(&mut out,ai,value)?;
            rest=&rest[end..];
            if variable{if let Some(t)=rest.strip_prefix('\x1d'){rest=t;}}
            else if rest.starts_with('\x1d'){return Err("Séparateur GS1 inattendu.".into());}
        }
    }
    if out.gtin.is_empty(){return Err("GTIN GS1 (01) obligatoire.".into());}
    Ok(Some(out))
}
pub fn find_stock_barcode(path:&Path,code:&str)->Result<BarcodeMatch,String>{
    use rusqlite::OptionalExtension;
    let gs1=decode_gs1(code)?;
    let code=clean_code(gs1.as_ref().map(|g|g.gtin.as_str()).unwrap_or(code))?;
    let c=open(path).map_err(|e|e.to_string())?;
    let item_id=c.query_row("SELECT item_id FROM stock_barcodes WHERE code=?1",[code],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
    Ok(BarcodeMatch{code:code.into(),item_id,gs1})
}
/// Explicit receipt; a scan alone never changes balances. Unknown identifiers
/// may be associated with an existing article or a newly created article.
pub enum ReceiptItem<'a>{Existing(i64),New{name:&'a str,unit:&'a str,threshold:i64}}
pub struct StockReceipt<'a>{pub code:&'a str,pub item:ReceiptItem<'a>,pub batch:&'a str,pub expiry:&'a str,pub quantity:i64}
pub fn receive_scanned_stock(path:&Path,actor:&crate::auth::Account,receipt:StockReceipt<'_>)->Result<(i64,i64),String>{
    use rusqlite::OptionalExtension;
    let err=|e:rusqlite::Error|e.to_string();
    let code=clean_code(receipt.code)?;
    let batch=receipt.batch.trim();let expiry=receipt.expiry.trim();
    if batch.is_empty()||batch.chars().count()>120||batch.chars().any(char::is_control)||!crate::date_valid(expiry)||receipt.quantity<=0{
        return Err("Vérifiez le lot, la date et la quantité positive.".into());
    }
    let mut c=open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if actor.role!=crate::auth::Role::Admin||!tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Accès refusé.".into());}
    let mapped:Option<i64>=tx.query_row("SELECT item_id FROM stock_barcodes WHERE code=?1",[code],|r|r.get(0)).optional().map_err(err)?;
    let item=match receipt.item{
        ReceiptItem::Existing(id)=>{
            if mapped.is_some_and(|existing|existing!=id){return Err("Ce code est déjà associé à un autre article.".into());}
            if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_items WHERE id=?1)",[id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Article introuvable.".into());}
            id
        },
        ReceiptItem::New{name,unit,threshold}=>{
            if mapped.is_some(){return Err("Ce code est déjà connu. Sélectionnez son article.".into());}
            let name=name.trim();let unit=unit.trim();
            if name.is_empty()||unit.is_empty()||name.chars().count()>160||unit.chars().count()>32||name.chars().any(char::is_control)||unit.chars().any(char::is_control)||threshold<0{return Err("Nom, unité ou seuil invalide.".into());}
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_items WHERE name=?1 COLLATE NOCASE AND unit=?2 COLLATE NOCASE)",params![name,unit],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Article déjà existant. Associez le code à cet article.".into());}
            tx.execute("INSERT INTO stock_items(name,unit,threshold) VALUES(?1,?2,?3)",params![name,unit,threshold]).map_err(err)?;
            tx.last_insert_rowid()
        }
    };
    let expired:bool=tx.query_row("SELECT ?1<>'' AND ?1<date('now','localtime')",[expiry],|r|r.get(0)).map_err(err)?;
    if expired{return Err("Lot expiré : réception refusée.".into());}
    let existing:Option<(i64,String,i64)>=tx.query_row("SELECT id,expiry,balance FROM stock_lots WHERE item_id=?1 AND batch=?2",params![item,batch],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
    let (lot,balance)=match existing{
        Some((id,saved,balance))=>{
            if saved!=expiry{return Err("Date d’expiration différente pour ce lot. Vérifiez l’étiquette.".into());}
            (id,balance)
        },
        None=>{tx.execute("INSERT INTO stock_lots(item_id,batch,expiry) VALUES(?1,?2,?3)",params![item,batch,expiry]).map_err(err)?;(tx.last_insert_rowid(),0)}
    };
    let next=balance.checked_add(receipt.quantity).ok_or("Quantité trop grande.")?;
    if mapped.is_none(){tx.execute("INSERT INTO stock_barcodes(code,item_id) VALUES(?1,?2)",params![code,item]).map_err(err)?;}
    tx.execute("UPDATE stock_lots SET balance=?1 WHERE id=?2",params![next,lot]).map_err(err)?;
    tx.execute("INSERT INTO stock_movements(lot_id,delta,reason) VALUES(?1,?2,'Réception par code-barres')",params![lot,receipt.quantity]).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Réception stock par code-barres',?2)",params![actor.username,format!("article #{item}, lot #{lot}")]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok((item,lot))
}
#[cfg(test)]
mod barcode_tests{
    use super::*;
    #[test]fn gs1_supported_formats_and_validation(){
        let expected=Gs1Fields{gtin:"09504000059118".into(),batch:Some("7654321D".into()),expiry:Some("2027-12-31".into()),serial:Some("10987".into())};
        assert_eq!(decode_gs1("(01)09504000059118(17)271231(10)7654321D(21)10987").unwrap(),Some(expected.clone()));
        assert_eq!(decode_gs1("]d2010950400005911817271231107654321D\x1d2110987").unwrap(),Some(expected));
        assert!(decode_gs1("(01)09504000059119(17)271231").is_err());
        assert!(decode_gs1("(01)09504000059118(17)270200").is_err());
        assert!(decode_gs1("(01)09504000059118(17)270229").is_err());
        assert!(decode_gs1("(01)09504000059118(10)A(10)B").is_err());
        assert!(decode_gs1("(01)09504000059118(99)X").is_err());
        assert!(decode_gs1("]d201123").is_err());
        assert_eq!(decode_gs1("001234").unwrap(),None);
        assert_eq!(decode_gs1("09504000059118").unwrap(),None);
    }
    #[test]fn receipt_is_atomic_and_reuses_lots(){
        let root=std::env::temp_dir().join(format!("novalab-stock-scan-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let path=root.join("data").join("novalab.db");
        crate::database::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let admin=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        assert_eq!(find_stock_barcode(&path,"001234").unwrap().item_id,None);
        let (item,lot)=receive_scanned_stock(&path,&admin,StockReceipt{code:"001234",item:ReceiptItem::New{name:"Zircone",unit:"g",threshold:1000},batch:"L01",expiry:"",quantity:5000}).unwrap();
        assert_eq!(find_stock_barcode(&path,"001234").unwrap().item_id,Some(item));
        assert_eq!(find_stock_barcode(&path,"1234").unwrap().item_id,None);
        assert_eq!(receive_scanned_stock(&path,&admin,StockReceipt{code:"001234",item:ReceiptItem::Existing(item),batch:"L01",expiry:"",quantity:2000}).unwrap(),(item,lot));
        assert_eq!(stock_items(&path).unwrap()[0].balance,7000);
        assert_eq!(stock_lots(&path,item).unwrap().len(),1);
        assert!(receive_scanned_stock(&path,&admin,StockReceipt{code:"001234",item:ReceiptItem::Existing(item),batch:"L01",expiry:"2099-01-01",quantity:1000}).is_err());
        assert!(receive_scanned_stock(&path,&admin,StockReceipt{code:"bad-lot",item:ReceiptItem::New{name:"Autre",unit:"g",threshold:0},batch:"X",expiry:"2000-01-01",quantity:1000}).is_err());
        assert_eq!(stock_items(&path).unwrap().len(),1);
        assert_eq!(find_stock_barcode(&path,"bad-lot").unwrap().item_id,None);
        assert_eq!(stock_movements(&path,lot).unwrap().len(),2);
        let (gs_item,_)=receive_scanned_stock(&path,&admin,StockReceipt{code:"09504000059118",item:ReceiptItem::Existing(item),batch:"GS1-A",expiry:"2099-12-31",quantity:1000}).unwrap();
        let gs=find_stock_barcode(&path,"(01)09504000059118(17)991231(10)GS1-A").unwrap();
        assert_eq!(gs.item_id,Some(gs_item));assert_eq!(gs.code,"09504000059118");
        assert_eq!(gs.gs1.unwrap().batch.as_deref(),Some("GS1-A"));
        crate::auth::create(&path,Some(admin.id),"tech","Test-only-password-456",crate::auth::Role::Technician).unwrap();
        let tech=crate::auth::login(&path,"tech","Test-only-password-456").unwrap();
        assert!(receive_scanned_stock(&path,&tech,StockReceipt{code:"001234",item:ReceiptItem::Existing(item),batch:"L01",expiry:"",quantity:1000}).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
