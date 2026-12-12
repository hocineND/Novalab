use rusqlite::{params,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct StockItem {pub id:i64,pub variant_id:Option<i64>,pub family:Option<String>,pub name:String,pub unit:String,pub threshold:i64,pub balance:i64,pub manufacturer:String,pub expiring_lots:i64,pub expired_lots:i64}
#[derive(Debug,Clone)]
pub struct StockLot {pub id:i64,pub batch:String,pub expiry:String,pub balance:i64,pub expired:bool,pub unit_cost:Option<i64>,pub expiring:bool}
#[derive(Debug,Clone)]
pub struct StockMovement {pub delta:i64,pub reason:String,pub date:String,pub prosthesis:Option<i64>}
#[derive(Debug,Clone)]
pub struct InventoryCountLine{pub id:i64,pub item:String,pub unit:String,pub batch:String,pub expiry:String,pub expected:i64,pub counted:Option<i64>}
#[derive(Debug,Clone,Copy)]
pub struct InventoryCountDraft{pub id:i64,pub started:String}
pub fn stock_items(path:&Path)->SqlResult<Vec<StockItem>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT i.id,i.name,i.unit,i.threshold,COALESCE(SUM(CASE WHEN l.expiry='' OR l.expiry>=date('now','localtime') THEN l.balance ELSE 0 END),0),i.manufacturer,COALESCE(SUM(CASE WHEN l.balance>0 AND l.expiry<>'' AND l.expiry>=date('now','localtime') AND l.expiry<=date('now','localtime','+30 days') THEN 1 ELSE 0 END),0),COALESCE(SUM(CASE WHEN l.balance>0 AND l.expiry<>'' AND l.expiry<date('now','localtime') THEN 1 ELSE 0 END),0)  ,i.variant_id,(SELECT family FROM product_variants WHERE id=i.variant_id) FROM stock_items i LEFT JOIN stock_lots l ON l.item_id=i.id GROUP BY i.id ORDER BY i.name")?;
    let rows=s.query_map([],|r|Ok(StockItem{id:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,threshold:r.get(3)?,balance:r.get(4)?,manufacturer:r.get(5)?,expiring_lots:r.get(6)?,expired_lots:r.get(7)?,variant_id:r.get(8)?,family:r.get(9)?}))?;
    let result=rows.collect();result
}
pub fn stock_lots(path:&Path,item:i64)->SqlResult<Vec<StockLot>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,item_id,batch,expiry,balance,expiry<>'' AND expiry<date('now','localtime'),unit_cost_minor,expiry<>'' AND expiry>=date('now','localtime') AND expiry<=date('now','localtime','+30 days') FROM stock_lots WHERE item_id=?1 ORDER BY expiry='',expiry,id")?;
    let rows=s.query_map([item],|r|Ok(StockLot{id:r.get(0)?,batch:r.get(2)?,expiry:r.get(3)?,balance:r.get(4)?,expired:r.get(5)?,unit_cost:r.get(6)?,expiring:r.get(7)?}))?;
    let result=rows.collect();result
}
pub fn stock_movements(path:&Path,lot:i64)->SqlResult<Vec<StockMovement>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT delta,reason,datetime(changed_at,'localtime'),prosthesis_id FROM stock_movements WHERE lot_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([lot],|r|Ok(StockMovement{delta:r.get(0)?,reason:r.get(1)?,date:r.get(2)?,prosthesis:r.get(3)?}))?;
    let result=rows.collect();result
}
pub fn open_inventory_count(path:&Path)->SqlResult<Option<InventoryCountDraft>>{
    use rusqlite::OptionalExtension;
    let c=open(path)?;c.query_row("SELECT id,started_at FROM stock_counts WHERE status='open'",[],|r|Ok(InventoryCountDraft{id:r.get(0)?,started:r.get(1)?})).optional()
}
pub fn inventory_count_lines(path:&Path,count:i64)->SqlResult<Vec<InventoryCountLine>>{
    let c=open(path)?;let mut q=c.prepare("SELECT x.id,i.name,i.unit,l.batch,l.expiry,x.expected_balance,x.counted_balance FROM stock_count_lines x JOIN stock_lots l ON l.id=x.lot_id JOIN stock_items i ON i.id=l.item_id WHERE x.count_id=?1 ORDER BY i.name,l.expiry='',l.expiry,l.batch")?;
    let rows=q.query_map([count],|r|Ok(InventoryCountLine{id:r.get(0)?,item:r.get(1)?,unit:r.get(2)?,batch:r.get(3)?,expiry:r.get(4)?,expected:r.get(5)?,counted:r.get(6)?}))?;rows.collect()
}
fn check_inventory_admin(tx:&rusqlite::Transaction<'_>,actor:&crate::auth::Account)->Result<(),String>{
    if actor.role!=crate::auth::Role::Admin||!tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Accès refusé ou session expirée.".into());}Ok(())
}
pub fn start_inventory_count(path:&Path,actor:&crate::auth::Account)->Result<i64,String>{
    let mut c=open(path).map_err(|e|e.to_string())?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;check_inventory_admin(&tx,actor)?;
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_counts WHERE status='open')",[],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Un inventaire est déjà en cours. Reprenez-le ou annulez-le.".into());}
    tx.execute("INSERT INTO stock_counts(started_by) VALUES(?1)",[actor.id]).map_err(|e|e.to_string())?;let id=tx.last_insert_rowid();
    tx.execute("INSERT INTO stock_count_lines(count_id,lot_id,expected_balance) SELECT ?1,id,balance FROM stock_lots",[id]).map_err(|e|e.to_string())?;
    if tx.query_row("SELECT COUNT(*) FROM stock_count_lines WHERE count_id=?1",[id],|r|r.get::<_,i64>(0)).map_err(|e|e.to_string())?==0{return Err("Ajoutez d’abord un article avec un lot à inventorier.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Inventaire physique démarré',?2)",params![actor.username,format!("session #{id}")]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())?;Ok(id)
}
pub fn save_inventory_count_entries(path:&Path,actor:&crate::auth::Account,count:i64,counts:&[(i64,Option<i64>)])->Result<(),String>{
    let mut c=open(path).map_err(|e|e.to_string())?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;check_inventory_admin(&tx,actor)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_counts WHERE id=?1 AND status='open')",[count],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Cet inventaire n’est plus ouvert.".into());}
    let expected_count:i64=tx.query_row("SELECT COUNT(*) FROM stock_count_lines WHERE count_id=?1",[count],|r|r.get(0)).map_err(|e|e.to_string())?;
    if i64::try_from(counts.len()).ok()!=Some(expected_count){return Err("La liste des lots a changé. Rechargez l’inventaire.".into());}
    let mut seen=std::collections::BTreeSet::new();
    for (line,counted) in counts{
        if counted.is_some_and(|n|n<0)||!seen.insert(*line){return Err("Quantités invalides ou ligne répétée.".into());}
        let (lot,expected):(i64,i64)=tx.query_row("SELECT lot_id,expected_balance FROM stock_count_lines WHERE id=?1 AND count_id=?2",params![line,count],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|"Ligne d’inventaire introuvable.")?;
        let balance:i64=tx.query_row("SELECT balance FROM stock_lots WHERE id=?1",[lot],|r|r.get(0)).map_err(|_|"Lot introuvable.")?;
        if balance!=expected{return Err("Le stock a changé depuis le début du comptage. Annulez puis recommencez l’inventaire.".into());}
        tx.execute("UPDATE stock_count_lines SET counted_balance=?1 WHERE id=?2 AND count_id=?3",params![counted,line,count]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e|e.to_string())
}
pub fn post_inventory_count(path:&Path,actor:&crate::auth::Account,count:i64,reason:&str)->Result<(),String>{
    let reason=reason.trim();if reason.is_empty()||reason.chars().count()>500||reason.chars().any(char::is_control){return Err("Expliquez l’origine de cet inventaire avant validation.".into());}
    let mut c=open(path).map_err(|e|e.to_string())?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;check_inventory_admin(&tx,actor)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_counts WHERE id=?1 AND status='open')",[count],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{return Err("Cet inventaire n’est plus ouvert.".into());}
    let lines={let mut q=tx.prepare("SELECT id,lot_id,expected_balance,counted_balance FROM stock_count_lines WHERE count_id=?1 ORDER BY id").map_err(|e|e.to_string())?;let rows=q.query_map([count],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,Option<i64>>(3)?))).map_err(|e|e.to_string())?;rows.collect::<SqlResult<Vec<_>>>().map_err(|e|e.to_string())?};
    if lines.is_empty()||lines.iter().any(|line|line.3.is_none()){return Err("Enregistrez une quantité pour chaque lot avant de confirmer.".into());}
    for (_,lot,expected,counted) in &lines{
        let counted=counted.unwrap();let balance:i64=tx.query_row("SELECT balance FROM stock_lots WHERE id=?1",[lot],|r|r.get(0)).map_err(|_|"Lot introuvable.")?;
        if balance!=*expected{return Err("Le stock a changé depuis le début du comptage. Annulez puis recommencez l’inventaire.".into());}
        let delta=counted.checked_sub(*expected).ok_or("Écart de quantité hors limites.")?;
        if delta!=0{move_stock_tx(&tx,*lot,delta,&format!("Ajustement d’inventaire #{count}: {reason}"),None).map_err(|_|"Ajustement impossible : vérifiez la quantité et l’unité du lot.")?;}
    }
    tx.execute("UPDATE stock_counts SET status='posted',reason=?1,confirmed_by=?2,closed_at=datetime('now') WHERE id=?3 AND status='open'",params![reason,actor.id,count]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Inventaire physique confirmé',?2)",params![actor.username,format!("session #{count} · {} lot(s)",lines.len())]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
}
pub fn cancel_inventory_count(path:&Path,actor:&crate::auth::Account,count:i64)->Result<(),String>{
    let mut c=open(path).map_err(|e|e.to_string())?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;check_inventory_admin(&tx,actor)?;
    if tx.execute("UPDATE stock_counts SET status='cancelled',confirmed_by=?1,closed_at=datetime('now') WHERE id=?2 AND status='open'",params![actor.id,count]).map_err(|e|e.to_string())?!=1{return Err("Cet inventaire n’est plus ouvert.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Inventaire physique annulé',?2)",params![actor.username,format!("session #{count}")]).map_err(|e|e.to_string())?;tx.commit().map_err(|e|e.to_string())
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
pub(super) fn initial_stock_tx(tx:&rusqlite::Transaction<'_>,item:i64,quantity:i64,batch:&str,expiry:&str)->Result<(),String>{
    tx.execute("INSERT INTO stock_lots(item_id,batch,expiry) VALUES(?1,?2,?3)",params![item,batch.trim(),expiry.trim()]).map_err(|e|e.to_string())?;
    let lot=tx.last_insert_rowid();
    move_stock_tx(tx,lot,quantity,"Inventaire initial confirmé",None).map_err(|e|e.to_string())
}
pub fn move_stock(path:&Path,lot:i64,delta:i64,reason:&str,prosthesis:Option<i64>)->SqlResult<()>{
    if delta==0 || reason.trim().is_empty() || (delta>0 && prosthesis.is_some()){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    move_stock_tx(&tx,lot,delta,reason,prosthesis)?;
    tx.commit()
}
fn structured_quantity_ok(c:&rusqlite::Connection,item:i64,n:i64)->SqlResult<bool>{
    let (unit,family):(String,Option<String>)=c.query_row("SELECT i.unit,v.family FROM stock_items i LEFT JOIN product_variants v ON v.id=i.variant_id WHERE i.id=?1",[item],|r|Ok((r.get(0)?,r.get(1)?)))?;
    Ok(family.as_deref().map_or(true,|f|super::validate_structured_quantity(f,&unit,n)))
}
fn move_stock_tx(tx:&rusqlite::Transaction<'_>,lot:i64,delta:i64,reason:&str,prosthesis:Option<i64>)->SqlResult<()>{
    if delta==0||reason.trim().is_empty()||(delta>0&&prosthesis.is_some()){return Err(rusqlite::Error::InvalidQuery);}
    let (balance,expired,unit_cost):(i64,bool,Option<i64>)=tx.query_row("SELECT balance,expiry<>'' AND expiry<date('now','localtime'),unit_cost_minor FROM stock_lots WHERE id=?1",[lot],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let item:i64=tx.query_row("SELECT item_id FROM stock_lots WHERE id=?1",[lot],|r|r.get(0))?;
    if !structured_quantity_ok(tx,item,delta.checked_abs().ok_or(rusqlite::Error::InvalidQuery)?)?{return Err(rusqlite::Error::InvalidQuery);}
    let next=balance.checked_add(delta).filter(|n|*n>=0).ok_or(rusqlite::Error::InvalidQuery)?;
    if prosthesis.is_some() && expired{return Err(rusqlite::Error::InvalidQuery);}
    if let Some(id)=prosthesis {
        let eligible:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.cancelled=0 AND p.stage NOT IN ('prete','livree'))",[id],|r|r.get(0))?;
        if !eligible{return Err(rusqlite::Error::InvalidQuery);}
    }
    // An unpriced manual receipt must not inherit the previous known rate.
    tx.execute("UPDATE stock_lots SET balance=?1,unit_cost_minor=CASE WHEN ?3>0 THEN NULL ELSE unit_cost_minor END WHERE id=?2",params![next,lot,delta])?;
    let cost=match (prosthesis,unit_cost){(Some(_),Some(rate))=>Some(super::proportional_cost(rate,delta.checked_neg().ok_or(rusqlite::Error::InvalidQuery)?,1000).ok_or(rusqlite::Error::InvalidQuery)?),_=>None};
    tx.execute("INSERT INTO stock_movements(lot_id,delta,reason,prosthesis_id,consumption_cost_minor) VALUES(?1,?2,?3,?4,?5)",params![lot,delta,reason.trim(),prosthesis,cost])?;
    if let Some(id)=prosthesis{super::costing::invalidate_cost_review(tx,id)?;}
    Ok(())
}

pub fn set_lot_cost(path:&Path,lot:i64,rate:i64,actor:&str)->SqlResult<()>{
    if rate<0{return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if tx.execute("UPDATE stock_lots SET unit_cost_minor=?1 WHERE id=?2",params![rate,lot])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût unitaire du lot modifié',?2)",params![actor,lot.to_string()])?;
    tx.commit()
}

#[derive(Debug,Clone)]
pub struct BarcodeMatch{pub code:String,pub item_id:Option<i64>,pub gs1:Option<Gs1Fields>,pub package_quantity:Option<i64>}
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
    let mapped:Option<(i64,Option<i64>)>=c.query_row("SELECT item_id,package_quantity FROM stock_barcodes WHERE code=?1",[code],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
    let (item_id,package_quantity)=mapped.map(|(id,q)|(Some(id),q)).unwrap_or((None,None));
    Ok(BarcodeMatch{code:code.into(),item_id,gs1,package_quantity})
}
/// Explicit receipt; a scan alone never changes balances. Unknown identifiers
/// may be associated with an existing article or a newly created article.
pub enum ReceiptItem<'a>{Existing(i64),New{name:&'a str,unit:&'a str,threshold:i64},Structured{draft:super::ProductDraft<'a>,unit:&'a str,threshold:i64,source:Option<&'a crate::product_lookup::Candidate>,template:Option<&'a str>}}
pub struct StockReceipt<'a>{pub code:&'a str,pub item:ReceiptItem<'a>,pub batch:&'a str,pub expiry:&'a str,pub quantity:i64}
#[derive(Default)]
pub struct PurchaseDetails<'a>{
    pub supplier:&'a str,pub manufacturer:&'a str,pub package:Option<(i64,i64)>,pub total:Option<i64>,pub delivery_reference:&'a str,pub supplier_invoice_reference:&'a str,pub received_on:&'a str,
}
pub fn package_total(size:i64,count:i64)->Option<i64>{
    if size<=0||count<=0{return None;}
    size.checked_mul(count)
}
// Stock quantities are thousandths of the stock unit, purchase totals are centimes.
pub fn purchase_unit_rate(total:i64,quantity:i64)->Option<i64>{super::proportional_cost(total,1000,quantity)}
pub fn supplier_names(path:&Path)->SqlResult<Vec<String>>{
    let c=open(path)?;let mut q=c.prepare("SELECT name FROM stock_suppliers ORDER BY name")?;
    let rows=q.query_map([],|r|r.get(0))?;rows.collect()
}
#[derive(Debug,Clone)]
pub struct StockSupplier{pub id:i64,pub name:String,pub contact_name:String,pub phone:String,pub email:String,pub address:String,pub registration_reference:String,pub notes:String}
pub fn stock_suppliers(path:&Path)->SqlResult<Vec<StockSupplier>>{
    let c=open(path)?;let mut q=c.prepare("SELECT id,name,contact_name,phone,email,address,registration_reference,notes FROM stock_suppliers ORDER BY name")?;
    let rows=q.query_map([],|r|Ok(StockSupplier{id:r.get(0)?,name:r.get(1)?,contact_name:r.get(2)?,phone:r.get(3)?,email:r.get(4)?,address:r.get(5)?,registration_reference:r.get(6)?,notes:r.get(7)?}))?;rows.collect()
}
pub fn save_stock_supplier(path:&Path,actor:&crate::auth::Account,id:Option<i64>,name:&str,contact:&str,phone:&str,email:&str,address:&str,registration:&str,notes:&str)->Result<i64,String>{
    use rusqlite::OptionalExtension;
    let err=|e:rusqlite::Error|e.to_string();
    let name=name.trim();let fields=[contact.trim(),phone.trim(),email.trim(),address.trim(),registration.trim(),notes.trim()];
    if name.is_empty()||name.chars().count()>160||name.chars().any(char::is_control)||fields.iter().any(|v|v.chars().count()>500||v.chars().any(char::is_control)){return Err("Vérifiez le nom et les coordonnées du fournisseur.".into());}
    let mut c=open(path).map_err(err)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if actor.role!=crate::auth::Role::Admin||!tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Accès refusé ou session expirée.".into());}
    let supplier=if let Some(id)=id{
        if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_suppliers WHERE id=?1 AND name=?2 COLLATE NOCASE)",params![id,name],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Le fournisseur sélectionné n’existe plus.".into());}
        id
    }else{
        let duplicate:Option<i64>=tx.query_row("SELECT id FROM stock_suppliers WHERE name=?1 COLLATE NOCASE",[name],|r|r.get(0)).optional().map_err(err)?;
        if duplicate.is_some(){return Err("Ce fournisseur existe déjà. Sélectionnez sa fiche pour la compléter.".into());}
        tx.execute("INSERT INTO stock_suppliers(name) VALUES(?1)",[name]).map_err(err)?;tx.last_insert_rowid()
    };
    tx.execute("UPDATE stock_suppliers SET contact_name=?1,phone=?2,email=?3,address=?4,registration_reference=?5,notes=?6 WHERE id=?7",params![fields[0],fields[1],fields[2],fields[3],fields[4],fields[5],supplier]).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Fiche fournisseur mise à jour',?2)",params![actor.username,format!("fournisseur #{supplier}")]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(supplier)
}
#[derive(Debug,Clone)]
pub struct PurchaseRecord{pub supplier:String,pub total:Option<i64>,pub quantity:i64,pub date:String,pub delivery_reference:String,pub supplier_invoice_reference:String,pub received_on:String}
pub fn stock_purchases(path:&Path,lot:i64)->SqlResult<Vec<PurchaseRecord>>{
    let c=open(path)?;let mut q=c.prepare("SELECT r.supplier_name,r.purchase_total_minor,m.delta,datetime(r.created_at,'localtime'),r.delivery_reference,r.supplier_invoice_reference,r.received_on FROM stock_receipts r JOIN stock_movements m ON m.id=r.movement_id WHERE m.lot_id=?1 ORDER BY r.id DESC")?;
    let rows=q.query_map([lot],|r|Ok(PurchaseRecord{supplier:r.get(0)?,total:r.get(1)?,quantity:r.get(2)?,date:r.get(3)?,delivery_reference:r.get(4)?,supplier_invoice_reference:r.get(5)?,received_on:r.get(6)?}))?;rows.collect()
}
#[cfg(test)]
pub fn receive_scanned_stock(path:&Path,actor:&crate::auth::Account,receipt:StockReceipt<'_>)->Result<(i64,i64),String>{
    receive_stock_purchase(path,actor,receipt,PurchaseDetails::default())
}
pub fn receive_stock_purchase(path:&Path,actor:&crate::auth::Account,receipt:StockReceipt<'_>,purchase:PurchaseDetails<'_>)->Result<(i64,i64),String>{
    use rusqlite::OptionalExtension;
    let err=|e:rusqlite::Error|e.to_string();
    let code=clean_code(receipt.code)?;
    let batch=receipt.batch.trim();let expiry=receipt.expiry.trim();
    let supplier=purchase.supplier.trim();let manufacturer=purchase.manufacturer.trim();
    if [supplier,manufacturer,purchase.delivery_reference.trim(),purchase.supplier_invoice_reference.trim()].iter().any(|s|s.chars().count()>160||s.chars().any(char::is_control))||purchase.total.is_some_and(|t|t<0)||!crate::date_valid(purchase.received_on.trim()){return Err("Vérifiez les références, la date de réception et le montant d’achat.".into());}
    if let Some((size,count))=purchase.package{if package_total(size,count)!=Some(receipt.quantity){return Err("Quantité de conditionnement incohérente.".into());}}
    let rate=match purchase.total{Some(total)=>Some(purchase_unit_rate(total,receipt.quantity).ok_or("Coût unitaire hors limites.")?),None=>None};
    if batch.is_empty()||batch.chars().count()>120||batch.chars().any(char::is_control)||!crate::date_valid(expiry)||receipt.quantity<=0{
        return Err("Vérifiez le lot, la date et la quantité positive.".into());
    }
    let mut c=open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if actor.role!=crate::auth::Role::Admin||!tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Accès refusé.".into());}
    let mapping:Option<(i64,Option<i64>)>=tx.query_row("SELECT item_id,package_quantity FROM stock_barcodes WHERE code=?1",[code],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
    let mapped=mapping.map(|(id,_)|id);
    let known_package=mapping.and_then(|(_,q)|q);
    if let (Some(saved),Some((size,_)))=(known_package,purchase.package){if saved!=size{return Err("Conditionnement déjà enregistré : utilisez la quantité connue.".into());}}
    let item=match receipt.item{
        ReceiptItem::Existing(id)=>{
            if mapped.is_some_and(|existing|existing!=id){return Err("Ce code est déjà associé à un autre article.".into());}
            if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_items WHERE id=?1)",[id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Article introuvable.".into());}
            id
        },
        ReceiptItem::Structured{draft,unit,threshold,source,template}=>{
            if mapped.is_some(){return Err("Ce code est déjà connu.".into());}
            let item=super::product_identity::insert_structured_stock(&tx,actor,&draft,unit,threshold)?;
            if let Some(key)=template{super::product_identity::record_template_source(&tx,item,&draft,key)?;}
            if let Some(source)=source{
                if crate::product_lookup::identifier(code).as_deref()!=Some(source.di.as_str()){return Err("Source non associée au code actuel.".into());}
                super::product_identity::record_openfda_source(&tx,item,source)?;
            }
            item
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
    if !structured_quantity_ok(&tx,item,receipt.quantity).map_err(err)? || purchase.package.is_some_and(|(size,_)|!structured_quantity_ok(&tx,item,size).unwrap_or(false)){return Err("Quantité incompatible avec l’unité du produit.".into());}
    let saved_manufacturer:String=tx.query_row("SELECT manufacturer FROM stock_items WHERE id=?1",[item],|r|r.get(0)).map_err(err)?;
    if !manufacturer.is_empty()&&!saved_manufacturer.is_empty()&&manufacturer!=saved_manufacturer{return Err("Fabricant différent : vérifiez l’article sélectionné.".into());}
    let actual_manufacturer=if manufacturer.is_empty(){saved_manufacturer.as_str()}else{manufacturer};
    if saved_manufacturer.is_empty()&&!manufacturer.is_empty(){tx.execute("UPDATE stock_items SET manufacturer=?1 WHERE id=?2",params![manufacturer,item]).map_err(err)?;}
    let expired:bool=tx.query_row("SELECT ?1<>'' AND ?1<date('now','localtime')",[expiry],|r|r.get(0)).map_err(err)?;
    if expired{return Err("Lot expiré : réception refusée.".into());}
    let existing:Option<(i64,String,i64,Option<i64>)>=tx.query_row("SELECT id,expiry,balance,unit_cost_minor FROM stock_lots WHERE item_id=?1 AND batch=?2",params![item,batch],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
    let (lot,balance,old_rate)=match existing{
        Some((id,saved,balance,old_rate))=>{
            if saved!=expiry{return Err("Date d’expiration différente pour ce lot. Vérifiez l’étiquette.".into());}
            (id,balance,old_rate)
        },
        None=>{tx.execute("INSERT INTO stock_lots(item_id,batch,expiry) VALUES(?1,?2,?3)",params![item,batch,expiry]).map_err(err)?;(tx.last_insert_rowid(),0,None)}
    };
    let next=balance.checked_add(receipt.quantity).ok_or("Quantité trop grande.")?;
    // Moving weighted average of remaining known stock and actual acquisition.
    // Unknown cost must remain unknown; historical consumption snapshots are immutable.
    let new_rate=if balance==0{rate}else{
        match (old_rate,purchase.total){
            (Some(old),Some(total))=>{
                let numerator=i128::from(old)*i128::from(balance)+i128::from(total)*1000;
                let denominator=i128::from(next);
                Some(i64::try_from((numerator+denominator/2)/denominator).map_err(|_|"Coût moyen hors limites.")?)
            },
            _=>None,
        }
    };
    let package_size=purchase.package.map(|(size,_)|size);
    let package_count=purchase.package.map(|(_,count)|count);
    if mapped.is_none(){tx.execute("INSERT INTO stock_barcodes(code,item_id,package_quantity) VALUES(?1,?2,?3)",params![code,item,package_size]).map_err(err)?;}
    else if known_package.is_none()&&package_size.is_some(){tx.execute("UPDATE stock_barcodes SET package_quantity=?1 WHERE code=?2",params![package_size,code]).map_err(err)?;}
    let supplier_id=if supplier.is_empty(){None}else{
        tx.execute("INSERT INTO stock_suppliers(name) VALUES(?1) ON CONFLICT(name) DO NOTHING",[supplier]).map_err(err)?;
        Some(tx.query_row("SELECT id FROM stock_suppliers WHERE name=?1 COLLATE NOCASE",[supplier],|r|r.get::<_,i64>(0)).map_err(err)?)
    };
    tx.execute("UPDATE stock_lots SET balance=?1,unit_cost_minor=?2 WHERE id=?3",params![next,new_rate,lot]).map_err(err)?;
    tx.execute("INSERT INTO stock_movements(lot_id,delta,reason) VALUES(?1,?2,'Réception par code-barres')",params![lot,receipt.quantity]).map_err(err)?;
    let movement=tx.last_insert_rowid();
    tx.execute("INSERT INTO stock_receipts(movement_id,supplier_id,supplier_name,manufacturer,barcode,package_quantity,package_count,purchase_total_minor,delivery_reference,supplier_invoice_reference,received_on) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,CASE WHEN ?11='' THEN date('now','localtime') ELSE ?11 END)",params![movement,supplier_id,supplier,actual_manufacturer,code,package_size,package_count,purchase.total,purchase.delivery_reference.trim(),purchase.supplier_invoice_reference.trim(),purchase.received_on.trim()]).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Réception stock par code-barres',?2)",params![actor.username,format!("article #{item}, lot #{lot}")]).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok((item,lot))
}
#[cfg(test)]
mod barcode_tests{
    use super::*;
    #[test]fn purchase_conversion_is_checked(){
        assert_eq!(package_total(25000,4),Some(100000));
        assert_eq!(purchase_unit_rate(120000,100000),Some(1200));
        assert_eq!(package_total(i64::MAX,2),None);
        assert_eq!(package_total(0,2),None);
        assert_eq!(purchase_unit_rate(100,0),None);
    }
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
        let (purchased,new_lot)=receive_stock_purchase(&path,&admin,StockReceipt{code:"PACK25",item:ReceiptItem::Existing(item),batch:"L02",expiry:"",quantity:100000},PurchaseDetails{supplier:"Fournisseur A",manufacturer:"Fabricant A",package:Some((25000,4)),total:Some(120000),..Default::default()}).unwrap();
        assert_eq!(purchased,item);
        assert_eq!(find_stock_barcode(&path,"PACK25").unwrap().package_quantity,Some(25000));
        assert_eq!(stock_lots(&path,item).unwrap().iter().find(|l|l.id==new_lot).unwrap().unit_cost,Some(1200));
        assert_eq!(stock_purchases(&path,new_lot).unwrap()[0].total,Some(120000));
        assert_eq!(supplier_names(&path).unwrap(),vec!["Fournisseur A".to_string()]);
        receive_stock_purchase(&path,&admin,StockReceipt{code:"PACK25",item:ReceiptItem::Existing(item),batch:"L02",expiry:"",quantity:100000},PurchaseDetails{supplier:"fournisseur a",package:Some((25000,4)),total:Some(160000),..Default::default()}).unwrap();
        assert_eq!(stock_lots(&path,item).unwrap().iter().find(|l|l.id==new_lot).unwrap().unit_cost,Some(1400));
        assert_eq!(supplier_names(&path).unwrap().len(),1);
        assert!(receive_stock_purchase(&path,&admin,StockReceipt{code:"PACK25",item:ReceiptItem::Existing(item),batch:"L02",expiry:"",quantity:1000},PurchaseDetails{package:Some((1000,1)),..Default::default()}).is_err());
        assert_eq!(stock_purchases(&path,new_lot).unwrap().len(),2);
        crate::auth::create(&path,Some(admin.id),"tech","Test-only-password-456",crate::auth::Role::Technician).unwrap();
        let tech=crate::auth::login(&path,"tech","Test-only-password-456").unwrap();
        assert!(receive_scanned_stock(&path,&tech,StockReceipt{code:"001234",item:ReceiptItem::Existing(item),batch:"L01",expiry:"",quantity:1000}).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn supplier_contact_updates_are_scoped_and_do_not_rename_receipt_identity(){
        let path=std::env::temp_dir().join(format!("novalab-supplier-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        crate::database::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let admin=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let id=save_stock_supplier(&path,&admin,None,"Fournisseur local","Contact","0550000000","contact@example.test","Alger","ID fourni","Notes").unwrap();
        assert!(save_stock_supplier(&path,&admin,None,"fournisseur LOCAL","","","","","","" ).is_err());
        save_stock_supplier(&path,&admin,Some(id),"Fournisseur local","Autre contact","","","","","modifié").unwrap();
        let rows=stock_suppliers(&path).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0].name,"Fournisseur local");assert_eq!(rows[0].contact_name,"Autre contact");
        let _=std::fs::remove_file(path);
    }
    #[test]fn receipt_document_references_are_preserved_separately_from_payment(){
        let path=std::env::temp_dir().join(format!("novalab-receipt-doc-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        crate::database::initialize(&path).unwrap();crate::auth::create(&path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();let admin=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let (_,lot)=receive_stock_purchase(&path,&admin,StockReceipt{code:"DOC-1",item:ReceiptItem::New{name:"Résine",unit:"mL",threshold:0},batch:"LOT-1",expiry:"",quantity:1000},PurchaseDetails{supplier:"Fournisseur test",delivery_reference:"BL-17",supplier_invoice_reference:"F-88",received_on:"2026-12-10",..Default::default()}).unwrap();
        let rows=stock_purchases(&path,lot).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0].received_on,"2026-12-10");assert_eq!(rows[0].delivery_reference,"BL-17");assert_eq!(rows[0].supplier_invoice_reference,"F-88");assert_eq!(rows[0].total,None);
        assert!(receive_stock_purchase(&path,&admin,StockReceipt{code:"DOC-2",item:ReceiptItem::Existing(stock_items(&path).unwrap()[0].id),batch:"LOT-2",expiry:"",quantity:1000},PurchaseDetails{received_on:"2026-02-31",..Default::default()}).is_err());
        let _=std::fs::remove_file(path);
    }
}


