//! Explicit, account-scoped draft persistence. Drafts are not orders.
//! Optimistic revision checks prevent stale windows overwriting another draft.
use rusqlite::{Connection,OptionalExtension,params,Result as SqlResult};
use crate::auth::{Account,Role};
use std::path::Path;
const MAX_PAYLOAD:usize=2*1024*1024;
pub(super) fn migrate(c:&Connection)->SqlResult<()>{
    c.execute_batch("CREATE TABLE order_drafts(
        account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
        revision INTEGER NOT NULL CHECK(revision>0),
        payload TEXT NOT NULL CHECK(length(CAST(payload AS BLOB)) BETWEEN 1 AND 2097152),
        saved_at TEXT NOT NULL DEFAULT(datetime('now'))
    );")
}
fn authorize(c:&Connection,a:&Account)->SqlResult<()>{
    if !matches!(a.role,Role::Admin|Role::Secretary){return Err(rusqlite::Error::InvalidQuery);}
    if !c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role=?2 AND session_version=?3)",params![a.id,a.role.key(),a.session_version],|r|r.get::<_,bool>(0))?{return Err(rusqlite::Error::InvalidQuery);}
    Ok(())
}
pub(crate) fn load(path:&Path,a:&Account)->SqlResult<Option<(i64,String)>>{
    let c=super::open(path)?;authorize(&c,a)?;
    c.query_row("SELECT revision,payload FROM order_drafts WHERE account_id=?1",[a.id],|r|Ok((r.get(0)?,r.get(1)?))).optional()
}
pub(crate) fn save(path:&Path,a:&Account,expected:Option<i64>,payload:&str)->SqlResult<i64>{
    if payload.is_empty()||payload.len()>MAX_PAYLOAD{return Err(rusqlite::Error::InvalidQuery);}
    let mut c=super::open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;authorize(&tx,a)?;
    let revision=match expected{
        None=>{tx.execute("INSERT INTO order_drafts(account_id,revision,payload) VALUES(?1,1,?2)",params![a.id,payload])?;1},
        Some(old)=>{
            let next=old.checked_add(1).ok_or(rusqlite::Error::InvalidQuery)?;
            if tx.execute("UPDATE order_drafts SET revision=?1,payload=?2,saved_at=datetime('now') WHERE account_id=?3 AND revision=?4",params![next,payload,a.id,old])?!=1{return Err(rusqlite::Error::InvalidQuery);}
            next
        }
    };
    tx.commit()?;Ok(revision)
}
/// Must run in the same transaction as order creation.
pub(super) fn consume(c:&Connection,a:&Account,expected:Option<i64>)->SqlResult<()>{
    authorize(c,a)?;
    let current=c.query_row("SELECT revision FROM order_drafts WHERE account_id=?1",[a.id],|r|r.get::<_,i64>(0)).optional()?;
    if current!=expected{return Err(rusqlite::Error::InvalidQuery);}
    if let Some(revision)=expected{
        if c.execute("DELETE FROM order_drafts WHERE account_id=?1 AND revision=?2",params![a.id,revision])?!=1{return Err(rusqlite::Error::InvalidQuery);}
    }
    Ok(())
}
pub(crate) fn discard(path:&Path,a:&Account,expected:Option<i64>)->SqlResult<()>{
    let mut c=super::open(path)?;let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    consume(&tx,a,expected)?;tx.commit()
}
