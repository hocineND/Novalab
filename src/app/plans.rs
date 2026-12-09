//! Production planning and indirect-cost configuration.
use crate::{auth::Role,database,App,Message,Page};
use super::state::{ProductionPlanEditor,ProductionTimeRow};
fn fill_overhead(e:&mut ProductionPlanEditor,rate:Option<database::OverheadRate>){
    e.annual=rate.as_ref().map(|v|format!("{}.{:02}",v.annual/100,v.annual%100)).unwrap_or_default();
    e.hours=rate.as_ref().map(|v|format!("{:.3}",v.productive_minutes as f64/60.0)).unwrap_or_default();
    e.overhead=rate;e.overhead_dirty=false;e.preview=None;
}
pub(super) fn handle(a:&mut App,msg:Message,role:Role){
    if role!=Role::Admin||a.page!=Page::Stock{return;}
    let Some(path)=a.path.clone()else{return;};let Some(actor)=a.account.clone()else{return;};
    let e=&mut a.plan_editor;
    match msg{
        Message::ToggleProductionPlan=>{
            if e.dirty||e.overhead_dirty{a.message="Enregistrez ou annulez les modifications.".into();return;}
            if e.open{*e=Default::default();return;}
            if a.inventory.recipe.open||a.inventory.scan_open||a.inventory.create_item_open{a.message="Fermez le formulaire de stock en cours.".into();return;}
            match database::overhead_rate(&path){
                Ok(rate)=>{*e=ProductionPlanEditor{open:true,elements:"1".into(),overhead_fixed:"0".into(),overhead_element:"0".into(),..Default::default()};fill_overhead(e,rate);},
                Err(err)=>a.message=err.to_string(),
            }
        },
        _ if !e.open=>return,
        Message::CancelProductionPlan=>{
            // Cancel recipe only; an independent overhead draft stays intact.
            e.loaded=false;e.dirty=false;e.kind.clear();e.material.clear();e.method.clear();e.revision=None;e.rows.clear();e.preview=None;
            e.labour_complete=false;e.machine_complete=false;e.overhead_complete=false;e.overhead_fixed="0".into();e.overhead_element="0".into();
        },
        Message::OverheadAnnual(v)=>{e.annual=v;e.overhead_dirty=true;e.preview=None;},
        Message::OverheadHours(v)=>{e.hours=v;e.overhead_dirty=true;e.preview=None;},
        Message::CancelOverheadRate=>{let rate=e.overhead.clone();fill_overhead(e,rate);},
        Message::SaveOverheadRate=>{
            if !e.overhead_dirty{return;}let Some((annual,minutes))=e.overhead_input()else{a.message="Budget ou capacité invalide.".into();return;};
            match database::save_overhead_rate(&path,&actor,annual,minutes){
                Ok(id)=>{let hourly=database::proportional_cost(annual,60,minutes).unwrap_or(0);fill_overhead(e,Some(database::OverheadRate{id,annual,productive_minutes:minutes,hourly}));a.message=format!("Taux de charges enregistré — révision {id}.");},
                Err(err)=>a.message=err,
            }
        },
        Message::PlanKind(v) if !e.loaded=>{e.kind=v;e.material.clear();},
        Message::PlanMaterial(v) if !e.loaded=>e.material=v,
        Message::PlanMethod(v) if !e.loaded=>e.method=v,
        Message::LoadProductionPlan if !e.loaded&&!e.kind.trim().is_empty()&&!e.material.trim().is_empty()=>{
            match database::production_recipe(&path,&e.kind,&e.material,&e.method){
                Ok(saved)=>{
                    e.loaded=true;e.dirty=false;e.preview=None;e.rows.clear();
                    if let Some((id,r))=saved{e.revision=Some(id);e.labour_complete=r.labour_complete;e.machine_complete=r.machine_complete;e.overhead_complete=r.overhead_complete;e.overhead_fixed=r.overhead_fixed_minutes.to_string();e.overhead_element=r.overhead_element_minutes.to_string();e.rows=r.resources.into_iter().map(|x|ProductionTimeRow{resource:x.resource,fixed:x.fixed_minutes.to_string(),element:x.element_minutes.to_string()}).collect();}
                },
                Err(err)=>a.message=err.to_string(),
            }
        },
        _ if !e.loaded=>return,
        Message::PlanAdd(id)=>{
            if e.rows.len()<100&&!e.rows.iter().any(|r|r.resource==id)&&a.resources.iter().any(|r|r.id==id&&r.active){e.rows.push(ProductionTimeRow{resource:id,fixed:"0".into(),element:"0".into()});e.changed();}
        },
        Message::PlanRemove(i)=>{if i<e.rows.len(){e.rows.remove(i);e.changed();}},
        Message::PlanTime(i,per,v)=>{if let Some(row)=e.rows.get_mut(i){if per{row.element=v;}else{row.fixed=v;}e.changed();}},
        Message::PlanComplete(kind,v)=>{match kind.as_str(){"labour"=>e.labour_complete=v,"machine"=>e.machine_complete=v,"overhead"=>e.overhead_complete=v,_=>return}e.changed();},
        Message::PlanOverheadTime(per,v)=>{if per{e.overhead_element=v;}else{e.overhead_fixed=v;}e.changed();},
        Message::PlanElements(v)=>{e.elements=v;e.preview=None;},
        Message::PreviewProductionPlan=>{
            if e.overhead_dirty{a.message="Enregistrez ou annulez le taux de charges avant la simulation.".into();return;}
            e.preview=Some((||{let recipe=e.draft().ok_or("Durées invalides.")?;let n=e.elements.trim().parse::<i64>().map_err(|_|"Nombre d’éléments invalide.")?;database::preview_production_recipe(&path,&e.kind,&e.material,&e.method,n,&recipe)})());
        },
        Message::SaveProductionPlan=>{
            if !e.dirty{return;}let Some(recipe)=e.draft()else{a.message="Durées invalides.".into();return;};
            match database::save_production_recipe(&path,&actor,&e.kind,&e.material,&e.method,&recipe){
                Ok(id)=>{e.revision=Some(id);e.dirty=false;a.message=format!("Modèle de production enregistré — révision {id}.");},
                Err(err)=>a.message=err,
            }
        },
        _=>{}
    }
}