/// Evaluate current stock conditions for one authorized recipient. Persistent
/// alert state prevents repeated notifications after dismissal or restart.
/// Recovery closes the episode; escalation opens a new notification.
pub fn sync_stock_alerts(path:&Path,actor:&crate::auth::Account)->SqlResult<()>{
    if !matches!(actor.role,crate::auth::Role::Admin|crate::auth::Role::Technician){return Ok(());}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role=?2 AND session_version=?3)",params![actor.id,actor.role.key(),actor.session_version],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    struct Alert{key:String,item:i64,lot:Option<i64>,severity:i64,title:&'static str,body:String}
    let mut alerts=Vec::new();
    {
        let mut q=tx.prepare("SELECT i.id,i.name,i.unit,i.threshold,COALESCE(SUM(CASE WHEN l.expiry='' OR l.expiry>=date('now','localtime') THEN l.balance ELSE 0 END),0) AS available FROM stock_items i LEFT JOIN stock_lots l ON l.item_id=i.id GROUP BY i.id HAVING available<=i.threshold")?;
        let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?)))?;
        for row in rows{let (item,name,unit,threshold,balance)=row?;
            let (severity,title)=if balance==0{(2,"Rupture de stock")}else{(1,"Stock insuffisant")};
            alerts.push(Alert{key:format!("stock:{item}"),item,lot:None,severity,title,body:format!("{name} : {} {unit} disponible(s), seuil {} {unit}.",crate::validation::quantity_label(balance),crate::validation::quantity_label(threshold))});
        }
    }
    {
        let mut q=tx.prepare("SELECT l.id,i.id,i.name,l.batch,l.expiry,l.expiry<date('now','localtime') FROM stock_lots l JOIN stock_items i ON i.id=l.item_id WHERE l.balance>0 AND l.expiry<>'' AND l.expiry<=date('now','localtime','+30 days')")?;
        let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,bool>(5)?)))?;
        for row in rows{let (lot,item,name,batch,expiry,expired)=row?;
            let (severity,title)=if expired{(2,"Lot expiré")}else{(1,"Expiration prochaine")};
            alerts.push(Alert{key:format!("expiry:{lot}"),item,lot:Some(lot),severity,title,body:format!("{name} · lot {batch} · expiration {}.",crate::order_tools::display_date(&expiry))});
        }
    }
    let active:std::collections::BTreeSet<_>=alerts.iter().map(|a|a.key.as_str()).collect();
    let existing={
        let mut q=tx.prepare("SELECT s.alert_key,s.severity,s.notification_id,n.title,n.body FROM stock_alert_state s JOIN notifications n ON n.id=s.notification_id WHERE s.account_id=?1")?;
        let rows=q.query_map([actor.id],|r|Ok((r.get::<_,String>(0)?,(r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?))))?;
        rows.collect::<SqlResult<std::collections::BTreeMap<_,_>>>()?
    };
    for (key,(_,notice,_,_)) in &existing{if !active.contains(key.as_str()){
        tx.execute("UPDATE notifications SET read_at=COALESCE(read_at,datetime('now')) WHERE id=?1 AND account_id=?2 AND read_at IS NULL",params![notice,actor.id])?;
        tx.execute("DELETE FROM stock_alert_state WHERE account_id=?1 AND alert_key=?2",params![actor.id,key])?;
    }}
    for a in &alerts{
        if let Some((severity,notice,title,body))=existing.get(&a.key){
            if *severity>=a.severity{
                // Preserve the episode and read state; do not write identical records.
                if title!=a.title||body!=&a.body{
                    tx.execute("UPDATE notifications SET title=?1,body=?2 WHERE id=?3 AND account_id=?4",params![a.title,a.body,notice,actor.id])?;
                }
                if *severity!=a.severity{
                    tx.execute("UPDATE stock_alert_state SET severity=?1 WHERE account_id=?2 AND alert_key=?3",params![a.severity,actor.id,a.key])?;
                }
                continue;
            }
            tx.execute("UPDATE notifications SET read_at=COALESCE(read_at,datetime('now')) WHERE id=?1 AND account_id=?2",params![notice,actor.id])?;
        }
        tx.execute("INSERT INTO notifications(account_id,title,body,stock_item_id,stock_lot_id) VALUES(?1,?2,?3,?4,?5)",params![actor.id,a.title,a.body,a.item,a.lot])?;
        let notice=tx.last_insert_rowid();
        tx.execute("INSERT INTO stock_alert_state(account_id,alert_key,severity,notification_id) VALUES(?1,?2,?3,?4) ON CONFLICT(account_id,alert_key) DO UPDATE SET severity=excluded.severity,notification_id=excluded.notification_id",params![actor.id,a.key,a.severity,notice])?;
    }
    tx.commit()
}


