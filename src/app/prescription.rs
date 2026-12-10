//! Prescription draft lifecycle and FDI selection.
use super::{PrescriptionEditor,PrescriptionTask};
use crate::database;
use super::{App,Message,Page,refresh};
use crate::auth::Role;
use super::navigation::clear_case_selection;

pub(super) fn clear_rx(a:&mut App){a.rx.discard_draft_confirm=false;a.rx.agreed_price.clear();a.rx.rx_queue.clear();a.rx.tooth_drag=None;a.rx.rx_units_open=false;a.rx.editor=PrescriptionEditor::Closed;a.rx.rx_advanced=false;a.rx.editor.back();a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();}

pub(super) const UPPER:[u8;16]=[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28];
pub(super) const LOWER:[u8;16]=[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38];
pub(super) fn drag_range(from:u8,to:u8)->Vec<u8>{
    for arch in [UPPER,LOWER]{
        if let (Some(a),Some(b))=(arch.iter().position(|n|*n==from),arch.iter().position(|n|*n==to)){return arch[a.min(b)..=a.max(b)].to_vec();}
    }
    if UPPER.contains(&to)||LOWER.contains(&to){vec![to]}else{vec![]}
}
pub(super) fn paint_teeth(a:&mut App,teeth:&[u8],add:bool){
    let mut selected=crate::dental_catalogue::selected_teeth(&a.rx.teeth);
    for n in teeth{if add{selected.insert(*n);}else{selected.remove(n);a.rx.prescription.units.remove(n);}}
    a.rx.teeth=selected.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
}
#[cfg(test)]mod drag_tests{use super::*;#[test]fn ranges(){assert_eq!(drag_range(13,22),vec![13,12,11,21,22]);assert_eq!(drag_range(34,42),vec![42,41,31,32,33,34]);assert_eq!(drag_range(11,31),vec![31]);assert!(drag_range(11,99).is_empty());}}

pub(super) fn stash_order_draft(a:&mut App){
    if a.rx.editor.is_open()&&a.rx.editor.is_new_order(){
        a.rx.draft_unsaved=true;
        a.rx.saved_order_draft=Some(super::state::OrderDraft{received:a.rx.received.clone(),patient_ref:a.rx.patient_ref.clone(),agreed_price:a.rx.agreed_price.clone(),queue:a.rx.rx_queue.clone(),reference:a.rx.reference.clone(),due:a.rx.due.clone(),notes:a.rx.notes.clone(),dentist:a.rx.dentist,client_query:a.client_query.clone(),kind:a.rx.kind.clone(),material:a.rx.material.clone(),teeth:a.rx.teeth.clone(),shade:a.rx.shade.clone(),technician:a.rx.technician.clone(),rx_personnel_id:a.rx.rx_personnel_id,details:a.rx.prescription.clone(),custom_kind:a.rx.rx_custom_kind,custom_material:a.rx.rx_custom_material,advanced:a.rx.rx_advanced,units_open:a.rx.rx_units_open});
    }
}
/// Load only the authenticated account's saved draft after login.
pub(super) fn load_persistent_draft(a:&mut App)->Result<(),String>{
    let Some(actor)=a.account.as_ref()else{return Ok(());};
    if actor.role==Role::Technician{return Ok(());}
    let db=a.path.as_ref().ok_or("Base indisponible.")?;
    if let Some((revision,payload))=database::order_drafts::load(db,actor).map_err(|_|"Brouillon indisponible.")?{
        let d:super::state::OrderDraft=serde_json::from_str(&payload).map_err(|_|"Brouillon illisible ; aucune donnée remplacée.")?;
        if d.queue.len()>100{return Err("Brouillon trop volumineux.".into());}
        a.rx.draft_revision=Some(revision);a.rx.saved_order_draft=Some(d);a.rx.draft_unsaved=false;
    }
    Ok(())
}
fn save_and_close_draft(a:&mut App)->Result<(),String>{
    if a.page!=Page::Orders||!a.rx.editor.is_new_order(){return Err("Aucune commande en cours.".into());}
    stash_order_draft(a);
    let d=a.rx.saved_order_draft.as_ref().ok_or("Brouillon indisponible.")?;
    let payload=serde_json::to_string(d).map_err(|_|"Brouillon non enregistré.")?;
    let actor=a.account.as_ref().ok_or("Session indisponible.")?;
    let db=a.path.as_ref().ok_or("Base indisponible.")?;
    let rev=database::order_drafts::save(db,actor,a.rx.draft_revision,&payload).map_err(|_|"Brouillon non enregistré : vérifiez la base ou une autre session.")?;
    a.rx.draft_revision=Some(rev);a.rx.draft_unsaved=false;clear_rx(a);a.calendar=None;
    a.message="Brouillon enregistré. Reprenez-le depuis Commandes.".into();Ok(())
}
pub(super) fn restore_order_draft(a:&mut App){
    if let Some(d)=a.rx.saved_order_draft.take(){
        a.rx.draft_unsaved=true;
        a.rx.received=d.received;a.rx.patient_ref=d.patient_ref;a.rx.agreed_price=d.agreed_price;a.rx.rx_queue=d.queue;a.rx.reference=d.reference;a.rx.due=d.due;a.rx.notes=d.notes;a.rx.dentist=d.dentist;a.client_query=d.client_query;
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);a.rx.kind=d.kind;a.rx.material=d.material;a.rx.teeth=d.teeth;a.rx.shade=d.shade;a.rx.technician=d.technician;a.rx.rx_personnel_id=d.rx_personnel_id;a.rx.prescription=d.details;a.rx.rx_custom_kind=d.custom_kind;a.rx.rx_custom_material=d.custom_material;a.rx.rx_advanced=d.advanced;a.rx.rx_units_open=d.units_open;
    }
}

