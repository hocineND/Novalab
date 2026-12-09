//! Production workspace, quality, traceability and costing event handlers.
use crate::{auth::Role,database};
use super::{App,Message,Page,ProductionEditor,refresh};
use super::navigation::{can_leave_editor,leave_workspace};
use super::permissions::audit_action;

// Called after the central authorization checks.
pub(super) fn handle_production(a:&mut App,msg:Message,role:Role){
    let Some(p)=a.path.clone() else{return;};
    let p=p.as_path();
    match msg{
        Message::CloseTraceEditor=>{a.production.close_editor();},
        Message::OpenCosting(id)=>{if role!=Role::Admin||a.page!=Page::Production||!a.production.prostheses.iter().any(|p|p.id==id){return;}a.production.costing_id=Some(id);a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::CloseCosting=>{a.production.costing_id=None;a.production.costing=Default::default();a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();},
        Message::CostDescription(s)=>a.production.cost_description=s,Message::CostMinutes(s)=>a.production.cost_minutes=s,Message::CostAmount(s)=>a.production.cost_amount=s,
        Message::AddRecordedCost|Message::VoidRecordedCost(_)|Message::ReviewRecordedCost=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let Some(id)=a.production.costing_id.filter(|id|a.production.prostheses.iter().any(|p|p.id==*id))else{return;};
            let actor=&a.account.as_ref().unwrap().username;
            let result=match msg{
                Message::AddRecordedCost=>{let minutes=if a.production.cost_minutes.trim().is_empty(){Some(None)}else{a.production.cost_minutes.trim().parse::<i64>().ok().map(Some)};match (minutes,database::parse_price(&a.production.cost_amount)){(Some(m),Some(v))=>database::add_recorded_cost(p,id,&a.production.cost_description,m,v,actor),_=>Err(rusqlite::Error::InvalidQuery)}},
                Message::VoidRecordedCost(entry)=>database::void_recorded_cost(p,id,entry,actor),
                Message::ReviewRecordedCost=>database::review_recorded_cost(p,id,actor),_=>unreachable!()
            };
            match result{Ok(())=>{a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();a.message="Coût de production mis à jour.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Coût non enregistré : {e}")}
        },
        Message::CloseProductionOrder=>{if a.page!=Page::Production||!can_leave_editor(a){return;}leave_workspace(a);},
        Message::EditTrace(id)=>{if !a.production.prostheses.iter().any(|p|p.id==id&&p.stage!="prete"&&p.stage!="livree"){return;}a.production.open_editor(ProductionEditor::Trace(id));if let Some(p)=a.production.prostheses.iter().find(|p|p.id==id){a.production.edit_batch=p.batch.clone();a.production.edit_tech=p.technician.clone();}},
        Message::OpenQuality(id)=>{if a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id&&p.stage=="finition"){a.production.open_editor(ProductionEditor::Quality(id));}},
        Message::OpenRework(id)=>{if a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id&&p.stage!="livree"&&p.workflow.iter().position(|s|s==&p.stage).is_some_and(|i|i>1)){a.production.open_editor(ProductionEditor::Rework(id));}},
        Message::QualityCheck(id,value)=>{if matches!(a.production.editor,ProductionEditor::Quality(_)){match value{Some(v)=>{a.production.inspection_checks.insert(id,v);},None=>{a.production.inspection_checks.remove(&id);}}}},
        Message::QualityAll=>{if let ProductionEditor::Quality(id)=a.production.editor{if let Some(p)=a.production.prostheses.iter().find(|p|p.id==id&&p.stage=="finition"){a.production.inspection_checks=database::inspection_options(&a.catalog.dental_references,&p.kind,true).into_iter().map(|e|(e.id,true)).collect();}}},
        Message::RetouchCheck(id,checked)=>{if matches!(a.production.editor,ProductionEditor::Rework(_)){if checked{a.production.retouch_checks.insert(id);}else{a.production.retouch_checks.remove(&id);}}},
        Message::ReworkTarget(s)=>{if matches!(a.production.editor,ProductionEditor::Rework(_)){a.production.rework_target=Some(s);}},
        Message::EditBatch(s)=>a.production.edit_batch=s, Message::EditTech(s)=>a.production.edit_tech=s, Message::Reason(s)=>a.production.reason=s,
        Message::History(id)=>{a.production.history_id=if a.production.history_id==Some(id){None}else{Some(id)};if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::RevisedDue(s)=>a.production.revised_due=s,
        Message::Order(id)=>{
            if a.page==Page::Production&&a.production.order==Some(id){return;}
            if !matches!(a.page,Page::Orders|Page::Production|Page::Home)||!a.orders.iter().any(|o|o.id==id&&o.status!="cancelled"){a.message="Commande indisponible.".into();return;}
            if !can_leave_editor(a){return;}
            let due=a.orders.iter().find(|o|o.id==id).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();
            leave_workspace(a);a.production.order=Some(id);a.production.revised_due=due;a.page=Page::Production;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        action=>{
            let result=match &action{
                Message::AssignStaff(prosthesis,person)=>database::assign_personnel(p,*prosthesis,*person),
                Message::SaveDue if a.production.order.is_some() && crate::order_tools::iso_date(&a.production.revised_due).is_some()=>database::revise_due(p,a.production.order.unwrap(),&crate::order_tools::iso_date(&a.production.revised_due).unwrap()),
                Message::SaveTrace(id,stage) if a.production.editor==ProductionEditor::Trace(*id)=>database::save_trace(p,*id,stage,&a.production.edit_batch,&a.production.edit_tech),
                Message::Approve(id) if a.production.editor==ProductionEditor::Quality(*id)=>database::quality_approve_checked(p,*id,&a.catalog.dental_references,&a.production.inspection_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Rework(id,from,to) if a.production.editor==ProductionEditor::Rework(*id)&&a.production.rework_target.as_ref()==Some(to)=>database::rework_checked(p,*id,from,to,&a.catalog.dental_references,&a.production.retouch_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Advance(id,stage)=>database::advance(p,*id,stage),
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            match result{
                Ok(())=>{
                    let audit_result=if let Some(u)=&a.account{database::audit(p,&u.username,audit_action(&action),"")}else{Ok(())};
                    if matches!(action,Message::AssignStaff(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::SaveTrace(_,_)){a.production.close_editor();}
                    a.message=match refresh(a){Ok(())=>if let Err(e)=audit_result{format!("Enregistré, mais journal incomplet : {e}")}else{"Enregistré.".into()},Err(e)=>format!("Enregistré, mais actualisation impossible : {e}")};
                },
                Err(e)=>a.message=format!("Erreur : {e}"),
            }
        }
    }
}
