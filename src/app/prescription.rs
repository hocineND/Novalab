//! Direct prescription registration and FDI selection.
use super::{PrescriptionEditor,PrescriptionTask};
use crate::database;
use super::{App,Message,Page,refresh};
use crate::auth::Role;
use super::navigation::clear_case_selection;

pub(super) fn clear_rx(a:&mut App){a.rx.staged_files.clear();a.rx.file_picker=None;a.rx.custom_commercial.clear();a.rx.external_reference=None;a.rx.cancel_confirm=false;a.rx.agreed_price.clear();a.rx.tooth_drag=None;a.rx.rx_units_open=false;a.rx.editor=PrescriptionEditor::Closed;a.rx.rx_advanced=false;a.rx.rx_custom_kind=false;a.rx.rx_custom_material=false;a.rx.patient_id=None;a.rx.patient_search.clear();a.rx.new_patient_name.clear();a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();}

pub(super) fn stage_files(a:&mut App, paths:impl IntoIterator<Item=std::path::PathBuf>) {
    if a.page!=Page::Orders || !a.rx.editor.is_new_order() || a.rx.cancel_confirm {return;}
    for path in paths {
        if a.rx.staged_files.iter().any(|entry|entry.path==path){continue;}
        if a.rx.staged_files.len()>=crate::digital_storage::max_items(){
            a.message="Limite de 500 éléments par commande.".into();
            break;
        }
        a.rx.staged_files.push(crate::digital_storage::ImportEntry::new(path));
    }
}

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
fn dentaldb_prefill_values(row:&crate::integrations::dentaldb::TechnicalRow)->Option<(Option<String>,Option<String>,Option<u8>)>{
    if row.reference{return None;}
    let value=|s:&str|{let s=s.trim();(!s.is_empty()&&!s.eq_ignore_ascii_case("—")).then(||s.to_owned())};
    let tooth=row.position.parse::<u8>().ok().filter(|n|crate::dental_catalogue::FDI_ARCHES.iter().flatten().any(|candidate|candidate==n));
    Some((value(&row.work),value(&row.material),tooth))
}
fn dentaldb_catalogue_labels(bytes:&[u8],work:&str,material:&str)->Option<(String,String)>{
    let snapshot=crate::integrations::catalogue::inventory_mapping::imported_snapshot(bytes).ok()?;
    let catalogue=snapshot.catalogue();
    if catalogue.work_index.pair(&catalogue.material_index,work,material)!=crate::integrations::catalogue::PairEvidence::Declared{return None;}
    let work_label=crate::integrations::catalogue::labels::label(crate::integrations::catalogue::labels::Domain::Work,crate::integrations::catalogue::labels::Language::French,work);
    let material_label=crate::integrations::catalogue::labels::label(crate::integrations::catalogue::labels::Domain::Material,crate::integrations::catalogue::labels::Language::French,material);
    Some((work_label.text.to_owned(),material_label.text.to_owned()))
}
#[cfg(test)]mod drag_tests{use super::*;#[test]fn ranges(){assert_eq!(drag_range(13,22),vec![13,12,11,21,22]);assert_eq!(drag_range(34,42),vec![42,41,31,32,33,34]);assert_eq!(drag_range(11,31),vec![31]);assert!(drag_range(11,99).is_empty());}
#[test]fn dentaldb_prefill_keeps_raw_values_and_only_accepts_fdi_position(){
    let row=crate::integrations::dentaldb::TechnicalRow{position:"11".into(),work:"Couronne".into(),material:"Zircone".into(),shades:"A2".into(),reference:false};
    assert_eq!(dentaldb_prefill_values(&row),Some((Some("Couronne".into()),Some("Zircone".into()),Some(11))));
    let invalid=crate::integrations::dentaldb::TechnicalRow{position:"99".into(),work:"—".into(),material:String::new(),shades:String::new(),reference:false};
    assert_eq!(dentaldb_prefill_values(&invalid),Some((None,None,None)));
    let reference=crate::integrations::dentaldb::TechnicalRow{position:"11".into(),work:"HealthyTooth".into(),material:"Healthy".into(),shades:String::new(),reference:true};
    assert_eq!(dentaldb_prefill_values(&reference),None);
}
#[test]fn dentaldb_uses_glossary_labels_only_for_exact_declared_catalogue_pair(){
    let xml=br#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>ZI</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>AnatomicCrown</ShortName><MaterialList><Material Id="ZI"/></MaterialList></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    assert_eq!(dentaldb_catalogue_labels(xml,"AnatomicCrown","ZI"),Some(("Couronne anatomique".into(),"Zircone".into())));
    assert_eq!(dentaldb_catalogue_labels(xml,"AnatomicCrown","TI"),None);
}}

