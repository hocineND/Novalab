//! Catalogue, tariffs, workflow templates and dental reference events.
use crate::{auth::Role,database};
use super::{App,Message,Page,refresh};
use super::commercial::{clear_tariff,price_input};
use super::navigation::{can_leave_editor,leave_workspace};

// All events arrive after central authorization.
pub(super) fn handle(a:&mut App,msg:Message,role:Role){
    let Some(db)=a.path.clone() else{return;};let p=db.as_path();
    match msg{
        Message::CatalogueTab(tab)=>{if a.page==Page::Catalogue&&tab<=2{a.catalog.catalogue_tab=tab;a.search.clear();a.catalog.tariff_history_target=None;clear_tariff(a);}},
        Message::EditRules(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id&&!c.per_element){a.catalog.tariff_form=false;a.catalog.rule_target=Some(id);a.catalog.rule_draft=c.rules.clone();a.catalog.rule_min.clear();a.catalog.rule_max.clear();a.catalog.rule_price.clear();a.catalog.rule_sides="any".into();a.catalog.rule_groups="any".into();a.catalog.rule_reason.clear();}},
        Message::CloseRules=>{a.catalog.rule_target=None;a.catalog.rule_draft.clear();},
        Message::RuleMin(s)=>a.catalog.rule_min=s,Message::RuleMax(s)=>a.catalog.rule_max=s,Message::RuleSides(s)=>a.catalog.rule_sides=s,Message::RuleGroups(s)=>a.catalog.rule_groups=s,Message::RulePrice(s)=>a.catalog.rule_price=s,Message::RuleReason(s)=>a.catalog.rule_reason=s,
        Message::AddRule=>{if a.catalog.rule_target.is_some(){if let (Ok(min),Ok(max),Some(price))=(a.catalog.rule_min.trim().parse::<u8>(),a.catalog.rule_max.trim().parse::<u8>(),database::parse_price(&a.catalog.rule_price)){let mut rules=a.catalog.rule_draft.clone();rules.push(database::TariffRule{min,max,sides:a.catalog.rule_sides.clone(),groups:a.catalog.rule_groups.clone(),price});if database::rules_valid(&rules){a.catalog.rule_draft=rules;a.catalog.rule_min.clear();a.catalog.rule_max.clear();a.catalog.rule_price.clear();a.message="Règle ajoutée au brouillon.".into();}else{a.message="Plage invalide ou chevauchement de règles.".into();}}else{a.message="Vérifiez la plage et le prix.".into();}}},
        Message::RemoveRule(i)=>{if a.catalog.rule_target.is_some()&&i<a.catalog.rule_draft.len(){a.catalog.rule_draft.remove(i);}},
        Message::SaveRules=>{if let Some(id)=a.catalog.rule_target{match database::save_rules(p,id,&a.catalog.rule_draft,&a.account.as_ref().unwrap().username,&a.catalog.rule_reason){Ok(())=>{a.catalog.rule_target=None;a.catalog.rule_draft.clear();a.message="Grille tarifaire enregistrée.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Grille refusée : vérifier les règles, tarifs clients, dossiers sans prix et motif. {e}")}}},
        Message::NewTariff=>{clear_tariff(a);a.catalog.tariff_form=true;},
        Message::TariffReason(s)=>a.catalog.tariff_reason=s,
        Message::ShowTariffHistory(id,d)=>a.catalog.tariff_history_target=Some((id,d)),
        Message::CloseTariffHistory=>a.catalog.tariff_history_target=None,
        Message::OpenClientTariffs(id)=>{
            if role!=Role::Admin||a.page!=Page::Dentists||!a.dentists.iter().any(|d|d.id==id&&d.active){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);
            a.catalog.price_dentist=Some(id);a.catalog.price_item=None;a.catalog.custom_price.clear();a.catalog.tariff_reason.clear();a.catalog.tariff_history_target=None;
            a.page=Page::Prices;a.search.clear();a.client_query.clear();a.catalog.catalogue_query.clear();a.documents.pdf=None;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::PriceDentist(id)=>{a.catalog.price_dentist=Some(id);a.catalog.custom_price.clear();a.catalog.tariff_reason.clear();}, Message::PriceItem(id)=>{a.catalog.price_item=Some(id);a.catalog.custom_price=a.catalog.price_dentist.and_then(|d|a.catalog.prices.iter().find(|p|p.dentist_id==d&&p.catalogue_id==id)).map(|p|price_input(Some(p.amount))).unwrap_or_default();a.catalog.tariff_reason.clear();}, Message::CustomPrice(s)=>a.catalog.custom_price=s,
        Message::WorkflowKind(s)=>{a.catalog.workflow_steps=a.catalog.workflows.iter().find(|w|w.kind==s).map(|w|w.steps.clone()).unwrap_or_else(database::standard);a.catalog.workflow_kind=s;},
        Message::WorkflowReset=>a.catalog.workflow_steps=database::standard(),
        Message::WorkflowToggle(s)=>{if database::OPTIONAL.iter().any(|(k,_)|*k==s){if a.catalog.workflow_steps.is_empty(){a.catalog.workflow_steps=database::standard();}if let Some(i)=a.catalog.workflow_steps.iter().position(|x|x==&s){if a.catalog.workflow_steps.len()>6{a.catalog.workflow_steps.remove(i);}}else{let i=a.catalog.workflow_steps.len()-3;a.catalog.workflow_steps.insert(i,s);}}},
        Message::WorkflowMove(i,up)=>{let n=a.catalog.workflow_steps.len();if i>=2&&i<n.saturating_sub(3){if up&&i>2{a.catalog.workflow_steps.swap(i,i-1);}else if !up&&i+1<n-3{a.catalog.workflow_steps.swap(i,i+1);}}},
        Message::ReferenceCategory(s)=>a.catalog.ref_category=s,Message::ReferenceLabel(s)=>a.catalog.ref_label=s,
        Message::EditReference(id)=>{if let Some(e)=a.catalog.dental_references.iter().find(|e|e.id==id){a.catalog.ref_edit=Some(id);a.catalog.ref_category=e.category.clone();a.catalog.ref_label=e.label.clone();}},
        Message::CancelReference=>{a.catalog.ref_edit=None;a.catalog.ref_label.clear();},
        Message::EditTariff(id)=>{a.catalog.rule_target=None;a.catalog.rule_draft.clear();if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){a.catalog.tariff_form=true;a.catalog.tariff_reason.clear();a.catalog.tariff_edit=Some(id);a.catalog.cat_kind=c.kind.clone();a.catalog.cat_material=c.material.clone();a.catalog.cat_price=price_input(Some(c.price_minor));a.catalog.tariff_per_element=c.per_element;a.catalog.tariff_material_cost=price_input(c.material_cost);a.catalog.tariff_labour_cost=price_input(c.labour_cost);a.catalog.tariff_fixed_cost=price_input(c.fixed_cost);}},
        Message::CancelTariff=>clear_tariff(a),
        Message::TariffUnit(v)=>a.catalog.tariff_per_element=v,Message::TariffMaterialCost(s)=>a.catalog.tariff_material_cost=s,Message::TariffLabourCost(s)=>a.catalog.tariff_labour_cost=s,Message::TariffFixedCost(s)=>a.catalog.tariff_fixed_cost=s,
        Message::CatKind(s)=>a.catalog.cat_kind=s, Message::CatMaterial(s)=>a.catalog.cat_material=s, Message::CatPrice(s)=>a.catalog.cat_price=s,
        Message::CatalogueQuery(s)=>a.catalog.catalogue_query=s,
        action=>{
            let result=match &action{
                Message::SavePrice if a.catalog.price_dentist.is_some() && a.catalog.price_item.is_some() && database::parse_price(&a.catalog.custom_price).is_some()=>database::change_client_price(p,a.catalog.price_dentist.unwrap(),a.catalog.price_item.unwrap(),database::parse_price(&a.catalog.custom_price),&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                Message::RemovePrice(d,c)=>database::change_client_price(p,*d,*c,None,&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                Message::SaveWorkflow=>database::save_template(p,&a.catalog.workflow_kind,&a.catalog.workflow_steps),
                Message::SaveReference=>database::save_reference(p,a.catalog.ref_edit,&a.catalog.ref_category,&a.catalog.ref_label),
                Message::ReferenceActive(id,active)=>database::set_reference_active(p,*id,*active),
                Message::AddCatalogue if !a.catalog.cat_kind.trim().is_empty() && database::parse_price(&a.catalog.cat_price).is_some() && [&a.catalog.tariff_material_cost,&a.catalog.tariff_labour_cost,&a.catalog.tariff_fixed_cost].iter().all(|s|s.trim().is_empty()||database::parse_price(s).is_some())=>database::save_tariff_audited(p,a.catalog.tariff_edit,&a.catalog.cat_kind,&a.catalog.cat_material,database::parse_price(&a.catalog.cat_price).unwrap(),a.catalog.tariff_per_element,database::parse_price(&a.catalog.tariff_material_cost),database::parse_price(&a.catalog.tariff_labour_cost),database::parse_price(&a.catalog.tariff_fixed_cost),&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            super::mutation::finish(a,p,&action,result,|a|{match &action{Message::SavePrice|Message::RemovePrice(_,_)=>{a.catalog.custom_price.clear();a.catalog.tariff_reason.clear();},Message::SaveReference=>{a.catalog.ref_edit=None;a.catalog.ref_label.clear();},Message::AddCatalogue=>clear_tariff(a),_=>{}}});
        }
    }
}
