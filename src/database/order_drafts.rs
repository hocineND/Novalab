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
    // Random positive tokens also distinguish a deleted/recreated draft from an old window.
    let mut random=[0u8;8];
    use rand_core::{OsRng,RngCore};
    OsRng.try_fill_bytes(&mut random).map_err(|_|rusqlite::Error::InvalidQuery)?;
    let next=(i64::from_le_bytes(random)&i64::MAX).max(1);
    if expected==Some(next){return Err(rusqlite::Error::InvalidQuery);}
    let revision=match expected{
        None=>{tx.execute("INSERT INTO order_drafts(account_id,revision,payload) VALUES(?1,?2,?3)",params![a.id,next,payload])?;next},
        Some(old)=>{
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

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn draft_revision_isolation_and_atomic_consumption(){
        let root=std::env::temp_dir().join(format!("novalab-drafts-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(root.clone());
        let db=root.join("test.sqlite");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",Role::Admin).unwrap();
        let a=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        crate::auth::create(&db,Some(a.id),"testsecretary","Test-only-password-123",Role::Secretary).unwrap();
        let b=crate::auth::login(&db,"testsecretary","Test-only-password-123").unwrap();
        let r=save(&db,&a,None,"{}").unwrap();
        assert_eq!(load(&db,&a).unwrap(),Some((r,"{}".into())));
        assert!(load(&db,&b).unwrap().is_none());
        assert!(save(&db,&a,None,"{}").is_err());
        let r2=save(&db,&a,Some(r),"{\"next\":true}").unwrap();
        assert_ne!(r,r2);assert!(discard(&db,&a,Some(r)).is_err());
        let mut c=super::super::open(&db).unwrap();
        {let tx=c.transaction().unwrap();consume(&tx,&a,Some(r2)).unwrap();tx.rollback().unwrap();}
        assert_eq!(load(&db,&a).unwrap().unwrap().0,r2);
        discard(&db,&a,Some(r2)).unwrap();
        let r3=save(&db,&a,None,"{}").unwrap();
        assert_ne!(r3,r2);assert!(discard(&db,&a,Some(r2)).is_err());
        let mut stale=a.clone();stale.session_version+=1;assert!(load(&db,&stale).is_err());
    }
}
