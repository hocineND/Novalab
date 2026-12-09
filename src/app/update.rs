use super::{PrescriptionEditor,PrescriptionTask};
use super::ProductionEditor;
use std::path::PathBuf;
use crate::{auth,auth::Role,database,appearance,backup,updates,invoice_pdf,date_valid,quantity};
use super::{App,Message,Page,refresh,start};
use super::permissions::{allowed,audit_action};
use iced::Task;
use super::pdf::*;
use super::documents::*;
use super::navigation::*;
use super::prescription::*;
use super::commercial::*;

pub(crate) fn update(a: &mut App, msg: Message) -> Task<Message> {
    if let Message::FocusTab(backwards) = msg {
        return if backwards { iced::widget::focus_previous() } else { iced::widget::focus_next() };
    }
    match msg {
        // Pane resizing and zoom are pure layout operations, not database writes.
        Message::PdfResize(split,ratio)=>{if let Some(v)=&mut a.documents.pdf{v.layout.resize(split,ratio.clamp(0.25,0.75));}return Task::none();},
        Message::PdfZoom(delta)=>{if let Some(v)=&mut a.documents.pdf{v.zoom_delta(delta);}return Task::none();},
        Message::PdfFit(width)=>{if let Some(v)=&mut a.documents.pdf{v.fit=if width{crate::pdf_viewer::Fit::Width}else{crate::pdf_viewer::Fit::Page};}return Task::none();},
        Message::CheckUpdates|Message::DownloadUpdate|Message::InstallUpdate=>{
            let Some((p,account))=a.path.clone().zip(a.account.as_ref()) else{return Task::none();};
            if !auth::current(&p,account.id).is_ok_and(|new|new.role==Role::Admin&&new.session_version==account.session_version)||a.update_busy{return Task::none();}
            match msg{
                Message::CheckUpdates=>{a.update_busy=true;a.update_available=None;a.update_downloaded=None;a.update_status="Recherche des mises à jour…".into();let dev=a.update_dev;let (tx,rx)=futures_channel::oneshot::channel();std::thread::spawn(move||{let _=tx.send(updates::check(dev));});return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Recherche interrompue.".into()))},Message::UpdatesChecked);},
                Message::DownloadUpdate=>{if let Some(release)=a.update_available.clone(){a.update_busy=true;a.update_status="Téléchargement et vérification…".into();let (tx,rx)=futures_channel::oneshot::channel();std::thread::spawn(move||{let _=tx.send(updates::download(&p,release));});return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Téléchargement interrompu.".into()))},Message::UpdateDownloaded);}},
                Message::InstallUpdate=>{if a.documents.case_job.is_some()||a.rx.editor.is_open()||a.rx.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.update_status="Terminez les imports et les brouillons avant l’installation.".into();return Task::none();}if let Some(download)=&a.update_downloaded{match updates::launch(&p,download){Ok(())=>return iced::exit(),Err(e)=>a.update_status=e,}}},
                _=>{}
            }
            return Task::none();
        },
        Message::UpdatesChecked(result)=>{a.update_busy=false;match result{Ok(Some(v))=>{a.update_status=format!("Build {} disponible",v.build);a.update_available=Some(v);},Ok(None)=>a.update_status="Aucune mise à jour disponible sur ce canal.".into(),Err(e)=>a.update_status=e}return Task::none();},
        Message::UpdateDownloaded(result)=>{a.update_busy=false;match result{Ok(v)=>{a.update_downloaded=Some(v);a.update_status="Téléchargement vérifié. Confirmez l’installation.".into();},Err(e)=>a.update_status=e}return Task::none();},
        Message::PickCaseFiles=>return start_case_job(a,None),
        Message::ImportCaseFile=>return start_case_job(a,Some(vec![PathBuf::from(a.documents.case_source.trim().trim_matches('"'))])),
        Message::DroppedCaseFile(path)=>{
            if a.documents.case_order.is_some() && matches!(a.page,Page::Orders|Page::Production){return start_case_job(a,Some(vec![path]));}
            return Task::none();
        },
        Message::CaseJobFinished(token,order,folder,result)=>{
            if a.documents.case_job!=Some(token){return Task::none();}
            a.documents.case_job=None;
            let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&allowed(new.role,&Message::ImportCaseFile)));
            if !authorized{*a=start();return Task::none();}
            if a.documents.case_order==Some(order)&&a.documents.case_folder==Some(folder){reload_case(a);}
            a.message=match result{
                Ok((0,errors)) if errors.is_empty()=>"Import annulé.".into(),
                Ok((n,errors))=>format!("{n} fichier(s) copié(s). {}",errors.join(" | ")),
                Err(e)=>e
            };
            return Task::none();
        },
        Message::PdfRendered(token,result)=>{
            if a.documents.pdf_render_job!=Some(token){return Task::none();}
            a.documents.pdf_render_job=None;
            if !pdf_session_valid(a){a.documents.pdf=None;return Task::none();}
            if let Some(v)=a.documents.pdf.as_mut().filter(|v|v.token==token){v.accept(result);}
        },
        Message::PdfIoDone(token,result)=>{
            if a.documents.pdf_io_job!=Some(token){return Task::none();}
            a.documents.pdf_io_job=None;
            if pdf_session_valid(a){let status=match result{Ok(s)=>s,Err(e)=>format!("PDF : {e}")};if let Some(v)=&mut a.documents.pdf{v.io_status=status.clone();}a.message=status;}
        },
        Message::PdfPrint|Message::PdfSave|Message::PdfShare|Message::PdfOpen=>{
            if !pdf_session_valid(a)||a.documents.pdf_io_job.is_some(){return Task::none();}
            let Some(v)=&a.documents.pdf else{return Task::none();};
            let path=v.path.clone();let actual=v.actual_size;let token=crate::pdf_viewer::next_token();
            let (tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-pdf-action".into()).spawn(move||{
                let result=match msg{Message::PdfPrint=>crate::pdf_viewer::print(&path,actual),Message::PdfSave=>crate::pdf_viewer::save_copy(&path,false),Message::PdfShare=>crate::pdf_viewer::save_copy(&path,true),_=>crate::pdf_viewer::open(&path)};
                let _=tx.send(result);
            });
            if let Err(e)=worker{a.message=e.to_string();return Task::none();}
            a.documents.pdf_io_job=Some(token);if let Some(v)=&mut a.documents.pdf{v.io_status="Opération PDF en cours…".into();}
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Opération PDF interrompue.".into()))},move|r|Message::PdfIoDone(token,r));
        },
        other=>update_state(a,other),
    }
    schedule_pdf(a)
}
pub(crate) fn update_state(a: &mut App, msg: Message) {
    match &msg {
        Message::ToggleNavigation=>{a.compact_nav=!a.compact_nav;return;},
        Message::LoginName(s)=>{a.login_name=s.clone();return;},
        Message::Password(s)=>{a.password=s.clone();return;},
        Message::Confirm(s)=>{a.confirm=s.clone();return;},
        Message::Logout=>{if a.rx.editor.is_open()||a.rx.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.message="Enregistrez ou annulez le brouillon avant de vous déconnecter.".into();return;}if a.update_busy{a.message="Mise à jour en cours.".into();return;}if a.documents.case_job.is_some(){a.message="Import en cours : attendez la fin de la copie.".into();return;}*a=start();return;},
        Message::Login=>{
            if a.account.is_some(){return;}
            if a.failed_until.is_some_and(|t|t>std::time::Instant::now()){a.message="Patientez quelques secondes avant de réessayer.".into();return;}
            let result=(||->Result<auth::Account,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                if a.setup {
                    if a.password!=a.confirm{return Err("Les mots de passe diffèrent.".into());}
                    auth::create(p,None,&a.login_name,&a.password,Role::Admin)?;
                    a.setup=false;
                }
                auth::login(p,&a.login_name,&a.password)
            })();
            a.password.clear();a.confirm.clear();
            match result{Ok(account)=>{if let Some(p)=&a.path {let _=database::audit(p,&account.username,"Connexion","");}a.account=Some(account);a.message="Connecté.".into();if let Err(e)=refresh(a){a.message=e.to_string();}if let Some(p)=&a.path{if let Err(e)=backup::daily(p){a.message=format!("Sauvegarde automatique impossible : {e}");}}},Err(e)=>{a.message=e;a.failed_until=Some(std::time::Instant::now()+std::time::Duration::from_secs(2));}}
            return;
        },
        _=>{}
    }
    let Some(id)=a.account.as_ref().map(|u|u.id) else{return;};
    let Some(p)=a.path.as_ref() else{return;};
    // Draft-only events never access or mutate persisted records. Recheck the
    // account against SQLite on every actual operation, including save.
    if matches!(&msg,Message::ToothDragEnd){a.rx.tooth_drag=None;return;}
    if matches!(&msg,Message::ToothDragEnter(_))&&a.rx.tooth_drag.is_none(){return;}
    let draft_only=a.rx.editor.is_open()&&matches!(&msg,Message::ToothDragStart(_)|Message::ToothDragEnter(_)|Message::SelectArch(_)|Message::Kind(_)|Message::Material(_)|Message::ShadeSystem(_)|Message::Shade(_)|Message::Teeth(_)|Message::ToggleTooth(_)|Message::ClearTeeth|Message::ToothRole(_,_)|Message::ToothShade(_,_)|Message::ToothNotes(_,_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Technician(_)|Message::CustomKind|Message::CustomMaterial|Message::ToggleRxAdvanced|Message::ToggleRxUnits|Message::Reference(_)|Message::Due(_)|Message::Notes(_)|Message::ClientQuery(_)|Message::Dentist(_)|Message::ShiftCalendar(_)|Message::CalendarDay(_)|Message::ReviewPrescription|Message::BackPrescription);
    let account=if draft_only{a.account.as_ref().unwrap().clone()}else{match auth::current(p,id){Ok(u)=>u,Err(_)=>{*a=start();a.message="Session fermée.".into();return;}}};
    if a.account.as_ref().is_some_and(|u|u.session_version!=account.session_version||u.role!=account.role){*a=start();a.message="Session expirée.".into();return;}
    let role=account.role;
    a.account=Some(account);
    if a.documents.case_job.is_some() && matches!(&msg,Message::RestoreBackup|Message::SavePassword){a.message="Import en cours : opération indisponible.".into();return;}
    if !allowed(role,&msg)||!super::permissions::page_allowed(role,a.page)||!super::permissions::workspace_allowed(a.page,&msg){a.message="Accès refusé pour cette opération.".into();return;}
    // Selected record checks apply equally to administrators and staff.
    let target=match &msg{
        Message::Advance(id,_)|Message::AssignStaff(id,_)|Message::SaveTrace(id,_)|Message::Approve(id)|Message::Rework(id,_,_)|Message::History(id)|Message::OpenCosting(id)=>Some(*id),
        _=>None,
    };
    if target.is_some_and(|id|!a.production.prostheses.iter().any(|p|p.id==id)){a.message="Sélectionnez la prothèse dans la commande ouverte.".into();return;}
    match msg {
        Message::PdfClose=>a.documents.pdf=None,
        Message::PdfExpand=>{if let Some(v)=&mut a.documents.pdf{v.expanded=!v.expanded;}},
        Message::PdfResize(split,ratio)=>{if let Some(v)=&mut a.documents.pdf{v.layout.resize(split,ratio.clamp(0.20,0.80));}},
        Message::PdfPage(delta)=>{if let Some(v)=&mut a.documents.pdf{v.page_delta(delta);}},
        Message::PdfZoom(delta)=>{if let Some(v)=&mut a.documents.pdf{v.zoom_delta(delta);}},
        Message::PdfFit(width)=>{if let Some(v)=&mut a.documents.pdf{v.fit=if width{crate::pdf_viewer::Fit::Width}else{crate::pdf_viewer::Fit::Page};}},
        Message::PdfActualSize(value)=>{if let Some(v)=&mut a.documents.pdf{v.actual_size=value;}},
        Message::ShowArchivedDentists=>a.show_archived_dentists=!a.show_archived_dentists,
        Message::InspectOrder(id)=>{
            if a.page!=Page::Orders||a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some(){return;}
            if !a.orders.iter().any(|o|o.id==id){return;}
            match database::load_prostheses(p,id){Ok(items)=>{if a.inspected_order!=Some(id){a.documents.pdf=None;}a.inspected_order=Some(id);a.inspected_prostheses=items;a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();},Err(e)=>a.message=e.to_string()}
        },
        Message::CloseOrderInspection=>{
            if a.documents.case_job.is_some(){a.message="Import en cours.".into();return;}
            a.documents.pdf=None;a.inspected_order=None;a.inspected_prostheses.clear();a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();
        },
        Message::ShowCancelledOrders=>{a.show_cancelled_orders=!a.show_cancelled_orders;a.inspected_order=None;a.inspected_prostheses.clear();},
        Message::RequestRecordAction(action)=>{
            if role!=Role::Admin{return;}
            let valid=match action{
                database::RecordAction::DeleteDentist(id)|database::RecordAction::ArchiveDentist(id)|database::RecordAction::RestoreDentist(id)=>a.page==Page::Dentists&&a.dentists.iter().any(|d|d.id==id),
                database::RecordAction::CancelOrder(id)|database::RecordAction::RecoverOrder(id)=>a.page==Page::Orders&&a.orders.iter().any(|o|o.id==id)&&!a.rx.editor.is_open()&&a.order_metadata_edit.is_none(),
                database::RecordAction::DeleteAgenda(id)=>a.page==Page::Agenda&&a.agenda.iter().any(|e|e.id==id),
                database::RecordAction::DeletePrescription(id)=>a.page==Page::Production&&a.production.prostheses.iter().any(|p|p.id==id)
            };
            if valid{a.record_action=Some(action);a.message.clear();}
        },
        Message::CancelRecordAction=>a.record_action=None,
        Message::ConfirmRecordAction=>{
            if role!=Role::Admin{return;}
            if let Some(action)=a.record_action.take(){
                match database::apply_record_action(p,action,&a.account.as_ref().unwrap().username){
                    Ok(())=>{
                        if matches!(action,database::RecordAction::DeleteDentist(_)|database::RecordAction::ArchiveDentist(_)){if a.rx.dentist==Some(action.id()){a.rx.dentist=None;}clear_dentist(a);}
                        if matches!(action,database::RecordAction::DeletePrescription(_)){a.production.history_id=None;a.production.close_editor();}
                        a.message="Opération enregistrée.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}
                    },
                    Err(e)=>a.message=format!("Opération refusée : dossier lié, historique existant ou état incompatible. {e}")
                }
            }
        },
        Message::EditOrderMetadata(id)=>{
            if a.page!=Page::Orders||a.rx.editor.is_open()||a.rx.saved_order_draft.is_some(){a.message="Terminez le brouillon en cours.".into();return;}
            if let Some(o)=a.orders.iter().find(|o|o.id==id).cloned(){
                a.order_metadata_edit=Some(id);a.rx.received=crate::order_tools::display_date(&o.received);a.rx.due=crate::order_tools::display_date(&o.due);a.rx.patient_ref=o.patient_ref;a.rx.notes=o.notes;a.calendar=None;
            }
        },
        Message::CancelOrderMetadata=>{a.order_metadata_edit=None;a.rx.received.clear();a.rx.due.clear();a.rx.patient_ref.clear();a.rx.notes.clear();a.calendar=None;},
        Message::SaveOrderMetadata=>{
            if a.page!=Page::Orders{return;}
            if let Some(id)=a.order_metadata_edit{
                let result=(||->rusqlite::Result<()>{let received=crate::order_tools::iso_date(&a.rx.received).ok_or(rusqlite::Error::InvalidQuery)?;let due=crate::order_tools::iso_date(&a.rx.due).ok_or(rusqlite::Error::InvalidQuery)?;database::edit_order_metadata(p,id,&received,&due,&a.rx.patient_ref,&a.rx.notes,&a.account.as_ref().unwrap().username)})();
                match result{Ok(())=>{a.order_metadata_edit=None;a.rx.received.clear();a.rx.due.clear();a.rx.patient_ref.clear();a.rx.notes.clear();a.calendar=None;a.message="Commande modifiée.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Modification impossible (commande livrée, facturée ou données invalides) : {e}")}
            }
        },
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
                if a.rx.received.is_empty(){a.rx.received=crate::order_tools::today(p).unwrap_or_default();}
                if a.rx.reference.is_empty(){a.rx.reference=crate::order_tools::reference(p).unwrap_or_default();}
                if a.rx.due.is_empty(){a.rx.due=crate::order_tools::today(p).unwrap_or_default();}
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
        Message::ClosePrescription=>{
            if a.rx.editor.is_new_order(){a.rx.saved_order_draft=None;a.rx.received.clear();a.rx.patient_ref.clear();a.rx.notes.clear();a.rx.reference.clear();a.rx.due.clear();a.rx.dentist=None;a.client_query.clear();}
            a.calendar=None;clear_rx(a);
        },
        Message::ToggleRxUnits=>a.rx.rx_units_open=!a.rx.rx_units_open,
        Message::ToggleRxAdvanced=>a.rx.rx_advanced=!a.rx.rx_advanced,
        Message::CustomKind=>{a.rx.rx_custom_kind=true;a.rx.kind.clear();a.rx.material.clear();},
        Message::CustomMaterial=>{a.rx.rx_custom_material=true;a.rx.material.clear();},
        Message::ReviewPrescription=>{if a.rx.editor.is_open()&&!a.rx.kind.trim().is_empty()&&!a.rx.material.trim().is_empty()&&database::fdi_valid(&a.rx.teeth)&&a.rx.prescription.valid(&a.rx.shade)&&a.rx.prescription.units_valid(&a.rx.teeth){a.rx.editor.review();}else{a.message="Vérifiez le type, le matériau, les dents et la teinte.".into();}},
        Message::BackPrescription=>a.rx.editor.back(),
        Message::QueuePrescription=>{
            if a.rx.editor.is_open()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&a.rx.rx_queue.len()<99{
                let item=current_prescription(a);
                if item.valid()&&(a.rx.agreed_price.trim().is_empty()||database::parse_price(&a.rx.agreed_price).is_some()){a.rx.rx_queue.push(item);reset_current_prescription(a);a.message="Prothèse ajoutée au brouillon.".into();}
                else{a.message="Complétez la prescription avant de l’ajouter.".into();}
            }
        },
        Message::RemoveQueuedPrescription(i)=>{if a.rx.editor.is_open()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&i<a.rx.rx_queue.len(){a.rx.rx_queue.remove(i);}},
        Message::EditQueuedPrescription(i)=>{
            if a.rx.editor.is_open()&&a.rx.editor.is_new_order()&&role!=Role::Technician&&i<a.rx.rx_queue.len(){
                if current_prescription_started(a){a.message="Ajoutez ou terminez la prescription actuelle avant de modifier une autre.".into();return;}
                let item=a.rx.rx_queue.remove(i);reset_current_prescription(a);
                a.rx.kind=item.kind;a.rx.material=item.material;a.rx.teeth=item.teeth;a.rx.shade=item.shade;a.rx.technician=item.technician;a.rx.rx_personnel_id=item.personnel_id;a.rx.prescription=item.details;a.rx.agreed_price=item.agreed_price.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default();
                a.rx.rx_custom_kind=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.rx.kind);
                a.rx.rx_custom_material=!a.catalog.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.rx.material);
            }
        },
        Message::SavePrescription=>{
            if !a.rx.editor.is_open()||(a.rx.editor.is_new_order()&&a.page!=Page::Orders)||(!a.rx.editor.is_new_order()&&a.page!=Page::Production){return;}
            if role==Role::Technician&&!a.rx.agreed_price.trim().is_empty(){a.message="Prix réservé au personnel administratif.".into();return;}
            let current=current_prescription(a);
            let mut items=a.rx.rx_queue.clone();
            if !a.rx.editor.is_new_order()||current_prescription_started(a){if !current.valid()||(!a.rx.agreed_price.trim().is_empty()&&database::parse_price(&a.rx.agreed_price).is_none()){a.message="Prescription incomplète.".into();return;}items.push(current);}
            if items.is_empty(){return;}
            if (a.rx.editor.is_new_order()&&role==Role::Technician)||(!a.rx.editor.is_new_order()&&role==Role::Secretary){return;}
            let result=(||->rusqlite::Result<i64>{
                if a.rx.editor.is_new_order(){
                    let dentist=a.rx.dentist.ok_or(rusqlite::Error::InvalidQuery)?;
                    let due=crate::order_tools::iso_date(&a.rx.due).ok_or(rusqlite::Error::InvalidQuery)?;
                    if a.rx.reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
                    let received=crate::order_tools::iso_date(&a.rx.received).ok_or(rusqlite::Error::InvalidQuery)?;
                    database::register_order(p,&a.rx.reference,dentist,&received,&due,&a.rx.patient_ref,&a.rx.notes,&items)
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
                if a.rx.editor.is_new_order(){if let Err(e)=crate::case_files::ensure(p,id,a.rx.reference.trim()){warning=format!(" | Dossier numérique : {e}");}a.rx.reference=crate::order_tools::reference(p).unwrap_or_default();a.rx.due=crate::order_tools::today(p).unwrap_or_default();a.rx.notes.clear();a.rx.patient_ref.clear();a.rx.received.clear();}
                if a.rx.editor.edit_id().is_none(){if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Prescription enregistrée",&id.to_string()){warning.push_str(&format!(" | Journal : {e}"));}}
                if a.rx.editor.is_new_order(){a.rx.saved_order_draft=None;}clear_rx(a);a.message=format!("Prescription enregistrée.{warning}");if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}
            },Err(e)=>a.message=format!("Enregistrement impossible : {e}") }
        },
        Message::BarcodeInput(s)=>a.barcode_input=s,
        Message::ScanOrder=>{if !can_leave_editor(a){return;}
            let reference=a.barcode_input.trim().to_string();
            if reference.is_empty(){a.message="Scannez ou saisissez une référence.".into();return;}
            match database::order_id_by_reference(p,&reference){
                Ok(order)=>{
                    if a.orders.iter().any(|o|o.id==order&&o.status=="cancelled"){a.message="Commande annulée : réactivation requise.".into();return;}
                    leave_workspace(a);
                    if role==Role::Secretary{a.page=Page::Orders;a.search=reference;a.inspected_order=Some(order);a.documents.case_order=Some(order);a.documents.case_folder=Some(crate::case_files::Folder::Scans);}
                    else{a.page=Page::Production;a.production.order=Some(order);}
                    a.barcode_input.clear();
                    match refresh(a){Ok(())=>{if role==Role::Secretary{reload_case(a);}else{a.production.revised_due=a.orders.iter().find(|o|o.id==order).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();}a.message="Commande retrouvée.".into();},Err(e)=>a.message=e.to_string()}
                },
                Err(rusqlite::Error::QueryReturnedNoRows)=>a.message="Aucune commande ne correspond à cette référence.".into(),
                Err(e)=>a.message=e.to_string()
            }
        },
        Message::ExportWorkOrder(order)=>{
            let result=(||->Result<std::path::PathBuf,String>{
                let o=database::load_orders(p).map_err(|e|e.to_string())?.into_iter().find(|o|o.id==order).ok_or("Commande introuvable")?;
                let items=database::load_prostheses(p,order).map_err(|e|e.to_string())?;
                let root=crate::case_files::ensure(p,order,&o.reference)?;
                crate::invoice_pdf::export_work_order(&root.join("01_Prescription"),&o,&items).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(path)=>{let status=format!("Bon de travail créé : {}",path.display());show_pdf(a,path);status},Err(e)=>format!("Export impossible : {e}")};
        },
        Message::ExportLabel(order)=>{
            let result=(||->Result<std::path::PathBuf,String>{let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;crate::barcode::export(p,order,&reference)})();
            a.message=match result{Ok(path)=>{let status=format!("Étiquette PDF créée : {} — imprimer à 100 %.",path.display());show_pdf(a,path);status},Err(e)=>e};
        },
        Message::ToggleCalendar(target)=>{
            if a.calendar.is_some_and(|c|c.target==target){a.calendar=None;}else{
                let value=match target{crate::calendar::Target::Reception=>&a.rx.received,crate::calendar::Target::Order=>&a.rx.due,crate::calendar::Target::Revision=>&a.production.revised_due,crate::calendar::Target::Agenda=>&a.agenda_date};
                a.calendar=crate::calendar::Calendar::from_date(target,value).or_else(||crate::order_tools::today(p).ok().and_then(|today|crate::calendar::Calendar::from_date(target,&today)));
            }
        },
        Message::ShiftCalendar(delta)=>{if let Some(c)=&mut a.calendar{c.shift(delta);}},
        Message::CalendarDay(day)=>{if let Some(c)=a.calendar{if let Some(date)=c.date(day){set_calendar_date(a,c.target,date);}}},
        Message::CalendarToday=>{if let Some(c)=a.calendar{if let Ok(date)=crate::order_tools::today(p){set_calendar_date(a,c.target,date);}}},
        Message::CloseCase=>{a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();},
        Message::CaseSource(s)=>a.documents.case_source=s,
        Message::BrowseCase(order,folder)=>{
            if !case_order_selected(a,order){return;}
            a.documents.case_order=Some(order);a.documents.case_folder=Some(folder);a.documents.case_entries.clear();a.documents.case_source.clear();
            reload_case(a);
        },
        Message::RefreshCase=>reload_case(a),
        Message::RevealCaseFile(name)=>{
            let result=(||->Result<Option<PathBuf>,String>{
                let order=a.documents.case_order.ok_or("Commande non sélectionnée")?;
                if !case_order_selected(a,order){return Err("Commande non sélectionnée".into());}
                let folder=a.documents.case_folder.ok_or("Catégorie non sélectionnée")?;
                let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;
                if name.to_lowercase().ends_with(".pdf"){return crate::case_files::pdf_path(p,order,&reference,folder,&name).map(Some);}
                crate::case_files::reveal(p,order,&reference,folder,&name).map(|_|None)
            })();
            match result{Ok(Some(path))=>show_pdf(a,path),Ok(None)=>{},Err(e)=>a.message=e}
        },
        Message::OpenCaseFolder(order,folder)=>{
            if !case_order_selected(a,order){return;}
            let result=(||->Result<(),String>{
                let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;
                crate::case_files::open(p,order,&reference,folder)
            })();
            a.message=match result{Ok(())=>"Dossier ouvert dans l’Explorateur.".into(),Err(e)=>format!("Impossible d’ouvrir le dossier : {e}")};
        },
        Message::ClientQuery(s)=>a.client_query=s,Message::CatalogueQuery(s)=>a.catalog.catalogue_query=s,
        Message::ToggleUpdateAdvanced=>{a.update_advanced=!a.update_advanced;if !a.update_advanced{a.update_token.clear();}},
        Message::UpdateToken(s)=>a.update_token=s,
        Message::StoreUpdateToken=>{a.update_status=match updates::store_token(&a.update_token){Ok(())=>{a.update_advanced=false;"Jeton enregistré dans le Gestionnaire d’identifiants Windows.".into()},Err(e)=>e};a.update_token.clear();},
        Message::ForgetUpdateToken=>{if !a.update_busy{a.update_status=match updates::forget_token(){Ok(())=>"Jeton supprimé.".into(),Err(e)=>e};a.update_available=None;a.update_downloaded=None;a.update_token.clear();}},
        Message::UpdateChannel(dev)=>{if !a.update_busy&&dev!=a.update_dev{match updates::save_channel(Some(p),dev){
            Ok(())=>{a.update_dev=dev;a.update_available=None;a.update_downloaded=None;a.update_status=if dev{"Canal développement enregistré."}else{"Canal stable enregistré."}.into();},
            Err(e)=>a.update_status=e,
        }}},
        Message::OpenReleases=>{a.message=match updates::open_releases(){Ok(())=>"Publications ouvertes dans le navigateur.".into(),Err(e)=>e};},
        Message::UpdateFile(s)=>a.update_file=s,Message::UpdateHash(s)=>a.update_hash=s,
        Message::VerifyUpdate=>{a.message=match updates::verify(std::path::Path::new(a.update_file.trim()),&a.update_hash){Ok(())=>"SHA-256 correspondant. Vérifiez aussi l’origine du fichier ; aucune installation automatique.".into(),Err(e)=>e};},
        Message::OldPassword(s)=>a.old_password=s,Message::ChangePassword(s)=>a.change_password=s,Message::ChangeConfirm(s)=>a.change_confirm=s,
        Message::SavePassword=>{
            let result=if a.change_password!=a.change_confirm{Err("Les mots de passe diffèrent.".into())}else{auth::change_password(a.path.as_ref().unwrap(),id,&a.old_password,&a.change_password)};
            a.old_password.clear();a.change_password.clear();a.change_confirm.clear();
            match result{Ok(())=>{*a=start();a.message="Mot de passe modifié. Reconnectez-vous.".into();},Err(e)=>a.message=e}
        },
        Message::DailyBackup(enabled)=>{
            let p=a.path.as_ref().unwrap();
            match database::set_daily_backup(p,enabled){Ok(())=>{a.daily_backup=enabled;a.message="Préférence enregistrée.".into();},Err(e)=>a.message=e.to_string()}
        },
        Message::AgendaTitle(s)=>a.agenda_title=s,Message::AgendaDate(s)=>a.agenda_date=s,Message::AgendaTime(s)=>a.agenda_time=s,
        Message::CatalogueTab(tab)=>{if a.page==Page::Catalogue&&tab<=2{a.catalog.catalogue_tab=tab;a.search.clear();a.catalog.tariff_history_target=None;clear_tariff(a);}},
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
        Message::IssuerField(field,value)=>{match field{0=>a.issuer.name=value,1=>a.issuer.address=value,2=>a.issuer.contact=value,3=>a.issuer.legal=value,_=>{}}},
        Message::OrganizationMode(value)=>{if role==Role::Admin&&a.page==Page::Settings{a.organization.automatic=value;}},
        Message::DefaultTechnician(id)=>{if role==Role::Admin&&a.page==Page::Settings&&a.personnel.iter().any(|v|v.id==id&&v.active){a.organization.default_person=Some(id);}},
        Message::SaveOrganization=>{
            if role!=Role::Admin||a.page!=Page::Settings{return;}
            match database::save_lab_organization(p,a.organization.automatic,a.organization.default_person){
                Ok(())=>{a.message="Organisation du laboratoire enregistrée.".into();},
                Err(e)=>a.message=format!("Sélectionner un technicien actif avant d’activer l’affectation automatique : {e}")
            }
        },
        Message::SaveIssuer=>{if a.page==Page::Settings&&role==Role::Admin{match database::save_invoice_identity(p,&a.issuer){Ok(())=>a.message="Identité du laboratoire enregistrée.".into(),Err(e)=>a.message=e.to_string()}}},
        Message::BackupSource(s)=>a.backup_source=s,
        Message::BackupConfirmation(s)=>a.backup_confirmation=s,
        Message::BackupPassword(s)=>a.backup_password=s,
        Message::BackupNow=>{
            let result=(||{let p=a.path.as_ref().ok_or("Base indisponible")?;backup::create(p,&backup::directory(p)?)})();
            a.message=match result{Ok(p)=>format!("Sauvegarde vérifiée : {}",p.display()),Err(e)=>format!("Échec : {e}")};
        },
        Message::RestoreBackup=>{
            if a.rx.editor.is_open()||a.rx.saved_order_draft.is_some()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some()||a.update_busy||a.documents.pdf_io_job.is_some(){
                a.message="Terminez les brouillons et les opérations en cours avant la restauration.".into();return;
            }
            let result=(||->Result<PathBuf,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                if a.backup_confirmation!="RESTAURER"{return Err("Saisissez RESTAURER pour confirmer.".into());}
                let u=a.account.as_ref().ok_or("Session indisponible")?;
                auth::login(p,&u.username,&a.backup_password)?;
                backup::restore(p,std::path::Path::new(a.backup_source.trim()),&backup::directory(p)?)
            })();
            a.backup_password.clear();a.backup_confirmation.clear();
            match result{Ok(p)=>{*a=start();a.message=format!("Base restaurée. Reconnectez-vous. Copie de sécurité : {}",p.display());},Err(e)=>a.message=format!("Restauration impossible : {e}")}
        },
        Message::NewName(s)=>a.new_name=s, Message::NewPassword(s)=>a.new_password=s, Message::NewRole(r)=>a.new_role=Some(r),
        Message::CreateAccount=>{
            let result=auth::create(a.path.as_ref().unwrap(),Some(id),&a.new_name,&a.new_password,a.new_role.unwrap_or(Role::Technician));
            a.new_password.clear();
            a.message=match result{Ok(())=>{a.new_name.clear();a.accounts=auth::list(a.path.as_ref().unwrap(),id).unwrap_or_default();"Compte créé.".into()},Err(e)=>e};
        },
        Message::AccountActive(target,active)=>{
            a.message=match auth::set_active(a.path.as_ref().unwrap(),id,target,active){Ok(())=>{a.accounts=auth::list(a.path.as_ref().unwrap(),id).unwrap_or_default();"Compte modifié.".into()},Err(e)=>e};
        },
        Message::Navigate(page)=>{
            if a.page==page{
                if page==Page::Orders&&!a.rx.editor.is_open()&&a.order_metadata_edit.is_none()&&a.documents.case_job.is_none(){restore_order_draft(a);}
                return;
            }
            if !can_leave_editor(a){return;}
            leave_workspace(a);a.page=page;
            if let Some(db)=a.path.as_ref(){
                if page==Page::Agenda&&a.agenda_date.is_empty(){a.agenda_date=crate::order_tools::today(db).unwrap_or_default();}
                if page==Page::Orders{
                    if a.rx.reference.is_empty(){a.rx.reference=crate::order_tools::reference(db).unwrap_or_default();}
                    if a.rx.due.is_empty(){a.rx.due=crate::order_tools::today(db).unwrap_or_default();}
                }
            }
            if page==Page::Orders{restore_order_draft(a);}
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::PriceDentist(id)=>{a.catalog.price_dentist=Some(id);a.catalog.custom_price.clear();a.catalog.tariff_reason.clear();}, Message::PriceItem(id)=>{a.catalog.price_item=Some(id);a.catalog.custom_price=a.catalog.price_dentist.and_then(|d|a.catalog.prices.iter().find(|p|p.dentist_id==d&&p.catalogue_id==id)).map(|p|price_input(Some(p.amount))).unwrap_or_default();a.catalog.tariff_reason.clear();}, Message::CustomPrice(s)=>a.catalog.custom_price=s,
        Message::ExpenseCategory(s)=>a.expense_category=s, Message::ExpenseDescription(s)=>a.expense_description=s, Message::ExpenseAmount(s)=>a.expense_amount=s, Message::ExpenseDate(s)=>a.expense_date=s,
        Message::FinanceMonth(s)=>{a.finance_month=s;},
        Message::StaffName(s)=>a.staff_name=s, Message::StaffSpecialty(s)=>a.staff_specialty=s,
        Message::StockName(s)=>a.inventory.stock_name=s, Message::StockUnit(s)=>a.inventory.stock_unit=s, Message::StockThreshold(s)=>a.inventory.stock_threshold=s,
        Message::LotBatch(s)=>a.inventory.lot_batch=s, Message::LotExpiry(s)=>a.inventory.lot_expiry=s, Message::StockQuantity(s)=>a.inventory.stock_quantity=s, Message::StockReason(s)=>a.inventory.stock_reason=s, Message::StockProsthesis(s)=>a.inventory.stock_prosthesis=s,
        Message::SelectStockItem(id)=>{a.inventory.stock_item=Some(id);a.inventory.stock_lot=None;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::SelectStockLot(id)=>{a.inventory.stock_lot=Some(id);a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::ExportInvoice(id)=>{
            if !matches!(a.page,Page::Orders|Page::Invoices|Page::Payments)||!a.billing.invoices.iter().any(|i|i.id==id){return;}
            let result=(||->Result<PathBuf,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                let invoice=database::load_invoices(p).map_err(|e|e.to_string())?.into_iter().find(|i|i.id==id).ok_or("Facture introuvable")?;
                let lines=database::invoice_document(p,id).map_err(|e|e.to_string())?;
                let base=p.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
                invoice_pdf::export(&base.join("exports"),&invoice,&lines).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(path)=>{let status=format!("PDF enregistré : {}",path.display());show_pdf(a,path);status},Err(e)=>format!("Export impossible : {e}")};
        },
        Message::InvoiceTab(tab)=>{
            if a.page==Page::Invoices&&tab<=3{a.billing.invoice_tab=tab;a.billing.invoice_id=None;a.billing.invoice_order=None;a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_number.clear();a.documents.pdf=None;}
        },
        Message::OpenCustomerAccount(id)=>{
            if a.page!=Page::Dentists||!a.billing.customer_balances.iter().any(|b|b.dentist_id==id){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.billing.payment_customer=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::SelectPaymentCustomer(id)=>{
            if a.page==Page::Payments&&a.billing.customer_balances.iter().any(|b|b.dentist_id==id){a.billing.payment_customer=Some(id);a.billing.invoice_id=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.billing.payment_method="Espèces".into();}
        },
        Message::FinanceTab(tab)=>{if a.page==Page::Statistics&&tab<=2{a.finance_tab=tab;a.profit_dentist=None;a.profit_order=None;}},
        Message::ProfitDentist(id)=>{a.profit_dentist=if a.profit_dentist==Some(id){None}else{Some(id)};a.profit_order=None;},
        Message::ProfitOrder(id)=>{a.profit_order=if a.profit_order==Some(id){None}else{Some(id)};},
        Message::InvoiceDiscount(v)=>a.billing.invoice_discount=v,
        Message::PreviewCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            a.billing.payment_preview.clear();
            if let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.billing.payment_amount)){
                match database::preview_payment(p,target,amount){Ok(v)=>a.billing.payment_preview=v,Err(e)=>a.message=format!("Répartition impossible : {e}")}
            }
        },
        Message::RecordCustomerPayment|Message::RecordPayment=>{
            if a.page!=Page::Payments{return;}
            let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.billing.payment_amount))else{a.message="Sélectionner un compte ou une facture et saisir un montant valide.".into();return;};
            if a.billing.payment_preview.is_empty(){a.message="Vérifier le règlement avant confirmation.".into();return;}
            match database::record_payment_checked(p,target,amount,&a.billing.payment_method,&a.billing.payment_reference,&a.account.as_ref().unwrap().username,&a.billing.payment_preview){
                Ok(())=>{a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.message="Règlement enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},
                Err(e)=>{a.billing.payment_preview.clear();a.message=format!("Règlement refusé : vérifier de nouveau la répartition. {e}");}
            }
        },
        Message::InvoiceOrder(id)=>{
            if a.page==Page::Invoices&&a.billing.invoice_candidates.iter().any(|c|c.order==id){
                a.billing.invoice_order=Some(id);a.billing.invoice_id=None;
            }
        },
        Message::ToggleInvoiceOrder(id)=>{
            if a.page!=Page::Invoices{return;}
            if a.billing.invoice_selection.contains(&id){a.billing.invoice_selection.retain(|v|*v!=id);a.billing.invoice_discount.clear();return;}
            let Some(c)=a.billing.invoice_candidates.iter().find(|c|c.order==id&&c.blocker.is_none())else{return;};
            if a.billing.invoice_selection.len()>=100{a.message="Maximum 100 commandes par facture.".into();return;}
            if a.billing.invoice_selection.iter().any(|id|!a.billing.invoice_candidates.iter().any(|v|v.order==*id&&v.dentist==c.dentist&&v.blocker.is_none())){a.message="Sélectionner uniquement les commandes du même dentiste.".into();return;}
            a.billing.invoice_selection.push(id);a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_id=None;
        },
        Message::SelectInvoiceDentist(id)=>{
            if a.page!=Page::Invoices{return;}
            let selected:Vec<i64>=a.billing.invoice_candidates.iter().filter(|c|c.dentist==id&&c.blocker.is_none()).map(|c|c.order).collect();
            if selected.len()>100{a.message="Plus de 100 commandes : sélectionner manuellement.".into();return;}
            a.billing.invoice_selection=selected;a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_id=None;
        },
        Message::ClearInvoiceSelection=>{
            a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();
        },
        Message::IssueInvoice=>{
            if a.page!=Page::Invoices{return;}
            let ids=a.billing.invoice_selection.clone();
            if ids.is_empty(){a.message="Sélectionner les commandes à facturer.".into();return;}
            let drafts:Option<Vec<_>>=ids.iter().map(|id|a.billing.invoice_candidates.iter().find(|c|c.order==*id).cloned()).collect();
            let Some(drafts)=drafts else{a.message="Sélection périmée : actualiser.".into();return;};
            let discount=if a.billing.invoice_discount.trim().is_empty(){Some(0)}else{database::parse_price(&a.billing.invoice_discount)};
            let Some(discount)=discount else{a.message="Remise invalide.".into();return;};
            match database::issue_discounted_invoice_group(p,&ids,&a.billing.invoice_number,Some(&drafts),discount){
                Ok(number)=>{a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.message=format!("Facture {number} créée.");if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Facture créée",&number){a.message.push_str(&format!(" | Journal : {e}"));}if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}else if let Some(i)=a.billing.invoices.iter().find(|i|i.number==number){a.billing.invoice_tab=1;a.billing.invoice_id=Some(i.id);if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}}},
                Err(e)=>a.message=format!("Facturation impossible : {e}")
            }
        },
        Message::InvoiceNumber(s)=>a.billing.invoice_number=s,
        Message::OpenInvoice(id)=>{if !matches!(a.page,Page::Invoices|Page::Payments|Page::Orders)||!a.billing.invoices.iter().any(|i|i.id==id){return;}let follow=a.page==Page::Invoices&&a.documents.pdf.is_some()&&a.billing.invoice_id!=Some(id);a.billing.invoice_selection.clear();a.billing.invoice_discount.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.billing.invoice_id=Some(id);a.billing.payment_customer=None;a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();a.billing.payment_method="Espèces".into();if let Err(e)=refresh(a){a.message=e.to_string();}else if follow{let result=a.path.as_ref().ok_or_else(||"Base indisponible.".to_owned()).and_then(|p|invoice_preview_path(p,id));match result{Ok(path)=>show_pdf(a,path),Err(e)=>{a.documents.pdf=None;a.message=format!("Aperçu impossible : {e}");}}}},
        Message::PaymentAmount(s)=>{a.billing.payment_amount=s;a.billing.payment_preview.clear();}, Message::PaymentMethod(s)=>{a.billing.payment_method=s;a.billing.payment_preview.clear();}, Message::PaymentReference(s)=>{a.billing.payment_reference=s;a.billing.payment_preview.clear();},
        Message::CloseTraceEditor=>{a.production.close_editor();},
        Message::LotCost(s)=>a.inventory.lot_cost=s,
        Message::SaveLotCost=>{if a.page!=Page::Stock||role!=Role::Admin{return;}if let (Some(lot),Some(rate))=(a.inventory.stock_lot,database::parse_price(&a.inventory.lot_cost)){match database::set_lot_cost(p,lot,rate,&a.account.as_ref().unwrap().username){Ok(())=>{a.inventory.lot_cost.clear();a.message="Coût du lot enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e.to_string()}}else{a.message="Saisir un coût unitaire valide.".into();}},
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
        Message::Filter(f)=>a.filter=f,
        Message::Refresh=>{if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::History(id)=>{a.production.history_id=if a.production.history_id==Some(id){None}else{Some(id)};if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::RevisedDue(s)=>a.production.revised_due=s,
        Message::Theme=>{a.dark=!a.dark;a.appearance_mode=if a.dark{"dark"}else{"light"}.into();if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}},
        Message::FirstName(s)=>a.first_name=s,Message::Practice(s)=>a.practice=s,Message::DentistEmail(s)=>a.email=s,Message::DentistPhone(s)=>a.phone=s,
        Message::EditDentist(id)=>{if let Some(d)=a.dentists.iter().find(|d|d.id==id){a.edit_dentist=Some(id);a.name=if d.last_name.is_empty(){d.name.clone()}else{d.last_name.clone()};a.first_name=d.first_name.clone();a.practice=d.practice.clone();a.email=d.email.clone();a.phone=d.phone.clone();}},
        Message::CancelDentistEdit=>clear_dentist(a),
        Message::GenerateReference=>{if let Ok(s)=crate::order_tools::reference(p){a.rx.reference=s;}},
        Message::AppearanceMode(mode)=>{if ["light","dark","auto"].contains(&mode.as_str()){a.appearance_mode=mode;a.dark=appearance::is_dark(&a.appearance_mode);if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Accent(accent)=>{if ["teal","blue","purple","green","slate"].contains(&accent.as_str()){a.accent=accent;if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Name(s)=>a.name=s, Message::Reference(s)=>a.rx.reference=s,
        Message::Due(s)=>a.rx.due=s, Message::Notes(s)=>a.rx.notes=s,
        Message::Received(s)=>a.rx.received=s,Message::PatientRef(s)=>a.rx.patient_ref=s,Message::AgreedPrice(s)=>a.rx.agreed_price=s,
        Message::Dentist(id)=>a.rx.dentist=Some(id),
        Message::Order(id)=>{
            if a.page==Page::Production&&a.production.order==Some(id){return;}
            if !matches!(a.page,Page::Orders|Page::Production|Page::Home)||!a.orders.iter().any(|o|o.id==id&&o.status!="cancelled"){a.message="Commande indisponible.".into();return;}
            if !can_leave_editor(a){return;}
            let due=a.orders.iter().find(|o|o.id==id).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();
            leave_workspace(a);a.production.order=Some(id);a.production.revised_due=due;a.page=Page::Production;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::Kind(s)=>{if a.rx.kind!=s{a.rx.kind=s;a.rx.material.clear();}}, Message::Material(s)=>a.rx.material=s,
        Message::ShadeSystem(s)=>{a.rx.prescription.shade_system=s;a.rx.shade.clear();for unit in a.rx.prescription.units.values_mut(){unit.shade.clear();}},Message::MaterialBrand(s)=>a.rx.prescription.brand=s,Message::Manufacturer(s)=>a.rx.prescription.manufacturer=s,Message::Translucency(s)=>a.rx.prescription.translucency=s,Message::ManufacturingMethod(s)=>a.rx.prescription.method=s,Message::PrescriptionInstructions(s)=>a.rx.prescription.instructions=s,
        Message::Teeth(s)=>{a.rx.teeth=s;a.rx.prescription.retain_teeth(&a.rx.teeth);},Message::Shade(s)=>a.rx.shade=s,
        Message::RxPersonnel(id)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&a.rx.editor.edit_id().is_none(){match id{None=>{a.rx.rx_personnel_id=None;a.rx.technician.clear();},Some(id)=>{if let Some(person)=a.personnel.iter().find(|p|p.id==id&&p.active){a.rx.rx_personnel_id=Some(id);a.rx.technician=person.name.clone();}}}}},
        Message::Technician(s)=>{a.rx.rx_personnel_id=None;a.rx.technician=s;},Message::Search(s)=>a.search=s,
        Message::WorkflowKind(s)=>{a.catalog.workflow_steps=a.catalog.workflows.iter().find(|w|w.kind==s).map(|w|w.steps.clone()).unwrap_or_else(database::standard);a.catalog.workflow_kind=s;},
        Message::WorkflowReset=>a.catalog.workflow_steps=database::standard(),
        Message::WorkflowToggle(s)=>{if database::OPTIONAL.iter().any(|(k,_)|*k==s){if a.catalog.workflow_steps.is_empty(){a.catalog.workflow_steps=database::standard();}if let Some(i)=a.catalog.workflow_steps.iter().position(|x|x==&s){if a.catalog.workflow_steps.len()>6{a.catalog.workflow_steps.remove(i);}}else{let i=a.catalog.workflow_steps.len()-3;a.catalog.workflow_steps.insert(i,s);}}},
        Message::WorkflowMove(i,up)=>{let n=a.catalog.workflow_steps.len();if i>=2&&i<n.saturating_sub(3){if up&&i>2{a.catalog.workflow_steps.swap(i,i-1);}else if !up&&i+1<n-3{a.catalog.workflow_steps.swap(i,i+1);}}},
        Message::ReferenceCategory(s)=>a.catalog.ref_category=s,Message::ReferenceLabel(s)=>a.catalog.ref_label=s,
        Message::EditReference(id)=>{if let Some(e)=a.catalog.dental_references.iter().find(|e|e.id==id){a.catalog.ref_edit=Some(id);a.catalog.ref_category=e.category.clone();a.catalog.ref_label=e.label.clone();}},
        Message::CancelReference=>{a.catalog.ref_edit=None;a.catalog.ref_label.clear();},
        Message::EditTariff(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){a.catalog.tariff_form=true;a.catalog.tariff_reason.clear();a.catalog.tariff_edit=Some(id);a.catalog.cat_kind=c.kind.clone();a.catalog.cat_material=c.material.clone();a.catalog.cat_price=price_input(Some(c.price_minor));a.catalog.tariff_per_element=c.per_element;a.catalog.tariff_material_cost=price_input(c.material_cost);a.catalog.tariff_labour_cost=price_input(c.labour_cost);a.catalog.tariff_fixed_cost=price_input(c.fixed_cost);}},
        Message::CancelTariff=>clear_tariff(a),
        Message::TariffUnit(v)=>a.catalog.tariff_per_element=v,Message::TariffMaterialCost(s)=>a.catalog.tariff_material_cost=s,Message::TariffLabourCost(s)=>a.catalog.tariff_labour_cost=s,Message::TariffFixedCost(s)=>a.catalog.tariff_fixed_cost=s,
        Message::CatKind(s)=>a.catalog.cat_kind=s, Message::CatMaterial(s)=>a.catalog.cat_material=s, Message::CatPrice(s)=>a.catalog.cat_price=s,
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalog.catalogue.iter().find(|c|c.id==id){a.rx.kind=c.kind.clone();a.rx.material=c.material.clone();}},
        Message::ToothDragStart(n)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing()&&crate::dental_catalogue::selected_teeth(&n.to_string()).contains(&n){let add=!crate::dental_catalogue::selected_teeth(&a.rx.teeth).contains(&n);a.rx.tooth_drag=Some((n,add));paint_teeth(a,&[n],add);}},
        Message::ToothDragEnter(n)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing(){if let Some((last,add))=a.rx.tooth_drag{let range=drag_range(last,n);paint_teeth(a,&range,add);a.rx.tooth_drag=Some((n,add));}}},
        Message::SelectArch(lower)=>{if a.rx.editor.is_open()&&!a.rx.editor.is_reviewing(){a.rx.tooth_drag=None;let arch=if lower{LOWER}else{UPPER};paint_teeth(a,&arch,true);}},
        Message::ToothDragEnd=>a.rx.tooth_drag=None,
        Message::ClearTeeth=>{a.rx.tooth_drag=None;a.rx.teeth.clear();a.rx.prescription.units.clear();},
        Message::ToggleTooth(n)=>{
            a.rx.prescription.units.remove(&n);
            let mut selected: std::collections::BTreeSet<u8>=a.rx.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
            if !selected.insert(n){selected.remove(&n);}
            a.rx.teeth=selected.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
        },
        action => {
            let Some(p)=a.path.clone() else {a.message="Base indisponible.".into();return;};
            let result=match &action {
                Message::AddAgenda if crate::order_tools::iso_date(&a.agenda_date).is_some_and(|d|!d.is_empty())=>database::add_agenda(&p,&a.agenda_title,&crate::order_tools::iso_date(&a.agenda_date).unwrap(),&a.agenda_time),
                Message::CompleteAgenda(id,done)=>database::complete_agenda(&p,*id,*done),
                Message::AddStaff=>database::add_personnel(&p,&a.staff_name,&a.staff_specialty),
                Message::StaffActive(id,active)=>database::set_personnel_active(&p,*id,*active),
                Message::AssignStaff(prosthesis,person)=>database::assign_personnel(&p,*prosthesis,*person),
                Message::AddStockItem if quantity(&a.inventory.stock_threshold).is_some()=>database::add_stock_item(&p,&a.inventory.stock_name,&a.inventory.stock_unit,quantity(&a.inventory.stock_threshold).unwrap()),
                Message::AddStockLot if a.inventory.stock_item.is_some() && date_valid(a.inventory.lot_expiry.trim())=>database::add_stock_lot(&p,a.inventory.stock_item.unwrap(),&a.inventory.lot_batch,&a.inventory.lot_expiry),
                Message::MoveStock(inbound) if a.inventory.stock_lot.is_some() && quantity(&a.inventory.stock_quantity).is_some() && (a.inventory.stock_prosthesis.trim().is_empty() || a.inventory.stock_prosthesis.trim().parse::<i64>().is_ok())=>{
                    let n=quantity(&a.inventory.stock_quantity).unwrap();
                    database::move_stock(&p,a.inventory.stock_lot.unwrap(),if *inbound{n}else{-n},&a.inventory.stock_reason,a.inventory.stock_prosthesis.trim().parse().ok())
                },
                Message::SavePrice if a.catalog.price_dentist.is_some() && a.catalog.price_item.is_some() && database::parse_price(&a.catalog.custom_price).is_some()=>database::change_client_price(&p,a.catalog.price_dentist.unwrap(),a.catalog.price_item.unwrap(),database::parse_price(&a.catalog.custom_price),&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                Message::RemovePrice(d,c)=>database::change_client_price(&p,*d,*c,None,&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                Message::AddExpense if date_valid(a.expense_date.trim()) && database::parse_price(&a.expense_amount).is_some()=>database::add_expense(&p,&a.expense_category,&a.expense_description,database::parse_price(&a.expense_amount).unwrap(),&a.expense_date),
                Message::MoneyMode(s)=>database::set_money_mode(&p,s),
                Message::AddDentist if !a.name.trim().is_empty()=>database::save_dentist(&p,a.edit_dentist,&a.name,&a.first_name,&a.practice,&a.email,&a.phone),
                Message::AddOrder if a.rx.rx_queue.is_empty()&&!current_prescription_started(a)&&!a.rx.reference.trim().is_empty() && a.rx.dentist.is_some() && crate::order_tools::iso_date(&a.rx.due).is_some()=>database::register_order(&p,&a.rx.reference,a.rx.dentist.unwrap(),&crate::order_tools::iso_date(&a.rx.received).unwrap_or_default(),&crate::order_tools::iso_date(&a.rx.due).unwrap(),&a.rx.patient_ref,&a.rx.notes,&[]).map(|_|()),
                Message::AddProsthesis if !a.rx.kind.trim().is_empty() && a.production.order.is_some() && database::fdi_valid(&a.rx.teeth)=>database::add_prescription(&p,a.production.order.unwrap(),&a.rx.kind,&a.rx.material,&a.rx.teeth,&a.rx.shade,&a.rx.technician,&a.rx.prescription),
                Message::SaveWorkflow=>database::save_template(&p,&a.catalog.workflow_kind,&a.catalog.workflow_steps),
                Message::SaveReference=>database::save_reference(&p,a.catalog.ref_edit,&a.catalog.ref_category,&a.catalog.ref_label),
                Message::ReferenceActive(id,active)=>database::set_reference_active(&p,*id,*active),
                Message::AddCatalogue if !a.catalog.cat_kind.trim().is_empty() && database::parse_price(&a.catalog.cat_price).is_some() && [&a.catalog.tariff_material_cost,&a.catalog.tariff_labour_cost,&a.catalog.tariff_fixed_cost].iter().all(|s|s.trim().is_empty()||database::parse_price(s).is_some())=>database::save_tariff_audited(&p,a.catalog.tariff_edit,&a.catalog.cat_kind,&a.catalog.cat_material,database::parse_price(&a.catalog.cat_price).unwrap(),a.catalog.tariff_per_element,database::parse_price(&a.catalog.tariff_material_cost),database::parse_price(&a.catalog.tariff_labour_cost),database::parse_price(&a.catalog.tariff_fixed_cost),&a.account.as_ref().unwrap().username,&a.catalog.tariff_reason),
                Message::SaveDue if a.production.order.is_some() && crate::order_tools::iso_date(&a.production.revised_due).is_some()=>database::revise_due(&p,a.production.order.unwrap(),&crate::order_tools::iso_date(&a.production.revised_due).unwrap()),
                Message::SaveTrace(id,stage) if a.production.editor==ProductionEditor::Trace(*id)=>database::save_trace(&p,*id,stage,&a.production.edit_batch,&a.production.edit_tech),
                Message::Approve(id) if a.production.editor==ProductionEditor::Quality(*id)=>database::quality_approve_checked(&p,*id,&a.catalog.dental_references,&a.production.inspection_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Rework(id,from,to) if a.production.editor==ProductionEditor::Rework(*id)&&a.production.rework_target.as_ref()==Some(to)=>database::rework_checked(&p,*id,from,to,&a.catalog.dental_references,&a.production.retouch_checks,&a.production.reason,&a.account.as_ref().unwrap().username),
                Message::Advance(id,stage)=>database::advance(&p,*id,stage),
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            match result {
                Ok(())=>{
                    let folder_error=if matches!(&action,Message::AddOrder){
                        (||->Result<(),String>{
                            let order=database::order_id_by_reference(&p,&a.rx.reference).map_err(|e|e.to_string())?;
                            crate::case_files::ensure(&p,order,a.rx.reference.trim()).map(|_|())
                        })().err()
                    }else{None};
                    let audit_result=if let Some(u)=&a.account{database::audit(&p,&u.username,audit_action(&action),"")}else{Ok(())};
                    match action {Message::AddAgenda=>{a.agenda_title.clear();a.agenda_date=crate::order_tools::today(&p).unwrap_or_default();a.agenda_time.clear();a.calendar=None;},Message::AddStaff=>{a.staff_name.clear();a.staff_specialty.clear();},Message::AssignStaff(_,_)=>{a.production.close_editor();},Message::AddStockItem=>{a.inventory.stock_name.clear();a.inventory.stock_unit.clear();a.inventory.stock_threshold.clear();},Message::AddStockLot=>{a.inventory.lot_batch.clear();a.inventory.lot_expiry.clear();},Message::MoveStock(_)=>{a.inventory.stock_quantity.clear();a.inventory.stock_reason.clear();a.inventory.stock_prosthesis.clear();},Message::SavePrice|Message::RemovePrice(_,_)=>{a.catalog.custom_price.clear();a.catalog.tariff_reason.clear();},Message::AddExpense=>{a.expense_description.clear();a.expense_amount.clear();},Message::IssueInvoice=>{a.billing.invoice_order=None;a.billing.invoice_number.clear();},Message::RecordPayment=>{a.billing.payment_amount.clear();a.billing.payment_preview.clear();a.billing.payment_reference.clear();},Message::Approve(_)|Message::Rework(_,_,_)|Message::SaveTrace(_,_)=>{a.production.close_editor();},Message::SaveReference=>{a.catalog.ref_edit=None;a.catalog.ref_label.clear();},Message::AddCatalogue=>clear_tariff(a),Message::AddDentist=>clear_dentist(a),Message::AddOrder=>{a.rx.saved_order_draft=None;clear_rx(a);a.calendar=None;a.rx.reference=crate::order_tools::reference(&p).unwrap_or_default();a.rx.due=crate::order_tools::today(&p).unwrap_or_default();a.rx.notes.clear();a.rx.patient_ref.clear();a.rx.received.clear();},Message::AddProsthesis=>{a.rx.kind.clear();a.rx.material.clear();a.rx.teeth.clear();a.rx.shade.clear();a.rx.technician.clear();a.rx.rx_personnel_id=None;a.rx.prescription=Default::default();},_=>{}}
                    a.message=match refresh(a){Ok(())=>if let Err(e)=audit_result{format!("Enregistré, mais journal incomplet : {e}")}else{"Enregistré.".into()},Err(e)=>format!("Enregistré, mais actualisation impossible : {e}")};
                    if let Some(e)=folder_error{a.message.push_str(&format!(" | Dossier numérique non créé : {e}. Réessayez depuis la commande."));}
                },
                Err(e)=>a.message=format!("Erreur : {e}"),
            }
        }
    }
}

fn clear_dentist(a:&mut App){a.edit_dentist=None;a.name.clear();a.first_name.clear();a.practice.clear();a.email.clear();a.phone.clear();}

fn set_calendar_date(a:&mut App,target:crate::calendar::Target,date:String){match target{crate::calendar::Target::Reception=>a.rx.received=date,crate::calendar::Target::Order=>a.rx.due=date,crate::calendar::Target::Revision=>a.production.revised_due=date,crate::calendar::Target::Agenda=>a.agenda_date=date};a.calendar=None;}