#[derive(Debug,Clone)]
pub struct ConsumptionChoice{
    pub item:i64,pub name:String,pub unit:String,pub lot:i64,pub batch:String,pub expiry:String,pub available:i64,
}
impl std::fmt::Display for ConsumptionChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        write!(f,"{} · lot {} · {} {}",self.name,self.batch,crate::validation::quantity_label(self.available),self.unit)
    }
}
impl PartialEq for ConsumptionChoice{fn eq(&self,other:&Self)->bool{self.item==other.item&&self.lot==other.lot}}
impl Eq for ConsumptionChoice{}
/// Only positive, nonexpired lots. Earliest expiry first; no-expiry last.
pub fn consumption_choices(path:&Path,raw:&str)->Result<Vec<ConsumptionChoice>,String>{
    let found=if raw.trim().is_empty(){None}else{Some(find_stock_barcode(path,raw)?)};
    if found.as_ref().is_some_and(|f|f.item_id.is_none()){return Err("Code produit inconnu. Demandez son enregistrement dans Stock.".into());}
    let item=found.as_ref().and_then(|f|f.item_id);
    let batch=found.as_ref().and_then(|f|f.gs1.as_ref()).and_then(|g|g.batch.as_deref());
    let expiry=found.as_ref().and_then(|f|f.gs1.as_ref()).and_then(|g|g.expiry.as_deref());
    let err=|e:rusqlite::Error|e.to_string();
    let c=open(path).map_err(err)?;
    let mut q=c.prepare("SELECT i.id,i.name,i.unit,l.id,l.batch,l.expiry,l.balance FROM stock_lots l JOIN stock_items i ON i.id=l.item_id WHERE l.balance>0 AND (l.expiry='' OR l.expiry>=date('now','localtime')) AND (?1 IS NULL OR i.id=?1) AND (?2 IS NULL OR l.batch=?2) AND (?3 IS NULL OR l.expiry=?3) ORDER BY l.expiry='',l.expiry,i.name,l.id").map_err(err)?;
    let rows=q.query_map(params![item,batch,expiry],|r|Ok(ConsumptionChoice{item:r.get(0)?,name:r.get(1)?,unit:r.get(2)?,lot:r.get(3)?,batch:r.get(4)?,expiry:r.get(5)?,available:r.get(6)?})).map_err(err)?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(err)
}
#[derive(Debug,Clone)]
pub struct ConsumptionEntry{pub name:String,pub unit:String,pub batch:String,pub quantity:i64,pub date:String}
pub fn prosthesis_consumption(path:&Path,id:i64)->SqlResult<Vec<ConsumptionEntry>>{
    let c=open(path)?;
    let mut q=c.prepare("SELECT i.name,i.unit,l.batch,-m.delta,datetime(m.changed_at,'localtime') FROM stock_movements m JOIN stock_lots l ON l.id=m.lot_id JOIN stock_items i ON i.id=l.item_id WHERE m.prosthesis_id=?1 AND m.delta<0 ORDER BY m.id DESC")?;
    let rows=q.query_map([id],|r|Ok(ConsumptionEntry{name:r.get(0)?,unit:r.get(1)?,batch:r.get(2)?,quantity:r.get(3)?,date:r.get(4)?}))?;
    rows.collect()
}
/// Confirm a specific physical lot against the current barcode, production
/// stage, account and balance. No write occurs during lookup.
pub fn consume_for_prosthesis(path:&Path,actor:&crate::auth::Account,order:i64,prosthesis:i64,expected_stage:&str,lot:i64,quantity:i64,raw:&str)->Result<(),String>{
    use rusqlite::OptionalExtension;
    let err=|e:rusqlite::Error|e.to_string();
    if quantity<=0||!matches!(actor.role,crate::auth::Role::Admin|crate::auth::Role::Technician){return Err("Quantité positive et accès atelier requis.".into());}
    let mut c=open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND role=?2 AND active=1 AND session_version=?3)",params![actor.id,actor.role.key(),actor.session_version],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Session expirée.".into());}
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.id=?2 AND p.stage=?3 AND p.stage NOT IN ('reception','prete','livree') AND o.cancelled=0)",params![prosthesis,order,expected_stage],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("La prothèse ou son étape a changé. Rechargez la commande.".into());}
    let (item,batch,expiry,balance,expired):(i64,String,String,i64,bool)=tx.query_row("SELECT item_id,batch,expiry,balance,expiry<>'' AND expiry<date('now','localtime') FROM stock_lots WHERE id=?1",[lot],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(err)?;
    if expired||quantity>balance{return Err("Lot expiré ou quantité disponible insuffisante.".into());}
    if !raw.trim().is_empty(){
        let gs=decode_gs1(raw)?;
        let code=clean_code(gs.as_ref().map(|g|g.gtin.as_str()).unwrap_or(raw))?;
        let mapped:Option<i64>=tx.query_row("SELECT item_id FROM stock_barcodes WHERE code=?1",[code],|r|r.get(0)).optional().map_err(err)?;
        if mapped!=Some(item)||gs.as_ref().is_some_and(|g|g.batch.as_ref().is_some_and(|b|b!=&batch)||g.expiry.as_ref().is_some_and(|d|d!=&expiry)){return Err("Le lot ne correspond pas au code scanné.".into());}
    }
    move_stock_tx(&tx,lot,-quantity,"Consommation atelier",Some(prosthesis)).map_err(err)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Consommation matière',?2)",params![actor.username,format!("prothèse #{prosthesis}, lot #{lot}, quantité {quantity}/1000")]).map_err(err)?;
    tx.commit().map_err(err)
}


