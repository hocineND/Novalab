//! Prescription draft lifecycle and FDI selection.
use crate::database;
use super::App;

pub(super) fn clear_rx(a:&mut App){a.agreed_price.clear();a.rx_queue.clear();a.tooth_drag=None;a.rx_units_open=false;a.rx_open=false;a.rx_new_order=false;a.rx_edit=None;a.rx_advanced=false;a.rx_review=false;a.rx_custom_kind=false;a.rx_custom_material=false;a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();a.rx_personnel_id=None;a.prescription=Default::default();}

pub(super) const UPPER:[u8;16]=[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28];
pub(super) const LOWER:[u8;16]=[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38];
pub(super) fn drag_range(from:u8,to:u8)->Vec<u8>{
    for arch in [UPPER,LOWER]{
        if let (Some(a),Some(b))=(arch.iter().position(|n|*n==from),arch.iter().position(|n|*n==to)){return arch[a.min(b)..=a.max(b)].to_vec();}
    }
    if UPPER.contains(&to)||LOWER.contains(&to){vec![to]}else{vec![]}
}
pub(super) fn paint_teeth(a:&mut App,teeth:&[u8],add:bool){
    let mut selected=crate::dental_catalogue::selected_teeth(&a.teeth);
    for n in teeth{if add{selected.insert(*n);}else{selected.remove(n);a.prescription.units.remove(n);}}
    a.teeth=selected.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
}
#[cfg(test)]mod drag_tests{use super::*;#[test]fn ranges(){assert_eq!(drag_range(13,22),vec![13,12,11,21,22]);assert_eq!(drag_range(34,42),vec![42,41,31,32,33,34]);assert_eq!(drag_range(11,31),vec![31]);assert!(drag_range(11,99).is_empty());}}

pub(super) fn stash_order_draft(a:&mut App){
    if a.rx_open&&a.rx_new_order{
        a.saved_order_draft=Some(super::state::OrderDraft{received:a.received.clone(),patient_ref:a.patient_ref.clone(),agreed_price:a.agreed_price.clone(),queue:a.rx_queue.clone(),reference:a.reference.clone(),due:a.due.clone(),notes:a.notes.clone(),dentist:a.dentist,client_query:a.client_query.clone(),kind:a.kind.clone(),material:a.material.clone(),teeth:a.teeth.clone(),shade:a.shade.clone(),technician:a.technician.clone(),rx_personnel_id:a.rx_personnel_id,details:a.prescription.clone(),custom_kind:a.rx_custom_kind,custom_material:a.rx_custom_material,advanced:a.rx_advanced,units_open:a.rx_units_open});
    }
}
pub(super) fn restore_order_draft(a:&mut App){
    if let Some(d)=a.saved_order_draft.take(){
        a.received=d.received;a.patient_ref=d.patient_ref;a.agreed_price=d.agreed_price;a.rx_queue=d.queue;a.reference=d.reference;a.due=d.due;a.notes=d.notes;a.dentist=d.dentist;a.client_query=d.client_query;
        a.rx_open=true;a.rx_new_order=true;a.kind=d.kind;a.material=d.material;a.teeth=d.teeth;a.shade=d.shade;a.technician=d.technician;a.rx_personnel_id=d.rx_personnel_id;a.prescription=d.details;a.rx_custom_kind=d.custom_kind;a.rx_custom_material=d.custom_material;a.rx_advanced=d.advanced;a.rx_units_open=d.units_open;
    }
}

pub(crate) fn commercial_prescription_changed(a:&App)->bool{
    a.rx_edit.and_then(|id|a.prostheses.iter().find(|p|p.id==id)).is_some_and(|p|p.kind!=a.kind.trim()||p.material!=a.material.trim()||crate::dental_catalogue::selected_teeth(&p.teeth)!=crate::dental_catalogue::selected_teeth(&a.teeth))
}
pub(crate) fn current_prescription(a:&App)->database::PrescriptionDraft{database::PrescriptionDraft{kind:a.kind.clone(),material:a.material.clone(),teeth:a.teeth.clone(),shade:a.shade.clone(),technician:a.technician.clone(),personnel_id:a.rx_personnel_id,details:a.prescription.clone(),agreed_price:database::parse_price(&a.agreed_price)}}
pub(crate) fn current_prescription_started(a:&App)->bool{
    a.rx_personnel_id.is_some()||!a.agreed_price.is_empty()||!a.kind.is_empty()||!a.material.is_empty()||!a.teeth.is_empty()||!a.shade.is_empty()||!a.technician.is_empty()||
    !a.prescription.brand.is_empty()||!a.prescription.manufacturer.is_empty()||!a.prescription.translucency.is_empty()||!a.prescription.method.is_empty()||!a.prescription.instructions.is_empty()||!a.prescription.units.is_empty()||
    (!a.prescription.shade_system.is_empty()&&a.prescription.shade_system!="VITA Classical")
}
pub(super) fn reset_current_prescription(a:&mut App){a.agreed_price.clear();
    a.tooth_drag=None;a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();a.rx_personnel_id=None;a.prescription=Default::default();a.prescription.shade_system="VITA Classical".into();
    a.rx_custom_kind=false;a.rx_custom_material=false;a.rx_advanced=false;a.rx_units_open=false;a.rx_review=false;
}

