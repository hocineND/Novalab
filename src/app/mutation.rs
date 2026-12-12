//! Shared completion of authorized database mutations.
use std::path::Path;
use crate::database;
use super::{App,Message,Page,refresh};
use super::permissions::audit_action;

// A committed mutation is never reported as a failed save merely because
// audit logging or refresh failed. Domain-specific cleanup happens once.
pub(super) fn finish(a:&mut App,p:&Path,action:&Message,result:rusqlite::Result<()>,cleanup:impl FnOnce(&mut App)){
    match result{
        Ok(())=>{
            let audit=if matches!(action,Message::SaveExpenseEdit){Ok(())}else if let Some(u)=&a.account{database::audit(p,&u.username,audit_action(action),"")}else{Ok(())};
            cleanup(a);
            let refreshed=refresh_after(a,p,action);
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

#[derive(Debug,PartialEq,Eq)]
enum Reload { Full, Agenda, Expenses, Personnel, Workflow, References }

fn reload_scope(page:Page,action:&Message)->Reload{
    match (page,action){
        (Page::Agenda,Message::AddAgenda)=>Reload::Agenda,
        (Page::Expenses,Message::AddExpense|Message::SaveExpenseEdit)=>Reload::Expenses,
        (Page::Personnel,Message::AddStaff|Message::StaffActive(_,_))=>Reload::Personnel,
        (Page::Catalogue,Message::SaveWorkflow)=>Reload::Workflow,
        (Page::Catalogue,Message::SaveReference|Message::ReferenceActive(_,_))=>Reload::References,
        _=>Reload::Full,
    }
}

// Only narrow, independent administrative writes use a targeted reload.
// Financial, stock and production changes retain the complete refresh.
fn refresh_after(a:&mut App,p:&Path,action:&Message)->rusqlite::Result<()>{
    match reload_scope(a.page,action){
        Reload::Full=>refresh(a),
        Reload::Agenda=>{a.agenda=database::load_agenda(p)?;Ok(())},
        Reload::Expenses=>{a.expenses=database::load_expenses(p)?;Ok(())},
        Reload::Personnel=>{
            let personnel=database::load_personnel(p)?;
            let workload=database::staff_workload(p)?;
            a.personnel=personnel;a.staff_workload=workload;Ok(())
        },
        Reload::Workflow=>{a.catalog.workflows=database::templates(p)?;Ok(())},
        Reload::References=>{a.catalog.dental_references=database::reference_entries(p)?;Ok(())},
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn narrow_reload_is_workspace_specific(){
        assert_eq!(reload_scope(Page::Agenda,&Message::AddAgenda),Reload::Agenda);
        assert_eq!(reload_scope(Page::Expenses,&Message::AddExpense),Reload::Expenses);
        assert_eq!(reload_scope(Page::Personnel,&Message::AddStaff),Reload::Personnel);
        assert_eq!(reload_scope(Page::Catalogue,&Message::SaveWorkflow),Reload::Workflow);
        assert_eq!(reload_scope(Page::Catalogue,&Message::SaveReference),Reload::References);
        assert_eq!(reload_scope(Page::Home,&Message::AddStaff),Reload::Full);
        assert_eq!(reload_scope(Page::Stock,&Message::MoveStock(false)),Reload::Full);
        assert_eq!(reload_scope(Page::Production,&Message::Advance(1,"finition".into())),Reload::Full);
        assert_eq!(reload_scope(Page::Catalogue,&Message::AddCatalogue),Reload::Full);
    }
}
