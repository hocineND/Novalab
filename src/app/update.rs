use std::path::PathBuf;
use crate::{auth,auth::Role,database,appearance,backup,updates,invoice_pdf,date_valid,quantity};
use super::{App,Message,Page,refresh,start};
use super::permissions::{allowed,audit_action};
use iced::Task;

pub(crate) fn update(a: &mut App, msg: Message) -> Task<Message> {
    if let Message::FocusTab(backwards) = msg {
        return if backwards { iced::widget::focus_previous() } else { iced::widget::focus_next() };
    }
    match msg {
        // Pane resizing and zoom are pure layout operations, not database writes.
        Message::PdfResize(split,ratio)=>{if let Some(v)=&mut a.pdf{v.layout.resize(split,ratio.clamp(0.25,0.75));}return Task::none();},
        Message::PdfZoom(delta)=>{if let Some(v)=&mut a.pdf{v.zoom_delta(delta);}return Task::none();},
        Message::PdfFit(width)=>{if let Some(v)=&mut a.pdf{v.fit=if width{crate::pdf_viewer::Fit::Width}else{crate::pdf_viewer::Fit::Page};}return Task::none();},
        Message::CheckUpdates|Message::DownloadUpdate|Message::InstallUpdate=>{
            let Some((p,account))=a.path.clone().zip(a.account.as_ref()) else{return Task::none();};
            if !auth::current(&p,account.id).is_ok_and(|new|new.role==Role::Admin&&new.session_version==account.session_version)||a.update_busy{return Task::none();}
            match msg{
                Message::CheckUpdates=>{a.update_busy=true;a.update_available=None;a.update_downloaded=None;a.update_status="Recherche des mises à jour…".into();let dev=a.update_dev;let (tx,rx)=futures_channel::oneshot::channel();std::thread::spawn(move||{let _=tx.send(updates::check(dev));});return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Recherche interrompue.".into()))},Message::UpdatesChecked);},
                Message::DownloadUpdate=>{if let Some(release)=a.update_available.clone(){a.update_busy=true;a.update_status="Téléchargement et vérification…".into();let (tx,rx)=futures_channel::oneshot::channel();std::thread::spawn(move||{let _=tx.send(updates::download(&p,release));});return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Téléchargement interrompu.".into()))},Message::UpdateDownloaded);}},
                Message::InstallUpdate=>{if a.case_job.is_some()||a.rx_open||a.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.update_status="Terminez les imports et les brouillons avant l’installation.".into();return Task::none();}if let Some(download)=&a.update_downloaded{match updates::launch(&p,download){Ok(())=>return iced::exit(),Err(e)=>a.update_status=e,}}},
                _=>{}
            }
            return Task::none();
        },
        Message::UpdatesChecked(result)=>{a.update_busy=false;match result{Ok(Some(v))=>{a.update_status=format!("Build {} disponible",v.build);a.update_available=Some(v);},Ok(None)=>a.update_status="Aucune mise à jour disponible sur ce canal.".into(),Err(e)=>a.update_status=e}return Task::none();},
        Message::UpdateDownloaded(result)=>{a.update_busy=false;match result{Ok(v)=>{a.update_downloaded=Some(v);a.update_status="Téléchargement vérifié. Confirmez l’installation.".into();},Err(e)=>a.update_status=e}return Task::none();},
        Message::PickCaseFiles=>return start_case_job(a,None),
        Message::ImportCaseFile=>return start_case_job(a,Some(vec![PathBuf::from(a.case_source.trim().trim_matches('"'))])),
        Message::DroppedCaseFile(path)=>{
            if a.case_order.is_some() && matches!(a.page,Page::Orders|Page::Production){return start_case_job(a,Some(vec![path]));}
            return Task::none();
        },
        Message::CaseJobFinished(token,order,folder,result)=>{
            if a.case_job!=Some(token){return Task::none();}
            a.case_job=None;
            let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&allowed(new.role,&Message::ImportCaseFile)));
            if !authorized{*a=start();return Task::none();}
            if a.case_order==Some(order)&&a.case_folder==Some(folder){reload_case(a);}
            a.message=match result{
                Ok((0,errors)) if errors.is_empty()=>"Import annulé.".into(),
                Ok((n,errors))=>format!("{n} fichier(s) copié(s). {}",errors.join(" | ")),
                Err(e)=>e
            };
            return Task::none();
        },
        Message::PdfRendered(token,result)=>{
            if a.pdf_render_job!=Some(token){return Task::none();}
            a.pdf_render_job=None;
            if !pdf_session_valid(a){a.pdf=None;return Task::none();}
            if let Some(v)=a.pdf.as_mut().filter(|v|v.token==token){v.accept(result);}
        },
        Message::PdfIoDone(token,result)=>{
            if a.pdf_io_job!=Some(token){return Task::none();}
            a.pdf_io_job=None;
            if pdf_session_valid(a){let status=match result{Ok(s)=>s,Err(e)=>format!("PDF : {e}")};if let Some(v)=&mut a.pdf{v.io_status=status.clone();}a.message=status;}
        },
        Message::PdfPrint|Message::PdfSave|Message::PdfShare|Message::PdfOpen=>{
            if !pdf_session_valid(a)||a.pdf_io_job.is_some(){return Task::none();}
            let Some(v)=&a.pdf else{return Task::none();};
            let path=v.path.clone();let actual=v.actual_size;let token=crate::pdf_viewer::next_token();
            let (tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-pdf-action".into()).spawn(move||{
                let result=match msg{Message::PdfPrint=>crate::pdf_viewer::print(&path,actual),Message::PdfSave=>crate::pdf_viewer::save_copy(&path,false),Message::PdfShare=>crate::pdf_viewer::save_copy(&path,true),_=>crate::pdf_viewer::open(&path)};
                let _=tx.send(result);
            });
            if let Err(e)=worker{a.message=e.to_string();return Task::none();}
            a.pdf_io_job=Some(token);if let Some(v)=&mut a.pdf{v.io_status="Opération PDF en cours…".into();}
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Opération PDF interrompue.".into()))},move|r|Message::PdfIoDone(token,r));
        },
        other=>update_state(a,other),
    }
    schedule_pdf(a)
}
fn pdf_session_valid(a:&App)->bool{
    a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role&&super::permissions::page_allowed(new.role,a.page)))
}
fn invoice_preview_path(db:&std::path::Path,id:i64)->Result<PathBuf,String>{
    let invoice=database::load_invoices(db).map_err(|e|e.to_string())?.into_iter().find(|i|i.id==id).ok_or("Facture introuvable")?;
    let lines=database::invoice_document(db,id).map_err(|e|e.to_string())?;
    let base=db.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
    invoice_pdf::preview_export(&base.join("exports"),&invoice,&lines).map_err(|e|e.to_string())
}
fn show_pdf(a:&mut App,path:PathBuf){if let Some(v)=&mut a.pdf{v.replace(path);}else{a.pdf=Some(crate::pdf_viewer::Viewer::new(path));}}
fn schedule_pdf(a:&mut App)->Task<Message>{
    if a.pdf_render_job.is_some(){return Task::none();}
    let Some(v)=a.pdf.as_mut().filter(|v|v.pending)else{return Task::none();};
    let (path,page,token)=(v.path.clone(),v.page,v.token);v.pending=false;
    let (tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-pdf-render".into()).spawn(move||{let _=tx.send(crate::pdf_viewer::render(&path,page));});
    if let Err(e)=worker{v.accept(Err(e.to_string()));return Task::none();}
    a.pdf_render_job=Some(token);
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Rendu PDF interrompu.".into()))},move|r|Message::PdfRendered(token,r))
}
pub(crate) fn update_state(a: &mut App, msg: Message) {
    match &msg {
        Message::ToggleNavigation=>{a.compact_nav=!a.compact_nav;return;},
        Message::LoginName(s)=>{a.login_name=s.clone();return;},
        Message::Password(s)=>{a.password=s.clone();return;},
        Message::Confirm(s)=>{a.confirm=s.clone();return;},
        Message::Logout=>{if a.rx_open||a.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.message="Enregistrez ou annulez le brouillon avant de vous déconnecter.".into();return;}if a.update_busy{a.message="Mise à jour en cours.".into();return;}if a.case_job.is_some(){a.message="Import en cours : attendez la fin de la copie.".into();return;}*a=start();return;},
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
    if matches!(&msg,Message::ToothDragEnd){a.tooth_drag=None;return;}
    if matches!(&msg,Message::ToothDragEnter(_))&&a.tooth_drag.is_none(){return;}
    let draft_only=a.rx_open&&matches!(&msg,Message::ToothDragStart(_)|Message::ToothDragEnter(_)|Message::SelectArch(_)|Message::Kind(_)|Message::Material(_)|Message::ShadeSystem(_)|Message::Shade(_)|Message::Teeth(_)|Message::ToggleTooth(_)|Message::ClearTeeth|Message::ToothRole(_,_)|Message::ToothShade(_,_)|Message::ToothNotes(_,_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Technician(_)|Message::CustomKind|Message::CustomMaterial|Message::ToggleRxAdvanced|Message::ToggleRxUnits|Message::Reference(_)|Message::Due(_)|Message::Notes(_)|Message::ClientQuery(_)|Message::Dentist(_)|Message::ShiftCalendar(_)|Message::CalendarDay(_)|Message::ReviewPrescription|Message::BackPrescription);
    let account=if draft_only{a.account.as_ref().unwrap().clone()}else{match auth::current(p,id){Ok(u)=>u,Err(_)=>{*a=start();a.message="Session fermée.".into();return;}}};
    if a.account.as_ref().is_some_and(|u|u.session_version!=account.session_version||u.role!=account.role){*a=start();a.message="Session expirée.".into();return;}
    let role=account.role;
    a.account=Some(account);
    if a.case_job.is_some() && matches!(&msg,Message::RestoreBackup|Message::SavePassword){a.message="Import en cours : opération indisponible.".into();return;}
    if !allowed(role,&msg)||!super::permissions::page_allowed(role,a.page)||!super::permissions::workspace_allowed(a.page,&msg){a.message="Accès refusé pour cette opération.".into();return;}
    // Selected record checks apply equally to administrators and staff.
    let target=match &msg{
        Message::Advance(id,_)|Message::AssignStaff(id,_)|Message::SaveTrace(id,_)|Message::Approve(id)|Message::Rework(id,_,_)|Message::History(id)|Message::OpenCosting(id)=>Some(*id),
        _=>None,
    };
    if target.is_some_and(|id|!a.prostheses.iter().any(|p|p.id==id)){a.message="Sélectionnez la prothèse dans la commande ouverte.".into();return;}
    match msg {
        Message::PdfClose=>a.pdf=None,
        Message::PdfExpand=>{if let Some(v)=&mut a.pdf{v.expanded=!v.expanded;}},
        Message::PdfResize(split,ratio)=>{if let Some(v)=&mut a.pdf{v.layout.resize(split,ratio.clamp(0.20,0.80));}},
        Message::PdfPage(delta)=>{if let Some(v)=&mut a.pdf{v.page_delta(delta);}},
        Message::PdfZoom(delta)=>{if let Some(v)=&mut a.pdf{v.zoom_delta(delta);}},
        Message::PdfFit(width)=>{if let Some(v)=&mut a.pdf{v.fit=if width{crate::pdf_viewer::Fit::Width}else{crate::pdf_viewer::Fit::Page};}},
        Message::PdfActualSize(value)=>{if let Some(v)=&mut a.pdf{v.actual_size=value;}},
        Message::ShowArchivedDentists=>a.show_archived_dentists=!a.show_archived_dentists,
        Message::InspectOrder(id)=>{
            if a.page!=Page::Orders||a.rx_open||a.order_metadata_edit.is_some()||a.case_job.is_some(){return;}
            if !a.orders.iter().any(|o|o.id==id){return;}
            match database::load_prostheses(p,id){Ok(items)=>{if a.inspected_order!=Some(id){a.pdf=None;}a.inspected_order=Some(id);a.inspected_prostheses=items;a.case_order=None;a.case_folder=None;a.case_entries.clear();a.case_source.clear();},Err(e)=>a.message=e.to_string()}
        },
        Message::CloseOrderInspection=>{
            if a.case_job.is_some(){a.message="Import en cours.".into();return;}
            a.pdf=None;a.inspected_order=None;a.inspected_prostheses.clear();a.case_order=None;a.case_folder=None;a.case_entries.clear();a.case_source.clear();
        },
        Message::ShowCancelledOrders=>{a.show_cancelled_orders=!a.show_cancelled_orders;a.inspected_order=None;a.inspected_prostheses.clear();},
        Message::RequestRecordAction(action)=>{
            if role!=Role::Admin{return;}
            let valid=match action{
                database::RecordAction::DeleteDentist(id)|database::RecordAction::ArchiveDentist(id)|database::RecordAction::RestoreDentist(id)=>a.page==Page::Dentists&&a.dentists.iter().any(|d|d.id==id),
                database::RecordAction::CancelOrder(id)|database::RecordAction::RecoverOrder(id)=>a.page==Page::Orders&&a.orders.iter().any(|o|o.id==id)&&!a.rx_open&&a.order_metadata_edit.is_none(),
                database::RecordAction::DeleteAgenda(id)=>a.page==Page::Agenda&&a.agenda.iter().any(|e|e.id==id),
                database::RecordAction::DeletePrescription(id)=>a.page==Page::Production&&a.prostheses.iter().any(|p|p.id==id)
            };
            if valid{a.record_action=Some(action);a.message.clear();}
        },
        Message::CancelRecordAction=>a.record_action=None,
        Message::ConfirmRecordAction=>{
            if role!=Role::Admin{return;}
            if let Some(action)=a.record_action.take(){
                match database::apply_record_action(p,action,&a.account.as_ref().unwrap().username){
                    Ok(())=>{
                        if matches!(action,database::RecordAction::DeleteDentist(_)|database::RecordAction::ArchiveDentist(_)){if a.dentist==Some(action.id()){a.dentist=None;}clear_dentist(a);}
                        if matches!(action,database::RecordAction::DeletePrescription(_)){a.history_id=None;a.edit_id=None;}
                        a.message="Opération enregistrée.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}
                    },
                    Err(e)=>a.message=format!("Opération refusée : dossier lié, historique existant ou état incompatible. {e}")
                }
            }
        },
        Message::EditOrderMetadata(id)=>{
            if a.page!=Page::Orders||a.rx_open||a.saved_order_draft.is_some(){a.message="Terminez le brouillon en cours.".into();return;}
            if let Some(o)=a.orders.iter().find(|o|o.id==id).cloned(){
                a.order_metadata_edit=Some(id);a.received=crate::order_tools::display_date(&o.received);a.due=crate::order_tools::display_date(&o.due);a.patient_ref=o.patient_ref;a.notes=o.notes;a.calendar=None;
            }
        },
        Message::CancelOrderMetadata=>{a.order_metadata_edit=None;a.received.clear();a.due.clear();a.patient_ref.clear();a.notes.clear();a.calendar=None;},
        Message::SaveOrderMetadata=>{
            if a.page!=Page::Orders{return;}
            if let Some(id)=a.order_metadata_edit{
                let result=(||->rusqlite::Result<()>{let received=crate::order_tools::iso_date(&a.received).ok_or(rusqlite::Error::InvalidQuery)?;let due=crate::order_tools::iso_date(&a.due).ok_or(rusqlite::Error::InvalidQuery)?;database::edit_order_metadata(p,id,&received,&due,&a.patient_ref,&a.notes,&a.account.as_ref().unwrap().username)})();
                match result{Ok(())=>{a.order_metadata_edit=None;a.received.clear();a.due.clear();a.patient_ref.clear();a.notes.clear();a.calendar=None;a.message="Commande modifiée.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Modification impossible (commande livrée, facturée ou données invalides) : {e}")}
            }
        },
        Message::DuplicateOrder(id)=>{
            if a.page!=Page::Orders||a.rx_open||a.saved_order_draft.is_some()||a.order_metadata_edit.is_some(){a.message="Terminez le brouillon ou la modification en cours.".into();return;}
            let Some(o)=a.orders.iter().find(|o|o.id==id).cloned()else{return;};
            if !a.dentists.iter().any(|d|d.id==o.dentist_id&&d.active){a.message="Dentiste archivé.".into();return;}
            let result=(||->rusqlite::Result<_>{Ok((database::load_prostheses(p,id)?,crate::order_tools::reference(p)?,crate::order_tools::today(p)?))})();
            match result{Ok((items,reference,today))=>{
                if items.len()>100{a.message="Trop de prothèses pour un brouillon.".into();return;}
                clear_rx(a);a.rx_open=true;a.rx_new_order=true;a.reference=reference;a.received=today.clone();a.due=today;a.dentist=Some(o.dentist_id);a.client_query.clear();a.patient_ref.clear();a.notes.clear();a.prescription.shade_system="VITA Classical".into();
                a.rx_queue=items.into_iter().map(|p|database::PrescriptionDraft{kind:p.kind,material:p.material,teeth:p.teeth,shade:p.shade,technician:String::new(),personnel_id:None,details:crate::dental_catalogue::Details{instructions:String::new(),units:p.details.units.into_iter().map(|(n,mut v)|{v.notes.clear();(n,v)}).collect(),..p.details},agreed_price:None}).collect();
                a.message="Copie technique préparée. Renseignez le nouveau patient et vérifiez les tarifs.".into();
            },Err(e)=>a.message=e.to_string()}
        },
        Message::OpenPrescription(new_order)=>{if a.order_metadata_edit.is_some()||a.rx_open{return;}
            if (new_order&&a.page!=Page::Orders)||(!new_order&&(a.page!=Page::Production||a.order.is_none())){return;}
            if new_order&&a.saved_order_draft.is_some(){restore_order_draft(a);return;}
            if new_order{
                if a.received.is_empty(){a.received=crate::order_tools::today(p).unwrap_or_default();}
                if a.reference.is_empty(){a.reference=crate::order_tools::reference(p).unwrap_or_default();}
                if a.due.is_empty(){a.due=crate::order_tools::today(p).unwrap_or_default();}
                a.inspected_order=None;a.inspected_prostheses.clear();a.pdf=None;
                clear_case_selection(a);
            }
            clear_rx(a);a.rx_open=true;a.rx_new_order=new_order;a.prescription.shade_system="VITA Classical".into();
        },
        Message::EditPrescription(id)=>{
            if a.page!=Page::Production||a.rx_open{return;}
            if let Some(item)=a.prostheses.iter().find(|x|x.id==id&&x.stage=="reception").cloned(){
                clear_rx(a);a.rx_open=true;a.rx_edit=Some(id);a.kind=item.kind;a.material=item.material;a.teeth=item.teeth;a.shade=item.shade;a.technician=item.technician;a.rx_personnel_id=item.personnel_id;a.prescription=item.details;
                a.rx_custom_kind=!a.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.kind);
                a.rx_custom_material=!a.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.material);
            }
        },
        Message::ToothRole(n,s)=>{if a.rx_open&&!a.rx_review&&crate::dental_catalogue::selected_teeth(&a.teeth).contains(&n)&&crate::dental_catalogue::UNIT_ROLES.contains(&s.as_str()){a.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).role=s;}},
        Message::ToothShade(n,s)=>{if a.rx_open&&!a.rx_review&&crate::dental_catalogue::selected_teeth(&a.teeth).contains(&n){a.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).shade=s;}},
        Message::ToothNotes(n,s)=>{if a.rx_open&&!a.rx_review&&crate::dental_catalogue::selected_teeth(&a.teeth).contains(&n){a.prescription.units.entry(n).or_insert_with(||crate::dental_catalogue::ToothUnit{role:"Non précisé".into(),..Default::default()}).notes=s;}},
        Message::ClosePrescription=>{
            if a.rx_new_order{a.saved_order_draft=None;a.received.clear();a.patient_ref.clear();a.notes.clear();a.reference.clear();a.due.clear();a.dentist=None;a.client_query.clear();}
            a.calendar=None;clear_rx(a);
        },
        Message::ToggleRxUnits=>a.rx_units_open=!a.rx_units_open,
        Message::ToggleRxAdvanced=>a.rx_advanced=!a.rx_advanced,
        Message::CustomKind=>{a.rx_custom_kind=true;a.kind.clear();a.material.clear();},
        Message::CustomMaterial=>{a.rx_custom_material=true;a.material.clear();},
        Message::ReviewPrescription=>{if a.rx_open&&!a.kind.trim().is_empty()&&!a.material.trim().is_empty()&&database::fdi_valid(&a.teeth)&&a.prescription.valid(&a.shade)&&a.prescription.units_valid(&a.teeth){a.rx_review=true;}else{a.message="Vérifiez le type, le matériau, les dents et la teinte.".into();}},
        Message::BackPrescription=>a.rx_review=false,
        Message::QueuePrescription=>{
            if a.rx_open&&a.rx_new_order&&role!=Role::Technician&&a.rx_queue.len()<99{
                let item=current_prescription(a);
                if item.valid()&&(a.agreed_price.trim().is_empty()||database::parse_price(&a.agreed_price).is_some()){a.rx_queue.push(item);reset_current_prescription(a);a.message="Prothèse ajoutée au brouillon.".into();}
                else{a.message="Complétez la prescription avant de l’ajouter.".into();}
            }
        },
        Message::RemoveQueuedPrescription(i)=>{if a.rx_open&&a.rx_new_order&&role!=Role::Technician&&i<a.rx_queue.len(){a.rx_queue.remove(i);}},
        Message::EditQueuedPrescription(i)=>{
            if a.rx_open&&a.rx_new_order&&role!=Role::Technician&&i<a.rx_queue.len(){
                if current_prescription_started(a){a.message="Ajoutez ou terminez la prescription actuelle avant de modifier une autre.".into();return;}
                let item=a.rx_queue.remove(i);reset_current_prescription(a);
                a.kind=item.kind;a.material=item.material;a.teeth=item.teeth;a.shade=item.shade;a.technician=item.technician;a.rx_personnel_id=item.personnel_id;a.prescription=item.details;a.agreed_price=item.agreed_price.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default();
                a.rx_custom_kind=!a.dental_references.iter().any(|e|e.active&&e.category=="Type de restauration"&&e.label==a.kind);
                a.rx_custom_material=!a.dental_references.iter().any(|e|e.active&&e.category=="Matériau"&&e.label==a.material);
            }
        },
        Message::SavePrescription=>{
            if !a.rx_open||(a.rx_new_order&&a.page!=Page::Orders)||(!a.rx_new_order&&a.page!=Page::Production){return;}
            if role==Role::Technician&&!a.agreed_price.trim().is_empty(){a.message="Prix réservé au personnel administratif.".into();return;}
            let current=current_prescription(a);
            let mut items=a.rx_queue.clone();
            if !a.rx_new_order||current_prescription_started(a){if !current.valid()||(!a.agreed_price.trim().is_empty()&&database::parse_price(&a.agreed_price).is_none()){a.message="Prescription incomplète.".into();return;}items.push(current);}
            if items.is_empty(){return;}
            if (a.rx_new_order&&role==Role::Technician)||(!a.rx_new_order&&role==Role::Secretary){return;}
            let result=(||->rusqlite::Result<i64>{
                if a.rx_new_order{
                    let dentist=a.dentist.ok_or(rusqlite::Error::InvalidQuery)?;
                    let due=crate::order_tools::iso_date(&a.due).ok_or(rusqlite::Error::InvalidQuery)?;
                    if a.reference.trim().is_empty(){return Err(rusqlite::Error::InvalidQuery);}
                    let received=crate::order_tools::iso_date(&a.received).ok_or(rusqlite::Error::InvalidQuery)?;
                    database::register_order(p,&a.reference,dentist,&received,&due,&a.patient_ref,&a.notes,&items)
                }else{
                    let order=a.order.ok_or(rusqlite::Error::InvalidQuery)?;
                    if let Some(id)=a.rx_edit{
                        let changed=commercial_prescription_changed(a);
                        let confirmed=if changed{
                            if role!=Role::Admin{return Err(rusqlite::Error::InvalidQuery);}
                            Some(database::parse_price(&a.agreed_price).ok_or(rusqlite::Error::InvalidQuery)?)
                        }else{None};
                        database::edit_priced_prescription(p,order,id,&a.kind,&a.material,&a.teeth,&a.shade,&a.prescription,&a.account.as_ref().unwrap().username,confirmed)?;
                    }
                    else{database::add_assigned_prescription(p,order,&items[0])?;}Ok(order)
                }
            })();
            match result{Ok(id)=>{
                let mut warning=String::new();
                if a.rx_new_order{if let Err(e)=crate::case_files::ensure(p,id,a.reference.trim()){warning=format!(" | Dossier numérique : {e}");}a.reference=crate::order_tools::reference(p).unwrap_or_default();a.due=crate::order_tools::today(p).unwrap_or_default();a.notes.clear();a.patient_ref.clear();a.received.clear();}
                if a.rx_edit.is_none(){if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Prescription enregistrée",&id.to_string()){warning.push_str(&format!(" | Journal : {e}"));}}
                if a.rx_new_order{a.saved_order_draft=None;}clear_rx(a);a.message=format!("Prescription enregistrée.{warning}");if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}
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
                    if role==Role::Secretary{a.page=Page::Orders;a.search=reference;a.inspected_order=Some(order);a.case_order=Some(order);a.case_folder=Some(crate::case_files::Folder::Scans);}
                    else{a.page=Page::Production;a.order=Some(order);}
                    a.barcode_input.clear();
                    match refresh(a){Ok(())=>{if role==Role::Secretary{reload_case(a);}else{a.revised_due=a.orders.iter().find(|o|o.id==order).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();}a.message="Commande retrouvée.".into();},Err(e)=>a.message=e.to_string()}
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
                let value=match target{crate::calendar::Target::Reception=>&a.received,crate::calendar::Target::Order=>&a.due,crate::calendar::Target::Revision=>&a.revised_due,crate::calendar::Target::Agenda=>&a.agenda_date};
                a.calendar=crate::calendar::Calendar::from_date(target,value).or_else(||crate::order_tools::today(p).ok().and_then(|today|crate::calendar::Calendar::from_date(target,&today)));
            }
        },
        Message::ShiftCalendar(delta)=>{if let Some(c)=&mut a.calendar{c.shift(delta);}},
        Message::CalendarDay(day)=>{if let Some(c)=a.calendar{if let Some(date)=c.date(day){set_calendar_date(a,c.target,date);}}},
        Message::CalendarToday=>{if let Some(c)=a.calendar{if let Ok(date)=crate::order_tools::today(p){set_calendar_date(a,c.target,date);}}},
        Message::CloseCase=>{a.case_order=None;a.case_folder=None;a.case_entries.clear();a.case_source.clear();},
        Message::CaseSource(s)=>a.case_source=s,
        Message::BrowseCase(order,folder)=>{
            if !case_order_selected(a,order){return;}
            a.case_order=Some(order);a.case_folder=Some(folder);a.case_entries.clear();a.case_source.clear();
            reload_case(a);
        },
        Message::RefreshCase=>reload_case(a),
        Message::RevealCaseFile(name)=>{
            let result=(||->Result<Option<PathBuf>,String>{
                let order=a.case_order.ok_or("Commande non sélectionnée")?;
                if !case_order_selected(a,order){return Err("Commande non sélectionnée".into());}
                let folder=a.case_folder.ok_or("Catégorie non sélectionnée")?;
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
        Message::ClientQuery(s)=>a.client_query=s,Message::CatalogueQuery(s)=>a.catalogue_query=s,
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
        Message::CatalogueTab(tab)=>{if a.page==Page::Catalogue&&tab<=2{a.catalogue_tab=tab;a.search.clear();a.tariff_history_target=None;clear_tariff(a);}},
        Message::NewTariff=>{clear_tariff(a);a.tariff_form=true;},
        Message::TariffReason(s)=>a.tariff_reason=s,
        Message::ShowTariffHistory(id,d)=>a.tariff_history_target=Some((id,d)),
        Message::CloseTariffHistory=>a.tariff_history_target=None,
        Message::OpenClientTariffs(id)=>{
            if role!=Role::Admin||a.page!=Page::Dentists||!a.dentists.iter().any(|d|d.id==id&&d.active){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);
            a.price_dentist=Some(id);a.price_item=None;a.custom_price.clear();a.tariff_reason.clear();a.tariff_history_target=None;
            a.page=Page::Prices;a.search.clear();a.client_query.clear();a.catalogue_query.clear();a.pdf=None;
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
            if a.rx_open||a.saved_order_draft.is_some()||a.order_metadata_edit.is_some()||a.case_job.is_some()||a.update_busy||a.pdf_io_job.is_some(){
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
                if page==Page::Orders&&!a.rx_open&&a.order_metadata_edit.is_none()&&a.case_job.is_none(){restore_order_draft(a);}
                return;
            }
            if !can_leave_editor(a){return;}
            leave_workspace(a);a.page=page;
            if let Some(db)=a.path.as_ref(){
                if page==Page::Agenda&&a.agenda_date.is_empty(){a.agenda_date=crate::order_tools::today(db).unwrap_or_default();}
                if page==Page::Orders{
                    if a.reference.is_empty(){a.reference=crate::order_tools::reference(db).unwrap_or_default();}
                    if a.due.is_empty(){a.due=crate::order_tools::today(db).unwrap_or_default();}
                }
            }
            if page==Page::Orders{restore_order_draft(a);}
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::PriceDentist(id)=>{a.price_dentist=Some(id);a.custom_price.clear();a.tariff_reason.clear();}, Message::PriceItem(id)=>{a.price_item=Some(id);a.custom_price=a.price_dentist.and_then(|d|a.prices.iter().find(|p|p.dentist_id==d&&p.catalogue_id==id)).map(|p|price_input(Some(p.amount))).unwrap_or_default();a.tariff_reason.clear();}, Message::CustomPrice(s)=>a.custom_price=s,
        Message::ExpenseCategory(s)=>a.expense_category=s, Message::ExpenseDescription(s)=>a.expense_description=s, Message::ExpenseAmount(s)=>a.expense_amount=s, Message::ExpenseDate(s)=>a.expense_date=s,
        Message::FinanceMonth(s)=>{a.finance_month=s;},
        Message::StaffName(s)=>a.staff_name=s, Message::StaffSpecialty(s)=>a.staff_specialty=s,
        Message::StockName(s)=>a.stock_name=s, Message::StockUnit(s)=>a.stock_unit=s, Message::StockThreshold(s)=>a.stock_threshold=s,
        Message::LotBatch(s)=>a.lot_batch=s, Message::LotExpiry(s)=>a.lot_expiry=s, Message::StockQuantity(s)=>a.stock_quantity=s, Message::StockReason(s)=>a.stock_reason=s, Message::StockProsthesis(s)=>a.stock_prosthesis=s,
        Message::SelectStockItem(id)=>{a.stock_item=Some(id);a.stock_lot=None;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::SelectStockLot(id)=>{a.stock_lot=Some(id);a.stock_quantity.clear();a.stock_reason.clear();a.stock_prosthesis.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::ExportInvoice(id)=>{
            if !matches!(a.page,Page::Orders|Page::Invoices|Page::Payments)||!a.invoices.iter().any(|i|i.id==id){return;}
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
            if a.page==Page::Invoices&&tab<=3{a.invoice_tab=tab;a.invoice_id=None;a.invoice_order=None;a.invoice_selection.clear();a.invoice_discount.clear();a.invoice_number.clear();a.pdf=None;}
        },
        Message::OpenCustomerAccount(id)=>{
            if a.page!=Page::Dentists||!a.customer_balances.iter().any(|b|b.dentist_id==id){return;}
            if !can_leave_editor(a){return;}leave_workspace(a);a.page=Page::Payments;a.payment_customer=Some(id);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::SelectPaymentCustomer(id)=>{
            if a.page==Page::Payments&&a.customer_balances.iter().any(|b|b.dentist_id==id){a.payment_customer=Some(id);a.invoice_id=None;a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();a.payment_method="Espèces".into();}
        },
        Message::FinanceTab(tab)=>{if a.page==Page::Statistics&&tab<=2{a.finance_tab=tab;a.profit_dentist=None;a.profit_order=None;}},
        Message::ProfitDentist(id)=>{a.profit_dentist=if a.profit_dentist==Some(id){None}else{Some(id)};a.profit_order=None;},
        Message::ProfitOrder(id)=>{a.profit_order=if a.profit_order==Some(id){None}else{Some(id)};},
        Message::InvoiceDiscount(v)=>a.invoice_discount=v,
        Message::PreviewCustomerPayment=>{
            if a.page!=Page::Payments{return;}
            a.payment_preview.clear();
            if let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.payment_amount)){
                match database::preview_payment(p,target,amount){Ok(v)=>a.payment_preview=v,Err(e)=>a.message=format!("Répartition impossible : {e}")}
            }
        },
        Message::RecordCustomerPayment|Message::RecordPayment=>{
            if a.page!=Page::Payments{return;}
            let (Some(target),Some(amount))=(payment_target(a),database::parse_price(&a.payment_amount))else{a.message="Sélectionner un compte ou une facture et saisir un montant valide.".into();return;};
            if a.payment_preview.is_empty(){a.message="Vérifier le règlement avant confirmation.".into();return;}
            match database::record_payment_checked(p,target,amount,&a.payment_method,&a.payment_reference,&a.account.as_ref().unwrap().username,&a.payment_preview){
                Ok(())=>{a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();a.message="Règlement enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},
                Err(e)=>{a.payment_preview.clear();a.message=format!("Règlement refusé : vérifier de nouveau la répartition. {e}");}
            }
        },
        Message::InvoiceOrder(id)=>{
            if a.page==Page::Invoices&&a.invoice_candidates.iter().any(|c|c.order==id){
                a.invoice_order=Some(id);a.invoice_id=None;
            }
        },
        Message::ToggleInvoiceOrder(id)=>{
            if a.page!=Page::Invoices{return;}
            if a.invoice_selection.contains(&id){a.invoice_selection.retain(|v|*v!=id);a.invoice_discount.clear();return;}
            let Some(c)=a.invoice_candidates.iter().find(|c|c.order==id&&c.blocker.is_none())else{return;};
            if a.invoice_selection.len()>=100{a.message="Maximum 100 commandes par facture.".into();return;}
            if a.invoice_selection.iter().any(|id|!a.invoice_candidates.iter().any(|v|v.order==*id&&v.dentist==c.dentist&&v.blocker.is_none())){a.message="Sélectionner uniquement les commandes du même dentiste.".into();return;}
            a.invoice_selection.push(id);a.invoice_discount.clear();a.invoice_order=None;a.invoice_id=None;
        },
        Message::SelectInvoiceDentist(id)=>{
            if a.page!=Page::Invoices{return;}
            let selected:Vec<i64>=a.invoice_candidates.iter().filter(|c|c.dentist==id&&c.blocker.is_none()).map(|c|c.order).collect();
            if selected.len()>100{a.message="Plus de 100 commandes : sélectionner manuellement.".into();return;}
            a.invoice_selection=selected;a.invoice_discount.clear();a.invoice_order=None;a.invoice_id=None;
        },
        Message::ClearInvoiceSelection=>{
            a.invoice_selection.clear();a.invoice_discount.clear();a.invoice_order=None;a.invoice_number.clear();
        },
        Message::IssueInvoice=>{
            if a.page!=Page::Invoices{return;}
            let ids=a.invoice_selection.clone();
            if ids.is_empty(){a.message="Sélectionner les commandes à facturer.".into();return;}
            let drafts:Option<Vec<_>>=ids.iter().map(|id|a.invoice_candidates.iter().find(|c|c.order==*id).cloned()).collect();
            let Some(drafts)=drafts else{a.message="Sélection périmée : actualiser.".into();return;};
            let discount=if a.invoice_discount.trim().is_empty(){Some(0)}else{database::parse_price(&a.invoice_discount)};
            let Some(discount)=discount else{a.message="Remise invalide.".into();return;};
            match database::issue_discounted_invoice_group(p,&ids,&a.invoice_number,Some(&drafts),discount){
                Ok(number)=>{a.invoice_selection.clear();a.invoice_discount.clear();a.invoice_order=None;a.invoice_number.clear();a.message=format!("Facture {number} créée.");if let Err(e)=database::audit(p,&a.account.as_ref().unwrap().username,"Facture créée",&number){a.message.push_str(&format!(" | Journal : {e}"));}if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}else if let Some(i)=a.invoices.iter().find(|i|i.number==number){a.invoice_tab=1;a.invoice_id=Some(i.id);if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}}},
                Err(e)=>a.message=format!("Facturation impossible : {e}")
            }
        },
        Message::InvoiceNumber(s)=>a.invoice_number=s,
        Message::OpenInvoice(id)=>{if !matches!(a.page,Page::Invoices|Page::Payments|Page::Orders)||!a.invoices.iter().any(|i|i.id==id){return;}let follow=a.page==Page::Invoices&&a.pdf.is_some()&&a.invoice_id!=Some(id);a.invoice_selection.clear();a.invoice_discount.clear();a.invoice_order=None;a.invoice_number.clear();a.invoice_id=Some(id);a.payment_customer=None;a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();a.payment_method="Espèces".into();if let Err(e)=refresh(a){a.message=e.to_string();}else if follow{let result=a.path.as_ref().ok_or_else(||"Base indisponible.".to_owned()).and_then(|p|invoice_preview_path(p,id));match result{Ok(path)=>show_pdf(a,path),Err(e)=>{a.pdf=None;a.message=format!("Aperçu impossible : {e}");}}}},
        Message::PaymentAmount(s)=>{a.payment_amount=s;a.payment_preview.clear();}, Message::PaymentMethod(s)=>{a.payment_method=s;a.payment_preview.clear();}, Message::PaymentReference(s)=>{a.payment_reference=s;a.payment_preview.clear();},
        Message::CloseTraceEditor=>{a.production_editor=0;a.rework_target=None;a.edit_id=None;a.reason.clear();a.edit_batch.clear();a.edit_tech.clear();},
        Message::LotCost(s)=>a.lot_cost=s,
        Message::SaveLotCost=>{if a.page!=Page::Stock||role!=Role::Admin{return;}if let (Some(lot),Some(rate))=(a.stock_lot,database::parse_price(&a.lot_cost)){match database::set_lot_cost(p,lot,rate,&a.account.as_ref().unwrap().username){Ok(())=>{a.lot_cost.clear();a.message="Coût du lot enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e.to_string()}}else{a.message="Saisir un coût unitaire valide.".into();}},
        Message::OpenCosting(id)=>{if role!=Role::Admin||a.page!=Page::Production||!a.prostheses.iter().any(|p|p.id==id){return;}a.costing_id=Some(id);a.cost_description.clear();a.cost_minutes.clear();a.cost_amount.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::CloseCosting=>{a.costing_id=None;a.costing=Default::default();a.cost_description.clear();a.cost_minutes.clear();a.cost_amount.clear();},
        Message::CostDescription(s)=>a.cost_description=s,Message::CostMinutes(s)=>a.cost_minutes=s,Message::CostAmount(s)=>a.cost_amount=s,
        Message::AddRecordedCost|Message::VoidRecordedCost(_)|Message::ReviewRecordedCost=>{
            if role!=Role::Admin||a.page!=Page::Production{return;}
            let Some(id)=a.costing_id.filter(|id|a.prostheses.iter().any(|p|p.id==*id))else{return;};
            let actor=&a.account.as_ref().unwrap().username;
            let result=match msg{
                Message::AddRecordedCost=>{let minutes=if a.cost_minutes.trim().is_empty(){Some(None)}else{a.cost_minutes.trim().parse::<i64>().ok().map(Some)};match (minutes,database::parse_price(&a.cost_amount)){(Some(m),Some(v))=>database::add_recorded_cost(p,id,&a.cost_description,m,v,actor),_=>Err(rusqlite::Error::InvalidQuery)}},
                Message::VoidRecordedCost(entry)=>database::void_recorded_cost(p,id,entry,actor),
                Message::ReviewRecordedCost=>database::review_recorded_cost(p,id,actor),_=>unreachable!()
            };
            match result{Ok(())=>{a.cost_description.clear();a.cost_minutes.clear();a.cost_amount.clear();a.message="Coût de production mis à jour.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=format!("Coût non enregistré : {e}")}
        },
        Message::CloseProductionOrder=>{if a.page!=Page::Production||!can_leave_editor(a){return;}leave_workspace(a);},
        Message::EditTrace(id)=>{if !a.prostheses.iter().any(|p|p.id==id&&p.stage!="prete"&&p.stage!="livree"){return;}a.production_editor=0;a.rework_target=None;a.edit_id=Some(id);a.reason.clear();if let Some(p)=a.prostheses.iter().find(|p|p.id==id){a.edit_batch=p.batch.clone();a.edit_tech=p.technician.clone();}},
        Message::OpenQuality(id)=>{if a.page==Page::Production&&a.prostheses.iter().any(|p|p.id==id&&p.stage=="finition"){a.edit_id=Some(id);a.production_editor=1;a.inspection_checks.clear();a.retouch_checks.clear();a.reason.clear();a.rework_target=None;}},
        Message::OpenRework(id)=>{if a.page==Page::Production&&a.prostheses.iter().any(|p|p.id==id&&p.stage!="livree"&&p.workflow.iter().position(|s|s==&p.stage).is_some_and(|i|i>1)){a.edit_id=Some(id);a.production_editor=2;a.inspection_checks.clear();a.retouch_checks.clear();a.reason.clear();a.rework_target=None;}},
        Message::QualityCheck(id,value)=>{if a.production_editor==1&&a.edit_id.is_some(){match value{Some(v)=>{a.inspection_checks.insert(id,v);},None=>{a.inspection_checks.remove(&id);}}}},
        Message::QualityAll=>{if a.production_editor==1{if let Some(p)=a.prostheses.iter().find(|p|Some(p.id)==a.edit_id&&p.stage=="finition"){a.inspection_checks=database::inspection_options(&a.dental_references,&p.kind,true).into_iter().map(|e|(e.id,true)).collect();}}},
        Message::RetouchCheck(id,checked)=>{if a.production_editor==2&&a.edit_id.is_some(){if checked{a.retouch_checks.insert(id);}else{a.retouch_checks.remove(&id);}}},
        Message::ReworkTarget(s)=>{if a.production_editor==2&&a.edit_id.is_some(){a.rework_target=Some(s);}},
        Message::EditBatch(s)=>a.edit_batch=s, Message::EditTech(s)=>a.edit_tech=s, Message::Reason(s)=>a.reason=s,
        Message::Filter(f)=>a.filter=f,
        Message::Refresh=>{if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::History(id)=>{a.history_id=if a.history_id==Some(id){None}else{Some(id)};if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::RevisedDue(s)=>a.revised_due=s,
        Message::Theme=>{a.dark=!a.dark;a.appearance_mode=if a.dark{"dark"}else{"light"}.into();if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}},
        Message::FirstName(s)=>a.first_name=s,Message::Practice(s)=>a.practice=s,Message::DentistEmail(s)=>a.email=s,Message::DentistPhone(s)=>a.phone=s,
        Message::EditDentist(id)=>{if let Some(d)=a.dentists.iter().find(|d|d.id==id){a.edit_dentist=Some(id);a.name=if d.last_name.is_empty(){d.name.clone()}else{d.last_name.clone()};a.first_name=d.first_name.clone();a.practice=d.practice.clone();a.email=d.email.clone();a.phone=d.phone.clone();}},
        Message::CancelDentistEdit=>clear_dentist(a),
        Message::GenerateReference=>{if let Ok(s)=crate::order_tools::reference(p){a.reference=s;}},
        Message::AppearanceMode(mode)=>{if ["light","dark","auto"].contains(&mode.as_str()){a.appearance_mode=mode;a.dark=appearance::is_dark(&a.appearance_mode);if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Accent(accent)=>{if ["teal","blue","purple","green","slate"].contains(&accent.as_str()){a.accent=accent;if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Name(s)=>a.name=s, Message::Reference(s)=>a.reference=s,
        Message::Due(s)=>a.due=s, Message::Notes(s)=>a.notes=s,
        Message::Received(s)=>a.received=s,Message::PatientRef(s)=>a.patient_ref=s,Message::AgreedPrice(s)=>a.agreed_price=s,
        Message::Dentist(id)=>a.dentist=Some(id),
        Message::Order(id)=>{
            if a.page==Page::Production&&a.order==Some(id){return;}
            if !matches!(a.page,Page::Orders|Page::Production|Page::Home)||!a.orders.iter().any(|o|o.id==id&&o.status!="cancelled"){a.message="Commande indisponible.".into();return;}
            if !can_leave_editor(a){return;}
            let due=a.orders.iter().find(|o|o.id==id).map(|o|crate::order_tools::display_date(&o.due)).unwrap_or_default();
            leave_workspace(a);a.order=Some(id);a.revised_due=due;a.page=Page::Production;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::Kind(s)=>{if a.kind!=s{a.kind=s;a.material.clear();}}, Message::Material(s)=>a.material=s,
        Message::ShadeSystem(s)=>{a.prescription.shade_system=s;a.shade.clear();for unit in a.prescription.units.values_mut(){unit.shade.clear();}},Message::MaterialBrand(s)=>a.prescription.brand=s,Message::Manufacturer(s)=>a.prescription.manufacturer=s,Message::Translucency(s)=>a.prescription.translucency=s,Message::ManufacturingMethod(s)=>a.prescription.method=s,Message::PrescriptionInstructions(s)=>a.prescription.instructions=s,
        Message::Teeth(s)=>{a.teeth=s;a.prescription.retain_teeth(&a.teeth);},Message::Shade(s)=>a.shade=s,
        Message::RxPersonnel(id)=>{if a.rx_open&&!a.rx_review&&a.rx_edit.is_none(){match id{None=>{a.rx_personnel_id=None;a.technician.clear();},Some(id)=>{if let Some(person)=a.personnel.iter().find(|p|p.id==id&&p.active){a.rx_personnel_id=Some(id);a.technician=person.name.clone();}}}}},
        Message::Technician(s)=>{a.rx_personnel_id=None;a.technician=s;},Message::Search(s)=>a.search=s,
        Message::WorkflowKind(s)=>{a.workflow_steps=a.workflows.iter().find(|w|w.kind==s).map(|w|w.steps.clone()).unwrap_or_else(database::standard);a.workflow_kind=s;},
        Message::WorkflowReset=>a.workflow_steps=database::standard(),
        Message::WorkflowToggle(s)=>{if database::OPTIONAL.iter().any(|(k,_)|*k==s){if a.workflow_steps.is_empty(){a.workflow_steps=database::standard();}if let Some(i)=a.workflow_steps.iter().position(|x|x==&s){if a.workflow_steps.len()>6{a.workflow_steps.remove(i);}}else{let i=a.workflow_steps.len()-3;a.workflow_steps.insert(i,s);}}},
        Message::WorkflowMove(i,up)=>{let n=a.workflow_steps.len();if i>=2&&i<n.saturating_sub(3){if up&&i>2{a.workflow_steps.swap(i,i-1);}else if !up&&i+1<n-3{a.workflow_steps.swap(i,i+1);}}},
        Message::ReferenceCategory(s)=>a.ref_category=s,Message::ReferenceLabel(s)=>a.ref_label=s,
        Message::EditReference(id)=>{if let Some(e)=a.dental_references.iter().find(|e|e.id==id){a.ref_edit=Some(id);a.ref_category=e.category.clone();a.ref_label=e.label.clone();}},
        Message::CancelReference=>{a.ref_edit=None;a.ref_label.clear();},
        Message::EditTariff(id)=>{if let Some(c)=a.catalogue.iter().find(|c|c.id==id){a.tariff_form=true;a.tariff_reason.clear();a.tariff_edit=Some(id);a.cat_kind=c.kind.clone();a.cat_material=c.material.clone();a.cat_price=price_input(Some(c.price_minor));a.tariff_per_element=c.per_element;a.tariff_material_cost=price_input(c.material_cost);a.tariff_labour_cost=price_input(c.labour_cost);a.tariff_fixed_cost=price_input(c.fixed_cost);}},
        Message::CancelTariff=>clear_tariff(a),
        Message::TariffUnit(v)=>a.tariff_per_element=v,Message::TariffMaterialCost(s)=>a.tariff_material_cost=s,Message::TariffLabourCost(s)=>a.tariff_labour_cost=s,Message::TariffFixedCost(s)=>a.tariff_fixed_cost=s,
        Message::CatKind(s)=>a.cat_kind=s, Message::CatMaterial(s)=>a.cat_material=s, Message::CatPrice(s)=>a.cat_price=s,
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalogue.iter().find(|c|c.id==id){a.kind=c.kind.clone();a.material=c.material.clone();}},
        Message::ToothDragStart(n)=>{if a.rx_open&&!a.rx_review&&crate::dental_catalogue::selected_teeth(&n.to_string()).contains(&n){let add=!crate::dental_catalogue::selected_teeth(&a.teeth).contains(&n);a.tooth_drag=Some((n,add));paint_teeth(a,&[n],add);}},
        Message::ToothDragEnter(n)=>{if a.rx_open&&!a.rx_review{if let Some((last,add))=a.tooth_drag{let range=drag_range(last,n);paint_teeth(a,&range,add);a.tooth_drag=Some((n,add));}}},
        Message::SelectArch(lower)=>{if a.rx_open&&!a.rx_review{a.tooth_drag=None;let arch=if lower{LOWER}else{UPPER};paint_teeth(a,&arch,true);}},
        Message::ToothDragEnd=>a.tooth_drag=None,
        Message::ClearTeeth=>{a.tooth_drag=None;a.teeth.clear();a.prescription.units.clear();},
        Message::ToggleTooth(n)=>{
            a.prescription.units.remove(&n);
            let mut selected: std::collections::BTreeSet<u8>=a.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
            if !selected.insert(n){selected.remove(&n);}
            a.teeth=selected.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
        },
        action => {
            let Some(p)=a.path.clone() else {a.message="Base indisponible.".into();return;};
            let result=match &action {
                Message::AddAgenda if crate::order_tools::iso_date(&a.agenda_date).is_some_and(|d|!d.is_empty())=>database::add_agenda(&p,&a.agenda_title,&crate::order_tools::iso_date(&a.agenda_date).unwrap(),&a.agenda_time),
                Message::CompleteAgenda(id,done)=>database::complete_agenda(&p,*id,*done),
                Message::AddStaff=>database::add_personnel(&p,&a.staff_name,&a.staff_specialty),
                Message::StaffActive(id,active)=>database::set_personnel_active(&p,*id,*active),
                Message::AssignStaff(prosthesis,person)=>database::assign_personnel(&p,*prosthesis,*person),
                Message::AddStockItem if quantity(&a.stock_threshold).is_some()=>database::add_stock_item(&p,&a.stock_name,&a.stock_unit,quantity(&a.stock_threshold).unwrap()),
                Message::AddStockLot if a.stock_item.is_some() && date_valid(a.lot_expiry.trim())=>database::add_stock_lot(&p,a.stock_item.unwrap(),&a.lot_batch,&a.lot_expiry),
                Message::MoveStock(inbound) if a.stock_lot.is_some() && quantity(&a.stock_quantity).is_some() && (a.stock_prosthesis.trim().is_empty() || a.stock_prosthesis.trim().parse::<i64>().is_ok())=>{
                    let n=quantity(&a.stock_quantity).unwrap();
                    database::move_stock(&p,a.stock_lot.unwrap(),if *inbound{n}else{-n},&a.stock_reason,a.stock_prosthesis.trim().parse().ok())
                },
                Message::SavePrice if a.price_dentist.is_some() && a.price_item.is_some() && database::parse_price(&a.custom_price).is_some()=>database::change_client_price(&p,a.price_dentist.unwrap(),a.price_item.unwrap(),database::parse_price(&a.custom_price),&a.account.as_ref().unwrap().username,&a.tariff_reason),
                Message::RemovePrice(d,c)=>database::change_client_price(&p,*d,*c,None,&a.account.as_ref().unwrap().username,&a.tariff_reason),
                Message::AddExpense if date_valid(a.expense_date.trim()) && database::parse_price(&a.expense_amount).is_some()=>database::add_expense(&p,&a.expense_category,&a.expense_description,database::parse_price(&a.expense_amount).unwrap(),&a.expense_date),
                Message::MoneyMode(s)=>database::set_money_mode(&p,s),
                Message::AddDentist if !a.name.trim().is_empty()=>database::save_dentist(&p,a.edit_dentist,&a.name,&a.first_name,&a.practice,&a.email,&a.phone),
                Message::AddOrder if a.rx_queue.is_empty()&&!current_prescription_started(a)&&!a.reference.trim().is_empty() && a.dentist.is_some() && crate::order_tools::iso_date(&a.due).is_some()=>database::register_order(&p,&a.reference,a.dentist.unwrap(),&crate::order_tools::iso_date(&a.received).unwrap_or_default(),&crate::order_tools::iso_date(&a.due).unwrap(),&a.patient_ref,&a.notes,&[]).map(|_|()),
                Message::AddProsthesis if !a.kind.trim().is_empty() && a.order.is_some() && database::fdi_valid(&a.teeth)=>database::add_prescription(&p,a.order.unwrap(),&a.kind,&a.material,&a.teeth,&a.shade,&a.technician,&a.prescription),
                Message::SaveWorkflow=>database::save_template(&p,&a.workflow_kind,&a.workflow_steps),
                Message::SaveReference=>database::save_reference(&p,a.ref_edit,&a.ref_category,&a.ref_label),
                Message::ReferenceActive(id,active)=>database::set_reference_active(&p,*id,*active),
                Message::AddCatalogue if !a.cat_kind.trim().is_empty() && database::parse_price(&a.cat_price).is_some() && [&a.tariff_material_cost,&a.tariff_labour_cost,&a.tariff_fixed_cost].iter().all(|s|s.trim().is_empty()||database::parse_price(s).is_some())=>database::save_tariff_audited(&p,a.tariff_edit,&a.cat_kind,&a.cat_material,database::parse_price(&a.cat_price).unwrap(),a.tariff_per_element,database::parse_price(&a.tariff_material_cost),database::parse_price(&a.tariff_labour_cost),database::parse_price(&a.tariff_fixed_cost),&a.account.as_ref().unwrap().username,&a.tariff_reason),
                Message::SaveDue if a.order.is_some() && crate::order_tools::iso_date(&a.revised_due).is_some()=>database::revise_due(&p,a.order.unwrap(),&crate::order_tools::iso_date(&a.revised_due).unwrap()),
                Message::SaveTrace(id,stage) if a.edit_id==Some(*id)&&a.production_editor==0=>database::save_trace(&p,*id,stage,&a.edit_batch,&a.edit_tech),
                Message::Approve(id) if a.edit_id==Some(*id)&&a.production_editor==1=>database::quality_approve_checked(&p,*id,&a.dental_references,&a.inspection_checks,&a.reason,&a.account.as_ref().unwrap().username),
                Message::Rework(id,from,to) if a.edit_id==Some(*id)&&a.production_editor==2&&a.rework_target.as_ref()==Some(to)=>database::rework_checked(&p,*id,from,to,&a.dental_references,&a.retouch_checks,&a.reason,&a.account.as_ref().unwrap().username),
                Message::Advance(id,stage)=>database::advance(&p,*id,stage),
                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            match result {
                Ok(())=>{
                    let folder_error=if matches!(&action,Message::AddOrder){
                        (||->Result<(),String>{
                            let order=database::order_id_by_reference(&p,&a.reference).map_err(|e|e.to_string())?;
                            crate::case_files::ensure(&p,order,a.reference.trim()).map(|_|())
                        })().err()
                    }else{None};
                    let audit_result=if let Some(u)=&a.account{database::audit(&p,&u.username,audit_action(&action),"")}else{Ok(())};
                    match action {Message::AddAgenda=>{a.agenda_title.clear();a.agenda_date=crate::order_tools::today(&p).unwrap_or_default();a.agenda_time.clear();a.calendar=None;},Message::AddStaff=>{a.staff_name.clear();a.staff_specialty.clear();},Message::AssignStaff(_,_)=>{a.edit_id=None;a.reason.clear();},Message::AddStockItem=>{a.stock_name.clear();a.stock_unit.clear();a.stock_threshold.clear();},Message::AddStockLot=>{a.lot_batch.clear();a.lot_expiry.clear();},Message::MoveStock(_)=>{a.stock_quantity.clear();a.stock_reason.clear();a.stock_prosthesis.clear();},Message::SavePrice|Message::RemovePrice(_,_)=>{a.custom_price.clear();a.tariff_reason.clear();},Message::AddExpense=>{a.expense_description.clear();a.expense_amount.clear();},Message::IssueInvoice=>{a.invoice_order=None;a.invoice_number.clear();},Message::RecordPayment=>{a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();},Message::Approve(_)|Message::Rework(_,_,_)|Message::SaveTrace(_,_)=>{a.edit_id=None;a.reason.clear();},Message::SaveReference=>{a.ref_edit=None;a.ref_label.clear();},Message::AddCatalogue=>clear_tariff(a),Message::AddDentist=>clear_dentist(a),Message::AddOrder=>{a.saved_order_draft=None;clear_rx(a);a.calendar=None;a.reference=crate::order_tools::reference(&p).unwrap_or_default();a.due=crate::order_tools::today(&p).unwrap_or_default();a.notes.clear();a.patient_ref.clear();a.received.clear();},Message::AddProsthesis=>{a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();a.rx_personnel_id=None;a.prescription=Default::default();},_=>{}}
                    a.message=match refresh(a){Ok(())=>if let Err(e)=audit_result{format!("Enregistré, mais journal incomplet : {e}")}else{"Enregistré.".into()},Err(e)=>format!("Enregistré, mais actualisation impossible : {e}")};
                    if let Some(e)=folder_error{a.message.push_str(&format!(" | Dossier numérique non créé : {e}. Réessayez depuis la commande."));}
                },
                Err(e)=>a.message=format!("Erreur : {e}"),
            }
        }
    }
}

fn reload_case(a:&mut App){
    a.case_entries.clear();
    let result=(||->Result<Vec<crate::case_files::CaseEntry>,String>{
        let p=a.path.as_ref().ok_or("Base indisponible")?;
        let order=a.case_order.ok_or("Commande non sélectionnée")?;
        let folder=a.case_folder.ok_or("Catégorie non sélectionnée")?;
        let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;
        crate::case_files::list(p,order,&reference,folder)
    })();
    match result{Ok(entries)=>a.case_entries=entries,Err(e)=>a.message=e}
}

fn case_order_selected(a:&App,order:i64)->bool{
    match a.page{
        Page::Orders=>a.inspected_order==Some(order),
        Page::Production=>a.order==Some(order),
        _=>false,
    }
}
fn start_case_job(a:&mut App,paths:Option<Vec<PathBuf>>)->Task<Message>{
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(1);
    if a.case_job.is_some(){a.message="Un import est déjà en cours.".into();return Task::none();}
    let Some((db,account))=a.path.clone().zip(a.account.as_ref()) else{return Task::none();};
    let account_id=account.id;let session_version=account.session_version;
    let Some((order,folder))=a.case_order.zip(a.case_folder) else{a.message="Sélectionnez un dossier numérique.".into();return Task::none();};
    if !case_order_selected(a,order)||folder==crate::case_files::Folder::Root{return Task::none();}
    let Ok(current)=auth::current(&db,account_id) else{*a=start();return Task::none();};
    if current.session_version!=session_version||!allowed(current.role,&Message::ImportCaseFile){*a=start();return Task::none();}
    let Ok(reference)=database::order_reference(&db,order) else{a.message="Commande introuvable.".into();return Task::none();};
    let token=NEXT.fetch_add(1,Ordering::Relaxed);
    a.case_job=Some(token);a.message="Sélection ou copie des fichiers en cours…".into();
    let (sender,receiver)=futures_channel::oneshot::channel();
    let spawned=std::thread::Builder::new().name("novalab-case-import".into()).spawn(move||{
        let selected=paths.unwrap_or_else(||rfd::FileDialog::new().set_title("Importer des fichiers dans Novalab").pick_files().unwrap_or_default());
        let mut count=0;let mut errors=Vec::new();
        for path in selected{
            let authorized=auth::current(&db,account_id).is_ok_and(|new|new.session_version==session_version&&allowed(new.role,&Message::ImportCaseFile));
            if !authorized{errors.push("Session expirée : import interrompu.".into());break;}
            if database::order_reference(&db,order).ok().as_deref()!=Some(reference.as_str()){errors.push("Commande modifiée : import interrompu.".into());break;}
            match crate::case_files::import_file(&db,order,&reference,folder,&path){
                Ok(_)=>{count+=1;},
                Err(e)=>errors.push(format!("{} : {e}",path.file_name().unwrap_or_default().to_string_lossy()))
            }
        }
        let _=sender.send((count,errors));
    });
    if let Err(e)=spawned{a.case_job=None;a.message=e.to_string();return Task::none();}
    Task::perform(async move{receiver.await.map_err(|_|"Le travailleur d’import a été interrompu.".to_string())},move|result|Message::CaseJobFinished(token,order,folder,result))
}

fn clear_dentist(a:&mut App){a.edit_dentist=None;a.name.clear();a.first_name.clear();a.practice.clear();a.email.clear();a.phone.clear();}

fn set_calendar_date(a:&mut App,target:crate::calendar::Target,date:String){match target{crate::calendar::Target::Reception=>a.received=date,crate::calendar::Target::Order=>a.due=date,crate::calendar::Target::Revision=>a.revised_due=date,crate::calendar::Target::Agenda=>a.agenda_date=date};a.calendar=None;}

fn can_leave_editor(a:&mut App)->bool{
    if a.case_job.is_some()||a.order_metadata_edit.is_some()||(a.rx_open&&!a.rx_new_order)||a.edit_id.is_some(){
        a.message="Terminez ou annulez la modification en cours avant de changer de dossier.".into();return false;
    }
    true
}
fn clear_case_selection(a:&mut App){
    a.case_order=None;a.case_folder=None;a.case_entries.clear();a.case_source.clear();
}
fn leave_workspace(a:&mut App){
    stash_order_draft(a);clear_rx(a);a.pdf=None;a.calendar=None;a.record_action=None;
    clear_case_selection(a);a.inspected_order=None;a.inspected_prostheses.clear();
    a.order=None;a.prostheses.clear();a.history_id=None;a.history.clear();a.assignments.clear();
    a.edit_id=None;a.production_editor=0;a.rework_target=None;a.inspection_checks.clear();a.retouch_checks.clear();a.reason.clear();a.edit_batch.clear();a.edit_tech.clear();a.revised_due.clear();
    a.costing_id=None;a.costing=Default::default();a.cost_description.clear();a.cost_minutes.clear();a.cost_amount.clear();
    a.invoice_id=None;a.invoice_order=None;a.invoice_selection.clear();a.invoice_number.clear();a.invoice_discount.clear();a.invoice_tab=0;
    a.payment_customer=None;a.payment_amount.clear();a.payment_preview.clear();a.payment_reference.clear();a.payment_method="Espèces".into();
    clear_tariff(a);a.tariff_history_target=None;a.price_dentist=None;a.price_item=None;a.custom_price.clear();
    a.search.clear();a.client_query.clear();a.catalogue_query.clear();
}
fn clear_rx(a:&mut App){a.agreed_price.clear();a.rx_queue.clear();a.tooth_drag=None;a.rx_units_open=false;a.rx_open=false;a.rx_new_order=false;a.rx_edit=None;a.rx_advanced=false;a.rx_review=false;a.rx_custom_kind=false;a.rx_custom_material=false;a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();a.rx_personnel_id=None;a.prescription=Default::default();}

const UPPER:[u8;16]=[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28];
const LOWER:[u8;16]=[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38];
fn drag_range(from:u8,to:u8)->Vec<u8>{
    for arch in [UPPER,LOWER]{
        if let (Some(a),Some(b))=(arch.iter().position(|n|*n==from),arch.iter().position(|n|*n==to)){return arch[a.min(b)..=a.max(b)].to_vec();}
    }
    if UPPER.contains(&to)||LOWER.contains(&to){vec![to]}else{vec![]}
}
fn paint_teeth(a:&mut App,teeth:&[u8],add:bool){
    let mut selected=crate::dental_catalogue::selected_teeth(&a.teeth);
    for n in teeth{if add{selected.insert(*n);}else{selected.remove(n);a.prescription.units.remove(n);}}
    a.teeth=selected.iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
}
#[cfg(test)]mod drag_tests{use super::*;#[test]fn ranges(){assert_eq!(drag_range(13,22),vec![13,12,11,21,22]);assert_eq!(drag_range(34,42),vec![42,41,31,32,33,34]);assert_eq!(drag_range(11,31),vec![31]);assert!(drag_range(11,99).is_empty());}}

fn stash_order_draft(a:&mut App){
    if a.rx_open&&a.rx_new_order{
        a.saved_order_draft=Some(super::state::OrderDraft{received:a.received.clone(),patient_ref:a.patient_ref.clone(),agreed_price:a.agreed_price.clone(),queue:a.rx_queue.clone(),reference:a.reference.clone(),due:a.due.clone(),notes:a.notes.clone(),dentist:a.dentist,client_query:a.client_query.clone(),kind:a.kind.clone(),material:a.material.clone(),teeth:a.teeth.clone(),shade:a.shade.clone(),technician:a.technician.clone(),rx_personnel_id:a.rx_personnel_id,details:a.prescription.clone(),custom_kind:a.rx_custom_kind,custom_material:a.rx_custom_material,advanced:a.rx_advanced,units_open:a.rx_units_open});
    }
}
fn restore_order_draft(a:&mut App){
    if let Some(d)=a.saved_order_draft.take(){
        a.received=d.received;a.patient_ref=d.patient_ref;a.agreed_price=d.agreed_price;a.rx_queue=d.queue;a.reference=d.reference;a.due=d.due;a.notes=d.notes;a.dentist=d.dentist;a.client_query=d.client_query;
        a.rx_open=true;a.rx_new_order=true;a.kind=d.kind;a.material=d.material;a.teeth=d.teeth;a.shade=d.shade;a.technician=d.technician;a.rx_personnel_id=d.rx_personnel_id;a.prescription=d.details;a.rx_custom_kind=d.custom_kind;a.rx_custom_material=d.custom_material;a.rx_advanced=d.advanced;a.rx_units_open=d.units_open;
    }
}

fn payment_target(a:&App)->Option<database::PaymentTarget>{
    match (a.payment_customer,a.invoice_id){
        (Some(id),None)=>Some(database::PaymentTarget::Customer(id)),
        (None,Some(id))=>Some(database::PaymentTarget::Invoice(id)),
        _=>None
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
fn reset_current_prescription(a:&mut App){a.agreed_price.clear();
    a.tooth_drag=None;a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();a.rx_personnel_id=None;a.prescription=Default::default();a.prescription.shade_system="VITA Classical".into();
    a.rx_custom_kind=false;a.rx_custom_material=false;a.rx_advanced=false;a.rx_units_open=false;a.rx_review=false;
}

fn price_input(v:Option<i64>)->String{v.map(|n|format!("{}.{:02}",n/100,n%100)).unwrap_or_default()}
fn clear_tariff(a:&mut App){a.tariff_form=false;a.tariff_reason.clear();a.tariff_edit=None;a.cat_kind.clear();a.cat_material.clear();a.cat_price.clear();a.tariff_per_element=false;a.tariff_material_cost.clear();a.tariff_labour_cost.clear();a.tariff_fixed_cost.clear();}

#[cfg(test)]
mod navigation_tests{
    use super::*;
    #[test]fn preserves_new_order_and_clears_old_context(){
        let mut a=App::default();a.rx_open=true;a.rx_new_order=true;a.kind="Bridge".into();a.patient_ref="TEST".into();a.rx_personnel_id=Some(2);a.order=Some(10);a.invoice_id=Some(5);
        assert!(can_leave_editor(&mut a));leave_workspace(&mut a);
        assert!(a.saved_order_draft.is_some());assert!(a.order.is_none());assert!(a.invoice_id.is_none());assert!(!a.rx_open);
        restore_order_draft(&mut a);assert_eq!(a.kind,"Bridge");assert_eq!(a.patient_ref,"TEST");assert_eq!(a.rx_personnel_id,Some(2));assert!(a.rx_open);
        a.rx_new_order=false;assert!(!can_leave_editor(&mut a));
    }
}