pub(crate) fn changed_commercial_prescription(a:&App)->Option<&database::Prosthesis>{
    a.rx.editor.edit_id().and_then(|id|a.production.prostheses.iter().find(|p|p.id==id)).filter(|p|p.kind!=a.rx.kind.trim()||p.material!=a.rx.material.trim()||crate::dental_catalogue::selected_teeth(&p.teeth)!=crate::dental_catalogue::selected_teeth(&a.rx.teeth))
}
pub(crate) fn commercial_prescription_changed(a:&App)->bool{changed_commercial_prescription(a).is_some()}
pub(crate) fn current_prescription(a:&App)->database::PrescriptionDraft{database::PrescriptionDraft{kind:a.rx.kind.clone(),material:a.rx.material.clone(),teeth:a.rx.teeth.clone(),shade:a.rx.shade.clone(),technician:a.rx.technician.clone(),personnel_id:a.rx.rx_personnel_id,details:a.rx.prescription.clone(),agreed_price:database::parse_price(&a.rx.agreed_price)}}
pub(crate) fn current_prescription_started(a:&App)->bool{
    a.rx.rx_personnel_id.is_some()||!a.rx.agreed_price.is_empty()||!a.rx.kind.is_empty()||!a.rx.material.is_empty()||!a.rx.teeth.is_empty()||!a.rx.shade.is_empty()||!a.rx.technician.is_empty()||
    !a.rx.prescription.brand.is_empty()||!a.rx.prescription.manufacturer.is_empty()||!a.rx.prescription.translucency.is_empty()||!a.rx.prescription.method.is_empty()||!a.rx.prescription.instructions.is_empty()||!a.rx.prescription.units.is_empty()||
    (!a.rx.prescription.shade_system.is_empty()&&a.rx.prescription.shade_system!="VITA Classical")
}
pub(crate) fn current_prescription_valid(a:&App)->bool{
    current_prescription(a).valid()&&(a.rx.agreed_price.trim().is_empty()||database::parse_price(&a.rx.agreed_price).is_some())
}
pub(crate) fn reception_dates_valid(a:&App)->bool{
    crate::order_tools::iso_date(&a.rx.received).is_some_and(|r|!r.is_empty()&&crate::order_tools::iso_date(&a.rx.due).is_some_and(|d|d.is_empty()||d>=r))
}
pub(crate) fn prescription_review_ready(a:&App)->bool{
    let admin=a.account.as_ref().is_some_and(|u|u.role==Role::Admin);
    let price_confirmed=changed_commercial_prescription(a).is_none()||(admin&&database::parse_price(&a.rx.agreed_price).is_some());
    price_confirmed&&if a.rx.editor.is_new_order(){
        (current_prescription_valid(a)||(!current_prescription_started(a)&&!a.rx.rx_queue.is_empty()))
        &&a.rx.rx_queue.iter().all(database::PrescriptionDraft::valid)
        &&a.rx.rx_queue.len()+usize::from(current_prescription_started(a))<=100
        &&a.rx.dentist.is_some()&&!a.rx.reference.trim().is_empty()&&reception_dates_valid(a)
    }else{current_prescription_valid(a)}
}
pub(crate) fn empty_order_ready(a:&App)->bool{
    a.rx.editor.is_new_order()&&a.rx.rx_queue.is_empty()&&!current_prescription_started(a)&&a.rx.dentist.is_some()&&!a.rx.reference.trim().is_empty()&&reception_dates_valid(a)
}
pub(super) fn reset_current_prescription(a:&mut App){a.rx.agreed_price.clear();
    a.rx.tooth_drag=None;a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();a.rx.prescription.shade_system="VITA Classical".into();
    a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.rx_advanced=false;a.rx.rx_units_open=false;a.rx.editor.back();
}


