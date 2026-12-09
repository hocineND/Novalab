//! Shared completion of authorized database mutations.
use std::path::Path;
use crate::database;
use super::{App,Message,refresh};
use super::permissions::audit_action;

// A committed mutation is never reported as a failed save merely because
// audit logging or refresh failed. Domain-specific cleanup happens once.
pub(super) fn finish(a:&mut App,p:&Path,action:&Message,result:rusqlite::Result<()>,cleanup:impl FnOnce(&mut App)){
    match result{
        Ok(())=>{
            let audit=if let Some(u)=&a.account{database::audit(p,&u.username,audit_action(action),"")}else{Ok(())};
            cleanup(a);
            let refreshed=refresh(a);
            a.message=completion_message(audit,refreshed);
        },
        Err(e)=>a.message=format!("Erreur : {e}"),
    }
}
fn completion_message(audit:rusqlite::Result<()>,refreshed:rusqlite::Result<()>)->String{
    let mut message="Enregistré.".to_owned();
    if let Err(e)=audit{message.push_str(&format!(" Journal incomplet : {e}."));}
    if let Err(e)=refreshed{message.push_str(&format!(" Actualisation impossible : {e}."));}
    message
}
