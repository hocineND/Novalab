//! Recorded production costs; all currency values are integer centimes.
use rusqlite::{params,Connection,Result as SqlResult};
use std::path::Path;
use super::open;

#[derive(Debug,Clone)]
pub struct CostEntry{pub id:i64,pub category:String,pub description:String,pub minutes:Option<i64>,pub amount:i64}
#[derive(Debug,Clone,Default)]
pub struct RecordedCost{pub material:i64,pub labour:i64,pub other:i64,pub unknown_material:i64,pub reviewed:bool,pub entries:Vec<CostEntry>}
impl RecordedCost{
    pub fn total(&self)->Option<i64>{self.material.checked_add(self.labour)?.checked_add(self.other)}
    pub fn complete(&self)->Option<i64>{if self.reviewed&&self.unknown_material==0{self.total()}else{None}}
}
// Round half up using a wide integer, rejecting overflow and invalid values.
pub fn proportional_cost(rate:i64,quantity:i64,divisor:i64)->Option<i64>{
    if rate<0||quantity<0||divisor<=0{return None;}
    i64::try_from((i128::from(rate)*i128::from(quantity)+i128::from(divisor)/2)/i128::from(divisor)).ok()
}
fn active(c:&Connection,id:i64)->SqlResult<()>{
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.id=?1 AND o.cancelled=0)",[id],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    Ok(())
}
pub(crate) fn invalidate_cost_review(c:&Connection,id:i64)->SqlResult<()>{
    c.execute("DELETE FROM production_cost_review WHERE prosthesis_id=?1",[id])?;Ok(())
}
pub fn recorded_cost(path:&Path,id:i64)->SqlResult<RecordedCost>{recorded_cost_on(&open(path)?,id)}
pub(crate) fn recorded_cost_on(c:&Connection,id:i64)->SqlResult<RecordedCost>{
    let (material,unknown_material):(i64,i64)=c.query_row("SELECT COALESCE(SUM(consumption_cost_minor),0),COUNT(*)-COUNT(consumption_cost_minor) FROM stock_movements WHERE prosthesis_id=?1 AND delta<0",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let (labour,other):(i64,i64)=c.query_row("SELECT COALESCE(SUM(CASE WHEN category='labour' THEN amount_minor ELSE 0 END),0),COALESCE(SUM(CASE WHEN category='other' THEN amount_minor ELSE 0 END),0) FROM production_cost_entries WHERE prosthesis_id=?1 AND voided=0",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let reviewed=c.query_row("SELECT EXISTS(SELECT 1 FROM production_cost_review WHERE prosthesis_id=?1)",[id],|r|r.get(0))?;
    let mut s=c.prepare("SELECT id,category,description,minutes,amount_minor FROM production_cost_entries WHERE prosthesis_id=?1 AND voided=0 ORDER BY id DESC")?;
    let entries=s.query_map([id],|r|Ok(CostEntry{id:r.get(0)?,category:r.get(1)?,description:r.get(2)?,minutes:r.get(3)?,amount:r.get(4)?}))?.collect::<SqlResult<Vec<_>>>()?;
    Ok(RecordedCost{material,labour,other,unknown_material,reviewed,entries})
}
pub fn add_recorded_cost(path:&Path,id:i64,description:&str,minutes:Option<i64>,rate_or_amount:i64,actor:&str)->SqlResult<()>{
    if description.trim().is_empty()||description.chars().count()>250||description.chars().any(char::is_control)||rate_or_amount<0||minutes.is_some_and(|m|m<=0||m>10080){return Err(rusqlite::Error::InvalidQuery);}
    let (category,amount)=match minutes{Some(m)=>("labour",proportional_cost(rate_or_amount,m,60).ok_or(rusqlite::Error::InvalidQuery)?),None=>("other",rate_or_amount)};
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    tx.execute("INSERT INTO production_cost_entries(prosthesis_id,category,description,minutes,hourly_rate_minor,amount_minor,actor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![id,category,description.trim(),minutes,minutes.map(|_|rate_or_amount),amount,actor])?;
    invalidate_cost_review(&tx,id)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production enregistré',?2)",params![actor,id.to_string()])?;
    tx.commit()
}
pub fn void_recorded_cost(path:&Path,id:i64,entry:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    if tx.execute("UPDATE production_cost_entries SET voided=1 WHERE id=?1 AND prosthesis_id=?2 AND voided=0",params![entry,id])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    invalidate_cost_review(&tx,id)?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production annulé',?2)",params![actor,format!("{id}/{entry}")])?;
    tx.commit()
}
pub fn review_recorded_cost(path:&Path,id:i64,actor:&str)->SqlResult<()>{
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    active(&tx,id)?;
    let stage:String=tx.query_row("SELECT stage FROM prostheses WHERE id=?1",[id],|r|r.get(0))?;
    let cost=recorded_cost_on(&tx,id)?;
    if stage!="livree"||cost.unknown_material!=0||cost.total().is_none(){return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("INSERT INTO production_cost_review(prosthesis_id,actor) VALUES(?1,?2) ON CONFLICT(prosthesis_id) DO UPDATE SET actor=excluded.actor,reviewed_at=datetime('now')",params![id,actor])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Coût de production vérifié',?2)",params![actor,id.to_string()])?;
    tx.commit()
}
#[cfg(test)]mod tests{use super::*;#[test]fn centime_rounding(){assert_eq!(proportional_cost(10000,500,1000),Some(5000));assert_eq!(proportional_cost(10000,45,60),Some(7500));assert_eq!(proportional_cost(1,1,2),Some(1));assert_eq!(proportional_cost(i64::MAX,2,1),None);assert_eq!(proportional_cost(-1,1,1),None);}}