/// Reverse traceability is based solely on recorded, linked consumption.
/// Historical delivered/cancelled orders remain visible.
#[derive(Debug,Clone)]
pub struct LotUse{
    pub prosthesis:i64,pub order:i64,pub reference:String,pub dentist:String,
    pub kind:String,pub teeth:String,pub stage:String,pub cancelled:bool,
    pub quantity:i64,pub unit:String,pub first_used:String,pub last_used:String,pub movements:i64,
}
pub fn lot_uses(path:&Path,lot:i64)->SqlResult<Vec<LotUse>>{
    let c=open(path)?;
    let mut q=c.prepare("SELECT p.id,o.id,o.reference,d.name,p.kind,p.tooth_numbers,p.stage,o.cancelled,SUM(-m.delta),i.unit,datetime(MIN(m.changed_at),'localtime'),datetime(MAX(m.changed_at),'localtime'),COUNT(*) FROM stock_movements m JOIN stock_lots l ON l.id=m.lot_id JOIN stock_items i ON i.id=l.item_id JOIN prostheses p ON p.id=m.prosthesis_id JOIN orders o ON o.id=p.order_id JOIN dentists d ON d.id=o.dentist_id WHERE m.lot_id=?1 AND m.delta<0 GROUP BY p.id ORDER BY MAX(m.changed_at) DESC,p.id")?;
    let rows=q.query_map([lot],|r|Ok(LotUse{prosthesis:r.get(0)?,order:r.get(1)?,reference:r.get(2)?,dentist:r.get(3)?,kind:r.get(4)?,teeth:r.get(5)?,stage:r.get(6)?,cancelled:r.get(7)?,quantity:r.get(8)?,unit:r.get(9)?,first_used:r.get(10)?,last_used:r.get(11)?,movements:r.get(12)?}))?;
    rows.collect()
}
#[cfg(test)]
mod reverse_trace_tests{
    use super::*;
    #[test]fn groups_linked_exits_only_and_keeps_cancelled_records(){
        let path=std::env::temp_dir().join(format!("novalab-reverse-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        super::super::initialize(&path).unwrap();
        super::super::add_dentist(&path,"Dr Test").unwrap();
        let dentist=super::super::load_dentists(&path).unwrap()[0].id;
        super::super::add_order(&path,"TRACE-1",dentist,"2027-01-01","").unwrap();
        let order=super::super::load_orders(&path).unwrap()[0].id;
        super::super::add_prosthesis(&path,order,"Couronne","Zircone","11","A2","").unwrap();
        let prosthesis=super::super::load_prostheses(&path,order).unwrap()[0].id;
        add_stock_item(&path,"Zircone","g",0).unwrap();
        let item=stock_items(&path).unwrap()[0].id;
        add_stock_lot(&path,item,"LOT-1","").unwrap();
        let lot=stock_lots(&path,item).unwrap()[0].id;
        move_stock(&path,lot,10000,"Réception",None).unwrap();
        move_stock(&path,lot,-1000,"Utilisation",Some(prosthesis)).unwrap();
        move_stock(&path,lot,-2000,"Utilisation",Some(prosthesis)).unwrap();
        move_stock(&path,lot,-500,"Perte",None).unwrap();
        let rows=lot_uses(&path,lot).unwrap();
        assert_eq!(rows.len(),1);assert_eq!(rows[0].quantity,3000);assert_eq!(rows[0].movements,2);
        assert_eq!(rows[0].prosthesis,prosthesis);assert!(!rows[0].cancelled);
        {let c=open(&path).unwrap();c.execute("UPDATE orders SET cancelled=1 WHERE id=?1",[order]).unwrap();}
        assert!(lot_uses(&path,lot).unwrap()[0].cancelled);
        let _=std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod alert_refresh_performance_tests{
    use super::*;
    #[test]fn unchanged_500_item_alert_refresh_has_no_row_writes(){
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path=std::env::temp_dir().join(format!("novalab-alert-perf-{}-{nonce}.db",std::process::id()));
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_file(&self.0);}}
        let _cleanup=Cleanup(path.clone());
        super::super::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        let c=open(&path).unwrap();
        c.execute_batch("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<500)
            INSERT INTO stock_items(name,unit,threshold) SELECT 'Fixture '||i,'g',1000 FROM n;").unwrap();
        sync_stock_alerts(&path,&actor).unwrap();
        assert_eq!(c.query_row("SELECT COUNT(*) FROM stock_alert_state WHERE account_id=?1",[actor.id],|r|r.get::<_,i64>(0)).unwrap(),500);
        c.execute_batch("CREATE TABLE test_alert_writes(n INTEGER); 
            CREATE TRIGGER test_notice_update AFTER UPDATE ON notifications BEGIN INSERT INTO test_alert_writes VALUES(1); END;
            CREATE TRIGGER test_notice_insert AFTER INSERT ON notifications BEGIN INSERT INTO test_alert_writes VALUES(1); END;
            CREATE TRIGGER test_state_update AFTER UPDATE ON stock_alert_state BEGIN INSERT INTO test_alert_writes VALUES(1); END;
            CREATE TRIGGER test_state_insert AFTER INSERT ON stock_alert_state BEGIN INSERT INTO test_alert_writes VALUES(1); END;
            CREATE TRIGGER test_state_delete AFTER DELETE ON stock_alert_state BEGIN INSERT INTO test_alert_writes VALUES(1); END;").unwrap();
        sync_stock_alerts(&path,&actor).unwrap();
        assert_eq!(c.query_row("SELECT COUNT(*) FROM test_alert_writes",[],|r|r.get::<_,i64>(0)).unwrap(),0);
        // A genuine balance change must still update the notification and severity.
        let item:i64=c.query_row("SELECT MIN(id) FROM stock_items",[],|r|r.get(0)).unwrap();
        c.execute("INSERT INTO stock_lots(item_id,batch,balance) VALUES(?1,'TEST',500)",[item]).unwrap();
        sync_stock_alerts(&path,&actor).unwrap();
        assert_eq!(c.query_row("SELECT severity FROM stock_alert_state WHERE account_id=?1 AND alert_key=?2",params![actor.id,format!("stock:{item}")],|r|r.get::<_,i64>(0)).unwrap(),1);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM test_alert_writes",[],|r|r.get::<_,i64>(0)).unwrap(),2);
        drop(c);
    }
}

#[cfg(test)]
mod physical_inventory_count_tests{
    use super::*;
    fn setup()->(std::path::PathBuf,crate::auth::Account,i64){
        let path=std::env::temp_dir().join(format!("novalab-count-{}-{}.db",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        crate::database::initialize(&path).unwrap();crate::auth::create(&path,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();crate::database::add_stock_item(&path,"Plâtre","g",0).unwrap();
        let item=stock_items(&path).unwrap()[0].id;crate::database::add_stock_lot(&path,item,"LOT-1","").unwrap();let lot=stock_lots(&path,item).unwrap()[0].id;
        crate::database::move_stock(&path,lot,5000,"Réception",None).unwrap();(path,actor,lot)
    }
    #[test]fn count_preview_is_non_mutating_and_confirmation_posts_audited_adjustment(){
        let (path,actor,lot)=setup();let count=start_inventory_count(&path,&actor).unwrap();let rows=inventory_count_lines(&path,count).unwrap();assert_eq!(rows.len(),1);
        save_inventory_count_entries(&path,&actor,count,&[(rows[0].id,Some(4200))]).unwrap();
        assert_eq!(stock_lots(&path,stock_items(&path).unwrap()[0].id).unwrap()[0].balance,5000);
        assert_eq!(inventory_count_lines(&path,count).unwrap()[0].counted,Some(4200));
        post_inventory_count(&path,&actor,count,"Comptage périodique").unwrap();
        assert_eq!(stock_lots(&path,stock_items(&path).unwrap()[0].id).unwrap()[0].balance,4200);assert!(open_inventory_count(&path).unwrap().is_none());
        let movements=stock_movements(&path,lot).unwrap();assert_eq!(movements[0].delta,-800);assert!(movements[0].reason.contains("Comptage périodique"));assert!(movements[0].prosthesis.is_none());
        let _=std::fs::remove_file(path);
    }
    #[test]fn stale_snapshot_and_missing_count_cannot_post(){
        let (path,actor,lot)=setup();let count=start_inventory_count(&path,&actor).unwrap();let line=inventory_count_lines(&path,count).unwrap().remove(0);
        assert!(post_inventory_count(&path,&actor,count,"Contrôle").is_err());
        crate::database::move_stock(&path,lot,-500,"Mouvement concurrent",None).unwrap();
        assert!(save_inventory_count_entries(&path,&actor,count,&[(line.id,Some(4500))]).is_err());
        assert!(cancel_inventory_count(&path,&actor,count).is_ok());assert_eq!(stock_lots(&path,stock_items(&path).unwrap()[0].id).unwrap()[0].balance,4500);
        let _=std::fs::remove_file(path);
    }
}
