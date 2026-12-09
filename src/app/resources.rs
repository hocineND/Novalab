//! Administrative resource cost editor. Financial values stay in the admin workspace.
use crate::{auth::Role,database,App,Message,Page};
use super::state::ResourceEditor;
fn amount(n:i64)->String{format!("{}.{:02}",n/100,n%100)}
fn load_basis(e:&mut ResourceEditor,b:database::RateBasis){
    let put=|e:&mut ResourceEditor,k:&str,v:String|{e.fields.insert(k.to_owned(),v);};
    let hours=|m:i64|format!("{:.3}",m as f64/60.0);
    match b{
        database::RateBasis::Manual{hourly}=>{e.mode="manual".into();put(e,"hourly",amount(hourly));},
        database::RateBasis::LabourBudget{annual_budget,productive_minutes}=>{e.mode="labour_budget".into();put(e,"budget",amount(annual_budget));put(e,"hours",hours(productive_minutes));},
        database::RateBasis::MachineBudget{acquisition,residual,life_months,annual_maintenance,productive_minutes,power_watts,energy_kwh}=>{
            e.mode="machine_budget".into();for (k,v) in [("acquisition",amount(acquisition)),("residual",amount(residual)),("life",life_months.to_string()),("maintenance",amount(annual_maintenance)),("hours",hours(productive_minutes)),("power",power_watts.to_string()),("energy",amount(energy_kwh))]{put(e,k,v);}
        }
    }
}
pub(super) fn handle(a:&mut App,msg:Message,role:Role){
    if role!=Role::Admin||a.page!=Page::Personnel{return;}
    let Some(path)=a.path.clone() else{return;};let Some(actor)=a.account.clone() else{return;};
    let e=&mut a.resource_editor;
    let refresh_list=matches!(&msg,Message::CreateResource|Message::SaveResourceRate|Message::ResourceActive(_,_));
    match msg{
        Message::ToggleResources=>{if e.dirty{a.message="Enregistrez ou annulez les modifications.".into();return;}*e=ResourceEditor{open:!e.open,kind:"machine".into(),mode:"manual".into(),..Default::default()};},
        Message::CancelResourceEdit=>{*e=ResourceEditor{open:true,kind:"machine".into(),mode:"manual".into(),..Default::default()};},
        _ if !e.open=>return,
        Message::ResourceKind(v) if e.selected.is_none()&&matches!(v.as_str(),"labour"|"machine")=>{e.kind=v;e.person=None;e.name.clear();e.dirty=true;},
        Message::ResourceName(v) if e.selected.is_none()=>{e.name=v;e.dirty=true;},
        Message::ResourcePerson(id) if e.selected.is_none()&&e.kind=="labour"=>{
            if let Some(person)=id{let Some(p)=a.personnel.iter().find(|p|p.id==person&&p.active)else{return;};if a.resources.iter().any(|r|r.personnel_id==Some(person)){return;}e.name=p.name.clone();}
            e.person=id;e.dirty=true;
        },
        Message::CreateResource if e.selected.is_none()=>{
            match database::create_cost_resource(&path,&actor,&e.kind,&e.name,e.person){
                Ok(id)=>{e.selected=Some(id);e.dirty=false;e.fields.clear();e.mode="manual".into();a.message="Ressource créée. Configurez son taux horaire.".into();},
                Err(err)=>{a.message=err;return;}
            }
        },
        Message::SelectResource(id)=>{
            if e.dirty{a.message="Enregistrez ou annulez la modification actuelle.".into();return;}
            let Some(r)=a.resources.iter().find(|r|r.id==id)else{return;};
            match database::resource_rate_basis(&path,id){
                Ok(b)=>{*e=ResourceEditor{open:true,selected:Some(id),kind:r.kind.clone(),name:r.name.clone(),person:r.personnel_id,mode:"manual".into(),..Default::default()};if let Some(b)=b{load_basis(e,b);}},
                Err(err)=>{a.message=err.to_string();return;}
            }
        },
        Message::ResourceMode(mode) if e.selected.is_some()&& (mode=="manual"||mode=="labour_budget"&&e.kind=="labour"||mode=="machine_budget"&&e.kind=="machine")=>{e.mode=mode;e.fields.clear();e.dirty=true;},
        Message::ResourceField(key,value) if e.selected.is_some()&&matches!(key.as_str(),"hourly"|"budget"|"hours"|"acquisition"|"residual"|"life"|"maintenance"|"power"|"energy")=>{e.fields.insert(key,value);e.dirty=true;},
        Message::SaveResourceRate=>{
            let Some(id)=e.selected else{return;};let Some(basis)=e.basis()else{a.message="Complétez les paramètres du taux.".into();return;};
            if !e.dirty{return;}
            match database::save_resource_rate(&path,&actor,id,&basis){Ok(id)=>{e.dirty=false;a.message=format!("Taux enregistré — révision {id}.");},Err(err)=>{a.message=err;return;}}
        },
        Message::ResourceActive(id,active)=>{
            if e.dirty{return;}
            match database::set_cost_resource_active(&path,&actor,id,active){Ok(())=>{a.message="Statut enregistré.".into();},Err(err)=>{a.message=err;return;}}
        },
        _=>return,
    }
    // Only successful writes and selection changes need a new list; avoid database work on typing.
    if refresh_list{
        match database::cost_resources(&path){Ok(rows)=>a.resources=rows,Err(err)=>a.message=err.to_string()}
    }
}
