//! Direct prescription registration and FDI selection.
use super::{PrescriptionEditor,PrescriptionTask};
use crate::database;
use super::{App,Message,Page,refresh};
use crate::auth::Role;
use super::navigation::clear_case_selection;

pub(super) fn clear_rx(a:&mut App){a.rx.custom_commercial.clear();a.rx.external_reference=None;a.rx.cancel_confirm=false;a.rx.agreed_price.clear();a.rx.tooth_drag=None;a.rx.rx_units_open=false;a.rx.editor=PrescriptionEditor::Closed;a.rx.rx_advanced=false;a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();}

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

pub(crate) fn changed_commercial_prescription(a:&App)->Option<&database::Prosthesis>{
    a.rx.editor.edit_id().and_then(|id|a.production.prostheses.iter().find(|p|p.id==id)).filter(|p|p.kind!=a.rx.kind.trim()||p.material!=a.rx.material.trim()||crate::dental_catalogue::selected_teeth(&p.teeth)!=crate::dental_catalogue::selected_teeth(&a.rx.teeth))
}
pub(crate) fn commercial_prescription_changed(a:&App)->bool{changed_commercial_prescription(a).is_some()}
pub(crate) fn current_prescription(a:&App)->database::PrescriptionDraft{database::PrescriptionDraft{kind:a.rx.kind.clone(),material:a.rx.material.clone(),teeth:a.rx.teeth.clone(),shade:a.rx.shade.clone(),technician:a.rx.technician.clone(),personnel_id:a.rx.rx_personnel_id,details:a.rx.prescription.clone(),agreed_price:database::parse_price(&a.rx.agreed_price)}}
pub(crate) fn current_prescription_started(a:&App)->bool{
    a.rx.rx_personnel_id.is_some()||!a.rx.agreed_price.is_empty()||!a.rx.kind.is_empty()||!a.rx.material.is_empty()||!a.rx.teeth.is_empty()||!a.rx.shade.is_empty()||!a.rx.technician.is_empty()||
    !a.rx.prescription.line.is_empty()||!a.rx.prescription.series.is_empty()||!a.rx.prescription.structure.is_empty()||!a.rx.prescription.brand.is_empty()||!a.rx.prescription.manufacturer.is_empty()||!a.rx.prescription.translucency.is_empty()||!a.rx.prescription.method.is_empty()||!a.rx.prescription.instructions.is_empty()||!a.rx.prescription.units.is_empty()||
    (!a.rx.prescription.shade_system.is_empty()&&a.rx.prescription.shade_system!="VITA Classical")
}
pub(crate) fn current_prescription_valid(a:&App)->bool{
    current_prescription(a).valid()&&!a.rx.kind.trim().eq_ignore_ascii_case("Autre")&&!a.rx.material.trim().eq_ignore_ascii_case("Autre")&&(a.rx.agreed_price.trim().is_empty()||database::parse_price(&a.rx.agreed_price).is_some())
}
pub(crate) fn reception_dates_valid(a:&App)->bool{
    crate::order_tools::iso_date(&a.rx.received).is_some_and(|r|!r.is_empty()&&crate::order_tools::iso_date(&a.rx.due).is_some_and(|d|d.is_empty()||d>=r))
}
pub(crate) fn prescription_save_ready(a:&App)->bool{
    let admin=a.account.as_ref().is_some_and(|u|u.role==Role::Admin);
    let price_confirmed=changed_commercial_prescription(a).is_none()||(admin&&database::parse_price(&a.rx.agreed_price).is_some());
    price_confirmed&&if a.rx.editor.is_new_order(){
        current_prescription_valid(a)
        &&a.rx.dentist.is_some()&&crate::barcode::label_reference_valid(&a.rx.reference)&&reception_dates_valid(a)
    }else{current_prescription_valid(a)}
}
// Called after session, role and workspace authorization in the dispatcher.
pub(super) fn handle_prescription(a:&mut App,msg:Message,role:Role){
    let Some(db)=a.path.clone() else{return;};
    let p=db.as_path();
    if a.rx.cancel_confirm&&!matches!(&msg,Message::KeepEditingPrescription|Message::ConfirmCancelPrescription|Message::ToothDragEnd){return;}
    let material_before = matches!(&msg, Message::Kind(_) | Message::Material(_) | Message::SelectCatalogue(_)
        | Message::CustomKind | Message::CustomMaterial | Message::CustomKindText(_) | Message::CustomMaterialText(_))
        .then(|| a.rx.material.clone());
    match msg{
        Message::OpenPrescription(new_order)=>{if a.order_metadata_edit.is_some()||a.rx.editor.is_open(){return;}
            if new_order&&a.page!=Page::Orders{return;}
            if !new_order{
                let target=match a.page{Page::Orders if role!=Role::Technician=>a.inspected_order,Page::Production if role!=Role::Secretary=>a.production.order,_=>None};
                if !target.is_some_and(|id|a.orders.iter().any(|o|o.id==id&&o.total==0&&o.status!="cancelled"&&!a.billing.invoiced_order_ids.contains(&id))){a.message="Créez une nouvelle commande pour chaque prothèse indépendante.".into();return;}
            }
            if new_order{
                // Initialize fresh records at the moment the editor opens, never from a cached date.
                let (today,reference)=match (crate::order_tools::today(p),crate::order_tools::reference(p)){
                    (Ok(today),Ok(reference))=>(today,reference),
                    _=>{a.message="Impossible d’initialiser la nouvelle commande.".into();return;}
                };
                a.rx.received=today.clone();a.rx.due=today;a.rx.reference=reference;a.rx.patient_ref.clear();a.rx.notes.clear();a.rx.dentist=None;a.client_query.clear();
                a.inspected_order=None;a.inspected_prostheses.clear();a.documents.pdf=None;
                clear_case_selection(a);
            }
            clear_rx(a);a.message.clear();a.rx.editor=PrescriptionEditor::Editing(if new_order{PrescriptionTask::NewOrder}else{PrescriptionTask::AddProsthesis});a.rx.prescription.shade_system="VITA Classical".into();
        },
        Message::EditPrescription(id)=>{
            if a.page!=Page::Production||a.rx.editor.is_open(){return;}
            if let Some(item)=a.production.prostheses.iter().find(|x|x.id==id&&x.stage=="reception").cloned(){
                clear_rx(a);a.message.clear();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::EditProsthesis(id));a.rx.kind=item.kind;a.rx.material=item.material;a.rx.teeth=item.teeth;a.rx.shade=item.shade;a.rx.technician=item.technician;a.rx.rx_personnel_id=item.personnel_id;a.rx.prescription=item.details;
                a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);
                a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);
            }
        },
        Message::ToothRole(n,s)=>{if a.rx.editor.is_open()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n)&&crate::dental_catalogue::UNIT_ROLES.contains(&s.as_str()){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).role=s;}},
        Message::ToothShade(n,s)=>{if a.rx.editor.is_open()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).shade=s;}},
        Message::ToothNotes(n,s)=>{if a.rx.editor.is_open()&&crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n){a.rx.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).notes=s;}},
        Message::ClosePrescription=>{if a.rx.editor.is_open(){a.rx.cancel_confirm=true;}},
        Message::KeepEditingPrescription=>a.rx.cancel_confirm=false,
        Message::ConfirmCancelPrescription=>{
            if !matches!(a.page,Page::Orders|Page::Production)||!a.rx.editor.is_open()||!a.rx.cancel_confirm{return;}
            clear_rx(a);a.calendar=None;a.message="Saisie annulée.".into();
        },
        Message::ToggleRxUnits=>a.rx.rx_units_open=!a.rx.rx_units_open,
        Message::ToggleRxAdvanced=>a.rx.rx_advanced=!a.rx.rx_advanced,
        Message::CustomKind=>{if a.rx.editor.is_open()&&!a.rx.rx_custom_kind{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();a.rx.rx_custom_material=false;}},
        Message::CustomMaterial=>{if a.rx.editor.is_open()&&!a.rx.rx_custom_material{a.rx.rx_custom_material=true;a.rx.material.clear();}},
        Message::CustomKindText(s)=>{if a.rx.editor.is_open()&&a.rx.rx_custom_kind&&a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();a.rx.rx_custom_material=false;}},
        Message::CustomMaterialText(s)=>{if a.rx.editor.is_open()&&a.rx.rx_custom_material{a.rx.material=s;}},
        Message::SavePrescription=>{
            if !a.rx.editor.is_open()||a.rx.cancel_confirm||(a.rx.editor.is_new_order()&&a.page!=Page::Orders)||(!a.rx.editor.is_new_order()&&!matches!(a.page,Page::Orders|Page::Production)){return;}
            if !prescription_save_ready(a){a.message="Complétez la prescription avant enregistrement.".into();return;}
            if role==Role::Technician&&!a.rx.agreed_price.trim().is_empty(){a.message="Prix réservé au personnel administratif.".into();return;}
            let current=current_prescription(a);
            if (a.page==Page::Orders&&role==Role::Technician)||(a.page==Page::Production&&role==Role::Secretary)||(a.page==Page::Orders&&a.rx.editor.edit_id().is_some()){return;}
            let result=(||->rusqlite::Result<i64>{
                if a.rx.editor.is_new_order(){
                    let dentist=a.rx.dentist.ok_or(rusqlite::Error::InvalidQuery)?;
                    let due=crate::order_tools::iso_date(&a.rx.due).ok_or(rusqlite::Error::InvalidQuery)?;
                    if a.rx.reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
                    let received=crate::order_tools::iso_date(&a.rx.received).ok_or(rusqlite::Error::InvalidQuery)?;
                    database::register_order(p,&a.rx.reference,dentist,&received,&due,&a.rx.patient_ref,&a.rx.notes,std::slice::from_ref(&current))
                }else{
                    let order=(if a.page==Page::Orders{a.inspected_order}else{a.production.order}).ok_or(rusqlite::Error::InvalidQuery)?;
                    if let Some(id)=a.rx.editor.edit_id(){
                        let changed=commercial_prescription_changed(a);
                        let confirmed=if changed{
                            if role!=Role::Admin{return Err(rusqlite::Error::InvalidQuery);}
                            Some(database::parse_price(&a.rx.agreed_price).ok_or(rusqlite::Error::InvalidQuery)?)
                        }else{None};
                        database::edit_priced_prescription(p,order,id,&a.rx.kind,&a.rx.material,&a.rx.teeth,&a.rx.shade,&a.rx.prescription,&a.account.as_ref().unwrap().username,confirmed)?;
                    }
                    else{database::add_assigned_prescription(p,order,&current)?;}Ok(order)
                }
            })();
            match result{Ok(id)=>{
                let mut warning=String::new();
                if a.rx.editor.is_new_order(){if let Err(e)=crate::case_files::ensure(p,id,a.rx.reference.trim()){warning=format!(" | Dossier numérique : {e}");}a.rx.reference.clear();a.rx.due.clear();a.rx.notes.clear();a.rx.patient_ref.clear();a.rx.received.clear();}
                if a.rx.editor.edit_id().is_none(){if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Prescription enregistrée",&id.to_string()){warning.push_str(&format!(" | Journal : {e}"));}}
                let new_order=a.rx.editor.is_new_order();clear_rx(a);a.calendar=None;a.message=format!("{}{warning}",if new_order{"Commande créée."}else{"Prescription enregistrée."});if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}if a.page==Page::Orders{if new_order{a.search.clear();a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;}match database::load_prostheses(p,id){Ok(items)=>{a.inspected_order=Some(id);a.inspected_prostheses=items;a.inspected_step=None;a.inspected_history.clear();},Err(_)=>a.message.push_str(" | Détails à actualiser.")}}
            },Err(e)=>a.message=format!("Enregistrement impossible : {e}") }
        },
        Message::Kind(s)=>{if s=="Autre"{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();a.rx.rx_custom_material=false;}else{if a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();a.rx.rx_custom_material=false;}a.rx.rx_custom_kind=false;}}, Message::Material(s)=>{if s=="Autre"{a.rx.rx_custom_material=true;a.rx.material.clear();}else{a.rx.rx_custom_material=false;a.rx.material=s;}},
        Message::ShadeSystem(s)=>{a.rx.prescription.shade_system=s;a.rx.shade.clear();for unit in a.rx.prescription.units.values_mut(){unit.shade.clear();}},Message::MaterialBrand(s)=>a.rx.prescription.brand=s,Message::Manufacturer(s)=>{
            if a.rx.prescription.manufacturer!=s {
                a.rx.custom_commercial.remove("Marque");
                a.rx.custom_commercial.remove("Gamme");
                a.rx.custom_commercial.remove("Série / variante");
                a.rx.prescription.manufacturer=s;
                a.rx.prescription.brand.clear();
                a.rx.prescription.line.clear();
                a.rx.prescription.series.clear();
            }
        },
        Message::ProductRange(s)=>{
            if a.rx.prescription.line!=s {
                a.rx.custom_commercial.remove("Série / variante");
                a.rx.prescription.line=s;
                a.rx.prescription.series.clear();
            }
        },
        Message::CommercialChoice(field, value)=>{
            if !a.rx.editor.is_open(){return;}
            if value.is_none(){a.rx.custom_commercial.insert(field);}else{a.rx.custom_commercial.remove(field);}
            let value=value.unwrap_or_default();
            let action=match field {
                "Fabricant"=>Message::Manufacturer(value),
                "Marque"=>Message::MaterialBrand(value),
                "Gamme"=>Message::ProductRange(value),
                "Série / variante"=>Message::ProductSeries(value),
                "Structure"=>Message::MaterialStructure(value),
                "Translucidité"=>Message::Translucency(value),
                "Méthode"=>Message::ManufacturingMethod(value),
                _=>return,
            };
            handle_prescription(a,action,role);
        },
        Message::ProductSeries(s)=>a.rx.prescription.series=s,
        Message::MaterialStructure(s)=>a.rx.prescription.structure=s,
        Message::Translucency(s)=>a.rx.prescription.translucency=s,Message::ManufacturingMethod(s)=>a.rx.prescription.method=s,Message::PrescriptionInstructions(s)=>a.rx.prescription.instructions=s,
        Message::Teeth(s)=>{a.rx.teeth=s;a.rx.prescription.retain_teeth(&a.rx.teeth);},Message::Shade(s)=>a.rx.shade=s,
        Message::RxPersonnel(id)=>{if a.rx.editor.is_open()&&a.rx.editor.edit_id().is_none(){match id{None=>{a.rx.rx_personnel_id=None;a.rx.technician.clear();},Some(id)=>{if let Some(person)=a.personnel.iter().find(|p|p.id==id&&p.active){a.rx.rx_personnel_id=Some(id);a.rx.technician=person.name.clone();}}}}},
        Message::Technician(s)=>{a.rx.rx_personnel_id=None;a.rx.technician=s;},
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){a.rx.kind=c.kind.clone();a.rx.material=c.material.clone();a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);}},
        Message::ToothDragStart(n)=>{if a.rx.editor.is_open()&&crate::dental_catalogue::selected_teeth(&n.to_string()).contains(&n){let add=!crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n);a.rx.tooth_drag=Some((n,add));paint_teeth(a,&[n],add);}},
        Message::ToothDragEnter(n)=>{if a.rx.editor.is_open(){if let Some((last,add))=a.rx.tooth_drag{let range=drag_range(last,n);paint_teeth(a,&range,add);a.rx.tooth_drag=Some((n,add));}}},
        Message::SelectArch(lower)=>{if a.rx.editor.is_open(){a.rx.tooth_drag=None;let arch=if lower{LOWER}else{UPPER};paint_teeth(a,&arch,true);}},
        Message::ToothDragEnd=>a.rx.tooth_drag=None,
        Message::ClearTeeth=>{a.rx.tooth_drag=None;a.rx.teeth.clear();a.rx.prescription.units.clear();},
        Message::ToggleTooth(n)=>{
            if !a.rx.editor.is_open()||!crate::dental_catalogue::FDI_ARCHES.iter().flatten().any(|&tooth|tooth==n){return;}
            a.rx.tooth_drag=None;
            let mut selected=crate::dental_catalogue::selected_teeth(&a.rx.teeth);
            if !selected.insert(n){selected.remove(&n);a.rx.prescription.units.remove(&n);}
            a.rx.teeth=selected.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
        },
        _=>unreachable!("non-prescription event routed to prescription handler"),
    }
    if material_before.is_some_and(|old|old!=a.rx.material) {
        a.rx.custom_commercial.clear();
        let d=&mut a.rx.prescription;
        d.manufacturer.clear();
        d.brand.clear();
        d.line.clear();
        d.series.clear();
        d.structure.clear();
        d.translucency.clear();
    }
}

#[cfg(test)]
mod direct_order_tests{
    use super::*;
    #[test]fn first_prescription_is_required_for_direct_save(){
        let mut a=App::default();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.rx.reference="TEST".into();a.rx.dentist=Some(1);a.rx.received="01/01/2026".into();
        assert!(!prescription_save_ready(&a));
        a.rx.kind="Couronne".into();a.rx.material="Zircone".into();a.rx.teeth="26".into();a.rx.shade="A2".into();a.rx.prescription.shade_system="VITA Classical".into();
        assert!(prescription_save_ready(&a));
    }
}
