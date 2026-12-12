use rusqlite::{params,OptionalExtension,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct Invoice {
    pub id:i64, pub order_id:i64, pub number:String, pub client:String,
    pub reference:String, pub date:String, pub total:i64, pub paid:i64,
}
#[derive(Debug,Clone)]
pub struct InvoiceDetail {pub description:String,pub amount:i64}
#[derive(Debug,Clone)]
pub struct Payment {pub amount:i64,pub method:String,pub reference:String,pub date:String}
pub fn load_invoices(path:&Path)->SqlResult<Vec<Invoice>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT i.id,i.order_id,i.number,i.client_name,i.order_reference,i.issued_on,i.total_minor,COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) FROM invoices i ORDER BY i.id DESC")?;
    let rows=s.query_map([],|r|Ok(Invoice{id:r.get(0)?,order_id:r.get(1)?,number:r.get(2)?,client:r.get(3)?,reference:r.get(4)?,date:r.get(5)?,total:r.get(6)?,paid:r.get(7)?}))?;
    let result=rows.collect();result
}
#[derive(Debug,Clone)]
pub struct CustomerBalance {pub dentist_id:i64,pub name:String,pub billed:i64,pub paid:i64,pub advance:i64}
pub fn customer_balances(path:&Path)->SqlResult<Vec<CustomerBalance>>{
    let c=open(path)?;
    let mut q=c.prepare("WITH receipts AS (SELECT invoice_id,SUM(amount_minor) AS paid FROM payments GROUP BY invoice_id)
      SELECT d.id,d.name,COALESCE(SUM(i.total_minor),0),COALESCE(SUM(r.paid),0),COALESCE((SELECT SUM(a.available) FROM available_advances a WHERE a.dentist_id=d.id),0)
      FROM dentists d LEFT JOIN orders o ON o.dentist_id=d.id LEFT JOIN invoices i ON i.order_id=o.id
      LEFT JOIN receipts r ON r.invoice_id=i.id GROUP BY d.id,d.name ORDER BY d.name,d.id")?;
    let rows=q.query_map([],|r|Ok(CustomerBalance{dentist_id:r.get(0)?,name:r.get(1)?,billed:r.get(2)?,paid:r.get(3)?,advance:r.get(4)?}))?;
    rows.collect()
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct PaymentAllocation{pub invoice:i64,pub number:String,pub due:i64,pub amount:i64}
pub const PAYMENT_METHODS:[&str;6]=["Espèces","BaridiMob","Versement CCP","Virement","Chèque","Autre"];
// Keep the established stored value Virement for historical compatibility.
pub const REFUND_METHODS:[&str;2]=["Espèces","Virement"];
#[derive(Debug,Clone)]
pub struct PaymentEvidence{pub filename:String,pub media_type:String,pub content:Vec<u8>}
impl PaymentEvidence{
    pub fn from_path(path:&Path)->Result<Self,String>{
        use std::io::Read;
        let mut file=std::fs::File::open(path).map_err(|e|e.to_string())?;
        let mut content=Vec::new();
        (&mut file).take(8388609).read_to_end(&mut content).map_err(|e|e.to_string())?;
        let media_type=if content.starts_with(b"%PDF-"){"application/pdf"}else if content.starts_with(&[0xff,0xd8,0xff]){"image/jpeg"}else if content.starts_with(&[137,80,78,71,13,10,26,10]){"image/png"}else{return Err("Format non pris en charge : PDF, JPEG ou PNG.".into());};
        if content.len()>8388608{return Err("Justificatif supérieur à 8 Mio.".into());}
        let filename=path.file_name().and_then(|n|n.to_str()).ok_or("Nom de fichier invalide.")?.to_owned();
        if filename.chars().count()>250||filename.chars().any(char::is_control){return Err("Nom de fichier invalide.".into());}
        Ok(Self{filename,media_type:media_type.into(),content})
    }
}
#[derive(Debug,Clone,Default)]
pub struct TransactionDetails{pub date:String,pub evidence:Option<PaymentEvidence>}
pub fn transaction_today(path:&Path)->SqlResult<String>{open(path)?.query_row("SELECT date('now','localtime')",[],|r|r.get(0))}
fn check_transaction(c:&rusqlite::Connection,method:&str,reference:&str,details:&TransactionDetails,refund:bool)->SqlResult<()>{
    if !details.date.is_empty(){
        let valid:bool=c.query_row("SELECT COALESCE(length(?1)=10 AND date(?1,'+0 days')=?1 AND ?1<=date('now','localtime'),0)",[&details.date],|r|r.get(0))?;
        if !valid{return Err(rusqlite::Error::InvalidQuery);}
    }
    if method=="Chèque"&&reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    // External IDs are optional. Exact nonempty electronic identifiers are
    // checked across customers and both incoming/outgoing transactions.
    // Generic bank references can be reused (e.g. invoice references).
    if matches!(method,"BaridiMob"|"Versement CCP")&&!reference.trim().is_empty(){
        let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM customer_receipts WHERE method=?1 AND trim(reference)=?2 UNION ALL SELECT 1 FROM advance_refunds WHERE method=?1 AND trim(reference)=?2)",params![method,reference.trim()],|r|r.get(0))?;
        if exists{return Err(rusqlite::Error::InvalidQuery);}
    }
    if refund&&!REFUND_METHODS.contains(&method){return Err(rusqlite::Error::InvalidQuery);}
    if let Some(e)=&details.evidence{
        if e.content.is_empty()||e.content.len()>8388608||e.filename.is_empty()||e.filename.chars().count()>250||e.filename.chars().any(char::is_control)||!match e.media_type.as_str(){"application/pdf"=>e.content.starts_with(b"%PDF-"),"image/jpeg"=>e.content.starts_with(&[0xff,0xd8,0xff]),"image/png"=>e.content.starts_with(&[137,80,78,71,13,10,26,10]),_=>false}{return Err(rusqlite::Error::InvalidQuery);}
    }
    Ok(())
}
pub fn validate_transaction(path:&Path,method:&str,reference:&str,details:&TransactionDetails,refund:bool)->Result<(),String>{
    let c=open(path).map_err(|e|e.to_string())?;
    if details.date.is_empty(){return Err("Indiquez la date réelle de la transaction.".into());}
    if matches!(method,"BaridiMob"|"Versement CCP")&&!reference.trim().is_empty(){
        let duplicate:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM customer_receipts WHERE method=?1 AND trim(reference)=?2 UNION ALL SELECT 1 FROM advance_refunds WHERE method=?1 AND trim(reference)=?2)",params![method,reference.trim()],|r|r.get(0)).map_err(|e|e.to_string())?;
        if duplicate{return Err("Cet identifiant de transaction est déjà enregistré. Vérifiez le justificatif avant de poursuivre.".into());}
    }
    check_transaction(&c,method,reference,details,refund).map_err(|_|"Date, identifiant ou justificatif invalide. Vérifiez les informations.".into())
}
fn save_evidence(tx:&rusqlite::Transaction<'_>,id:i64,refund:bool,details:&TransactionDetails)->SqlResult<()>{
    if let Some(e)=&details.evidence{
        tx.execute("INSERT INTO payment_evidence(receipt_id,refund_id,filename,media_type,content) VALUES(?1,?2,?3,?4,?5)",params![(!refund).then_some(id),refund.then_some(id),e.filename,e.media_type,e.content])?;
    }
    Ok(())
}