pub(crate) fn changed_commercial_prescription(a:&App)->Option<&database::Prosthesis>{
    a.rx.editor.edit_id().and_then(|id|{let items=if a.page==Page::Dossiers{&a.inspected_prostheses}else{&a.production.prostheses};items.iter().find(|p|p.id==id)}).filter(|p|p.kind!=a.rx.kind.trim()||p.material!=a.rx.material.trim()||crate::dental_catalogue::selected_teeth(&p.teeth)!=crate::dental_catalogue::selected_teeth(&a.rx.teeth))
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
    if a.rx.file_picker.is_some(){return false;}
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
                if !target.is_some_and(|id|a.orders.iter().any(|o|o.id==id&&o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&id))){a.message="La commande est terminée ou facturée ; impossible d’ajouter une prothèse.".into();return;}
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
        Message::PatientSearch(value)=>{if a.page==Page::Orders&&a.rx.editor.is_new_order()&&matches!(role,Role::Admin|Role::Secretary){a.rx.patient_search=value;a.rx.patient_id=None;a.rx.new_patient_name.clear();}},
        Message::SelectOrderPatient(id)=>{
            if a.page==Page::Orders&&a.rx.editor.is_new_order()&&matches!(role,Role::Admin|Role::Secretary)&&a.patients.iter().any(|p|p.id==id){
                a.rx.patient_id=Some(id);a.rx.patient_search.clear();a.rx.new_patient_name.clear();
            }
        },
        Message::CreateOrderPatient=>{
            if a.page==Page::Orders&&a.rx.editor.is_new_order()&&matches!(role,Role::Admin|Role::Secretary){
                let name=a.rx.patient_search.trim();
                if !name.is_empty()&&name.chars().count()<=200&&!name.chars().any(char::is_control){
                    a.rx.new_patient_name=name.to_owned();a.rx.patient_id=None;a.rx.patient_search.clear();
                }
            }
        },
        Message::ClearOrderPatient=>{
            if a.page==Page::Orders&&a.rx.editor.is_new_order()&&matches!(role,Role::Admin|Role::Secretary){
                let query=if !a.rx.new_patient_name.is_empty(){a.rx.new_patient_name.clone()}else{a.rx.patient_id.and_then(|id|a.patients.iter().find(|p|p.id==id).and_then(|p|p.name.clone())).unwrap_or_default()};
                a.rx.patient_id=None;a.rx.new_patient_name.clear();a.rx.patient_search=query;
            }
        },
        Message::DentalDbPrefill(index)=>{
            if a.page!=Page::Orders||!a.rx.editor.is_new_order(){return;}
            let Some(row)=a.rx.external_reference.as_ref().and_then(|source|source.rows.get(index)) else{return;};
            let Some((kind,material,tooth))=dentaldb_prefill_values(row) else{return;};
            let catalogue_labels=kind.as_deref().zip(material.as_deref()).and_then(|(work,material)|a.cad_mapping.review.as_ref().and_then(|review|dentaldb_catalogue_labels(review.bytes.as_slice(),work,material)));
            let mut catalogued=false;
            let mut copied=Vec::new();
            if a.rx.kind.trim().is_empty(){if let Some(value)=kind{
                a.rx.kind=catalogue_labels.as_ref().map(|(label,_)|label.clone()).unwrap_or(value);
                let values=database::merge_reference(&a.catalog.dental_references,"Type de restauration",&[]);
                a.rx.rx_custom_kind=!values.iter().any(|v|v.eq_ignore_ascii_case(&a.rx.kind));
                copied.push("type");
                catalogued=catalogue_labels.is_some();
            }}
            if a.rx.material.trim().is_empty(){if let Some(value)=material{
                a.rx.material=catalogue_labels.as_ref().map(|(_,label)|label.clone()).unwrap_or(value);
                let values=database::merge_reference(&a.catalog.dental_references,"Matériau",&[]);
                a.rx.rx_custom_material=!values.iter().any(|v|v.eq_ignore_ascii_case(&a.rx.material));
                copied.push("matériau");
                catalogued|=catalogue_labels.is_some();
            }}
            if a.rx.teeth.trim().is_empty(){if let Some(value)=tooth{
                a.rx.teeth=value.to_string();copied.push("position FDI");
            }}
            a.message=if copied.is_empty(){
                "Aucun champ vide compatible à compléter. Les données source restent inchangées.".into()
            }else{
                format!("{} copié(s) en saisie{}. Vérifiez-les avant l’enregistrement ; la teinte reste à confirmer.",copied.join(", "),if catalogued{" avec une paire déclarée dans le catalogue CAO relu — suggestion de libellé, pas validation clinique"}else{" depuis le dossier DentalDB"})
            };
        },
        Message::RepeatOrder(order,prosthesis)=>{
            if a.page!=Page::Orders || a.inspected_order!=Some(order) || a.rx.editor.is_open()
                || a.order_metadata_edit.is_some() || a.documents.case_job.is_some() {return;}
            let Some(source)=a.orders.iter().find(|o|o.id==order) else{return;};
            let dentist=source.dentist_id;
            if !a.dentists.iter().any(|d|d.id==dentist&&d.active){a.message="Le dentiste de cette commande est archivé.".into();return;}
            let Some(item)=database::load_prostheses(p,order).ok().and_then(|items|items.into_iter().find(|item|item.id==prosthesis)) else{
                a.message="Prescription source indisponible.".into();return;
            };
            let patient=source.patient_ref.clone();let patient_id=source.patient_id;
            handle_prescription(a,Message::OpenPrescription(true),role);
            if !a.rx.editor.is_new_order(){return;}
            a.rx.dentist=Some(dentist);
            a.rx.patient_ref=patient;a.rx.patient_id=patient_id;
            a.rx.kind=item.kind;
            a.rx.material=item.material;
            a.rx.teeth=item.teeth;
            a.rx.shade=item.shade;
            a.rx.prescription=item.details;
            a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);
            a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);
            a.message="Vérifiez la prescription reprise, le délai et le prix avant d’enregistrer.".into();
        },
        Message::EditPrescription(id)=>{
            if a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some(){return;}
            let items=match a.page{
                Page::Production if role!=Role::Secretary=>&a.production.prostheses,
                Page::Dossiers if role==Role::Admin&&a.inspected_order.is_some_and(|order|a.orders.iter().any(|o|o.id==order&&o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&order)))=>&a.inspected_prostheses,
                _=>return,
            };
            if let Some(item)=items.iter().find(|x|x.id==id&&x.stage=="reception").cloned(){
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
            if !matches!(a.page,Page::Dossiers|Page::Orders|Page::Production)||!a.rx.editor.is_open()||!a.rx.cancel_confirm{return;}
            clear_rx(a);a.calendar=None;a.message="Saisie annulée.".into();
        },
        Message::ToggleRxUnits=>a.rx.rx_units_open=!a.rx.rx_units_open,
        Message::ToggleRxAdvanced=>a.rx.rx_advanced=!a.rx.rx_advanced,
        Message::CustomKind=>{if a.rx.editor.is_open()&&!a.rx.rx_custom_kind{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();a.rx.rx_custom_material=false;}},
        Message::CustomMaterial=>{if a.rx.editor.is_open()&&!a.rx.rx_custom_material{a.rx.rx_custom_material=true;a.rx.material.clear();}},
        Message::CustomKindText(s)=>{if a.rx.editor.is_open()&&a.rx.rx_custom_kind&&a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();a.rx.rx_custom_material=false;}},
        Message::CustomMaterialText(s)=>{if a.rx.editor.is_open()&&a.rx.rx_custom_material{a.rx.material=s;}},
        Message::SavePrescription=>{
            if !a.rx.editor.is_open()||a.rx.cancel_confirm||(a.rx.editor.is_new_order()&&a.page!=Page::Orders)||(!a.rx.editor.is_new_order()&&!matches!(a.page,Page::Dossiers|Page::Orders|Page::Production)){return;}
            if !prescription_save_ready(a){a.message="Complétez la prescription avant enregistrement.".into();return;}
            if a.rx.editor.is_new_order()&&(a.rx.patient_id.is_some()||!a.rx.new_patient_name.is_empty())&&!a.rx.patient_ref.trim().is_empty(){
                if let Some(dentist)=a.rx.dentist{
                    match database::patient_for_dentist_reference(p,dentist,&a.rx.patient_ref){
                        Ok(Some(existing)) if a.rx.patient_id!=Some(existing)=>{a.message="Cette référence est déjà associée à un autre patient pour ce dentiste. Vérifiez la référence ou choisissez le patient correspondant.".into();return;},
                        Err(e)=>{a.message=format!("Vérification de la référence impossible : {e}");return;},
                        _=>{}
                    }
                }
            }
            if role==Role::Technician&&!a.rx.agreed_price.trim().is_empty(){a.message="Prix réservé au personnel administratif.".into();return;}
            let current=current_prescription(a);
            if (a.page==Page::Orders&&role==Role::Technician)||(a.page==Page::Production&&role==Role::Secretary)||(a.page==Page::Orders&&a.rx.editor.edit_id().is_some())||(a.page==Page::Dossiers&&(role!=Role::Admin||a.rx.editor.edit_id().is_none())){return;}
            let result=(||->rusqlite::Result<i64>{
                if a.rx.editor.is_new_order(){
                    let dentist=a.rx.dentist.ok_or(rusqlite::Error::InvalidQuery)?;
                    let due=crate::order_tools::iso_date(&a.rx.due).ok_or(rusqlite::Error::InvalidQuery)?;
                    if a.rx.reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
                    let received=crate::order_tools::iso_date(&a.rx.received).ok_or(rusqlite::Error::InvalidQuery)?;
                    database::register_order_with_patient(p,&a.rx.reference,dentist,&received,&due,&a.rx.patient_ref,a.rx.patient_id,(!a.rx.new_patient_name.is_empty()).then_some(a.rx.new_patient_name.as_str()),&a.rx.notes,std::slice::from_ref(&current),&a.account.as_ref().unwrap().username)
                }else{
                    let order=(if matches!(a.page,Page::Orders|Page::Dossiers){a.inspected_order}else{a.production.order}).ok_or(rusqlite::Error::InvalidQuery)?;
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
                if a.rx.editor.is_new_order(){
                    if !a.rx.staged_files.is_empty(){
                        let reference=a.rx.reference.trim().to_owned();
                        a.digital_drop_order=Some((id,reference.clone()));a.digital_drop_inbox=false;a.digital_target_query=reference.clone();a.digital_error.clear();
                        if let Some(account)=a.account.as_ref(){match database::asset_targets(p,account,&reference){Ok(rows)=>{let candidates:Vec<_>=rows.iter().filter(|target|target.order==id).cloned().collect();if candidates.len()==1{a.digital_target=candidates.into_iter().next();}a.digital_targets=rows;if a.digital_target.is_none(){a.digital_error="Vérifiez la prothèse à associer avant l’import.".into();}},Err(error)=>{a.digital_target=None;a.digital_targets.clear();a.digital_error=error;}}}
                        a.digital_drop=std::mem::take(&mut a.rx.staged_files);
                        a.inspected_order=Some(id);
                    }
                    if let Err(e)=crate::case_files::ensure(p,id,a.rx.reference.trim()){warning=format!(" | Dossier numérique : {e}");}a.rx.reference.clear();a.rx.due.clear();a.rx.notes.clear();a.rx.patient_ref.clear();a.rx.received.clear();}
                if a.rx.editor.edit_id().is_none(){if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Prescription enregistrée",&id.to_string()){warning.push_str(&format!(" | Journal : {e}"));}}
                let new_order=a.rx.editor.is_new_order();clear_rx(a);a.calendar=None;a.message=format!("{}{warning}",if new_order{"Commande créée."}else{"Prescription enregistrée."});if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}if matches!(a.page,Page::Orders|Page::Dossiers){if new_order{a.search.clear();a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;}match database::load_prostheses(p,id){Ok(items)=>{a.inspected_order=Some(id);a.inspected_prostheses=items;a.inspected_step=None;a.inspected_history.clear();},Err(_)=>a.message.push_str(" | Détails à actualiser.")}}
            },Err(e)=>a.message=format!("Enregistrement impossible : {e}") }
        },
        Message::Kind(s)=>{
            if s=="Autre"{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();a.rx.rx_custom_material=false;}
            else{if a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();a.rx.rx_custom_material=false;}a.rx.rx_custom_kind=false;}
        },
        Message::Material(s)=>{
            if s=="Autre"{a.rx.rx_custom_material=true;a.rx.material.clear();}
            else{a.rx.rx_custom_material=false;a.rx.material=s;}
        },
        Message::ApplyZirconiaPreference(save_default)=>{
            if !a.rx.editor.is_open()||a.rx.editor.edit_id().is_some()||a.rx.material!="Zircone"{return;}
            if save_default{
                if role!=Role::Admin{return;}
                let Some(actor)=a.account.as_ref()else{return;};
                if let Err(e)=database::set_zirconia_preference(p,"seed-195",actor){a.message=format!("Préférence non enregistrée : {e}");return;}
                match database::reference_entries(p){Ok(rows)=>a.catalog.dental_references=rows,Err(e)=>{a.message=e.to_string();return;}}
            }
            if let Some(t)=database::preferred_zirconia(&a.catalog.dental_references).or_else(||crate::product_templates::get("seed-195")){
                apply_zirconia_product(a,t);
                a.message=if save_default{"Zircone par défaut enregistrée pour le laboratoire.".into()}else{"Produit proposé pour cette prescription. Vérifiez-le avant enregistrement.".into()};
            }
        },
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
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){if a.rx.material!=c.material{a.rx.prescription.manufacturer.clear();a.rx.prescription.brand.clear();a.rx.prescription.line.clear();a.rx.prescription.series.clear();}a.rx.kind=c.kind.clone();a.rx.material=c.material.clone();a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);}},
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
        reset_material_details(a);
    }
}
/// Apply only an explicitly configured laboratory preference to a new
/// prescription. Never overwrite an existing saved or repeated prescription.
fn reset_material_details(a:&mut App){
    a.rx.custom_commercial.clear();
    let d=&mut a.rx.prescription;
    d.manufacturer.clear();d.brand.clear();d.line.clear();d.series.clear();
    d.structure.clear();d.translucency.clear();d.method.clear();
    if a.rx.editor.is_open()&&a.rx.editor.edit_id().is_none()&&a.rx.material=="Zircone"{
        if let Some(t)=database::preferred_zirconia(&a.catalog.dental_references){apply_zirconia_product(a,t);}
    }
}
fn apply_zirconia_product(a:&mut App,t:&crate::product_templates::Template){
    let identity=t.identity();
    if identity.material!="Zircone"{return;}
    for key in ["Fabricant","Marque","Gamme","Série / variante"]{a.rx.custom_commercial.remove(key);}
    let d=&mut a.rx.prescription;
    d.manufacturer=identity.manufacturer.into();d.brand=t.brand.into();
    d.line=identity.line.into();d.series=identity.series.into();
    // Suggest milling only if no method has been entered by the operator.
    if t.key=="seed-195"&&d.method.is_empty(){d.method="Usinage".into();}
}

