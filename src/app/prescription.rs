use super::{PrescriptionEditor,PrescriptionTask};
//! Prescription draft lifecycle and FDI selection.
use crate::database;
use super::App;

pub(super) fn clear_rx(a:&mut App){a.rx.agreed_price.clear();a.rx.rx_queue.clear();a.rx.tooth_drag=None;a.rx.rx_units_open=false;a.rx.editor=PrescriptionEditor::Closed;a.rx.rx_advanced=false;a.rx.editor.back();a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();}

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
        a.rx.saved_order_draft=Some(super::state::OrderDraft{received:a.rx.received.clone(),patient_ref:a.rx.patient_ref.clone(),agreed_price:a.rx.agreed_price.clone(),queue:a.rx.rx_queue.clone(),reference:a.rx.reference.clone(),due:a.rx.due.clone(),notes:a.rx.notes.clone(),dentist:a.rx.dentist,client_query:a.client_query.clone(),kind:a.rx.kind.clone(),material:a.rx.material.clone(),teeth:a.rx.teeth.clone(),shade:a.rx.shade.clone(),technician:a.rx.technician.clone(),rx_personnel_id:a.rx.rx_personnel_id,details:a.rx.prescription.clone(),custom_kind:a.rx.rx_custom_kind,custom_material:a.rx.rx_custom_material,advanced:a.rx.rx_advanced,units_open:a.rx.rx_units_open});
    }
}
pub(super) fn restore_order_draft(a:&mut App){
    if let Some(d)=a.rx.saved_order_draft.take(){
        a.rx.received=d.received;a.rx.patient_ref=d.patient_ref;a.rx.agreed_price=d.agreed_price;a.rx.rx_queue=d.queue;a.rx.reference=d.reference;a.rx.due=d.due;a.rx.notes=d.notes;a.rx.dentist=d.dentist;a.client_query=d.client_query;
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);a.rx.kind=d.kind;a.rx.material=d.material;a.rx.teeth=d.teeth;a.rx.shade=d.shade;a.rx.technician=d.technician;a.rx.rx_personnel_id=d.rx_personnel_id;a.rx.prescription=d.details;a.rx.rx_custom_kind=d.custom_kind;a.rx.rx_custom_material=d.custom_material;a.rx.rx_advanced=d.advanced;a.rx.rx_units_open=d.units_open;
    }
}

pub(crate) fn commercial_prescription_changed(a:&App)->bool{
    a.rx.editor.edit_id().and_then(|id|a.production.prostheses.iter().find(|p|p.id==id)).is_some_and(|p|p.kind!=a.rx.kind.trim()||p.material!=a.rx.material.trim()||crate::dental_catalogue::selected_teeth(&p.teeth)!=crate::dental_catalogue::selected_teeth(&a.rx.teeth))
}
pub(crate) fn current_prescription(a:&App)->database::PrescriptionDraft{database::PrescriptionDraft{kind:a.rx.kind.clone(),material:a.rx.material.clone(),teeth:a.rx.teeth.clone(),shade:a.rx.shade.clone(),technician:a.rx.technician.clone(),personnel_id:a.rx.rx_personnel_id,details:a.rx.prescription.clone(),agreed_price:database::parse_price(&a.rx.agreed_price)}}
pub(crate) fn current_prescription_started(a:&App)->bool{
    a.rx.rx_personnel_id.is_some()||!a.rx.agreed_price.is_empty()||!a.rx.kind.is_empty()||!a.rx.material.is_empty()||!a.rx.teeth.is_empty()||!a.rx.shade.is_empty()||!a.rx.technician.is_empty()||
    !a.rx.prescription.brand.is_empty()||!a.rx.prescription.manufacturer.is_empty()||!a.rx.prescription.translucency.is_empty()||!a.rx.prescription.method.is_empty()||!a.rx.prescription.instructions.is_empty()||!a.rx.prescription.units.is_empty()||
    (!a.rx.prescription.shade_system.is_empty()&&a.rx.prescription.shade_system!="VITA Classical")
}
pub(super) fn reset_current_prescription(a:&mut App){a.rx.agreed_price.clear();
    a.rx.tooth_drag=None;a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();a.rx.prescription.shade_system="VITA Classical".into();
    a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.rx_advanced=false;a.rx.rx_units_open=false;a.rx.editor.back();
}

