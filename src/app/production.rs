//! Production workspace, quality, traceability and costing event handlers.
use crate::{auth::Role,database};
use super::{App,Message,Page,ProductionEditor,refresh};
use super::navigation::{can_leave_editor,leave_workspace};

// Called after the central authorization checks.
pub(super) fn handle_production(a:&mut App,msg:Message,role:Role){
    let Some(p)=a.path.clone() else{return;};
    let p=p.as_path();
    if a.production.consumption.is_some()&&!matches!(&msg,Message::OpenConsumption(_)|Message::CloseConsumption|Message::ConsumptionCode(_)|Message::LookupConsumption|Message::ConsumptionLot(_)|Message::ConsumptionQuantity(_)|Message::ConfirmConsumption|Message::ToggleProductionDetails(_)){a.message="Terminez ou annulez la consommation en cours.".into();return;}
    match msg{
        Message::OpenConsumption(id)=>{
            if a.page!=Page::Production||a.production.editor.is_open()||a.documents.case_job.is_some()||a.rx.editor.is_open(){return;}
            let Some(order)=a.production.order else{return;};
            let Some(item)=a.production.prostheses.iter().find(|x|x.id==id&&!matches!(x.stage.as_str(),"reception"|"prete"|"livree"))else{return;};
            if a.production.consumption.is_some(){return;}
            match (database::consumption_choices(p,""),database::prosthesis_consumption(p,id)){
                (Ok(choices),Ok(history))=>{a.production.consumption=Some(super::state::ConsumptionDraft{prosthesis:id,order,stage:item.stage.clone(),code:String::new(),resolved_code:String::new(),choices,lot:None,quantity:String::new(),history});a.message.clear();},
                (Err(e),_)=>a.message=e,(_,Err(e))=>a.message=e.to_string(),
            }
        },
        Message::CloseConsumption=>{a.production.consumption=None;},
        Message::ConsumptionCode(s)=>{if let Some(d)=&mut a.production.consumption{d.code=s;d.choices.clear();d.lot=None;d.quantity.clear();}},
        Message::LookupConsumption=>{
            if let Some(d)=&mut a.production.consumption{
                match database::consumption_choices(p,&d.code){
                    Ok(choices)=>{
                        d.lot=if !d.code.trim().is_empty()&&choices.len()==1{Some(choices[0].lot)}else{None};
                        d.resolved_code=d.code.clone();d.choices=choices;d.quantity.clear();
                        a.message=if d.choices.is_empty(){"Aucun lot disponible correspondant.".into()}else{String::new()};
                    },
                    Err(e)=>{d.choices.clear();d.lot=None;d.quantity.clear();a.message=e;}
                }
            }
        },
        Message::ConsumptionLot(id)=>{if let Some(d)=&mut a.production.consumption{if d.choices.iter().any(|c|c.lot==id){d.lot=Some(id);d.quantity.clear();}}},
        Message::ConsumptionQuantity(s)=>{if let Some(d)=&mut a.production.consumption{d.quantity=s;}},
        Message::ConfirmConsumption=>{
            let Some(d)=a.production.consumption.as_ref()else{return;};
            if a.production.order!=Some(d.order)||!a.production.prostheses.iter().any(|x|x.id==d.prosthesis&&x.stage==d.stage)||d.code!=d.resolved_code{return;}
            let Some(lot)=d.lot.filter(|id|d.choices.iter().any(|c|c.lot==*id))else{return;};
            let Some(quantity)=crate::quantity(&d.quantity).filter(|n|*n>0)else{a.message="Quantité positive obligatoire.".into();return;};
            let result=database::consume_for_prosthesis(p,a.account.as_ref().unwrap(),d.order,d.prosthesis,&d.stage,lot,quantity,&d.resolved_code);
            match result{
                Ok(())=>{
                    // Close the draft before refreshing: a second click cannot book twice.
                    a.production.consumption=None;a.message="Consommation enregistrée.".into();
                    if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}
                },
                Err(e)=>a.message=e,
            }
        },
        Message::ToggleProductionDetails(id)=>{if a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id){a.production.detail_id=if a.production.detail_id==Some(id){None}else{Some(id)};}},
        Message::CloseTraceEditor=>{a.production.close_editor();},
        Message::ResolveMaterial(id)=>{
            if role!=Role::Admin||a.page!=Page::Production||a.production.costing_id.is_none()||!a.production.costing.materials.iter().any(|m|m.id==id&&m.amount.is_none()){return;}
            a.production.cost_resolution=Some(id);a.production.cost_resolution_amount.clear();a.production.cost_resolution_reason.clear();
        },
        Message::ResolveMaterialAmount(s)=>{if role==Role::Admin&&a.production.cost_resolution.is_some(){a.production.cost_resolution_amount=s;}},
        Message::ResolveMaterialReason(s)=>{if role==Role::Admin&&a.production.cost_resolution.is_some(){a.production.cost_resolution_reason=s;}},
        Message::CancelMaterialResolution=>{a.production.cost_resolution=None;a.production.cost_resolution_amount.clear();a.production.cost_resolution_reason.clear();},
        Message::SaveMaterialResolution=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let (Some(prosthesis),Some(movement),Some(amount))=(a.production.costing_id,a.production.cost_resolution,database::parse_price(&a.production.cost_resolution_amount))else{return;};
            match database::resolve_material_cost(p,a.account.as_ref().unwrap(),prosthesis,movement,amount,&a.production.cost_resolution_reason){
                Ok(())=>{a.production.cost_resolution=None;a.production.cost_resolution_amount.clear();a.production.cost_resolution_reason.clear();a.message="Coût historique documenté.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},
                Err(e)=>a.message=e,
            }
        },
        Message::OpenCosting(id)=>{if role!=Role::Admin||a.page!=Page::Production||!a.production.prostheses.iter().any(|p|p.id==id){return;}if a.production.cost_draft_pending(){a.message="Enregistrez ou annulez la saisie de coût.".into();return;}match database::recorded_cost(p,id){
                Ok(costing)=>{a.production.reset_cost_workspace();a.production.costing=costing;a.production.costing_id=Some(id);},
                Err(e)=>a.message=format!("Coût de production indisponible : {e}"),
            }},
        Message::CloseCosting=>{if a.production.cost_draft_pending(){a.message="Enregistrez ou annulez la saisie de coût.".into();return;}a.production.reset_cost_workspace();},
        action @ (Message::TogglePriceRecommendation|Message::RecommendationMargin(_)|Message::RecommendationIncrement(_)|Message::RecommendationActual(_))=>{
            if role!=Role::Admin||a.page!=Page::Production||!a.production.costing_id.is_some_and(|id|a.production.prostheses.iter().any(|p|p.id==id)){return;}
            match action{
                Message::TogglePriceRecommendation=>{a.production.pricing_open=!a.production.pricing_open;},
                Message::RecommendationMargin(v) if a.production.pricing_open=>a.production.pricing_margin=v,
                Message::RecommendationIncrement(v) if a.production.pricing_open=>a.production.pricing_increment=v,
                Message::RecommendationActual(v) if a.production.pricing_open=>a.production.pricing_actual=v,
                _=>{}
            }
        },
        action @ (Message::EditActualOverhead|Message::ActualOverheadMinutes(_)|Message::ActualOverheadReason(_)|Message::SaveActualOverhead|Message::CancelActualOverhead)=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let Some(id)=a.production.costing_id.filter(|id|a.production.prostheses.iter().any(|x|x.id==*id))else{return;};
            match action{
                Message::EditActualOverhead=>match database::overhead_rate(p){
                    Ok(rate)=>{a.production.overhead_rate=rate;a.production.overhead_edit=true;a.production.overhead_minutes.clear();a.production.overhead_reason.clear();},
                    Err(e)=>a.message=e.to_string(),
                },
                Message::ActualOverheadMinutes(v) if a.production.overhead_edit=>a.production.overhead_minutes=v,
                Message::ActualOverheadReason(v) if a.production.overhead_edit=>a.production.overhead_reason=v,
                Message::CancelActualOverhead=>a.production.overhead_edit=false,
                Message::SaveActualOverhead if a.production.overhead_edit=>{
                    let Some(minutes)=a.production.overhead_minutes.trim().parse::<i64>().ok().filter(|n|(0..=10080).contains(n))else{return;};
                    match database::record_actual_overhead(p,a.account.as_ref().unwrap(),id,a.production.costing.overhead.as_ref().map(|o|o.id),a.production.overhead_rate.as_ref().map(|r|r.id),minutes,&a.production.overhead_reason){
                        Ok(())=>{a.production.overhead_edit=false;a.message="Charges indirectes imputées.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},
                        Err(e)=>a.message=e,
                    }
                },
                _=>{}
            }
        },
        action @ (Message::UsageSelect(_,_)|Message::UsageMinutes(_)|Message::UsageDescription(_)|Message::RecordUsage|Message::CancelUsage|Message::RequestVoidUsage(_)|Message::ConfirmVoidUsage|Message::CancelVoidUsage|Message::ToggleManualCost)=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let Some(id)=a.production.costing_id.filter(|id|a.production.prostheses.iter().any(|x|x.id==*id))else{return;};
            match action{
                Message::UsageSelect(resource,rate)=>{
                    if a.resources.iter().any(|r|r.id==resource&&r.active&&r.rate_id==Some(rate)&&r.hourly.is_some()){
                        a.production.usage.selection=Some((resource,rate));a.production.usage.void_pending=None;
                    }
                },
                Message::UsageMinutes(v)=>a.production.usage.minutes=v,
                Message::UsageDescription(v)=>a.production.usage.description=v,
                Message::CancelUsage=>{a.production.usage.selection=None;a.production.usage.minutes.clear();a.production.usage.description.clear();},
                Message::ToggleManualCost=>{if a.production.usage.manual_open&&a.production.manual_cost_dirty(){a.message="Enregistrez ou annulez le coût manuel.".into();return;}a.production.usage.manual_open=!a.production.usage.manual_open;},
                Message::RequestVoidUsage(usage)=>{if !a.production.usage.dirty()&&a.production.costing.resources.iter().any(|r|r.id==usage){a.production.usage.void_pending=Some(usage);}},
                Message::CancelVoidUsage=>a.production.usage.void_pending=None,
                Message::RecordUsage=>{
                    let Some((resource,rate))=a.production.usage.selection else{return;};
                    let Some(minutes)=a.production.usage.minutes.trim().parse::<i64>().ok().filter(|n|(1..=10080).contains(n))else{a.message="Durée invalide.".into();return;};
                    match database::record_resource_usage(p,a.account.as_ref().unwrap(),id,resource,rate,minutes,&a.production.usage.description){
                        Ok(_)=>{a.production.usage.selection=None;a.production.usage.minutes.clear();a.production.usage.description.clear();a.production.usage.void_pending=None;a.message="Temps de ressource imputé.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},
                        Err(e)=>{a.message=e;match database::cost_resources(p){Ok(rows)=>a.resources=rows,Err(e)=>a.message.push_str(&format!(" | {e}"))}}
                    }
                },
                Message::ConfirmVoidUsage=>{
                    let Some(usage)=a.production.usage.void_pending.take()else{return;};
                    if !a.production.costing.resources.iter().any(|r|r.id==usage){return;}
                    match database::void_resource_usage(p,a.account.as_ref().unwrap(),id,usage){
                        Ok(())=>{a.message="Imputation annulée ; historique conservé.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},
                        Err(e)=>a.message=e,
                    }
                },
                _=>{}
            }
        },
        Message::CostDescription(s)=>a.production.cost_description=s,Message::CostMinutes(s)=>a.production.cost_minutes=s,Message::CostAmount(s)=>a.production.cost_amount=s,
        Message::CancelManualCost=>{if role==Role::Admin&&a.page==Page::Production{a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();a.production.usage.manual_open=false;}},
        Message::AddRecordedCost|Message::VoidRecordedCost(_)|Message::ReviewRecordedCost=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let Some(id)=a.production.costing_id.filter(|id|a.production.prostheses.iter().any(|p|p.id==*id))else{return;};
            if matches!(&msg,Message::ReviewRecordedCost)&&a.production.cost_draft_pending(){a.message="Terminez ou annulez les saisies de coût avant la vérification.".into();return;}
            if matches!(&msg,Message::VoidRecordedCost(_))&&a.production.manual_cost_dirty(){a.message="Enregistrez ou annulez le coût manuel.".into();return;}
            let actor=&a.account.as_ref().unwrap().username;
            let result=match msg{
                Message::AddRecordedCost=>{let minutes=if a.production.cost_minutes.trim().is_empty(){Some(None)}else{a.production.cost_minutes.trim().parse::<i64>().ok().map(Some)};match (minutes,database::parse_price(&a.production.cost_amount)){(Some(m),Some(v))=>database::add_recorded_cost(p,id,&a.production.cost_description,m,v,actor),_=>Err(rusqlite::Error::InvalidQuery)}},
                Message::VoidRecordedCost(entry)=>database::void_recorded_cost(p,id,entry,actor),
                Message::ReviewRecordedCost=>database::review_recorded_cost(p,id,actor),_=>unreachable!()
            };
            match result{Ok(())=>{a.production.cost_description.clear();a.production.cost_minutes.clear();a.production.cost_amount.clear();a.message="Coût de production mis à jour.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Coût non enregistré : {e}")}
        },
        Message::CloseProductionOrder=>{
            if a.page!=Page::Production||!can_leave_editor(a){return;}
            let search=a.search.clone();leave_workspace(a);a.search=search;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::EditTrace(id)=>{if !a.production.prostheses.iter().any(|p|p.id==id&&p.stage!="prete"&&p.stage!="livree"){return;}a.production.open_editor(ProductionEditor::Trace(id));if let Some(p)=a.production.prostheses.iter().find(|p|p.id==id){a.production.edit_batch=p.batch.clone();a.production.edit_tech=p.technician.clone();}},
        Message::OpenQuality(id)=>{if a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id&&p.stage=="finition"){a.production.open_editor(ProductionEditor::Quality(id));}},
        Message::OpenRework(id)=>{if a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id&&p.stage!="livree"&&p.workflow.iter().position(|s|s==&p.stage).is_some_and(|i|i>1)){a.production.open_editor(ProductionEditor::Rework(id));}},
        Message::QualityCheck(id,value)=>{if matches!(a.production.editor,ProductionEditor::Quality(_)){match value{Some(v)=>{a.production.inspection_checks.insert(id,v);},None=>{a.production.inspection_checks.remove(&id);}}}},
        Message::QualityAll=>{if let ProductionEditor::Quality(id)=a.production.editor{if let Some(p)=a.production.prostheses.iter().find(|p|p.id==id&&p.stage=="finition"){a.production.inspection_checks=database::inspection_options(&a.catalog.dental_references,&p.kind,true).into_iter().map(|e|(e.id,true)).collect();}}},
        Message::RetouchCheck(id,checked)=>{if matches!(a.production.editor,ProductionEditor::Rework(_)){if checked{a.production.retouch_checks.insert(id);}else{a.production.retouch_checks.remove(&id);}}},
        Message::ReworkTarget(s)=>{if matches!(a.production.editor,ProductionEditor::Rework(_)){a.production.rework_target=Some(s);}},
        Message::EditBatch(s)=>a.production.edit_batch=s, Message::EditTech(s)=>a.production.edit_tech=s, Message::Reason(s)=>a.production.reason=s,
        Message::CloseProductionHistory=>{a.production.history_id=None;a.production.history_step=None;a.production.history.clear();a.production.assignments.clear();},
        Message::InspectProductionStep(id,step)=>{
            if a.page!=Page::Production||a.production.editor.is_open()||a.documents.case_job.is_some()||!a.production.prostheses.iter().any(|item|item.id==id&&item.workflow.contains(&step)){return;}
            match database::load_history(p,id){
                Ok(history)=>{a.production.history_id=Some(id);a.production.history_step=Some(step);a.production.history=history;a.production.assignments.clear();},
                Err(e)=>a.message=format!("Historique indisponible : {e}"),
            }
        },
        Message::History(id)=>{
            if a.page!=Page::Production||!a.production.prostheses.iter().any(|item|item.id==id){return;}
            if a.production.history_id==Some(id)&&a.production.history_step.is_none(){
                a.production.history_id=None;a.production.history_step=None;
                a.production.history.clear();
                a.production.assignments.clear();
            }else{
                // Read both datasets before changing selection, so a failed read
                // cannot display the previous prosthesis's history under this ID.
                match (|| -> rusqlite::Result<_> {
                    Ok((database::load_history(p,id)?,database::load_assignments(p,id)?))
                })(){
                    Ok((history,assignments))=>{
                        a.production.history=history;
                        a.production.assignments=assignments;
                        a.production.history_id=Some(id);a.production.history_step=None;
                    },
                    Err(e)=>a.message=format!("Historique indisponible : {e}"),
                }
            }
        },
        Message::RevisedDue(s)=>a.production.revised_due=s,
        Message::Order(id)=>{
            if a.page==Page::Production&&a.production.order==Some(id){return;}
            if !matches!(a.page,Page::Orders|Page::Production|Page::Home|Page::Deliveries)||!a.orders.iter().any(|o|o.id==id&&o.status!="cancelled"){a.message="Commande indisponible.".into();return;}
            if !can_leave_editor(a){return;}
            let due=a.orders.iter().find(|o|o.id==id).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();
            let search=if a.page==Page::Production{a.search.clone()}else{String::new()};
            leave_workspace(a);a.search=search;a.production.order=Some(id);a.production.revised_due=due;a.page=Page::Production;
            super::navigation::select_case_order(a,id,super::state::CaseTab::Production);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        action=>{
            let result=match &action{
                Message::AssignStaff(prosthesis,person)=>database::assign_personnel(p,*prosthesis,*person),
                Message::SaveDue if a.production.order.is_some() && crate::order_tools::iso_date(&a.production.revised_due).is_some()=>database::revise_due(p,a.production.order.unwrap(),&crate::order_tools::iso_date(&a.production.revised_due).unwrap()),
                Message::SaveTrace(id,stage) if a.production.editor==ProductionEditor::Trace(*id)=>database::save_trace(p,*id,stage,&a.production.edit_batch,&a.production.edit_tech),
                Message::Approve(id) if a.production.editor==ProductionEditor::Quality(*id)=>database::quality_approve_checked(p,*id,&a.catalog.dental_references,&a.production.inspection_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Rework(id,from,to) if a.production.editor==ProductionEditor::Rework(*id)&&a.production.rework_target.as_ref()==Some(to)=>database::rework_checked(p,*id,from,to,&a.catalog.dental_references,&a.production.retouch_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Advance(id,stage)=>{
                    if stage=="prete"&&role==Role::Admin{a.message="Confirmez la remise depuis Livraisons.".into();return;}
                    if stage=="reception"&&!a.production.prostheses.iter().find(|item|item.id==*id).is_some_and(|item|a.personnel.iter().any(|person|person.active&&Some(person.id)==item.personnel_id)){
                        a.message="Affectez un technicien actif avant de commencer la préparation.".into();return;
                    }
                    database::advance(p,*id,stage)
                },
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            super::mutation::finish(a,p,&action,result,|a|{if matches!(action,Message::AssignStaff(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::SaveTrace(_,_)){a.production.close_editor();}});
        }
    }
}