// Called after session, role and workspace authorization in the dispatcher.
pub(super) fn handle_prescription(a:&mut App,msg:Message,role:Role){
    let Some(db)=a.path.clone() else{return;};
    let p=db.as_path();
    match msg{
        Message::DuplicateOrder(id)=>{
            if a.page!=Page::Orders||a.rx.editor.is_open()||a.rx.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.message="Terminez le brouillon ou la modification en cours.".into();return;}
            let Some(o)=a.orders.iter().find(|o|o.id==id).cloned()else{return;};
            if !a.dentists.iter().any(|d|d.id==o.dentist_id&&d.active){a.message="Dentiste archivé.".into();return;}
            let result=(||->rusqlite::Result<_>{Ok((database::load_prostheses(p,id)?,crate::order_tools::reference(p)?,crate::order_tools::today(p)?))})();
            match result{Ok((items,reference,today))=>{
                if items.len()>100{a.message="Trop de prothèses pour un brouillon.".into();return;}
                clear_rx(a);a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);a.rx.reference=reference;a.rx.received=today.clone();a.rx.due=today;a.rx.dentist=Some(o.dentist_id);a.client_query.clear();a.rx.patient_ref.clear();a.rx.notes.clear();a.rx.prescription.shade_system="VITA Classical".into();
                a.rx.rx_queue=items.into_iter().map(|p|database::PrescriptionDraft{kind:p.kind,material:p.material,teeth:p.teeth,shade:p.shade,technician:String::new(),personnel_id:None,details:crate::dental_catalogue::Details{instructions:String::new(),units:p.details.units.into_iter().map(|(n,mut v)|{v.notes.clear();(n,v)}).collect(),..p.details},agreed_price:None}).collect();
                a.message="Copie technique préparée. Renseignez le nouveau patient et vérifiez les tarifs.".into();
            },Err(e)=>a.message=e.to_string()}
        },
        Message::OpenPrescription(new_order)=>{if a.order_metadata_edit.is_some()||a.rx.editor.is_open(){return;}
            if (new_order&&a.page!=Page::Orders)||(!new_order&&(a.page!=Page::Production||a.production.order.is_none())){return;}
            if new_order&&a.rx.saved_order_draft.is_some(){restore_order_draft(a);return;}
            if new_order{
                // Initialize fresh records at the moment the editor opens, never from a cached date.
                let (today,reference)=match (crate::order_tools::today(p),crate::order_tools::reference(p)){
                    (Ok(today),Ok(reference))=>(today,reference),
                    _=>{a.message="Impossible d’initialiser la nouvelle commande.".into();return;}
                };
                a.rx.received=today.clone();a.rx.due=today;a.rx.reference=reference;
                a.inspected_order=None;a.inspected_prostheses.clear();a.documents.pdf=None;
                clear_case_selection(a);
            }
            clear_rx(a);a.rx.editor=PrescriptionEditor::Editing(if new_order{PrescriptionTask::NewOrder}else{PrescriptionTask::AddProsthesis});a.rx.prescription.shade_system="VITA Classical".into();
        },
        Message::EditPrescription(id)=>{
            if a.page!=Page::Production||a.rx.editor.is_open(){return;}
            if let Some(item)=a.production.prostheses.iter().find(|x|x.id==id&&x.stage=="reception").cloned(){
                clear_rx(a);a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::EditProsthesis(id));a.rx.kind=item.kind;a.rx.material=item.material;a.rx.teeth=item.teeth;a.rx.shade=item.shade;a.rx.technician=item.technician;a.rx.rx_personnel_id=item.personnel_id;a.rx.prescription=item.details;
                a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);
                a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);
            }
        },
        Message::ToothRole(n,s)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n)&&crate::dental_catalogue::UNIT_ROLES.contains(&s.as_str()){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).role=s;}},
        Message::ToothShade(n,s)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).shade=s;}},
        Message::ToothNotes(n,s)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).notes=s;}},
        Message::ClosePrescription|Message::SaveOrderDraft=>{
            if a.rx.editor.is_new_order(){if let Err(e)=save_and_close_draft(a){a.message=e;}}
            else if matches!(msg,Message::ClosePrescription){a.calendar=None;clear_rx(a);}
        },
        Message::DiscardOrderDraft=>{if a.page==Page::Orders&&a.rx.editor.is_new_order(){a.rx.discard_draft_confirm=true;}},
        Message::CancelDiscardOrderDraft=>a.rx.discard_draft_confirm=false,
        Message::ConfirmDiscardOrderDraft=>{
            if a.page!=Page::Orders||!a.rx.editor.is_new_order()||!a.rx.discard_draft_confirm{return;}
            match database::order_drafts::discard(p,a.account.as_ref().unwrap(),a.rx.draft_revision){
                Ok(())=>{a.rx.saved_order_draft=None;a.rx.draft_revision=None;a.rx.draft_unsaved=false;clear_rx(a);a.rx.received.clear();a.rx.patient_ref.clear();a.rx.notes.clear();a.rx.reference.clear();a.rx.due.clear();a.rx.dentist=None;a.client_query.clear();a.calendar=None;a.message="Brouillon abandonné.".into();},
                Err(_)=>a.message="Impossible d’abandonner le brouillon : vérifiez la session.".into(),
            }
        },
        Message::ToggleRxUnits=>a.rx.rx_units_open=!a.rx.rx_units_open,
        Message::ToggleRxAdvanced=>a.rx.rx_advanced=!a.rx.rx_advanced,
        Message::CustomKind=>{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();},
        Message::CustomMaterial=>{a.rx.rx_custom_material=true;a.rx.material.clear();},
        Message::ReviewPrescription=>{if a.rx.editor.is_open()&&prescription_review_ready(a){a.rx.editor.review();a.message.clear();}else{a.message="Vérifiez les informations obligatoires avant de continuer.".into();}},
        Message::BackPrescription=>a.rx.editor.back(),
        Message::QueuePrescription=>{
            if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&a.rx.rx_queue.len()<99{
                let item=current_prescription(a);
                if current_prescription_valid(a){a.rx.rx_queue.push(item);reset_current_prescription(a);a.message="Prothèse ajoutée au brouillon.".into();}
                else{a.message="Complétez la prescription avant de l’ajouter.".into();}
            }
        },
        Message::RemoveQueuedPrescription(i)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&i<a.rx.rx_queue.len(){a.rx.rx_queue.remove(i);}},
        Message::EditQueuedPrescription(i)=>{
            if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&i<a.rx.rx_queue.len(){
                let started=current_prescription_started(a);
                if started&&!current_prescription_valid(a){a.message="Terminez la prothèse en cours avant de changer de prothèse.".into();return;}
                let current=started.then(||current_prescription(a));
                let item=if let Some(current)=current{std::mem::replace(&mut a.rx.rx_queue[i],current)}else{a.rx.rx_queue.remove(i)};
                reset_current_prescription(a);
                a.rx.kind=item.kind;a.rx.material=item.material;a.rx.teeth=item.teeth;a.rx.shade=item.shade;a.rx.technician=item.technician;a.rx.rx_personnel_id=item.personnel_id;a.rx.prescription=item.details;a.rx.agreed_price=item.agreed_price.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default();
                a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);
                a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);
            }
        },
        Message::SavePrescription=>{
            if !a.rx.editor.is_open()||(a.rx.editor.is_new_order()&&a.page!=Page::Orders)||(!a.rx.editor.is_new_order()&&a.page!=Page::Production){return;}
            if !a.rx.editor.is_reviewing()||!prescription_review_ready(a){a.message="Vérifiez la prescription avant confirmation.".into();return;}
            if role==Role::Technician&&!a.rx.agreed_price.trim().is_empty(){a.message="Prix réservé au personnel administratif.".into();return;}
            let current=current_prescription(a);
            let mut items=a.rx.rx_queue.clone();
            if !a.rx.editor.is_new_order()||current_prescription_started(a){if !current_prescription_valid(a){a.message="Prescription incomplète.".into();return;}items.push(current);}
            if items.is_empty(){return;}
            if (a.rx.editor.is_new_order()&&role==Role::Technician)||(!a.rx.editor.is_new_order()&&role==Role::Secretary){return;}
            let result=(||->rusqlite::Result<i64>{
                if a.rx.editor.is_new_order(){
                    let dentist=a.rx.dentist.ok_or(rusqlite::Error::InvalidQuery)?;
                    let due=crate::order_tools::iso_date(&a.rx.due).ok_or(rusqlite::Error::InvalidQuery)?;
                    if a.rx.reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
                    let received=crate::order_tools::iso_date(&a.rx.received).ok_or(rusqlite::Error::InvalidQuery)?;
                    database::register_order_from_draft(p,&a.rx.reference,dentist,&received,&due,&a.rx.patient_ref,&a.rx.notes,&items,a.account.as_ref().unwrap(),a.rx.draft_revision)
                }else{
                    let order=a.production.order.ok_or(rusqlite::Error::InvalidQuery)?;
                    if let Some(id)=a.rx.editor.edit_id(){
                        let changed=commercial_prescription_changed(a);
                        let confirmed=if changed{
                            if role!=Role::Admin{return Err(rusqlite::Error::InvalidQuery);}
                            Some(database::parse_price(&a.rx.agreed_price).ok_or(rusqlite::Error::InvalidQuery)?)
                        }else{None};
                        database::edit_priced_prescription(p,order,id,&a.rx.kind,&a.rx.material,&a.rx.teeth,&a.rx.shade,&a.rx.prescription,&a.account.as_ref().unwrap().username,confirmed)?;
                    }
                    else{database::add_assigned_prescription(p,order,&items[0])?;}Ok(order)
                }
            })();
            match result{Ok(id)=>{
                let mut warning=String::new();
                if a.rx.editor.is_new_order(){if let Err(e)=crate::case_files::ensure(p,id,a.rx.reference.trim()){warning=format!(" | Dossier numérique : {e}");}a.rx.reference.clear();a.rx.due.clear();a.rx.notes.clear();a.rx.patient_ref.clear();a.rx.received.clear();}
                if a.rx.editor.edit_id().is_none(){if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Prescription enregistrée",&id.to_string()){warning.push_str(&format!(" | Journal : {e}"));}}
                let new_order=a.rx.editor.is_new_order();if new_order{a.rx.saved_order_draft=None;a.rx.draft_revision=None;a.rx.draft_unsaved=false;}clear_rx(a);a.message=format!("Prescription enregistrée.{warning}");if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}if new_order{a.search.clear();a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;match database::load_prostheses(p,id){Ok(items)=>{a.inspected_order=Some(id);a.inspected_prostheses=items;a.inspected_step=None;a.inspected_history.clear();},Err(_)=>a.message.push_str(" | Détails à actualiser.")}}
            },Err(e)=>a.message=format!("Enregistrement impossible : {e}") }
        },
        Message::Kind(s)=>{if a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();}}, Message::Material(s)=>a.rx.material=s,
        Message::ShadeSystem(s)=>{a.rx.prescription.shade_system=s;a.rx.shade.clear();for unit in a.rx.prescription.units.values_mut(){unit.shade.clear();}},Message::MaterialBrand(s)=>a.rx.prescription.brand=s,Message::Manufacturer(s)=>a.rx.prescription.manufacturer=s,Message::Translucency(s)=>a.rx.prescription.translucency=s,Message::ManufacturingMethod(s)=>a.rx.prescription.method=s,Message::PrescriptionInstructions(s)=>a.rx.prescription.instructions=s,
        Message::Teeth(s)=>{a.rx.teeth=s;a.rx.prescription.retain_teeth(&a.rx.teeth);},Message::Shade(s)=>a.rx.shade=s,
        Message::RxPersonnel(id)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&a.rx.editor.edit_id().is_none(){match id{None=>{a.rx.rx_personnel_id=None;a.rx.technician.clear();},Some(id)=>{if let Some(person)=a.personnel.iter().find(|p|p.id==id&&p.active){a.rx.rx_personnel_id=Some(id);a.rx.technician=person.name.clone();}}}}},
        Message::Technician(s)=>{a.rx.rx_personnel_id=None;a.rx.technician=s;},
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){a.rx.kind=c.kind.clone();a.rx.material=c.material.clone();}},
        Message::ToothDragStart(n)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&crate::dental_catalogue::selected_teeth(&n.to_string()).contains(&n){let add=!crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n);a.rx.tooth_drag=Some((n,add));paint_teeth(a,&[n],add);}},
        Message::ToothDragEnter(n)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing(){if let Some((last,add))=a.rx.tooth_drag{let range=drag_range(last,n);paint_teeth(a,&range,add);a.rx.tooth_drag=Some((n,add));}}},
        Message::SelectArch(lower)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing(){a.rx.tooth_drag=None;let arch=if lower{LOWER}else{UPPER};paint_teeth(a,&arch,true);}},
        Message::ToothDragEnd=>a.rx.tooth_drag=None,
        Message::ClearTeeth=>{a.rx.tooth_drag=None;a.rx.teeth.clear();a.rx.prescription.units.clear();},
        Message::ToggleTooth(n)=>{
            if !a.rx.editor.is_open()||a.rx.editor.is_reviewing()||!crate::dental_catalogue::FDI_ARCHES.iter().flatten().any(|&tooth|tooth==n){return;}
            a.rx.tooth_drag=None;
            let mut selected=crate::dental_catalogue::selected_teeth(&a.rx.teeth);
            if !selected.insert(n){selected.remove(&n);a.rx.prescription.units.remove(&n);}
            a.rx.teeth=selected.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
        },
        _=>unreachable!("non-prescription event routed to prescription handler"),
    }
}

