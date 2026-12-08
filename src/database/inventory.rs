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
