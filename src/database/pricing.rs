//! Explicit tariff units, checked integer-centime arithmetic, no invented prices.
use rusqlite::{params,OptionalExtension,Connection,Result as SqlResult};
use std::path::Path;
use super::{open,CatalogueItem,ClientPrice};
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub struct Estimate{pub sale:Option<i64>,pub cost:Option<i64>}
pub fn units(per_element:bool,teeth:&str)->Option<i64>{
    if !per_element{return Some(1);}
    if !super::fdi_valid(teeth){return None;}
    let n=crate::dental_catalogue::selected_teeth(teeth).len() as i64;
    (n>0).then_some(n)
}
pub fn calculate(per_element:bool,teeth:&str,rate:i64,material:Option<i64>,labour:Option<i64>,fixed:Option<i64>,explicit:Option<i64>)->Estimate{
    let n=units(per_element,teeth);
    let sale=explicit.or_else(||n.and_then(|n|rate.checked_mul(n)));
    let cost=n.and_then(|n|material?.checked_add(labour?)?.checked_mul(n)?.checked_add(fixed?));
    Estimate{sale,cost}
}
pub fn estimate(catalogue:&[CatalogueItem],prices:&[ClientPrice],dentist:Option<i64>,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->Estimate{
    let Some(c)=catalogue.iter().find(|c|c.kind==kind.trim()&&c.material==material.trim()) else{return Estimate{sale:explicit,cost:None};};
    let rate=prices.iter().find(|p|Some(p.dentist_id)==dentist&&p.catalogue_id==c.id).map(|p|p.amount).unwrap_or(c.price_minor);
    calculate(c.per_element,teeth,rate,c.material_cost,c.labour_cost,c.fixed_cost,explicit)
}
pub(crate) fn estimate_db(c:&Connection,dentist:i64,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->SqlResult<Estimate>{
    let rule=c.query_row("SELECT c.per_element,COALESCE(cp.price_minor,c.price_minor),c.material_cost_minor,c.labour_cost_minor,c.fixed_cost_minor FROM catalogue c LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=?1 WHERE c.kind=?2 AND c.material=?3",params![dentist,kind.trim(),material.trim()],|r|Ok((r.get::<_,bool>(0)?,r.get::<_,i64>(1)?,r.get::<_,Option<i64>>(2)?,r.get::<_,Option<i64>>(3)?,r.get::<_,Option<i64>>(4)?))).optional()?;
    Ok(match rule{Some((per,rate,m,l,f))=>calculate(per,teeth,rate,m,l,f,explicit),None=>Estimate{sale:explicit,cost:None}})
}
/// Capture the actual billing rule at the time a price is agreed, not at invoice export.
pub(super) fn agreed_units(c:&Connection,dentist:i64,kind:&str,material:&str,teeth:&str,explicit:Option<i64>)->SqlResult<(Option<i64>,Option<i64>)>{
    if let Some(price)=explicit{return Ok((Some(1),Some(price)));}
    let rule=c.query_row("SELECT c.per_element,COALESCE(cp.price_minor,c.price_minor) FROM catalogue c LEFT JOIN client_prices cp ON cp.catalogue_id=c.id AND cp.dentist_id=?1 WHERE c.kind=?2 AND c.material=?3",params![dentist,kind.trim(),material.trim()],|r|Ok((r.get::<_,bool>(0)?,r.get::<_,i64>(1)?))).optional()?;
    Ok(match rule{Some((per,rate))=>match units(per,teeth){Some(n) if rate.checked_mul(n).is_some()=>(Some(n),Some(rate)),_=>(None,None)},None=>(None,None)})
}
#[derive(Debug,Clone)]
pub struct TariffHistory {pub catalogue_id:i64,pub dentist_id:Option<i64>,pub service:String,pub client:Option<String>,pub old_price:Option<i64>,pub new_price:Option<i64>,pub old_unit:Option<bool>,pub new_unit:Option<bool>,pub actor:String,pub reason:String,pub date:String}
pub fn tariff_history(path:&Path)->SqlResult<Vec<TariffHistory>>{
    let c=open(path)?;
    let mut q=c.prepare("SELECT catalogue_id,dentist_id,service,client,old_price,new_price,old_unit,new_unit,actor,reason,datetime(changed_at,'localtime') FROM tariff_history ORDER BY id DESC")?;
    let rows=q.query_map([],|r|Ok(TariffHistory{catalogue_id:r.get(0)?,dentist_id:r.get(1)?,service:r.get(2)?,client:r.get(3)?,old_price:r.get(4)?,new_price:r.get(5)?,old_unit:r.get(6)?,new_unit:r.get(7)?,actor:r.get(8)?,reason:r.get(9)?,date:r.get(10)?}))?;
    rows.collect()
}
pub(super) fn freeze_unpriced(tx:&Connection,kind:&str,material:&str,dentist:Option<i64>)->SqlResult<()>{
    let rows:Vec<(i64,i64,String)> = {
        let mut s=tx.prepare("SELECT p.id,o.dentist_id,p.tooth_numbers FROM prostheses p JOIN orders o ON o.id=p.order_id WHERE p.kind=?1 AND p.material=?2 AND p.agreed_price_minor IS NULL AND o.cancelled=0 AND (?3 IS NULL OR o.dentist_id=?3) AND NOT EXISTS(SELECT 1 FROM invoice_orders WHERE order_id=o.id)")?;
        let rows=s.query_map(params![kind,material,dentist],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        rows.collect::<SqlResult<Vec<_>>>()?
    };
    for (id,d,teeth) in rows{
        let e=estimate_db(tx,d,kind,material,&teeth,None)?;
        if let Some(price)=e.sale{
            let (quantity,rate)=agreed_units(tx,d,kind,material,&teeth,None)?;
            tx.execute("UPDATE prostheses SET agreed_price_minor=?1,estimated_cost_minor=COALESCE(estimated_cost_minor,?2),agreed_quantity=?3,agreed_unit_price_minor=?4 WHERE id=?5",params![price,e.cost,quantity,rate,id])?;
        }else{return Err(rusqlite::Error::InvalidQuery);}
    }
    Ok(())
}
pub fn save_tariff(path:&Path,id:Option<i64>,kind:&str,material:&str,price:i64,per_element:bool,material_cost:Option<i64>,labour_cost:Option<i64>,fixed_cost:Option<i64>)->SqlResult<()>{
    save_tariff_audited(path,id,kind,material,price,per_element,material_cost,labour_cost,fixed_cost,"","")
}
pub fn save_tariff_audited(path:&Path,id:Option<i64>,kind:&str,material:&str,price:i64,per_element:bool,material_cost:Option<i64>,labour_cost:Option<i64>,fixed_cost:Option<i64>,actor:&str,reason:&str)->SqlResult<()>{
    if kind.trim().is_empty()||material.trim().is_empty()||price<0||[material_cost,labour_cost,fixed_cost].into_iter().flatten().any(|v|v<0){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (id,old,old_unit)=if let Some(id)=id{
        let (k,m,per,old):(String,String,bool,i64)=tx.query_row("SELECT kind,material,per_element,price_minor FROM catalogue WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        if k!=kind.trim()||m!=material.trim(){return Err(rusqlite::Error::InvalidQuery);}
        if per!=per_element&&tx.query_row("SELECT EXISTS(SELECT 1 FROM client_prices WHERE catalogue_id=?1)",[id],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
        freeze_unpriced(&tx,&k,&m,None)?;
        tx.execute("UPDATE catalogue SET price_minor=?1,per_element=?2,material_cost_minor=?3,labour_cost_minor=?4,fixed_cost_minor=?5 WHERE id=?6",params![price,per_element,material_cost,labour_cost,fixed_cost,id])?;
        (id,Some(old),Some(per))
    }else{
        tx.execute("INSERT INTO catalogue(kind,material,price_minor,per_element,material_cost_minor,labour_cost_minor,fixed_cost_minor) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![kind.trim(),material.trim(),price,per_element,material_cost,labour_cost,fixed_cost])?;
        (tx.last_insert_rowid(),None,None)
    };
    if old!=Some(price)||old_unit!=Some(per_element){
        tx.execute("INSERT INTO tariff_history(catalogue_id,service,old_price,new_price,old_unit,new_unit,actor,reason) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",params![id,format!("{} / {}",kind.trim(),material.trim()),old,price,old_unit,per_element,actor,reason.trim()])?;
    }
    tx.commit()
}
#[cfg(test)]mod tests{use super::*;#[test]fn arithmetic(){
    assert_eq!(calculate(true,"21 22 23",450000,Some(150000),Some(80000),Some(100000),None),Estimate{sale:Some(1350000),cost:Some(790000)});
    assert_eq!(calculate(false,"21 22 23",450000,None,None,None,None).sale,Some(450000));
    assert_eq!(calculate(true,"",450000,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 21",450000,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 22",i64::MAX,None,None,None,None).sale,None);
    assert_eq!(calculate(true,"21 22",450000,None,None,None,Some(100)).sale,Some(100));
}}