#[cfg(test)]
mod shared_validation_tests{
    use super::*;
    #[test]fn technical_only_input_is_not_an_empty_order(){
        let mut a=App::default();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);a.rx.reference="TEST".into();a.rx.dentist=Some(1);a.rx.received="01/01/2026".into();a.rx.prescription.shade_system="VITA Classical".into();
        assert!(reception_dates_valid(&a));assert!(empty_order_ready(&a));
        a.rx.due="31/12/2025".into();assert!(!empty_order_ready(&a));
        a.rx.due="02/01/2026".into();assert!(empty_order_ready(&a));
        a.rx.received="2026-01-01".into();assert!(!empty_order_ready(&a));
        a.rx.received="01/01/2026".into();assert!(empty_order_ready(&a));a.rx.prescription.instructions="note".into();assert!(current_prescription_started(&a));assert!(!empty_order_ready(&a));a.rx.prescription.instructions.clear();a.rx.rx_personnel_id=Some(2);assert!(!empty_order_ready(&a));
    }
}

#[cfg(test)]
mod draft_lifecycle_tests{
    use super::*;
    #[test]fn navigation_marks_stashed_changes_unsaved(){
        let mut a=App::default();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.rx.draft_revision=Some(7);a.rx.patient_ref="fixture".into();
        stash_order_draft(&mut a);
        assert!(a.rx.draft_unsaved);assert_eq!(a.rx.saved_order_draft.as_ref().unwrap().patient_ref,"fixture");
        clear_rx(&mut a);restore_order_draft(&mut a);
        assert!(a.rx.draft_unsaved);assert_eq!(a.rx.patient_ref,"fixture");
    }
}
