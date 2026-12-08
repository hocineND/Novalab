use rusqlite::{params,Result as SqlResult};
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
pub fn issue_invoice(path:&Path,order_id:i64,number:&str)->SqlResult<()> {
    if number.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let legacy:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_order_map WHERE order_id=?1)",[order_id],|r|r.get(0))?;
    if legacy{return Err(rusqlite::Error::InvalidQuery);}
    let (client,reference):(String,String)=tx.query_row("SELECT d.name,o.reference FROM orders o JOIN dentists d ON d.id=o.dentist_id WHERE o.id=?1",[order_id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let lines:Vec<(i64,String,Option<i64>,String)>={
        let mut s=tx.prepare("SELECT p.id,p.kind||' / '||p.material||' / Dents: '||p.tooth_numbers,COALESCE(p.agreed_price_minor,cp.price_minor,c.price_minor),p.stage FROM prostheses p JOIN orders o ON o.id=p.order_id LEFT JOIN catalogue c ON c.kind=p.kind AND c.material=p.material LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=o.dentist_id WHERE p.order_id=?1 ORDER BY p.id")?;
        let rows=s.query_map([order_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        rows.collect::<SqlResult<Vec<_>>>()?
    };
    if lines.is_empty() || lines.iter().any(|l|l.2.is_none() || l.3!="livree"){return Err(rusqlite::Error::InvalidQuery);}
    let total=lines.iter().try_fold(0i64,|sum,l|sum.checked_add(l.2.unwrap_or(0))).ok_or(rusqlite::Error::InvalidQuery)?;
    tx.execute("INSERT INTO invoices(order_id,number,client_name,order_reference,issued_on,total_minor) VALUES(?1,?2,?3,?4,date('now','localtime'),?5)",params![order_id,number.trim(),client,reference,total])?;
    let id=tx.last_insert_rowid();
    for (p,description,price,_) in lines {
        tx.execute("INSERT INTO invoice_lines(invoice_id,prosthesis_id,description,amount_minor) VALUES(?1,?2,?3,?4)",params![id,p,description,price])?;
    }
    tx.commit()
}
pub fn record_payment(path:&Path,invoice:i64,amount:i64,method:&str,reference:&str)->SqlResult<()> {
    if amount<=0 || !["Espèces","Virement","Chèque","Autre"].contains(&method){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let pending:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM legacy_invoice_map m JOIN invoices i ON i.id=m.invoice_id WHERE i.id=?1 AND i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)<>m.expected_balance AND NOT EXISTS(SELECT 1 FROM payments p WHERE p.invoice_id=i.id AND NOT EXISTS(SELECT 1 FROM legacy_payment_map l WHERE l.payment_id=p.id)))",[invoice],|r|r.get(0))?;
    if pending{return Err(rusqlite::Error::InvalidQuery);}
    let remaining:i64=tx.query_row("SELECT i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0) FROM invoices i WHERE i.id=?1",[invoice],|r|r.get(0))?;
    if amount>remaining{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO payments(invoice_id,amount_minor,method,reference) VALUES(?1,?2,?3,?4)",params![invoice,amount,method,reference.trim()])?;
    tx.commit()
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
pub fn save_client_price(path:&Path,dentist:i64,item:i64,amount:i64)->SqlResult<()> {
    let c=open(path)?;
    c.execute("INSERT INTO client_prices(dentist_id,catalogue_id,price_minor) VALUES(?1,?2,?3) ON CONFLICT(dentist_id,catalogue_id) DO UPDATE SET price_minor=excluded.price_minor",params![dentist,item,amount])?;
    Ok(())
}
pub fn remove_client_price(path:&Path,dentist:i64,item:i64)->SqlResult<()> {
    let c=open(path)?;
    c.execute("DELETE FROM client_prices WHERE dentist_id=?1 AND catalogue_id=?2",params![dentist,item])?;
    Ok(())
}
#[derive(Debug,Clone)]
pub struct Expense {pub category:String,pub description:String,pub amount:i64,pub date:String}
pub fn add_expense(path:&Path,category:&str,description:&str,amount:i64,date:&str)->SqlResult<()> {
    if category.trim().is_empty() || description.trim().is_empty() || amount<=0{return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    c.execute("INSERT INTO expenses(category,description,amount_minor,spent_on) VALUES(?1,?2,?3,COALESCE(NULLIF(?4,''),date('now','localtime')))",params![category.trim(),description.trim(),amount,date.trim()])?;
    Ok(())
}
pub fn load_expenses(path:&Path)->SqlResult<Vec<Expense>> {
    let c=open(path)?;
    let mut s=c.prepare("SELECT category,description,amount_minor,spent_on FROM expenses ORDER BY spent_on DESC,id DESC")?;
    let rows=s.query_map([],|r|Ok(Expense{category:r.get(0)?,description:r.get(1)?,amount:r.get(2)?,date:r.get(3)?}))?;
    let result=rows.collect();result
}
#[derive(Debug,Clone,Default)]
pub struct Finance {pub billed:i64,pub received:i64,pub outstanding:i64,pub expenses:i64}
pub fn finance(path:&Path,month:&str)->SqlResult<Finance> {
    let c=open(path)?;
    let billed:i64=c.query_row("SELECT COALESCE(SUM(total_minor),0) FROM invoices WHERE ?1='' OR substr(issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let received:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM payments WHERE ?1='' OR CASE WHEN length(paid_on)=10 THEN substr(paid_on,1,7) ELSE strftime('%Y-%m',paid_on,'localtime') END=?1",[month],|r|r.get(0))?;
    let outstanding:i64=c.query_row("SELECT COALESCE(SUM(i.total_minor-COALESCE((SELECT SUM(p.amount_minor) FROM payments p WHERE p.invoice_id=i.id),0)),0) FROM invoices i WHERE ?1='' OR substr(i.issued_on,1,7)=?1",[month],|r|r.get(0))?;
    let expenses:i64=c.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM expenses WHERE ?1='' OR substr(spent_on,1,7)=?1",[month],|r|r.get(0))?;
    Ok(Finance{billed,received,outstanding,expenses})
}