#[cfg(test)]
mod direct_order_tests{
    use super::*;
    #[test]
    fn repeat_and_stage_until_explicit_save() {
        let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("novalab-reception-{}-{nonce}",std::process::id()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();
        let db=root.join("lab/data/novalab.db");
        database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",Role::Admin).unwrap();
        database::add_dentist(&db,"Dentiste test").unwrap();
        let dentist=database::load_dentists(&db).unwrap()[0].id;
        let draft=database::PrescriptionDraft{kind:"Bridge".into(),material:"Zircone".into(),teeth:"21 22 23".into(),
            agreed_price:Some(19000),..Default::default()};
        let source=database::register_order(&db,"SOURCE",dentist,"2026-01-03","","PAT-1","",&[draft]).unwrap();
        let job=database::load_prostheses(&db,source).unwrap()[0].id;
        let mut a=App::default();
        a.path=Some(db.clone());
        a.account=Some(crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap());
        a.page=Page::Orders;
        a.inspected_order=Some(source);
        refresh(&mut a).unwrap();
        handle_prescription(&mut a,Message::RepeatOrder(source,job),Role::Admin);
        assert!(a.rx.editor.is_new_order());
        assert_eq!(a.rx.patient_ref,"PAT-1");
        assert_eq!(a.rx.teeth,"21 22 23");
        assert!(a.rx.agreed_price.is_empty());
        assert_ne!(a.rx.reference,"SOURCE");
        let file=root.join("fixture.stl");
        stage_files(&mut a,[file.clone(),file.clone()]);
        assert_eq!(a.rx.staged_files.len(),1);
        assert_eq!(database::load_orders(&db).unwrap().len(),1);
        handle_prescription(&mut a,Message::SavePrescription,Role::Admin);
        let id=a.inspected_order.unwrap();
        assert_ne!(id,source);
        assert_eq!(a.digital_drop_order.as_ref().unwrap().0,id);
        assert_eq!(a.digital_drop[0].path,file);
        assert!(a.rx.staged_files.is_empty());
        handle_prescription(&mut a,Message::SavePrescription,Role::Admin);
        assert_eq!(database::load_orders(&db).unwrap().len(),2);
        drop(a);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn zirconia_preference_survives_reselection_and_clears_stale_method(){
        let mut a=App::default();a.path=Some(std::path::PathBuf::from("fixture.db"));
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.catalog.dental_references.push(database::ReferenceEntry{id:1,category:database::DEFAULT_ZIRCONIA_CATEGORY.into(),label:"seed-195".into(),active:true});
        a.rx.material="Métal".into();a.rx.prescription.method="Coulée".into();
        handle_prescription(&mut a,Message::Material("Zircone".into()),Role::Admin);
        assert_eq!(a.rx.prescription.series,"Bion");assert_eq!(a.rx.prescription.method,"Usinage");
        a.rx.prescription.method="CAO/FAO".into();
        handle_prescription(&mut a,Message::Material("Zircone".into()),Role::Admin);
        assert_eq!(a.rx.prescription.series,"Bion");assert_eq!(a.rx.prescription.method,"CAO/FAO");
        handle_prescription(&mut a,Message::Material("PMMA".into()),Role::Admin);
        assert!(a.rx.prescription.series.is_empty());assert!(a.rx.prescription.method.is_empty());
        a.catalog.dental_references.clear();
        handle_prescription(&mut a,Message::Material("Zircone".into()),Role::Admin);
        assert!(a.rx.prescription.series.is_empty());assert!(a.rx.prescription.method.is_empty());
    }
    #[test]fn explicit_zirconia_choice_preserves_manual_method(){
        let mut a=App::default();a.path=Some(std::path::PathBuf::from("fixture.db"));
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.rx.material="Zircone".into();a.rx.prescription.method="Coulée".into();
        handle_prescription(&mut a,Message::ApplyZirconiaPreference(false),Role::Secretary);
        assert_eq!(a.rx.prescription.series,"Bion");assert_eq!(a.rx.prescription.method,"Coulée");
        assert!(a.catalog.dental_references.is_empty());
    }
    #[test]fn first_prescription_is_required_for_direct_save(){
        let mut a=App::default();a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.rx.reference="TEST".into();a.rx.dentist=Some(1);a.rx.received="01/01/2026".into();
        assert!(!prescription_save_ready(&a));
        a.rx.kind="Couronne".into();a.rx.material="Zircone".into();a.rx.teeth="26".into();a.rx.shade="A2".into();a.rx.prescription.shade_system="VITA Classical".into();
        assert!(prescription_save_ready(&a));
    }
}
#[cfg(test)]
mod dentaldb_workflow_tests{
    use super::*;
    const XML:&[u8]=br#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>ZI</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>AnatomicCrown</ShortName><MaterialList><Material Id="ZI"/></MaterialList></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    fn app(work:&str,material:&str,position:&str)->App{
        let mut a=App::default();a.path=Some(std::path::PathBuf::from("novalab.db"));a.page=Page::Orders;
        a.rx.editor=PrescriptionEditor::Editing(PrescriptionTask::NewOrder);
        a.rx.external_reference=Some(crate::integrations::dentaldb::TechnicalReview{case_id:7,rows:vec![crate::integrations::dentaldb::TechnicalRow{position:position.into(),work:work.into(),material:material.into(),shades:"A2".into(),reference:false}],truncated:false});
        a.cad_mapping.review=Some(crate::integrations::catalogue::inventory_mapping::CatalogueReview{bytes:std::sync::Arc::new(XML.to_vec()),name:"Reviewed fixture".into(),digest:"0123456789abcdef".repeat(4),works:vec!["AnatomicCrown".into()],materials:vec![("AnatomicCrown".into(),"ZI".into())]});
        a
    }
    #[test]fn explicit_dentaldb_action_prefills_reviewed_blank_fields_only(){
        let mut a=app("AnatomicCrown","ZI","11");
        handle_prescription(&mut a,Message::DentalDbPrefill(0),Role::Admin);
        assert_eq!(a.rx.kind,"Couronne anatomique");assert_eq!(a.rx.material,"Zircone");assert_eq!(a.rx.teeth,"11");
        assert!(a.rx.shade.is_empty());assert!(a.rx.dentist.is_none());assert!(a.rx.patient_ref.is_empty());
        assert!(a.message.contains("paire déclarée"));
        a.rx.kind="Type choisi par l’opérateur".into();a.rx.teeth="21".into();
        handle_prescription(&mut a,Message::DentalDbPrefill(0),Role::Admin);
        assert_eq!(a.rx.kind,"Type choisi par l’opérateur");assert_eq!(a.rx.teeth,"21");
    }
    #[test]fn undeclared_catalogue_pair_keeps_source_codes_as_editable_values(){
        let mut a=app("AnatomicCrown","NOT_DECLARED","11");
        handle_prescription(&mut a,Message::DentalDbPrefill(0),Role::Admin);
        assert_eq!(a.rx.kind,"AnatomicCrown");assert_eq!(a.rx.material,"NOT_DECLARED");
        assert!(a.rx.rx_custom_kind&&a.rx.rx_custom_material);assert!(!a.message.contains("paire déclarée"));
    }
}