fn payment_allowed(c:&rusqlite::Connection,invoice:i64)->SqlResult<()>{
    let pending:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id WHERE i.id=?1 AND i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)<>m.expected_balance AND NOT EXISTS(SELECT 1 FROM payments p WHERE p.invoice_id=i.id AND NOT EXISTS(SELECT 1 FROM legacy_payment_map l WHERE l.payment_id=p.id)))",[invoice],|r|r.get(0))?;
    if pending{return Err(rusqlite::Error::InvalidQuery);}
    Ok(())
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum PaymentTarget{Customer(i64),Invoice(i64)}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct ReceiptPlan{
    pub dentist:i64,pub target:PaymentTarget,pub received:i64,
    pub allocations:Vec<PaymentAllocation>,pub advance:i64,
}
fn receipt_plan_on(c:&rusqlite::Connection,target:PaymentTarget,amount:i64,selection:Option<&[i64]>)->SqlResult<ReceiptPlan>{
    if amount<=0{return Err(rusqlite::Error::InvalidQuery);}
    let (dentist,invoice)=match target{
        PaymentTarget::Customer(id)=>(id,None),
        PaymentTarget::Invoice(id)=>(c.query_row("SELECT o.dentist_id FROM invoices i JOIN orders o ON o.id=i.order_id WHERE i.id=?1",[id],|r|r.get(0))?,Some(id))
    };
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM dentists WHERE id=?1)",[dentist],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    if invoice.is_some()&&selection.is_some(){return Err(rusqlite::Error::InvalidQuery);}
    let mut q=c.prepare("SELECT i.id,i.number,i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) AS balance FROM invoices i JOIN orders o ON o.id=i.order_id WHERE o.dentist_id=?1 AND (?2 IS NULL OR i.id=?2) AND balance>0 ORDER BY i.issued_on,i.id")?;
    let rows=q.query_map(params![dentist,invoice],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?)))?;
    let rows=rows.collect::<SqlResult<Vec<_>>>()?;
    if let Some(ids)=selection{
        if ids.len()>1000||ids.iter().collect::<std::collections::BTreeSet<_>>().len()!=ids.len()||ids.iter().any(|id|!rows.iter().any(|r|r.0==*id)){return Err(rusqlite::Error::InvalidQuery);}
    }
    let mut left=amount;let mut result=Vec::new();
    for (invoice,number,due) in rows{
        if selection.is_some_and(|ids|!ids.contains(&invoice)){continue;}
        if left==0{break;}
        payment_allowed(c,invoice)?;
        let part=left.min(due);result.push(PaymentAllocation{invoice,number,due,amount:part});left-=part;
    }
    Ok(ReceiptPlan{dentist,target,received:amount,allocations:result,advance:left})
}
fn allocation_on(c:&rusqlite::Connection,target:PaymentTarget,amount:i64)->SqlResult<(i64,Vec<PaymentAllocation>)>{
    let plan=receipt_plan_on(c,target,amount,None)?;
    if plan.advance!=0{return Err(rusqlite::Error::InvalidQuery);}
    Ok((plan.dentist,plan.allocations))
}
pub fn preview_receipt(path:&Path,target:PaymentTarget,amount:i64,selection:Option<&[i64]>)->SqlResult<ReceiptPlan>{
    receipt_plan_on(&open(path)?,target,amount,selection)
}
/// List outstanding invoices belonging to the chosen customer, without using display names as keys.
pub fn receipt_invoices(path:&Path,target:PaymentTarget)->SqlResult<Vec<PaymentAllocation>>{
    let c=open(path)?;
    let dentist=match target{PaymentTarget::Customer(id)=>id,PaymentTarget::Invoice(id)=>c.query_row("SELECT o.dentist_id FROM invoices i JOIN orders o ON o.id=i.order_id WHERE i.id=?1",[id],|r|r.get(0))?};
    let mut q=c.prepare("SELECT i.id,i.number,i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) AS balance FROM invoices i JOIN orders o ON o.id=i.order_id WHERE o.dentist_id=?1 AND balance>0 ORDER BY i.issued_on,i.id")?;
    let rows=q.query_map([dentist],|r|Ok(PaymentAllocation{invoice:r.get(0)?,number:r.get(1)?,due:r.get(2)?,amount:0}))?;
    rows.collect()
}
pub fn record_receipt_checked(path:&Path,expected:&ReceiptPlan,selection:Option<&[i64]>,allow_advance:bool,method:&str,reference:&str,actor:&str)->SqlResult<()>{
    record_receipt_detailed(path,expected,selection,allow_advance,method,reference,actor,&TransactionDetails::default()).map(|_|())
}
pub fn record_receipt_detailed(path:&Path,expected:&ReceiptPlan,selection:Option<&[i64]>,allow_advance:bool,method:&str,reference:&str,actor:&str,details:&TransactionDetails)->SqlResult<i64>{
    if !PAYMENT_METHODS.contains(&method)||reference.chars().count()>250||reference.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    if expected.advance>0&&(!allow_advance||!matches!(expected.target,PaymentTarget::Customer(_))){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    check_transaction(&tx,method,reference,details,false)?;
    let actual=receipt_plan_on(&tx,expected.target,expected.received,selection)?;
    if actual!=*expected{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO customer_receipts(dentist_id,amount_minor,method,reference,actor,advance_minor,transaction_date) VALUES(?1,?2,?3,?4,?5,?6,COALESCE(NULLIF(?7,''),date('now','localtime')))",params![actual.dentist,actual.received,method,reference.trim(),actor,actual.advance,details.date])?;
    let receipt=tx.last_insert_rowid();save_evidence(&tx,receipt,false,details)?;
    for part in &actual.allocations{tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,receipt_id) VALUES(?1,?2,?3,?4,?5)",params![part.invoice,part.amount,method,reference.trim(),receipt])?;}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Règlement enregistré',?2)",params![actor,format!("Versement #{receipt} : {} centimes, avance {} centimes",actual.received,actual.advance)])?;
    tx.commit()?;Ok(receipt)
}
#[derive(Debug,Clone,Default)]
pub struct ChequeDraft{pub institution:String,pub series:String,pub holder:String,pub issued_on:String}
#[derive(Debug,Clone)]
pub struct Cheque{pub id:i64,pub dentist:i64,pub client:String,pub amount:i64,pub institution:String,pub number:String,pub series:String,pub received_on:String,pub state:String,pub event_date:String,pub reason:String}
impl Cheque{
    pub fn label(&self)->&'static str{match self.state.as_str(){"received"=>"Reçu","deposited"=>"Remis à l’encaissement","cleared"=>"Encaissé","rejected"=>"Rejeté",_=>"État inconnu"}}
}
pub fn cheques(path:&Path)->SqlResult<Vec<Cheque>>{
    let c=open(path)?;let mut q=c.prepare("SELECT q.id,q.dentist_id,d.name,q.amount_minor,q.institution,q.number,q.series,q.received_on,q.state,q.event_date,q.reason FROM cheque_current q JOIN dentists d ON d.id=q.dentist_id ORDER BY CASE q.state WHEN 'received' THEN 0 WHEN 'deposited' THEN 1 ELSE 2 END,q.id DESC")?;
    let rows=q.query_map([],|r|Ok(Cheque{id:r.get(0)?,dentist:r.get(1)?,client:r.get(2)?,amount:r.get(3)?,institution:r.get(4)?,number:r.get(5)?,series:r.get(6)?,received_on:r.get(7)?,state:r.get(8)?,event_date:r.get(9)?,reason:r.get(10)?}))?;
    rows.collect()
}
fn cheque_date(c:&rusqlite::Connection,date:&str)->SqlResult<bool>{
    c.query_row("SELECT COALESCE(length(?1)=10 AND date(?1,'+0 days')=?1 AND ?1<=date('now','localtime'),0)",[date],|r|r.get(0))
}
fn check_cheque(c:&rusqlite::Connection,dentist:i64,number:&str,draft:&ChequeDraft,details:&TransactionDetails)->SqlResult<()>{
    check_transaction(c,"Chèque",number,details,false)?;
    if draft.institution.trim().is_empty()||[number,&draft.institution,&draft.series,&draft.holder].iter().any(|s|s.chars().count()>160||s.chars().any(char::is_control))||!cheque_date(c,&draft.issued_on)?||!cheque_date(c,&details.date)?||draft.issued_on>details.date{return Err(rusqlite::Error::InvalidQuery);}
    let duplicate:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM cheques WHERE dentist_id=?1 AND institution=?2 COLLATE NOCASE AND number=?3 AND series=?4 COLLATE NOCASE)",params![dentist,draft.institution.trim(),number.trim(),draft.series.trim()],|r|r.get(0))?;
    if duplicate{return Err(rusqlite::Error::InvalidQuery);}Ok(())
}
pub fn validate_cheque(path:&Path,dentist:i64,number:&str,draft:&ChequeDraft,details:&TransactionDetails)->Result<(),String>{
    check_cheque(&open(path).map_err(|e|e.to_string())?,dentist,number,draft,details).map_err(|_|"Vérifiez les dates, le numéro, l’établissement et l’absence de doublon.".into())
}
pub fn register_cheque(path:&Path,dentist:i64,amount:i64,number:&str,draft:&ChequeDraft,details:&TransactionDetails,actor:&str)->SqlResult<i64>{
    if amount<=0{return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    check_cheque(&tx,dentist,number,draft,details)?;
    let evidence=details.evidence.as_ref();
    tx.execute("INSERT INTO cheques(dentist_id,amount_minor,institution,number,series,holder,issued_on,received_on,actor,evidence_filename,evidence_media,evidence_content) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![dentist,amount,draft.institution.trim(),number.trim(),draft.series.trim(),draft.holder.trim(),draft.issued_on,details.date,actor,evidence.map(|e|e.filename.as_str()),evidence.map(|e|e.media_type.as_str()),evidence.map(|e|e.content.as_slice())])?;
    let id=tx.last_insert_rowid();
    tx.execute("INSERT INTO cheque_events(cheque_id,state,event_date,reason,actor) VALUES(?1,'received',?2,'',?3)",params![id,details.date,actor])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Chèque reçu',?2)",params![actor,format!("Chèque #{id}")])?;
    tx.commit()?;Ok(id)
}
pub fn advance_cheque(path:&Path,id:i64,state:&str,date:&str,reason:&str,actor:&str)->SqlResult<()>{
    if !matches!(state,"deposited"|"rejected")||reason.chars().count()>250||reason.chars().any(char::is_control)||state=="rejected"&&reason.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if !cheque_date(&tx,date)?{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO cheque_events(cheque_id,state,event_date,reason,actor) VALUES(?1,?2,?3,?4,?5)",params![id,state,date,reason.trim(),actor])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'État chèque modifié',?2)",params![actor,format!("Chèque #{id} : {state}")])?;
    tx.commit()
}
pub fn clear_cheque_checked(path:&Path,id:i64,expected:&ReceiptPlan,selection:&[i64],allow_advance:bool,date:&str,actor:&str)->SqlResult<i64>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (dentist,amount,number,institution,series,last):(i64,i64,String,String,String,String)=tx.query_row("SELECT dentist_id,amount_minor,number,institution,series,event_date FROM cheque_current WHERE id=?1 AND state='deposited'",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    if !cheque_date(&tx,date)?||date<last.as_str()||expected.target!=PaymentTarget::Customer(dentist)||expected.received!=amount{return Err(rusqlite::Error::InvalidQuery);}
    let actual=receipt_plan_on(&tx,PaymentTarget::Customer(dentist),amount,Some(selection))?;
    if actual!=*expected||actual.advance>0&&!allow_advance{return Err(rusqlite::Error::InvalidQuery);}
    let reference=format!("{institution} {series} {number}");
    tx.execute("INSERT INTO customer_receipts(dentist_id,amount_minor,method,reference,actor,advance_minor,transaction_date) VALUES(?1,?2,'Chèque',?3,?4,?5,?6)",params![dentist,amount,reference,actor,actual.advance,date])?;
    let receipt=tx.last_insert_rowid();
    for part in &actual.allocations{tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,receipt_id) VALUES(?1,?2,'Chèque',?3,?4)",params![part.invoice,part.amount,reference,receipt])?;}
    tx.execute("INSERT INTO cheque_events(cheque_id,state,event_date,reason,actor,receipt_id) VALUES(?1,'cleared',?2,'',?3,?4)",params![id,date,actor,receipt])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Chèque encaissé',?2)",params![actor,format!("Chèque #{id} / reçu #{receipt}")])?;
    tx.commit()?;Ok(receipt)
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AdvanceSource{pub receipt:i64,pub available:i64,pub amount:i64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AdvancePlan{pub allocation:ReceiptPlan,pub available:i64,pub sources:Vec<AdvanceSource>}
fn advance_plan_on(c:&rusqlite::Connection,target:PaymentTarget,amount:i64,selection:Option<&[i64]>)->SqlResult<AdvancePlan>{
    let allocation=receipt_plan_on(c,target,amount,selection)?;
    if allocation.advance!=0||allocation.allocations.is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let mut q=c.prepare("SELECT id,available FROM available_advances WHERE dentist_id=?1 AND available>0 ORDER BY created_at,id")?;
    let rows=q.query_map([allocation.dentist],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?)))?.collect::<SqlResult<Vec<_>>>()?;
    let available=rows.iter().try_fold(0i64,|sum,(_,n)|sum.checked_add(*n)).ok_or(rusqlite::Error::InvalidQuery)?;
    if amount>available{return Err(rusqlite::Error::InvalidQuery);}
    let mut left=amount;let mut sources=Vec::new();
    for (receipt,available) in rows{if left==0{break;}let part=left.min(available);sources.push(AdvanceSource{receipt,available,amount:part});left-=part;}
    if left!=0{return Err(rusqlite::Error::InvalidQuery);}
    Ok(AdvancePlan{allocation,available,sources})
}
pub fn preview_advance(path:&Path,target:PaymentTarget,amount:i64,selection:Option<&[i64]>)->SqlResult<AdvancePlan>{
    advance_plan_on(&open(path)?,target,amount,selection)
}
pub fn apply_advance_checked(path:&Path,expected:&AdvancePlan,selection:Option<&[i64]>,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let actual=advance_plan_on(&tx,expected.allocation.target,expected.allocation.received,selection)?;
    if actual!=*expected{return Err(rusqlite::Error::InvalidQuery);}
    // Each invoice payment is linked to its original cash receipt. Multiple
    // source receipts can settle a single invoice; no new receipt is created.
    let mut sources=actual.sources.iter();let mut source=sources.next().ok_or(rusqlite::Error::InvalidQuery)?;let mut left=source.amount;
    for part in &actual.allocation.allocations{
        let mut due=part.amount;
        while due>0{
            if left==0{source=sources.next().ok_or(rusqlite::Error::InvalidQuery)?;left=source.amount;}
            let amount=due.min(left);
            tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,receipt_id) VALUES(?1,?2,'Avance client',?3,?4)",params![part.invoice,amount,format!("Versement #{}",source.receipt),source.receipt])?;
            let payment=tx.last_insert_rowid();
            tx.execute("INSERT INTO advance_allocations(receipt_id,payment_id,amount_minor,actor) VALUES(?1,?2,?3,?4)",params![source.receipt,payment,amount,actor])?;
            due-=amount;left-=amount;
        }
    }
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Avance client affectée',?2)",params![actor,format!("Dentiste #{} : {} centimes",actual.allocation.dentist,actual.allocation.received)])?;
    tx.commit()
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct RefundPlan{pub dentist:i64,pub amount:i64,pub available:i64,pub sources:Vec<AdvanceSource>}
#[derive(Debug,Clone)]
pub struct AdvanceRefund{pub id:i64,pub amount:i64,pub method:String,pub reference:String,pub reason:String,pub actor:String,pub date:String}
fn refund_plan_on(c:&rusqlite::Connection,dentist:i64,amount:i64)->SqlResult<RefundPlan>{
    if amount<=0{return Err(rusqlite::Error::InvalidQuery);}
    let mut q=c.prepare("SELECT id,available FROM available_advances WHERE dentist_id=?1 AND available>0 ORDER BY created_at,id")?;
    let rows=q.query_map([dentist],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?)))?.collect::<SqlResult<Vec<_>>>()?;
    let available=rows.iter().try_fold(0i64,|sum,(_,n)|sum.checked_add(*n)).ok_or(rusqlite::Error::InvalidQuery)?;
    if amount>available{return Err(rusqlite::Error::InvalidQuery);}
    let mut left=amount;let mut sources=Vec::new();
    for (receipt,available) in rows{if left==0{break;}let part=left.min(available);sources.push(AdvanceSource{receipt,available,amount:part});left-=part;}
    if left!=0{return Err(rusqlite::Error::InvalidQuery);}
    Ok(RefundPlan{dentist,amount,available,sources})
}
pub fn preview_refund(path:&Path,dentist:i64,amount:i64)->SqlResult<RefundPlan>{refund_plan_on(&open(path)?,dentist,amount)}
pub fn record_refund_checked(path:&Path,expected:&RefundPlan,method:&str,reference:&str,reason:&str,actor:&str)->SqlResult<()>{
    record_refund_detailed(path,expected,method,reference,reason,actor,&TransactionDetails::default()).map(|_|())
}
pub fn record_refund_detailed(path:&Path,expected:&RefundPlan,method:&str,reference:&str,reason:&str,actor:&str,details:&TransactionDetails)->SqlResult<i64>{
    if !REFUND_METHODS.contains(&method)||reason.trim().is_empty()||[reference,reason].iter().any(|s|s.chars().count()>250||s.chars().any(char::is_control)){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    check_transaction(&tx,method,reference,details,true)?;
    let actual=refund_plan_on(&tx,expected.dentist,expected.amount)?;
    if actual!=*expected{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO advance_refunds(dentist_id,amount_minor,method,reference,reason,actor,transaction_date) VALUES(?1,?2,?3,?4,?5,?6,COALESCE(NULLIF(?7,''),date('now','localtime')))",params![actual.dentist,actual.amount,method,reference.trim(),reason.trim(),actor,details.date])?;
    let id=tx.last_insert_rowid();save_evidence(&tx,id,true,details)?;
    for source in &actual.sources{tx.execute("INSERT INTO advance_refund_sources(refund_id,receipt_id,amount_minor) VALUES(?1,?2,?3)",params![id,source.receipt,source.amount])?;}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Avance client remboursée',?2)",params![actor,format!("Remboursement #{id} : {} centimes",actual.amount)])?;
    tx.commit()?;Ok(id)
}
pub fn advance_refunds(path:&Path,dentist:i64)->SqlResult<Vec<AdvanceRefund>>{
    let c=open(path)?;let mut q=c.prepare("SELECT id,amount_minor,method,reference,reason,actor,COALESCE(transaction_date,date(created_at,'localtime')) FROM advance_refunds WHERE dentist_id=?1 ORDER BY id DESC")?;
    let rows=q.query_map([dentist],|r|Ok(AdvanceRefund{id:r.get(0)?,amount:r.get(1)?,method:r.get(2)?,reference:r.get(3)?,reason:r.get(4)?,actor:r.get(5)?,date:r.get(6)?}))?;
    rows.collect()
}
pub fn preview_payment(path:&Path,target:PaymentTarget,amount:i64)->SqlResult<Vec<PaymentAllocation>>{
    Ok(allocation_on(&open(path)?,target,amount)?.1)
}
pub fn record_payment_checked(path:&Path,target:PaymentTarget,amount:i64,method:&str,reference:&str,actor:&str,expected:&[PaymentAllocation])->SqlResult<()>{
    if !PAYMENT_METHODS.contains(&method)||reference.chars().count()>250||reference.chars().any(char::is_control){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (dentist,actual)=allocation_on(&tx,target,amount)?;
    if actual!=expected{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO customer_receipts(dentist_id,amount_minor,method,reference,actor) VALUES(?1,?2,?3,?4,?5)",params![dentist,amount,method,reference.trim(),actor])?;
    let receipt=tx.last_insert_rowid();
    for part in actual{tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference,receipt_id) VALUES(?1,?2,?3,?4,?5)",params![part.invoice,part.amount,method,reference.trim(),receipt])?;}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Règlement enregistré',?2)",params![actor,format!("Versement #{receipt} : {amount} centimes")])?;
    tx.commit()
}
#[derive(Debug,Clone,Default)]
pub struct InvoiceIdentity{pub name:String,pub address:String,pub contact:String,pub legal:String}
pub fn invoice_identity(path:&Path)->SqlResult<InvoiceIdentity>{identity_on(&open(path)?)}
fn identity_on(c:&rusqlite::Connection)->SqlResult<InvoiceIdentity>{
    let get=|key:&str|c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key=?1),'')",[key],|r|r.get::<_,String>(0));
    Ok(InvoiceIdentity{name:get("issuer_name")?,address:get("issuer_address")?,contact:get("issuer_contact")?,legal:get("issuer_legal")?})
}
pub fn save_invoice_identity(path:&Path,v:&InvoiceIdentity)->SqlResult<()>{
    if v.name.trim().is_empty()||[&v.name,&v.address,&v.contact,&v.legal].iter().any(|s|s.chars().count()>160||s.chars().any(char::is_control)){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    for (key,value) in [("issuer_name",&v.name),("issuer_address",&v.address),("issuer_contact",&v.contact),("issuer_legal",&v.legal)]{
        tx.execute("INSERT INTO preferences(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value.trim()])?;
    }
    tx.commit()
}
#[derive(Debug,Clone)]
pub struct DocumentLine{pub description:String,pub fdi:String,pub quantity:Option<i64>,pub unit_price:Option<i64>,pub gross:Option<i64>,pub net:i64}
#[derive(Debug,Clone,Default)]
pub struct InvoiceDocument{pub issuer:InvoiceIdentity,pub practice:String,pub contact:String,pub prior:Option<i64>,pub discount:i64,pub lines:Vec<DocumentLine>}
pub fn invoice_document(path:&Path,id:i64)->SqlResult<InvoiceDocument>{
    let c=open(path)?;
    let mut doc=c.query_row("SELECT issuer_name,issuer_address,issuer_contact,issuer_legal,client_practice,client_contact,prior_balance_minor,discount_minor FROM invoices WHERE id=?1",[id],|r|Ok(InvoiceDocument{issuer:InvoiceIdentity{name:r.get(0)?,address:r.get(1)?,contact:r.get(2)?,legal:r.get(3)?},practice:r.get(4)?,contact:r.get(5)?,prior:r.get(6)?,discount:r.get(7)?,lines:vec![]}))?;
    let mut q=c.prepare("SELECT description,fdi,quantity,unit_price_minor,gross_minor,amount_minor FROM invoice_lines WHERE invoice_id=?1 UNION ALL SELECT description,'',NULL,NULL,amount_minor,amount_minor FROM legacy_invoice_details WHERE invoice_id=?1")?;
    let rows=q.query_map([id],|r|Ok(DocumentLine{description:r.get(0)?,fdi:r.get(1)?,quantity:r.get(2)?,unit_price:r.get(3)?,gross:r.get(4)?,net:r.get(5)?}))?;
    doc.lines=rows.collect::<SqlResult<Vec<_>>>()?;
    Ok(doc)
}
pub fn invoice_discount(path:&Path,id:i64)->SqlResult<i64>{
    open(path)?.query_row("SELECT discount_minor FROM invoices WHERE id=?1",[id],|r|r.get(0))
}
pub fn invoiced_order_ids(path:&Path)->SqlResult<Vec<i64>>{
    let c=open(path)?;let mut s=c.prepare("SELECT order_id FROM invoice_orders ORDER BY order_id")?;
    let rows=s.query_map([],|r|r.get(0))?;rows.collect()
}
pub fn invoice_details(path:&Path,id:i64)->SqlResult<Vec<InvoiceDetail>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT description,amount_minor FROM invoice_lines WHERE invoice_id=?1 UNION ALL SELECT description,amount_minor FROM legacy_invoice_details WHERE invoice_id=?1")?;
    let rows=s.query_map([id],|r|Ok(InvoiceDetail{description:r.get(0)?,amount:r.get(1)?}))?;
    let result=rows.collect();result
}
pub fn load_payments(path:&Path,id:i64)->SqlResult<Vec<Payment>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT amount_minor,method,reference,CASE WHEN length(paid_on)=10 THEN paid_on ELSE datetime(paid_on,'localtime') END FROM payments WHERE invoice_id=?1 ORDER BY id DESC")?;
    let rows=s.query_map([id],|r|Ok(Payment{amount:r.get(0)?,method:r.get(1)?,reference:r.get(2)?,date:r.get(3)?}))?;
    let result=rows.collect();result
}
#[derive(Debug,Clone)]
pub struct InvoiceCandidateLine {pub prosthesis:i64,pub description:String,pub amount:Option<i64>,pub provisional:bool,pub quantity:Option<i64>,pub unit_price:Option<i64>}
#[derive(Debug,Clone)]
pub struct InvoiceCandidate {pub order:i64,pub dentist:i64,pub reference:String,pub client:String,pub lines:Vec<InvoiceCandidateLine>,pub total:Option<i64>,pub blocker:Option<String>}
fn candidate(c:&rusqlite::Connection,order:i64)->SqlResult<InvoiceCandidate>{
    let (client,reference,dentist,cancelled):(String,String,i64,bool)=c.query_row("SELECT d.name,o.reference,d.id,o.cancelled FROM orders o JOIN dentists d ON d.id=o.dentist_id WHERE o.id=?1",[order],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let legacy:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM legacy_order_map WHERE order_id=?1)",[order],|r|r.get(0))?;
    let invoiced:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=?1)",[order],|r|r.get(0))?;
    let mut q=c.prepare("SELECT id,kind,material,tooth_numbers,agreed_price_minor,stage,agreed_quantity,agreed_unit_price_minor FROM prostheses WHERE order_id=?1 ORDER BY id")?;
    let rows=q.query_map([order],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,Option<i64>>(4)?,r.get::<_,String>(5)?,r.get::<_,Option<i64>>(6)?,r.get::<_,Option<i64>>(7)?)))?;
    let mut lines=Vec::new();let mut total=Some(0i64);let mut delivered=true;
    for row in rows{
        let (pid,k,m,t,agreed,stage,quantity,unit_price)=row?;
        let (quantity,unit_price)=if agreed.is_none(){super::pricing::agreed_units(c,dentist,&k,&m,&t,None)?}else{(quantity,unit_price)};
        let amount=if agreed.is_some(){agreed}else{super::pricing::estimate_db(c,dentist,&k,&m,&t,None)?.sale};
        total=total.zip(amount).and_then(|(a,b)|a.checked_add(b));delivered&=stage=="livree";
        lines.push(InvoiceCandidateLine{prosthesis:pid,description:format!("{k} / {m} / Dents : {}",crate::dental_catalogue::format_fdi(&t)),amount,provisional:agreed.is_none(),quantity,unit_price});
    }
    let blocker=if cancelled{Some("Commande annulée")}else if invoiced{Some("Commande déjà facturée")}else if legacy{Some("Commande historique importée : rapprochement requis")}else if lines.is_empty(){Some("Aucune prothèse")}else if !delivered{Some("Livraison incomplète")}else if lines.iter().any(|l|l.amount.is_none()){Some("Tarif manquant : configurer la prestation dans Catalogue")}else if total.is_none(){Some("Total hors limites")}else{None}.map(str::to_owned);
    Ok(InvoiceCandidate{order,dentist,reference,client,lines,total,blocker})
}
pub fn invoice_candidates(path:&Path)->SqlResult<Vec<InvoiceCandidate>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT o.id FROM orders o WHERE o.cancelled=0 AND NOT EXISTS(SELECT 1 FROM invoice_orders i WHERE i.order_id=o.id) AND EXISTS(SELECT 1 FROM prostheses p WHERE p.order_id=o.id) AND NOT EXISTS(SELECT 1 FROM prostheses p WHERE p.order_id=o.id AND p.stage<>'livree') ORDER BY o.id DESC")?;
    let ids=s.query_map([],|r|r.get::<_,i64>(0))?.collect::<SqlResult<Vec<_>>>()?;
    ids.into_iter().map(|id|candidate(&c,id)).collect()
}
// Allocate within the same immediate transaction as issuance. Preview is advisory.
fn next_invoice_number_on(c:&rusqlite::Connection)->SqlResult<String>{
    let year:String=c.query_row("SELECT strftime('%Y','now','localtime')",[],|r|r.get(0))?;
    let prefix=format!("FAC-{year}-");
    let mut stmt=c.prepare("SELECT number FROM invoices WHERE substr(number,1,?1)=?2")?;
    let rows=stmt.query_map(params![prefix.len() as i64,prefix],|r|r.get::<_,String>(0))?;
    let mut largest=0u64;
    for row in rows{
        let number=row?;
        if let Some(suffix)=number.strip_prefix(&prefix){
            if !suffix.is_empty()&&suffix.bytes().all(|b|b.is_ascii_digit()){
                let n=suffix.parse::<u64>().map_err(|_|rusqlite::Error::InvalidQuery)?;
                largest=largest.max(n);
            }
        }
    }
    let next=largest.checked_add(1).ok_or(rusqlite::Error::InvalidQuery)?;
    Ok(format!("{prefix}{next:06}"))
}
pub fn next_invoice_number(path:&Path)->SqlResult<String>{next_invoice_number_on(&open(path)?)}
pub fn issue_invoice_checked(path:&Path,order:i64,number:&str,expected:Option<&InvoiceCandidate>)->Result<String,String>{
    issue_invoice_group(path,&[order],number,expected.map(std::slice::from_ref))
}
pub fn issue_invoice_group(path:&Path,orders:&[i64],number:&str,expected:Option<&[InvoiceCandidate]>)->Result<String,String>{
    issue_discounted_invoice_group(path,orders,number,expected,0)
}
pub fn issue_discounted_invoice_group(path:&Path,orders:&[i64],number:&str,expected:Option<&[InvoiceCandidate]>,discount:i64)->Result<String,String>{
    if orders.is_empty()||orders.len()>100{return Err("Sélectionner de 1 à 100 commandes.".into());}
    let unique:std::collections::BTreeSet<_>=orders.iter().copied().collect();
    if unique.len()!=orders.len(){return Err("Commande sélectionnée plusieurs fois.".into());}
    if expected.is_some_and(|e|e.len()!=orders.len()){return Err("Sélection modifiée : actualiser.".into());}
    let requested=number.trim();
    if requested.chars().count()>80||requested.chars().any(char::is_control){return Err("Saisir un numéro de facture valide.".into());}
    let mut c=open(path).map_err(|e|e.to_string())?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
    let generated=if requested.is_empty(){Some(next_invoice_number_on(&tx).map_err(|e|e.to_string())?)}else{None};
    let number=generated.as_deref().unwrap_or(requested);
    let mut drafts=Vec::with_capacity(orders.len());
    let mut total=0i64;
    for (index,&order) in orders.iter().enumerate(){
        let draft=candidate(&tx,order).map_err(|e|e.to_string())?;
        if let Some(reason)=&draft.blocker{return Err(format!("{} : {reason}",draft.reference));}
        if let Some(old)=expected.map(|e|&e[index]){
            if old.order!=order||old.dentist!=draft.dentist||old.reference!=draft.reference||old.client!=draft.client||old.total!=draft.total||old.lines.len()!=draft.lines.len()||old.lines.iter().zip(&draft.lines).any(|(a,b)|a.prosthesis!=b.prosthesis||a.description!=b.description||a.amount!=b.amount||a.provisional!=b.provisional||a.quantity!=b.quantity||a.unit_price!=b.unit_price){
                return Err("Les données ont changé. Actualiser et vérifier le montant avant de facturer.".into());
            }
        }
        total=total.checked_add(draft.total.ok_or("Total indisponible")?).ok_or("Total hors limites")?;
        drafts.push(draft);
    }
    if discount<0||discount>total{return Err("Remise supérieure au sous-total ou invalide.".into());}
    let first=&drafts[0];
    if drafts.iter().any(|d|d.dentist!=first.dentist){return Err("Toutes les commandes doivent appartenir au même dentiste.".into());}
    let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM invoices WHERE number=?1)",[number],|r|r.get(0)).map_err(|e|e.to_string())?;
    if duplicate{return Err("Ce numéro de facture existe déjà.".into());}
    let reference=if drafts.len()==1{first.reference.clone()}else{format!("{} commandes regroupées",drafts.len())};
    let issuer=identity_on(&tx).map_err(|e|e.to_string())?;
    let (practice,contact):(String,String)=tx.query_row("SELECT practice,trim(phone||' '||email) FROM dentists WHERE id=?1",[first.dentist],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
    let prior:i64=tx.query_row("SELECT COALESCE(SUM(i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)),0) FROM invoices i JOIN orders o ON o.id=i.order_id WHERE o.dentist_id=?1",[first.dentist],|r|r.get(0)).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO invoices(order_id,number,client_name,order_reference,issued_on,total_minor,discount_minor,prior_balance_minor,issuer_name,issuer_address,issuer_contact,issuer_legal,client_practice,client_contact) VALUES(?1,?2,?3,?4,date('now','localtime'),?5,?6,?7,?8,?9,?10,?11,?12,?13)",params![first.order,number,first.client,reference,total-discount,discount,prior,issuer.name,issuer.address,issuer.contact,issuer.legal,practice,contact]).map_err(|e|e.to_string())?;
    let id=tx.last_insert_rowid();
    for draft in drafts.iter().skip(1){
        tx.execute("INSERT INTO invoice_orders(invoice_id,order_id) VALUES(?1,?2)",params![id,draft.order]).map_err(|e|e.to_string())?;
    }
    let mut cumulative=0i64;let mut allocated=0i64;
    for draft in &drafts{
        for line in &draft.lines{
            let amount=line.amount.ok_or("Tarif manquant")?;
            tx.execute("UPDATE prostheses SET agreed_price_minor=?1,agreed_quantity=?2,agreed_unit_price_minor=?3 WHERE id=?4 AND agreed_price_minor IS NULL",params![amount,line.quantity,line.unit_price,line.prosthesis]).map_err(|e|e.to_string())?;
            let description=if drafts.len()==1{line.description.clone()}else{format!("{} — {}",draft.reference,line.description)};
            cumulative=cumulative.checked_add(amount).ok_or("Total hors limites")?;
            let next=if total==0{0}else{((cumulative as i128)*(discount as i128)/(total as i128)) as i64};
            let net=amount-(next-allocated);allocated=next;
            let fdi:String=tx.query_row("SELECT tooth_numbers FROM prostheses WHERE id=?1",[line.prosthesis],|r|r.get(0)).map_err(|e|e.to_string())?;
            let (quantity,rate)=match (line.quantity,line.unit_price){(Some(q),Some(r)) if q.checked_mul(r)==Some(amount)=>(Some(q),Some(r)),_=>(None,None)};
            tx.execute("INSERT INTO invoice_lines(invoice_id,prosthesis_id,description,amount_minor,gross_minor,fdi,quantity,unit_price_minor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,line.prosthesis,description,net,amount,fdi,quantity,rate]).map_err(|e|e.to_string())?;
        }
    }
    tx.commit().map_err(|e|e.to_string())?;
    Ok(number.to_owned())
}
pub fn issue_invoice(path:&Path,order_id:i64,number:&str)->SqlResult<()>{
    if number.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    issue_invoice_checked(path,order_id,number,None).map(|_|()).map_err(|_|rusqlite::Error::InvalidQuery)
}
pub fn get_money_mode(path:&Path)->SqlResult<String> {
    let c=open(path)?;
    c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='money_mode'),'dzd')",[],|r|r.get(0))
}
pub fn set_money_mode(path:&Path,mode:&str)->SqlResult<()> {
    if !["dzd","centimes","both"].contains(&mode){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO preferences(key,value) VALUES('money_mode',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[mode])?;
    Ok(())
}
pub fn money(amount:i64,mode:&str)->String {
    fn grouped(n:u64)->String {
        let s=n.to_string();
        let mut out=String::new();
        for (i,c) in s.chars().enumerate(){if i>0 && (s.len()-i)%3==0{out.push(' ');}out.push(c);}
        out
    }
    let sign=if amount<0{"-"}else{""};
    let n=amount.unsigned_abs();
    let dzd=format!("{sign}{},{:02} DA",grouped(n/100),n%100);
    let cents=format!("{sign}{} centimes",grouped(n));
    match mode {"centimes"=>cents,"both"=>format!("{dzd} ({cents})"),_=>dzd}
}
#[derive(Debug,Clone)]
pub struct ClientPrice {pub dentist_id:i64,pub catalogue_id:i64,pub dentist:String,pub item:String,pub amount:i64}
pub fn client_prices(path:&Path)->SqlResult<Vec<ClientPrice>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT d.id,c.id,d.name,c.kind||' / '||c.material,p.price_minor FROM client_prices p JOIN dentists d ON d.id=p.dentist_id JOIN catalogue c ON c.id=p.catalogue_id ORDER BY d.name,c.kind,c.material")?;
    let rows=s.query_map([],|r|Ok(ClientPrice{dentist_id:r.get(0)?,catalogue_id:r.get(1)?,dentist:r.get(2)?,item:r.get(3)?,amount:r.get(4)?}))?;
    let result=rows.collect();result
}
pub fn save_client_price(path:&Path,dentist:i64,item:i64,amount:i64)->SqlResult<()>{
    change_client_price(path,dentist,item,Some(amount),"","")
}
pub fn remove_client_price(path:&Path,dentist:i64,item:i64)->SqlResult<()>{
    change_client_price(path,dentist,item,None,"","")
}
pub fn change_client_price(path:&Path,dentist:i64,item:i64,amount:Option<i64>,actor:&str,reason:&str)->SqlResult<()>{
    use rusqlite::OptionalExtension;
    if amount.is_some_and(|v|v<0){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (kind,material,unit,client):(String,String,bool,String)=tx.query_row("SELECT c.kind,c.material,c.per_element,d.name FROM catalogue c CROSS JOIN dentists d WHERE c.id=?1 AND d.id=?2",params![item,dentist],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let old:Option<i64>=tx.query_row("SELECT price_minor FROM client_prices WHERE dentist_id=?1 AND catalogue_id=?2",params![dentist,item],|r|r.get(0)).optional()?;
    if old==amount{return Ok(());}
    if amount.is_some()&&!super::pricing::load_rules(&tx,item)?.is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    super::pricing::freeze_unpriced(&tx,&kind,&material,Some(dentist))?;
    if let Some(v)=amount{tx.execute("INSERT INTO client_prices(dentist_id,catalogue_id,price_minor) VALUES(?1,?2,?3) ON CONFLICT(dentist_id,catalogue_id) DO UPDATE SET price_minor=excluded.price_minor",params![dentist,item,v])?;}
    else{tx.execute("DELETE FROM client_prices WHERE dentist_id=?1 AND catalogue_id=?2",params![dentist,item])?;}
    tx.execute("INSERT INTO tariff_history(catalogue_id,dentist_id,service,client,old_price,new_price,old_unit,new_unit,actor,reason) VALUES(?1,?2,?3,?4,?5,?6,?7,?7,?8,?9)",params![item,dentist,format!("{kind} / {material}"),client,old,amount,unit,actor,reason.trim()])?;
    tx.commit()
}
#[derive(Debug,Clone)]
pub struct SupplierSettlement{pub id:i64,pub amount:i64,pub paid_on:String,pub method:String,pub reference:String,pub voided:bool}
#[derive(Debug,Clone)]
pub struct SupplierObligation{pub id:i64,pub supplier_id:i64,pub supplier:String,pub reference:String,pub issued_on:String,pub due_on:String,pub total:i64,pub settled:i64,pub balance:i64,pub voided:bool,pub overdue:bool,pub payments:Vec<SupplierSettlement>}
pub(super) fn finance_admin(tx:&rusqlite::Transaction<'_>,actor:&crate::auth::Account)->SqlResult<bool>{
    Ok(actor.role==crate::auth::Role::Admin&&tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get(0))?)
}
fn supplier_document_valid(reference:&str,note:&str,total:i64,issued:&str,due:&str)->bool{
    !reference.trim().is_empty()&&reference.chars().count()<=160&&!reference.chars().any(char::is_control)
        &&note.chars().count()<=500&&!note.chars().any(char::is_control)&&total>0&&!issued.is_empty()&&crate::date_valid(issued)
        &&(due.is_empty()||crate::date_valid(due)&&due>=issued)
}
pub fn create_supplier_obligation(path:&Path,actor:&crate::auth::Account,supplier:i64,reference:&str,issued:&str,due:&str,total:i64,note:&str)->Result<i64,String>{
    let err=|e:rusqlite::Error|e.to_string();
    if supplier<=0||!supplier_document_valid(reference,note,total,issued,due){return Err("Vérifiez le fournisseur, la référence, les dates et le montant de la pièce.".into());}
    let mut c=open(path).map_err(err)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !finance_admin(&tx,actor).map_err(err)?{return Err("Accès refusé ou session expirée.".into());}
    let today:String=tx.query_row("SELECT date('now','localtime')",[],|r|r.get(0)).map_err(err)?;
    if issued>today.as_str(){return Err("La date de la pièce fournisseur ne peut pas être future.".into());}
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM stock_suppliers WHERE id=?1)",[supplier],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Fournisseur introuvable.".into());}
    let reference=reference.trim();
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM supplier_obligations WHERE supplier_id=?1 AND document_reference=?2 COLLATE NOCASE AND voided_at IS NULL)",params![supplier,reference],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Cette pièce fournisseur est déjà enregistrée.".into());}
    tx.execute("INSERT INTO supplier_obligations(supplier_id,document_reference,issued_on,due_on,total_minor,note,created_by) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![supplier,reference,issued.trim(),due.trim(),total,note.trim(),actor.username]).map_err(err)?;
    let id=tx.last_insert_rowid();tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Obligation fournisseur enregistrée',?2)",params![actor.username,format!("pièce fournisseur #{id}, fournisseur #{supplier}")]).map_err(err)?;
    tx.commit().map_err(err)?;Ok(id)
}
pub fn supplier_obligations(path:&Path)->SqlResult<Vec<SupplierObligation>>{
    let c=open(path)?;let mut q=c.prepare("SELECT o.id,o.supplier_id,s.name,o.document_reference,o.issued_on,o.due_on,o.total_minor,COALESCE((SELECT SUM(p.amount_minor) FROM supplier_settlements p WHERE p.obligation_id=o.id AND p.voided_at IS NULL),0),o.voided_at IS NOT NULL,CASE WHEN o.voided_at IS NULL AND o.due_on<>'' AND o.due_on<date('now','localtime') AND o.total_minor>COALESCE((SELECT SUM(p.amount_minor) FROM supplier_settlements p WHERE p.obligation_id=o.id AND p.voided_at IS NULL),0) THEN 1 ELSE 0 END FROM supplier_obligations o JOIN stock_suppliers s ON s.id=o.supplier_id ORDER BY CASE WHEN o.due_on='' THEN 1 ELSE 0 END,o.due_on,o.id DESC")?;
    let rows=q.query_map([],|r|{let total:i64=r.get(6)?;let settled:i64=r.get(7)?;let balance=total.checked_sub(settled).ok_or(rusqlite::Error::InvalidQuery)?;Ok(SupplierObligation{id:r.get(0)?,supplier_id:r.get(1)?,supplier:r.get(2)?,reference:r.get(3)?,issued_on:r.get(4)?,due_on:r.get(5)?,total,settled,balance,voided:r.get(8)?,overdue:r.get(9)?,payments:vec![]})})?;
    let mut result:Vec<SupplierObligation>=rows.collect::<SqlResult<_>>()?;
    let mut payments=c.prepare("SELECT id,amount_minor,paid_on,method,reference,voided_at IS NOT NULL FROM supplier_settlements WHERE obligation_id=?1 ORDER BY id DESC")?;
    for item in &mut result{item.payments=payments.query_map([item.id],|r|Ok(SupplierSettlement{id:r.get(0)?,amount:r.get(1)?,paid_on:r.get(2)?,method:r.get(3)?,reference:r.get(4)?,voided:r.get(5)?}))?.collect::<SqlResult<_>>()?;}
    Ok(result)
}
pub fn supplier_finance_csv(items:&[SupplierObligation])->String{
    fn cell(value:&str)->String{
        let safe=if value.trim_start().chars().next().is_some_and(|c|matches!(c,'='|'+'|'-'|'@')){format!("'{value}")}else{value.to_owned()};
        format!("\"{}\"",safe.replace('"',"\"\""))
    }
    fn amount(value:i64)->String{format!("{},{:02}",value/100,value%100)}
    let mut csv=String::from("\u{feff}\"Type\";\"Fournisseur\";\"Référence pièce\";\"Date pièce\";\"Échéance\";\"Total pièce (DA)\";\"Réglé à date (DA)\";\"Solde (DA)\";\"Montant du règlement (DA)\";\"Date du règlement\";\"Mode\";\"Référence du règlement\";\"État\"\r\n");
    for item in items{
        let status=if item.voided{"Annulée"}else if item.balance==0{"Réglée"}else if item.overdue&&item.settled>0{"En retard · partiellement réglée"}else if item.overdue{"En retard"}else if item.settled>0{"Partiellement réglée"}else{"À régler"};
        let fields=["Pièce".to_owned(),item.supplier.clone(),item.reference.clone(),item.issued_on.clone(),item.due_on.clone(),amount(item.total),if item.voided{String::new()}else{amount(item.settled)},if item.voided{String::new()}else{amount(item.balance)},String::new(),String::new(),String::new(),String::new(),status.to_owned()];
        csv.push_str(&fields.iter().map(|field|cell(field)).collect::<Vec<_>>().join(";"));csv.push_str("\r\n");
        for payment in &item.payments{
            let fields=["Règlement".to_owned(),item.supplier.clone(),item.reference.clone(),item.issued_on.clone(),item.due_on.clone(),String::new(),String::new(),String::new(),amount(payment.amount),payment.paid_on.clone(),payment.method.clone(),payment.reference.clone(),if payment.voided{"Annulé (corrigé)".to_owned()}else{"Enregistré".to_owned()}];
            csv.push_str(&fields.iter().map(|field|cell(field)).collect::<Vec<_>>().join(";"));csv.push_str("\r\n");
        }
    }
    csv
}
pub fn record_supplier_settlement(path:&Path,actor:&crate::auth::Account,obligation:i64,amount:i64,paid_on:&str,method:&str,reference:&str)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();
    if obligation<=0||amount<=0||paid_on.is_empty()||!crate::date_valid(paid_on)||reference.chars().count()>160||reference.chars().any(char::is_control)||!PAYMENT_METHODS.contains(&method)||method=="Chèque"&&reference.trim().is_empty(){return Err("Vérifiez le montant, la date et le mode de règlement. Un numéro est requis pour un chèque.".into());}
    let mut c=open(path).map_err(err)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !finance_admin(&tx,actor).map_err(err)?{return Err("Accès refusé ou session expirée.".into());}
    let data:Option<(i64,i64,bool)>=tx.query_row("SELECT total_minor,COALESCE((SELECT SUM(amount_minor) FROM supplier_settlements WHERE obligation_id=o.id AND voided_at IS NULL),0),voided_at IS NOT NULL FROM supplier_obligations o WHERE id=?1",[obligation],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
    let Some((total,settled,voided))=data else{return Err("Pièce fournisseur introuvable.".into());};
    let balance=total.checked_sub(settled).ok_or_else(||"Solde fournisseur invalide.".to_owned())?;
    if voided||amount>balance{return Err("Le règlement dépasse le solde restant ou la pièce est annulée.".into());}
    let today:String=tx.query_row("SELECT date('now','localtime')",[],|r|r.get(0)).map_err(err)?;
    if paid_on>today.as_str(){return Err("La date du règlement ne peut pas être future.".into());}
    let reference=reference.trim();
    if matches!(method,"BaridiMob"|"Versement CCP")&&!reference.is_empty(){
        let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM customer_receipts WHERE method=?1 AND trim(reference)=?2 UNION ALL SELECT 1 FROM advance_refunds WHERE method=?1 AND trim(reference)=?2 UNION ALL SELECT 1 FROM supplier_settlements WHERE method=?1 AND trim(reference)=?2 AND voided_at IS NULL)",params![method,reference],|r|r.get(0)).map_err(err)?;
        if duplicate{return Err("Cet identifiant de transaction est déjà utilisé. Vérifiez le justificatif avant de poursuivre.".into());}
    }
    tx.execute("INSERT INTO supplier_settlements(obligation_id,amount_minor,paid_on,method,reference,created_by) VALUES(?1,?2,?3,?4,?5,?6)",params![obligation,amount,paid_on.trim(),method,reference,actor.username]).map_err(err)?;
    let id=tx.last_insert_rowid();tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Règlement fournisseur enregistré',?2)",params![actor.username,format!("règlement #{id}, pièce #{obligation}, {} centimes",amount)]).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn void_supplier_settlement(path:&Path,actor:&crate::auth::Account,settlement:i64,reason:&str)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();let reason=reason.trim();
    if settlement<=0||reason.is_empty()||reason.chars().count()>500||reason.chars().any(char::is_control){return Err("Indiquez un motif de correction.".into());}
    let mut c=open(path).map_err(err)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !finance_admin(&tx,actor).map_err(err)?{return Err("Accès refusé ou session expirée.".into());}
    let changed=tx.execute("UPDATE supplier_settlements SET voided_at=datetime('now'),voided_by=?1,void_reason=?2 WHERE id=?3 AND voided_at IS NULL",params![actor.username,reason,settlement]).map_err(err)?;
    if changed!=1{return Err("Règlement introuvable ou déjà annulé.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Règlement fournisseur corrigé',?2)",params![actor.username,format!("règlement #{settlement} annulé : {reason}")]).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn void_supplier_obligation(path:&Path,actor:&crate::auth::Account,obligation:i64,reason:&str)->Result<(),String>{
    let err=|e:rusqlite::Error|e.to_string();let reason=reason.trim();
    if obligation<=0||reason.is_empty()||reason.chars().count()>500||reason.chars().any(char::is_control){return Err("Indiquez un motif d’annulation.".into());}
    let mut c=open(path).map_err(err)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if !finance_admin(&tx,actor).map_err(err)?{return Err("Accès refusé ou session expirée.".into());}
    let active:i64=tx.query_row("SELECT COUNT(*) FROM supplier_settlements WHERE obligation_id=?1 AND voided_at IS NULL",[obligation],|r|r.get(0)).map_err(err)?;
    if active>0{return Err("Annulez d’abord les règlements actifs avec leur motif.".into());}
    let changed=tx.execute("UPDATE supplier_obligations SET voided_at=datetime('now'),voided_by=?1,void_reason=?2 WHERE id=?3 AND voided_at IS NULL",params![actor.username,reason,obligation]).map_err(err)?;
    if changed!=1{return Err("Pièce introuvable ou déjà annulée.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Obligation fournisseur annulée',?2)",params![actor.username,format!("pièce #{obligation} : {reason}")]).map_err(err)?;
    tx.commit().map_err(err)
}
#[derive(Debug,Clone)]
pub struct Expense {pub id:i64,pub category:String,pub description:String,pub amount:i64,pub date:String}
fn valid_expense(category:&str,description:&str,amount:i64,date:&str)->bool{
    !category.trim().is_empty()&&category.chars().count()<=120&&!description.trim().is_empty()&&description.chars().count()<=500&&amount>0
        &&![category,description].iter().any(|s|s.chars().any(char::is_control))&&(date.is_empty()||crate::date_valid(date))
}
pub fn add_expense(path:&Path,category:&str,description:&str,amount:i64,date:&str)->SqlResult<()> {
    if !valid_expense(category,description,amount,date){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO expenses(category,description,amount_minor,spent_on) VALUES(?1,?2,?3,COALESCE(NULLIF(?4,''),date('now','localtime')))",params![category.trim(),description.trim(),amount,date.trim()])?;
    Ok(())
}
pub fn update_expense(path:&Path,id:i64,category:&str,description:&str,amount:i64,date:&str,actor:&str)->SqlResult<()> {
    if id<=0||actor.trim().is_empty()||!valid_expense(category,description,amount,date){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let old:Option<(String,String,i64,String)>=tx.query_row("SELECT category,description,amount_minor,spent_on FROM expenses WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
    let Some((old_category,old_description,old_amount,old_date))=old else{return Err(rusqlite::Error::QueryReturnedNoRows);};
    let next_date=if date.trim().is_empty(){old_date.as_str()}else{date.trim()};
    tx.execute("UPDATE expenses SET category=?1,description=?2,amount_minor=?3,spent_on=?4 WHERE id=?5",params![category.trim(),description.trim(),amount,next_date,id])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Dépense corrigée',?2)",params![actor.trim(),format!("Dépense #{id} : [{}] [{}] {} centimes / {} → [{}] [{}] {} centimes / {}",old_category,old_description,old_amount,old_date,category.trim(),description.trim(),amount,next_date)])?;
    tx.commit()
}
pub fn load_expenses(path:&Path)->SqlResult<Vec<Expense>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,category,description,amount_minor,spent_on FROM expenses ORDER BY spent_on DESC,id DESC")?;
    let rows=s.query_map([],|r|Ok(Expense{id:r.get(0)?,category:r.get(1)?,description:r.get(2)?,amount:r.get(3)?,date:r.get(4)?}))?;
    let result=rows.collect();result
}
pub fn expenses_csv(expenses:&[Expense])->String{
    fn cell(value:&str)->String{let safe=if value.trim_start().chars().next().is_some_and(|c|matches!(c,'='|'+'|'-'|'@')){format!("'{value}")}else{value.to_owned()};format!("\"{}\"",safe.replace('"',"\"\""))}
    let mut csv=String::from("\u{feff}\"Date\";\"Catégorie\";\"Description\";\"Montant (DA)\"\r\n");
    for expense in expenses{
        let absolute=expense.amount.unsigned_abs();
        let amount=format!("{}{},{:02}",if expense.amount<0{"-"}else{""},absolute/100,absolute%100);
        csv.push_str(&format!("{};{};{};{}\r\n",cell(&expense.date),cell(&expense.category),cell(&expense.description),cell(&amount)));
    }
    csv
}
#[derive(Debug,Clone)]
pub struct CashflowEntry{pub date:String,pub direction:String,pub kind:String,pub party:String,pub method:String,pub reference:String,pub inflow:i64,pub outflow:i64,pub status:String}
const CASHFLOW_SOURCE:&str="SELECT event_date,direction,kind,party,method,reference,inflow,outflow,status FROM (
        SELECT COALESCE(NULLIF(r.transaction_date,''),date(r.created_at,'localtime')) AS event_date,'Entrée' AS direction,'Encaissement client' AS kind,d.name AS party,r.method,r.reference,r.amount_minor AS inflow,0 AS outflow,'Enregistré' AS status FROM customer_receipts r JOIN dentists d ON d.id=r.dentist_id
        UNION ALL SELECT CASE WHEN length(p.paid_on)=10 THEN p.paid_on ELSE date(p.paid_on,'localtime') END,'Entrée','Encaissement historique',d.name,p.method,p.reference,p.amount_minor,0,'Enregistré' FROM payments p JOIN invoices i ON i.id=p.invoice_id JOIN orders o ON o.id=i.order_id JOIN dentists d ON d.id=o.dentist_id WHERE p.receipt_id IS NULL
        UNION ALL SELECT COALESCE(NULLIF(r.transaction_date,''),date(r.created_at,'localtime')),'Sortie','Remboursement client',d.name,r.method,r.reference,0,r.amount_minor,'Enregistré' FROM advance_refunds r JOIN dentists d ON d.id=r.dentist_id
        UNION ALL SELECT e.spent_on,'Sortie','Dépense',e.category,'','',0,e.amount_minor,'Enregistré' FROM expenses e
        UNION ALL SELECT s.paid_on,'Sortie','Règlement fournisseur',v.name,s.method,s.reference,0,CASE WHEN s.voided_at IS NULL THEN s.amount_minor ELSE 0 END,CASE WHEN s.voided_at IS NULL THEN 'Enregistré' ELSE 'Annulé (corrigé)' END FROM supplier_settlements s JOIN supplier_obligations o ON o.id=s.obligation_id JOIN stock_suppliers v ON v.id=o.supplier_id
    ) WHERE ?1='' OR substr(event_date,1,7)=?1";
fn cashflow_rows(c:&rusqlite::Connection,month:&str,limit:i64)->SqlResult<Vec<CashflowEntry>>{
    if !crate::month_valid(month){return Err(rusqlite::Error::InvalidQuery);}
    let mut q=c.prepare(&format!("{CASHFLOW_SOURCE} ORDER BY event_date DESC,kind,party LIMIT ?2"))?;
    let rows=q.query_map(params![month,limit],|r|Ok(CashflowEntry{date:r.get(0)?,direction:r.get(1)?,kind:r.get(2)?,party:r.get(3)?,method:r.get(4)?,reference:r.get(5)?,inflow:r.get(6)?,outflow:r.get(7)?,status:r.get(8)?}))?;
    rows.collect()
}
pub fn cashflow_csv(path:&Path,month:&str)->SqlResult<String>{
    let c=open(path)?;let rows=cashflow_rows(&c,month,i64::MAX)?;
    let mut csv=String::from("\u{feff}\"Date\";\"Sens\";\"Type\";\"Tiers / catégorie\";\"Mode\";\"Référence\";\"Entrée (DA)\";\"Sortie (DA)\";\"État\"\r\n");
    fn cell(value:&str)->String{let safe=if value.trim_start().chars().next().is_some_and(|c|matches!(c,'='|'+'|'-'|'@')){format!("'{value}")}else{value.to_owned()};format!("\"{}\"",safe.replace('"',"\"\""))}
    fn amount(value:i64)->String{format!("{},{:02}",value/100,value%100)}
    for row in rows{
        let fields=[row.date,row.direction,row.kind,row.party,row.method,row.reference,if row.inflow==0{String::new()}else{amount(row.inflow)},if row.outflow==0{String::new()}else{amount(row.outflow)},row.status];
        csv.push_str(&fields.iter().map(|field|cell(field)).collect::<Vec<_>>().join(";"));csv.push_str("\r\n");
    }
    Ok(csv)
}
/// One native invoice line; legacy invoice details have no reliable prosthesis link.
#[derive(Debug,Clone)]
pub struct ProfitLine {
    pub dentist_id:i64,pub dentist:String,pub order_id:i64,pub reference:String,
    pub description:String,pub sale:i64,pub estimated:Option<i64>,
    pub recorded:i64,pub actual:Option<i64>,pub unknown_material:i64,pub overhead_recorded:bool,pub reviewed:bool,
}
impl ProfitLine {
    pub fn variance(&self)->Option<i64>{self.actual?.checked_sub(self.estimated?)}
    pub fn margin(&self)->Option<i64>{self.sale.checked_sub(self.actual?)}
}
/// Aggregate only complete, matched cohorts. A missing cost is not zero.
#[derive(Debug,Clone,Default)]
pub struct ProfitGroup {
    pub lines:usize,pub verified:usize,pub comparable:usize,
    pub sale:i64,pub verified_sale:i64,pub verified_cost:i64,
    pub planned:usize,pub planned_sale:i64,pub planned_cost:i64,pub loss_cases:usize,
    pub comparable_estimated:i64,pub comparable_actual:i64,
}
impl ProfitGroup {
    pub fn add(&mut self,line:&ProfitLine)->Option<()> {
        self.lines=self.lines.checked_add(1)?;
        self.sale=self.sale.checked_add(line.sale)?;
        if let Some(estimated)=line.estimated{
            self.planned=self.planned.checked_add(1)?;
            self.planned_sale=self.planned_sale.checked_add(line.sale)?;
            self.planned_cost=self.planned_cost.checked_add(estimated)?;
        }
        if let Some(actual)=line.actual {
            if actual>line.sale{self.loss_cases=self.loss_cases.checked_add(1)?;}
            self.verified=self.verified.checked_add(1)?;
            self.verified_sale=self.verified_sale.checked_add(line.sale)?;
            self.verified_cost=self.verified_cost.checked_add(actual)?;
            if let Some(estimated)=line.estimated {
                self.comparable=self.comparable.checked_add(1)?;
                self.comparable_estimated=self.comparable_estimated.checked_add(estimated)?;
                self.comparable_actual=self.comparable_actual.checked_add(actual)?;
            }
        }
        Some(())
    }
    pub fn margin(&self)->Option<i64>{if self.verified==0{None}else{self.verified_sale.checked_sub(self.verified_cost)}}
    pub fn planned_margin(&self)->Option<i64>{if self.planned==0{None}else{self.planned_sale.checked_sub(self.planned_cost)}}
    pub fn margin_bps(&self)->Option<i64>{if self.verified==0{None}else{super::sale_margin_bps(self.verified_cost,self.verified_sale)}}
    pub fn variance(&self)->Option<i64>{if self.comparable==0{None}else{self.comparable_actual.checked_sub(self.comparable_estimated)}}
}
fn profit_lines(c:&rusqlite::Connection,month:&str)->SqlResult<Vec<ProfitLine>>{
    // Invoice line amounts already include allocated discounts. Aggregate costs once per
    // prosthesis; never join several raw cost streams together.
    let mut s=c.prepare("WITH selected AS (
        SELECT l.prosthesis_id,MIN(l.description) AS description,SUM(l.amount_minor) AS amount_minor
        FROM invoice_lines l JOIN invoices i ON i.id=l.invoice_id
        WHERE (?1='' OR substr(i.issued_on,1,7)=?1) AND l.prosthesis_id IS NOT NULL
        GROUP BY l.prosthesis_id
    ), material AS (
        SELECT m.prosthesis_id,COALESCE(SUM(m.consumption_cost_minor),0) AS cost,
               COUNT(*)-COUNT(m.consumption_cost_minor) AS unknown
        FROM stock_movements m JOIN selected s ON s.prosthesis_id=m.prosthesis_id
        WHERE m.delta<0 GROUP BY m.prosthesis_id
    ), entries AS (
        SELECT e.prosthesis_id,SUM(e.amount_minor) AS cost
        FROM (
            SELECT prosthesis_id,amount_minor FROM production_cost_entries WHERE voided=0
            UNION ALL SELECT prosthesis_id,amount_minor FROM resource_usage WHERE voided=0
        ) e JOIN selected s ON s.prosthesis_id=e.prosthesis_id GROUP BY e.prosthesis_id
    )
    SELECT d.id,d.name,o.id,o.reference,s.description,s.amount_minor,
           pe.material_minor,pe.labour_minor,pe.machine_minor,pe.overhead_minor,
           COALESCE(m.cost,0),COALESCE(e.cost,0),COALESCE(m.unknown,0),
           r.prosthesis_id IS NOT NULL AND p.stage='livree' AND o.cancelled=0,
           oh.amount_minor
    FROM selected s JOIN prostheses p ON p.id=s.prosthesis_id
    JOIN orders o ON o.id=p.order_id JOIN dentists d ON d.id=o.dentist_id
    LEFT JOIN material m ON m.prosthesis_id=p.id
    LEFT JOIN entries e ON e.prosthesis_id=p.id
    LEFT JOIN production_cost_review r ON r.prosthesis_id=p.id
    LEFT JOIN actual_overhead_allocations oh ON oh.prosthesis_id=p.id AND oh.voided=0
    LEFT JOIN production_estimates pe ON pe.id=(SELECT MAX(id) FROM production_estimates WHERE prosthesis_id=p.id)
    ORDER BY d.name,d.id,o.reference,o.id,p.id")?;
    let rows=s.query_map([month],|r|{
        let components=[r.get::<_,Option<i64>>(6)?,r.get(7)?,r.get(8)?,r.get(9)?];
        let estimated=components.into_iter().try_fold(0i64,|sum,v|sum.checked_add(v?));
        let overhead:Option<i64>=r.get(14)?;
        let recorded=r.get::<_,i64>(10)?.checked_add(r.get::<_,i64>(11)?).and_then(|v|v.checked_add(overhead.unwrap_or(0))).ok_or(rusqlite::Error::InvalidQuery)?;
        let unknown_material:i64=r.get(12)?;
        let reviewed:bool=r.get(13)?;
        Ok(ProfitLine{dentist_id:r.get(0)?,dentist:r.get(1)?,order_id:r.get(2)?,reference:r.get(3)?,
            description:r.get(4)?,sale:r.get(5)?,estimated,recorded,
            actual:(reviewed&&unknown_material==0&&overhead.is_some()).then_some(recorded),unknown_material,overhead_recorded:overhead.is_some(),reviewed})
    })?;
    rows.collect()
}
#[derive(Debug,Clone,Default)]
pub struct Finance {pub period:String,pub by_method:Vec<MethodSummary>,pub reconciled:bool,pub billed:i64,pub received:i64,pub refunded:i64,pub outstanding:i64,pub expenses:i64,pub supplier_paid:i64,pub supplier_outstanding:i64,pub supplier_overdue:i64,pub supplier_overdue_count:i64,pub recent_cashflow:Vec<CashflowEntry>,pub pending_billing:i64,pub blocked_orders:usize,pub known_cost:i64,pub matched_sales:i64,pub costed_lines:i64,pub uncosted_lines:i64,pub reviewed_actual_cost:i64,pub reviewed_actual_sales:i64,pub reviewed_actual_lines:i64,pub profitability:Vec<ProfitLine>,pub comparison:ProfitGroup}
#[derive(Debug,Clone)]
pub struct MethodSummary {
    pub method:String, pub inflow:i64, pub outflow:i64, pub entries:i64, pub cancelled:i64,
}

fn payment_summary(c:&rusqlite::Connection,month:&str)->SqlResult<Vec<MethodSummary>>{
    let mut statement=c.prepare(&format!("SELECT trim(method),sum(inflow),sum(outflow),
        sum(CASE WHEN inflow>0 OR outflow>0 THEN 1 ELSE 0 END),
        sum(CASE WHEN inflow=0 AND outflow=0 THEN 1 ELSE 0 END)
        FROM ({CASHFLOW_SOURCE}) GROUP BY trim(method) ORDER BY trim(method)"))?;
    let rows=statement.query_map([month],|r|Ok(MethodSummary{
        method:r.get(0)?,inflow:r.get(1)?,outflow:r.get(2)?,entries:r.get(3)?,cancelled:r.get(4)?,
    }))?;
    rows.collect()
}

pub fn finance(path:&Path,month:&str)->SqlResult<Finance> {
    if !crate::month_valid(month){return Err(rusqlite::Error::InvalidQuery);}
    let db=open(path)?;
    let c=db.unchecked_transaction()?;
    let billed:i64=c.query_row("SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE ?1='' OR substr(issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let received:i64=c.query_row("SELECT COALESCE((SELECT SUM(amount_minor) FROM customer_receipts WHERE ?1='' OR substr(COALESCE(NULLIF(transaction_date,''),date(created_at,'localtime')),1,7)=?1),0)+COALESCE((SELECT SUM(amount_minor) FROM payments WHERE receipt_id IS NULL AND (?1='' OR CASE WHEN length(paid_on)=10 THEN substr(paid_on,1,7) ELSE strftime('%Y-%m',paid_on,'localtime') END=?1)),0)",[month],|r|r.get(0))?;
    let refunded:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM advance_refunds WHERE ?1='' OR substr(COALESCE(NULLIF(transaction_date,''),date(created_at,'localtime')),1,7)=?1",[month],|r|r.get(0))?;
    let outstanding:i64=c.query_row("SELECT COALESCE(SUM(i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)),0) FROM invoices i WHERE ?1='' OR substr(i.issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let expenses:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM expenses WHERE ?1='' OR substr(spent_on,1,7)=?1",[month],|r|r.get(0))?;
    let supplier_paid:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM supplier_settlements WHERE voided_at IS NULL AND (?1='' OR substr(paid_on,1,7)=?1)",[month],|r|r.get(0))?;
    let supplier_outstanding:i64=c.query_row("SELECT COALESCE(SUM(o.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM supplier_settlements p WHERE p.obligation_id=o.id AND p.voided_at IS NULL),0)),0) FROM supplier_obligations o WHERE o.voided_at IS NULL",[],|r|r.get(0))?;
    let (supplier_overdue,supplier_overdue_count):(i64,i64)=c.query_row("SELECT COALESCE(SUM(o.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM supplier_settlements p WHERE p.obligation_id=o.id AND p.voided_at IS NULL),0)),0),COUNT(*) FROM supplier_obligations o WHERE o.voided_at IS NULL AND o.due_on<>'' AND o.due_on<date('now','localtime') AND o.total_minor>COALESCE((SELECT SUM(p.amount_minor) FROM supplier_settlements p WHERE p.obligation_id=o.id AND p.voided_at IS NULL),0)",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let recent_cashflow=cashflow_rows(&c,month,20)?;
    // Pending billing is a current queue, independent of the invoice month filter.
    let pending=invoice_candidates(path)?;
    let blocked_orders=pending.iter().filter(|v|v.blocker.is_some()).count();
    let pending_billing=pending.iter().filter(|v|v.blocker.is_none()).try_fold(0i64,|sum,v|sum.checked_add(v.total.unwrap_or(0))).ok_or(rusqlite::Error::InvalidQuery)?;
    // All public cost summaries use the same comprehensive matched cohorts.
    let profitability=profit_lines(&c,month)?;
    let mut comparison=ProfitGroup::default();
    for line in &profitability{comparison.add(line).ok_or(rusqlite::Error::InvalidQuery)?;}
    let known_cost=comparison.planned_cost;
    let matched_sales=comparison.planned_sale;
    let costed_lines=i64::try_from(comparison.planned).map_err(|_|rusqlite::Error::InvalidQuery)?;
    let uncosted_lines=i64::try_from(comparison.lines.checked_sub(comparison.planned).ok_or(rusqlite::Error::InvalidQuery)?).map_err(|_|rusqlite::Error::InvalidQuery)?;
    let reviewed_actual_cost=comparison.verified_cost;
    let reviewed_actual_sales=comparison.verified_sale;
    let reviewed_actual_lines=i64::try_from(comparison.verified).map_err(|_|rusqlite::Error::InvalidQuery)?;
    let by_method=payment_summary(&c,month)?;
    let incoming=by_method.iter().try_fold(0i64,|sum,m|sum.checked_add(m.inflow));
    let outgoing=by_method.iter().try_fold(0i64,|sum,m|sum.checked_add(m.outflow));
    let expected=expenses.checked_add(refunded).and_then(|v|v.checked_add(supplier_paid));
    let reconciled=incoming==Some(received)&&expected.is_some()&&outgoing==expected;
    c.commit()?;
    Ok(Finance{period:month.to_owned(),by_method,reconciled,billed,received,refunded,outstanding,expenses,supplier_paid,supplier_outstanding,supplier_overdue,supplier_overdue_count,recent_cashflow,pending_billing,blocked_orders,known_cost,matched_sales,costed_lines,uncosted_lines,reviewed_actual_cost,reviewed_actual_sales,reviewed_actual_lines,profitability,comparison})
}

#[cfg(test)]mod numbering_tests{
    use super::*;
    #[test]fn annual_sequence_ignores_other_series(){
        let c=rusqlite::Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE invoices(number TEXT UNIQUE)").unwrap();
        let year:String=c.query_row("SELECT strftime('%Y','now','localtime')",[],|r|r.get(0)).unwrap();
        assert_eq!(next_invoice_number_on(&c).unwrap(),format!("FAC-{year}-000001"));
        for number in [format!("FAC-{year}-000007"),format!("FAC-{year}-003"),"FAC-1900-999999".into(),"LEGACY-999".into(),format!("FAC-{year}-TEST")]{c.execute("INSERT INTO invoices VALUES(?1)",[number]).unwrap();}
        assert_eq!(next_invoice_number_on(&c).unwrap(),format!("FAC-{year}-000008"));
    }
}

#[cfg(test)]mod consolidated_tests{
    use super::*;
    #[test]fn rejects_empty_and_duplicate_selection_before_database_access(){
        let path=Path::new("not-opened.db");
        assert!(issue_invoice_group(path,&[],"",None).is_err());
        assert!(issue_invoice_group(path,&[1,1],"",None).is_err());
        assert!(issue_invoice_group(path,&[1],"",Some(&[])).is_err());
    }
}

#[cfg(test)]
mod profitability_tests {
    use super::*;
    fn line(estimated:Option<i64>,actual:Option<i64>)->ProfitLine{
        ProfitLine{dentist_id:1,dentist:"D".into(),order_id:1,reference:"C".into(),
            description:"P".into(),sale:1000,estimated,recorded:actual.unwrap_or(200),
            actual,unknown_material:0,overhead_recorded:actual.is_some(),reviewed:actual.is_some()}
    }
    #[test]fn matched_cohorts_exclude_incomplete_costs(){
        let mut g=ProfitGroup::default();
        for l in [line(Some(400),Some(500)),line(Some(300),None),line(None,Some(200))]{g.add(&l).unwrap();}
        assert_eq!((g.lines,g.verified,g.comparable),(3,2,1));
        assert_eq!(g.sale,3000);
        assert_eq!((g.planned,g.planned_sale,g.planned_cost),(2,2000,700));
        assert_eq!(g.planned_margin(),Some(1300));
        assert_eq!(g.margin_bps(),Some(6500));
        assert_eq!(g.margin(),Some(1300));
        assert_eq!(g.variance(),Some(100));
        assert_eq!(line(Some(300),None).margin(),None);
        assert_eq!(line(Some(300),None).variance(),None);
        assert_eq!(ProfitGroup::default().margin(),None);
    }
    #[test]fn signed_variance_and_zero_reviewed_cost(){
        let l=line(Some(400),Some(0));
        assert_eq!(l.variance(),Some(-400));
        assert_eq!(l.margin(),Some(1000));
    }
}


/// Read-only, all-history statement. Unbilled delivered work is shown separately
/// from the invoice ledger; estimates and advances never become posted debt.
#[derive(Debug,Clone)]
pub struct StatementWork {pub reference:String,pub date:Option<String>,pub description:String,pub quantity:Option<i64>,pub amount:Option<i64>}
#[derive(Debug,Clone)]
pub struct StatementInvoice {pub reference:String,pub date:String,pub total:i64,pub paid:i64,pub lines:Vec<StatementWork>}
#[derive(Debug,Clone)]
pub struct StatementReceipt {pub date:String,pub method:String,pub amount:i64}
#[derive(Debug,Clone)]
pub struct CustomerStatement {
    pub dentist_id:i64,pub client:String,pub date:String,pub issuer:InvoiceIdentity,
    pub invoices:Vec<StatementInvoice>,pub delivered:Vec<StatementWork>,pub advance:i64,pub last_receipt:Option<StatementReceipt>,
}
pub fn customer_statement(path:&Path,dentist:i64)->SqlResult<CustomerStatement>{
    let mut c=open(path)?;
    let tx=c.transaction()?;
    let client=tx.query_row("SELECT name FROM dentists WHERE id=?1",[dentist],|r|r.get::<_,String>(0))?;
    let date=tx.query_row("SELECT date('now','localtime')",[],|r|r.get::<_,String>(0))?;
    let issuer=identity_on(&tx)?;
    let advance=tx.query_row("SELECT COALESCE(SUM(available),0) FROM available_advances WHERE dentist_id=?1",[dentist],|r|r.get::<_,i64>(0))?;
    let mut invoices=Vec::new();
    {
        let mut q=tx.prepare("SELECT i.id,i.order_reference,i.issued_on,i.total_minor,COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) FROM invoices i JOIN orders o ON o.id=i.order_id WHERE o.dentist_id=?1 ORDER BY i.issued_on,i.id")?;
        let rows=q.query_map([dentist],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?)))?;
        for row in rows{
            let (id,reference,date,total,paid)=row?;
            let mut lines=tx.prepare("SELECT o.reference,l.description,l.quantity,l.amount_minor FROM invoice_lines l JOIN prostheses p ON p.id=l.prosthesis_id JOIN orders o ON o.id=p.order_id WHERE l.invoice_id=?1 UNION ALL SELECT i.order_reference,l.description,NULL,l.amount_minor FROM legacy_invoice_details l JOIN invoices i ON i.id=l.invoice_id WHERE l.invoice_id=?1")?;
            let items=lines.query_map([id],|r|Ok(StatementWork{reference:r.get(0)?,date:Some(date.clone()),description:r.get(1)?,quantity:r.get(2)?,amount:Some(r.get(3)?)}))?.collect::<SqlResult<Vec<_>>>()?;
            invoices.push(StatementInvoice{reference,date,total,paid,lines:items});
        }
    }
    let delivered={
        let mut q=tx.prepare("SELECT o.reference,p.kind,p.material,p.tooth_numbers,p.agreed_price_minor,p.agreed_quantity,(SELECT date(MAX(h.changed_at)) FROM stage_history h WHERE h.prosthesis_id=p.id AND h.new_stage='livree') FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE o.dentist_id=?1 AND o.cancelled=0 AND p.stage='livree' AND NOT EXISTS(SELECT 1 FROM invoice_orders io WHERE io.order_id=o.id) AND NOT EXISTS(SELECT 1 FROM invoices i WHERE i.order_id=o.id) ORDER BY o.id,p.id")?;
        let rows=q.query_map([dentist],|r|Ok(StatementWork{reference:r.get(0)?,date:r.get(6)?,description:format!("{} / {} / {}",r.get::<_,String>(1)?,r.get::<_,String>(2)?,crate::dental_catalogue::format_fdi(&r.get::<_,String>(3)?)),quantity:r.get(5)?,amount:r.get(4)?}))?;
        rows.collect::<SqlResult<Vec<_>>>()?
    };
    // Actual receipts, not later allocations of an advance. Include legacy direct
    // payments only when they have no linked receipt, so nothing is counted twice.
    let last_receipt={
        let mut q=tx.prepare("SELECT event_date,method,amount_minor FROM (SELECT COALESCE(transaction_date,date(created_at)) AS event_date,method,amount_minor, id,1 AS source FROM customer_receipts WHERE dentist_id=?1 UNION ALL SELECT date(p.paid_on),p.method,p.amount_minor,p.id,0 FROM payments p JOIN invoices i ON i.id=p.invoice_id JOIN orders o ON o.id=i.order_id WHERE o.dentist_id=?1 AND p.receipt_id IS NULL) WHERE event_date IS NOT NULL ORDER BY event_date DESC,source DESC,id DESC LIMIT 1")?;
        let mut rows=q.query([dentist])?;
        match rows.next()?{Some(row)=>Some(StatementReceipt{date:row.get(0)?,method:row.get(1)?,amount:row.get(2)?}),None=>None}
    };
    tx.commit()?;
    Ok(CustomerStatement{dentist_id:dentist,client,date,issuer,invoices,delivered,advance,last_receipt})
}
