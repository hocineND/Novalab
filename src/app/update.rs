use std::path::PathBuf;
use crate::{auth,auth::Role,database,appearance,backup,updates,date_valid};
use super::{App,Message,Page,refresh,start};
use super::permissions::allowed;
use iced::Task;
use super::pdf::*;
use super::documents::*;
use super::navigation::*;
use super::prescription::*;

fn preview_visible(a:&App,order:Option<i64>,id:i64)->bool{
    if !a.account.as_ref().is_some_and(|u|super::permissions::page_allowed(u.role,a.page)){return false;}
    match order{
        None=>a.page==Page::DigitalInbox&&a.digital_assets.iter().any(|f|f.id==id),
        Some(order)=>{
            let selected=selected_case_order(a);
            selected==Some(order)&&a.digital_order==Some(order)&&a.digital_linked.iter().any(|f|f.id==id)
        }
    }
}
fn dentaldb_context_valid(a:&App)->bool{
    a.page==Page::Settings||(a.page==Page::Orders&&a.rx.editor.is_new_order())
}
pub(crate) fn update(a:&mut App,msg:Message)->Task<Message>{
    if let Message::DismissFeedback(token)=&msg{if a.feedback_token==*token{if let Some(v)=a.documents.pdf.as_mut(){if v.io_status==a.message{v.io_status.clear();}}a.message.clear();}return Task::none();}
    // Scroll notifications are presentation state only: no database round trip.
    if let Message::InboxListScrolled(offset)=&msg{
        if a.page==Page::DigitalInbox&&offset.is_finite(){a.digital_list_scroll=offset.max(0.0);}
        return Task::none();
    }
    let restore_inbox_scroll=matches!(&msg,Message::CloseDigitalPreview|Message::CancelDigitalLink|Message::CancelDigitalDiscard|Message::PdfExpand|Message::PdfClose|Message::WindowResized(_));
    let reset_inbox_scroll=matches!(&msg,Message::DigitalInboxSearch(_)|Message::DigitalInboxFilter(_)|Message::DigitalInboxPage(_));
    let before=a.message.clone();
    let previous_page=a.page;
    let previous_pending=a.shelf_pending;
    let previous_nav=(a.compact_nav,a.nav_expanded);
    // Category changes use the existing permission-checked page transition.
    // Subcategories sharing Page::Settings do not refresh or discard drafts.
    let requested=if let Message::ChooseSettings(tab)=&msg{Some(*tab)}else{None};
    let msg=if let Some(tab)=requested{
        if !a.account.as_ref().is_some_and(|u|tab.allowed(u.role)){return Task::none();}
        Message::Navigate(tab.page())
    }else{msg};
    let mut task=if let Message::ChooseWorkspace(tab)=&msg{
        let tab=*tab;
        if !a.account.as_ref().is_some_and(|u|tab.allowed(u.role)){return Task::none();}
        if a.page!=tab.page(){
            let navigation=update_inner(a,Message::Navigate(tab.page()));
            if a.page==tab.page(){Task::batch([navigation,update_inner(a,Message::ChooseWorkspace(tab))])}else{navigation}
        }else{update_inner(a,msg)}
    }else{update_inner(a,msg)};
    // Close an emptied shelf using the ordinary navigation/resume path.
    if previous_page==Page::DigitalInbox&&a.page==Page::DigitalInbox&&previous_pending>0&&a.shelf_pending==0&&a.digital_drop.is_empty()&&a.digital_job.is_none(){
        if let Some(role)=a.account.as_ref().map(|u|u.role){
            let destination=if super::permissions::page_allowed(role,Page::Dossiers){Page::Dossiers}else{Page::Home};
            task=Task::batch([task,update_inner(a,Message::Navigate(destination))]);
        }
    }
    if let Some(tab)=requested{
        if a.page==tab.page()&&a.account.as_ref().is_some_and(|u|tab.allowed(u.role)){
            a.settings_tab=tab;
        }
    }else if previous_page!=a.page{
        if let Some(tab)=super::SettingsTab::current(a.page,super::SettingsTab::Laboratory){a.settings_tab=tab;}
    }
    if previous_page!=a.page{
        if let Some(group)=super::NavGroup::for_page(a.page){a.nav_expanded|=group.bit();}
        if a.page!=Page::Stock{a.stock_tab=Default::default();}
        if a.page!=Page::Payments{a.cheques_only=false;}
    }
    if previous_nav!=(a.compact_nav,a.nav_expanded)&&a.account.is_some(){
        if let Err(e)=appearance::save_navigation(a.path.as_deref(),a.compact_nav,a.nav_expanded){a.message=format!("Préférences de navigation : {e}");}
    }
    if a.page==Page::DigitalInbox&&(restore_inbox_scroll||reset_inbox_scroll){
        if reset_inbox_scroll{a.digital_list_scroll=0.0;}
        task=Task::batch([task,iced::widget::operation::scroll_to(iced::widget::Id::new("inbox-file-list"),iced::widget::scrollable::AbsoluteOffset{x:0.0,y:a.digital_list_scroll})]);
    }
    if a.message!=before{
        a.feedback_token=crate::pdf_viewer::next_token();
        if transient_feedback(&a.message){
            let token=a.feedback_token;
            let (tx,rx)=futures_channel::oneshot::channel();
            std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_secs(5));let _=tx.send(());});
            return Task::batch([task,Task::perform(async move{let _=rx.await;},move |_|Message::DismissFeedback(token))]);
        }
    }
    task
}
fn transient_feedback(message:&str)->bool{
    // Conservative allowlist: unknown/errors/mixed outcomes stay until dismissed.
    message.starts_with("Copie PDF enregistrée : ")||message.starts_with("PDF ouvert dans l’application par défaut.")||message.trim().ends_with(" page(s) transmise(s) au spouleur Windows. Vérifiez la file pour le résultat final.")||matches!(message.trim(),"Commande créée."|"Commande modifiée."|"Prescription enregistrée."|"Photo enregistrée."|"Fichier associé."|"Classement enregistré."|"Commande retrouvée."|"Saisie annulée."|"Impression annulée."|"Coordonnées enregistrées."|"Préférence enregistrée.")
}
fn update_inner(a: &mut App, msg: Message) -> Task<Message> {
    if let Message::LinkedRevisionRegistered(token,order,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;a.revision_source=None;a.revision_comparison=None;
        if a.digital_order!=Some(*order){return Task::none();}
        if let Some((db,account))=a.path.as_ref().zip(a.account.as_ref()){
            if let Ok(rows)=database::linked_assets(db,account,*order){a.digital_linked=rows;}else{a.digital_linked.clear();a.digital_order=None;return Task::none();}
        }
        a.message=match result{Ok(id)=>format!("Révision #{id} enregistrée ; original conservé."),Err(e)=>e.clone()};
        return Task::none();
    }
    if let Message::RegisterLinkedRevision(order,id,allow_parallel)=&msg{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.update_busy||a.documents.case_job.is_some()||!preview_visible(a,Some(*order),*id){return Task::none();}
        let Some((owner,asset,source,approved,children))=a.revision_source.clone()else{return Task::none();};
        if (owner,asset)!=(*order,*id)||a.revision_comparison!=Some((*order,*id,crate::digital_storage::RevisionComparison::Changed)){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if database::linked_payload(&db,&account,*order,*id).is_err(){return Task::none();}
        if *allow_parallel!=!children.is_empty(){return Task::none();}
        let allow_parallel=*allow_parallel;
        let order=*order;let id=*id;let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-revision-register".into()).spawn(move||{let _=tx.send(crate::digital_storage::register_revision(&db,&account,order,id,&source,&approved,&children,allow_parallel));});
        if worker.is_err(){a.message="Enregistrement indisponible.".into();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Enregistrement interrompu : vérifiez la boîte numérique.".into()))},move|result|Message::LinkedRevisionRegistered(token,order,result));
    }
    if let Message::LinkedRevisionCompared(token,order,id,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        if !preview_visible(a,Some(*order),*id)||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|database::linked_payload(p,u,*order,*id).is_ok()){return Task::none();}
        match result{Ok(Some((source,status,fingerprint,children)))=>{a.revision_comparison=Some((*order,*id,*status));if *status==crate::digital_storage::RevisionComparison::Changed{if let Some(approved)=fingerprint{a.revision_source=Some((*order,*id,source.clone(),approved.clone(),children.clone()));}}},Ok(None)=>{},Err(e)=>a.message=e.clone()}
        return Task::none();
    }
    if let Message::CloseBlenderReturn(order,id)=&msg{
        if a.digital_job.is_none()&&a.backup_job.is_none()&&preview_visible(a,Some(*order),*id){
            if let Some(u)=a.account.as_ref(){a.blender_returns.retain(|s|!(s.order==*order&&s.asset==*id&&s.actor==u.id&&s.session_version==u.session_version));}
            a.revision_source=None;a.revision_comparison=None;
            a.message="Transfert fermé ; fichiers de travail conservés. Supprimez-les manuellement lorsque vous n’en avez plus besoin.".into();
        }
        return Task::none();
    }
    if let Message::ReviewBlenderReturn(order,id,kind)=&msg{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.digital_preview_job.is_some()||a.update_busy||a.documents.case_job.is_some()||!preview_visible(a,Some(*order),*id){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        let Some(session)=a.blender_returns.iter().find(|s|s.order==*order&&s.asset==*id&&s.actor==account.id&&s.session_version==account.session_version).cloned()else{return Task::none();};
        if !matches!(account.role,Role::Admin|Role::Technician){return Task::none();}
        let (order,id,kind)=(*order,*id,*kind);let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        a.revision_source=None;a.revision_comparison=None;
        let worker=std::thread::Builder::new().name("novalab-blender-return".into()).spawn(move||{
            let result=(||->Result<Option<_>,String>{
                if database::linked_payload(&db,&account,order,id)?!=session.original{return Err("Association d’origine modifiée.".into());}
                let source=session.result_file(kind)?;
                let (status,fingerprint)=crate::digital_storage::compare_linked_revision(&db,&account,order,id,&source)?;
                let children=if fingerprint.is_some(){database::reviewed_revision_children(&db,&account,order,id)?}else{vec![]};
                Ok(Some((source,status,fingerprint,children)))
            })();let _=tx.send(result);
        });
        if worker.is_err(){a.message="Examen indisponible.".into();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Examen interrompu.".into()))},move|result|Message::LinkedRevisionCompared(token,order,id,result));
    }
    if let Message::CompareLinkedRevision(order,id,folder)=&msg{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.digital_preview_job.is_some()||a.update_busy||a.documents.case_job.is_some()||!preview_visible(a,Some(*order),*id){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if database::linked_payload(&db,&account,*order,*id).is_err(){return Task::none();}
        let (order,id,folder)=(*order,*id,*folder);let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        a.revision_source=None;a.revision_comparison=None;
        let worker=std::thread::Builder::new().name("novalab-revision-review".into()).spawn(move||{
            let dialog=rfd::FileDialog::new().set_title("Choisir la révision externe à comparer");
            let source=if folder{dialog.pick_folder()}else{dialog.pick_file()};
            let result=match source{Some(source)=>crate::digital_storage::compare_linked_revision(&db,&account,order,id,&source).and_then(|(status,fingerprint)|{let children=if fingerprint.is_some(){database::reviewed_revision_children(&db,&account,order,id)?}else{vec![]};Ok(Some((source,status,fingerprint,children)))}),None=>Ok(None)};
            let _=tx.send(result);
        });
        if worker.is_err(){a.message="Comparaison indisponible.".into();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Comparaison interrompue.".into()))},move|result|Message::LinkedRevisionCompared(token,order,id,result));
    }
    if let Message::CadCatalogueReviewed(token,result)=&msg{
        if a.cad_discovery_job!=Some(*token){return Task::none();}
        a.cad_discovery_job=None;
        if a.page!=Page::Settings||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.active&&new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{Ok(Some((review,choices)))=>{a.cad_mapping=Default::default();a.cad_mapping.review=Some(review.clone());a.cad_mapping.choices=choices.clone();},Ok(None)=>{},Err(e)=>a.cad_mapping.error=e.clone()}
        return Task::none();
    }
    if matches!(&msg,Message::ReviewCadCatalogue|Message::CadMappingWork(_)|Message::CadMappingMaterial(_)|Message::CadMappingStock(_)|Message::CadMappingEvidence(_)|Message::SaveCadMapping|Message::ClearCadMapping){
        if a.page!=Page::Settings||a.cad_discovery_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.dentaldb_review_job.is_some()||a.update_busy{return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(&db,account.id).is_ok_and(|new|new.active&&new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        if matches!(&msg,Message::ReviewCadCatalogue){
            let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-cad-catalogue".into()).spawn(move||{
                let result=(||->Result<Option<_>,String>{
                    let Some(path)=rfd::FileDialog::new().set_title("Choisir un catalogue technique WorkParameterDB").add_filter("XML",&["xml"]).pick_file()else{return Ok(None);};
                    let review=crate::integrations::catalogue::inventory_mapping::read_review(&path)?;
                    let choices=database::cad_stock_choices(&db,&account)?;
                    Ok(Some((review,choices)))
                })();let _=tx.send(result);
            });
            if worker.is_err(){a.cad_mapping.error="Lecture indisponible.".into();return Task::none();}
            a.cad_discovery_job=Some(token);
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Lecture interrompue.".into()))},move|result|Message::CadCatalogueReviewed(token,result));
        }
        let m=&mut a.cad_mapping;m.error.clear();
        match &msg{
            Message::ClearCadMapping=>*m=Default::default(),
            Message::CadMappingWork(w)=>{if m.review.as_ref().is_some_and(|r|r.works.contains(w)){m.work=Some(w.clone());m.material=None;m.stock=None;m.evidence.clear();m.saved.clear();}},
            Message::CadMappingMaterial(v)=>{if m.review.as_ref().zip(m.work.as_ref()).is_some_and(|(r,w)|r.materials.contains(&(w.clone(),v.clone()))){m.material=Some(v.clone());m.stock=None;m.evidence.clear();}},
            Message::CadMappingStock(v)=>{if m.choices.contains(v){m.stock=Some(v.clone());}},
            Message::CadMappingEvidence(v)=>{m.evidence=v.chars().take(1024).collect();},
            Message::SaveCadMapping=>{
                if let (Some(r),Some(w),Some(v),Some(s))=(&m.review,&m.work,&m.material,&m.stock){
                    match database::save_cad_stock_mapping(&db,&account,&r.bytes,w,v,s.item,&m.evidence){Ok(())=>{m.stock=None;m.evidence.clear();a.message="Correspondance technique enregistrée.".into();},Err(e)=>m.error=e}
                }
            },
            _=>{}
        }
        if let (Some(r),Some(w),Some(v))=(&m.review,&m.work,&m.material){match database::cad_mapping_labels(&db,&account,&r.digest,w,v){Ok(rows)=>m.saved=rows,Err(e)=>{m.saved.clear();m.error=e;}}}else{m.saved.clear();}
        return Task::none();
    }
    if matches!(&msg,Message::CancelCadLaunch){a.cad_launch_pending=None;return Task::none();}
    if matches!(&msg,Message::RequestCadLaunch(_)|Message::ConfirmCadLaunch){
        if a.page!=Page::Settings||a.cad_discovery_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.dentaldb_review_job.is_some()||a.update_busy{return Task::none();}
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){a.cad_launch_pending=None;return Task::none();}
        match &msg{
            Message::RequestCadLaunch(index)=>{
                a.cad_launch_pending=a.cad_apps.get(*index).filter(|app|app.candidate.product!=crate::integrations::discovery::Product::DentalCad&&!app.candidate.product.pilot_only()).cloned();
                a.cad_discovery_error.clear();
            },
            Message::ConfirmCadLaunch=>{
                if let Some(app)=a.cad_launch_pending.take(){
                    if !a.cad_apps.iter().any(|current|current.candidate==app.candidate&&current.version==app.version){return Task::none();}
                    match crate::integrations::launcher::launch(&app){
                        Ok(())=>a.message=format!("Démarrage demandé : {}. Aucun dossier transmis.",app.candidate.product.label()),
                        Err(e)=>a.cad_discovery_error=e,
                    }
                }
            },
            _=>{},
        }
        return Task::none();
    }
    if let Message::CadConfigurationInspected(token,result)=&msg{
        if a.cad_discovery_job!=Some(*token){return Task::none();}
        a.cad_discovery_job=None;
        if a.page!=Page::Settings||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{Ok(report)=>a.cad_configuration=Some(report.clone()),Err(e)=>a.cad_discovery_error=e.clone()}
        return Task::none();
    }
    if let Message::InspectCadConfiguration(index)=&msg{
        if a.page!=Page::Settings||a.cad_discovery_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.update_busy{return Task::none();}
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        let Some(app)=a.cad_apps.get(*index).cloned()else{return Task::none();};
        if !matches!(app.candidate.product,crate::integrations::discovery::Product::DentalDb|crate::integrations::discovery::Product::DentalCad){return Task::none();}
        a.cad_configuration=None;a.cad_discovery_error.clear();
        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-cad-configuration".into()).spawn(move||{
            let result=crate::integrations::diagnostics::select_executable(app.candidate.product,&app.candidate.executable).map(|app|crate::integrations::configuration_report::inspect(&app)).map_err(|e|e.message().to_owned());
            let _=tx.send(result);
        });
        if worker.is_err(){a.cad_discovery_error="Inspection indisponible.".into();return Task::none();}
        a.cad_discovery_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Inspection interrompue.".into()))},move|result|Message::CadConfigurationInspected(token,result));
    }
    if let Message::CadAppsDiscovered(token,result)=&msg{
        if a.cad_discovery_job!=Some(*token){return Task::none();}
        a.cad_discovery_job=None;
        if a.page!=Page::Settings||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{
            Ok((manual,apps,partial,unavailable))=>{
                if *manual{
                    for app in apps{if a.cad_apps.len()<128&&!a.cad_apps.iter().any(|old|old.candidate==app.candidate){a.cad_apps.push(app.clone());}}
                }else{a.cad_apps=apps.clone();a.cad_discovery_partial=*partial;a.cad_discovery_unavailable=*unavailable;a.cad_discovery_done=true;}
            },
            Err(e)=>a.cad_discovery_error=e.clone(),
        }
        return Task::none();
    }
    if matches!(&msg,Message::ClearCadApps){
        a.cad_launch_pending=None;a.cad_configuration=None;a.cad_apps.clear();a.cad_discovery_done=false;a.cad_discovery_partial=false;a.cad_discovery_unavailable=0;a.cad_discovery_error.clear();a.cad_discovery_job=None;return Task::none();
    }
    if matches!(&msg,Message::DiscoverCadApps|Message::ChooseCadExecutable){
        if a.page!=Page::Settings||a.cad_discovery_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.dentaldb_review_job.is_some()||a.update_busy{return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        let manual=matches!(&msg,Message::ChooseCadExecutable);
        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        a.cad_launch_pending=None;a.cad_configuration=None;a.cad_discovery_error.clear();
        let worker=std::thread::Builder::new().name("novalab-cad-discovery".into()).spawn(move||{
            use crate::integrations as cad;
            let result=(||->Result<(bool,Vec<cad::DetectedApplication>,bool,usize),String>{
                if manual{
                    let Some(path)=rfd::FileDialog::new().set_title("Choisir un exécutable CAO ou scanner").add_filter("Exécutable Windows",&["exe"]).pick_file()else{return Ok((true,vec![],false,0));};
                    let candidate=cad::discovery::inspect_executable(&path).ok_or("Exécutable non reconnu ou chemin indisponible.")?;
                    let app=cad::diagnostics::select_executable(candidate.product,&candidate.executable).map_err(|e|e.message().to_owned())?;
                    Ok((true,vec![app],false,0))
                }else{
                    let report=cad::discover_installed();
                    Ok((false,cad::describe_candidates(&report),report.truncated,report.inaccessible))
                }
            })();let _=tx.send(result);
        });
        if worker.is_err(){a.cad_discovery_error="Détection indisponible.".into();return Task::none();}
        a.cad_discovery_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Détection interrompue.".into()))},move|result|Message::CadAppsDiscovered(token,result));
    }
    if let Message::TechnicalReferenceExported(token,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|matches!(u.role,Role::Admin|Role::Technician)&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{Ok(true)=>a.message="Référence technique Novalab exportée (format neutre, non importable dans exocad).".into(),Ok(false)=>{},Err(e)=>a.message=e.clone()}
        return Task::none();
    }
    if let Message::ExportTechnicalReference(order)=&msg{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.update_busy||a.documents.case_job.is_some()||a.rx.editor.is_open(){return Task::none();}
        let selected=selected_case_order(a);
        if selected!=Some(*order){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if !matches!(account.role,Role::Admin|Role::Technician)||!auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        let order=*order;let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-technical-export".into()).spawn(move||{
            let result=(||->Result<bool,String>{
                let Some(path)=rfd::FileDialog::new().set_title("Exporter une référence technique Novalab — pas un fichier exocad").set_file_name("novalab-reference-technique.json").add_filter("JSON",&["json"]).save_file()else{return Ok(false);};
                if !auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Err("Session indisponible.".into());}
                let local=db.parent().and_then(std::path::Path::parent).ok_or("Stockage indisponible.")?.canonicalize().map_err(|_|"Stockage indisponible.")?;
                let parent=path.parent().ok_or("Destination indisponible.")?.canonicalize().map_err(|_|"Destination indisponible.")?;
                if parent.starts_with(local)||!path.extension().is_some_and(|e|e.eq_ignore_ascii_case("json")){return Err("Choisissez un fichier JSON extérieur aux données actives.".into());}
                if !database::load_orders(&db).map_err(|_|"Commande indisponible.")?.iter().any(|o|o.id==order&&o.status!="cancelled"){return Err("Commande indisponible.".into());}
                let items=database::load_prostheses(&db,order).map_err(|_|"Prothèses indisponibles.")?;
                let values=items.iter().map(|p|crate::integrations::technical_export::TechnicalItem{restoration:&p.kind,material:&p.material,teeth_fdi:&p.teeth,shade_system:&p.details.shade_system,shade:&p.shade}).collect::<Vec<_>>();
                let bytes=crate::integrations::technical_export::encode(&values)?;
                crate::integrations::technical_export::write_new(&parent.join(path.file_name().ok_or("Nom indisponible.")?),&bytes)?;
                Ok(true)
            })();let _=tx.send(result);
        });
        if worker.is_err(){a.message="Export indisponible.".into();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Export interrompu.".into()))},move|result|Message::TechnicalReferenceExported(token,result));
    }
    if let Message::DentalDbReviewed(token,result)=&msg{
        if a.dentaldb_review_job!=Some(*token){return Task::none();}
        a.dentaldb_review_job=None;
        if !dentaldb_context_valid(a)||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{Ok(Some((path,summary,cases,next)))=>{a.dentaldb_source=Some(path.clone());a.dentaldb_review=Some(*summary);a.dentaldb_cases=cases.clone();a.dentaldb_more=next.is_some();},Ok(None)=>{},Err(e)=>a.dentaldb_review_error=e.clone()}
        return Task::none();
    }
    if matches!(&msg,Message::ClearDentalDbReview){
        a.dentaldb_review=None;a.dentaldb_source=None;a.dentaldb_cases.clear();a.dentaldb_case=None;a.dentaldb_more=false;a.dentaldb_review_job=None;a.dentaldb_review_error.clear();return Task::none();
    }
    if matches!(&msg,Message::ReviewDentalDb){
        if !dentaldb_context_valid(a)||a.dentaldb_review_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.update_busy{return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        a.dentaldb_review=None;a.dentaldb_source=None;a.dentaldb_cases.clear();a.dentaldb_case=None;a.dentaldb_more=false;a.dentaldb_review_error.clear();
        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-dentaldb-review".into()).spawn(move||{
            let result=(||->Result<Option<(PathBuf,crate::integrations::dentaldb::Summary,Vec<i64>,Option<i64>)>,String>{
                let Some(path)=rfd::FileDialog::new().set_title("Choisir la base DentalDB en lecture seule").add_filter("SQLite",&["sqlite","sqlite3","db"]).pick_file()else{return Ok(None);};
                if !auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Err("Session indisponible.".into());}
                let path=path.canonicalize().map_err(|_|"Base inaccessible.")?;
                let local=db.parent().and_then(std::path::Path::parent).ok_or("Stockage indisponible.")?.canonicalize().map_err(|_|"Stockage indisponible.")?;
                if path.starts_with(local){return Err("Sélectionnez une base DentalDB extérieure aux données Novalab.".into());}
                let snapshot=crate::integrations::dentaldb::Snapshot::open(&path).map_err(|e|format!("Base DentalDB non validée : {e:?}."))?;
                let summary=snapshot.summary().map_err(|_|"Lecture de la structure DentalDB impossible.")?;
                let (cases,next)=snapshot.case_ids(None).map_err(|_|"Liste des dossiers indisponible.")?;
                Ok(Some((path,summary,cases,next)))
            })();let _=tx.send(result);
        });
        if worker.is_err(){a.dentaldb_review_error="Analyse indisponible.".into();return Task::none();}
        a.dentaldb_review_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Analyse interrompue.".into()))},move|result|Message::DentalDbReviewed(token,result));
    }
    if matches!(&msg,Message::DentalDbHideReference){a.rx.external_reference=None;return Task::none();}
    if matches!(&msg,Message::DentalDbUseReference){
        if a.page!=Page::Orders||!a.rx.editor.is_new_order()||a.dentaldb_review_job.is_some(){return Task::none();}
        let Some((db,account))=a.path.as_ref().zip(a.account.as_ref())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        let Some(review)=a.dentaldb_case.clone()else{return Task::none();};
        if review.truncated||!review.rows.iter().any(|r|!r.reference)||!a.dentaldb_cases.contains(&review.case_id){return Task::none();}
        a.rx.external_reference=Some(review);a.message="Référence DentalDB jointe. Vérifiez chaque information avant de l’utiliser.".into();return Task::none();
    }
    if matches!(&msg,Message::DentalDbOpenOrder){
        if a.page!=Page::Settings||a.dentaldb_review_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.update_busy||a.profile_photo_job.is_some()||a.documents.case_job.is_some(){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        let Some(review)=a.dentaldb_case.clone()else{return Task::none();};
        if review.truncated||!review.rows.iter().any(|r|!r.reference)||!a.dentaldb_cases.contains(&review.case_id)||!can_leave_editor(a){return Task::none();}
        leave_workspace(a);a.page=Page::Orders;a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;
        if let Err(e)=refresh(a){a.message=e.to_string();return Task::none();}
        super::prescription::handle_prescription(a,Message::OpenPrescription(true),account.role);
        if a.rx.editor.is_new_order(){
            // The source is reference material only. The operator chooses the patient,
            // dentist, tooth positions, restoration, material and shade independently.
            a.rx.external_reference=Some(review);
        }
        return Task::none();
    }
    if let Message::DentalDbCaseReviewed(token,result)=&msg{
        if a.dentaldb_review_job!=Some(*token){return Task::none();}
        a.dentaldb_review_job=None;
        if !dentaldb_context_valid(a)||!a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,u)|u.role==Role::Admin&&auth::current(p,u.id).is_ok_and(|new|new.role==u.role&&new.session_version==u.session_version)){return Task::none();}
        match result{Ok(case)=>a.dentaldb_case=Some(case.clone()),Err(e)=>a.dentaldb_review_error=e.clone()}
        return Task::none();
    }
    if let Message::DentalDbCase(id)=&msg{
        if !dentaldb_context_valid(a)||a.dentaldb_review_job.is_some()||a.backup_job.is_some()||a.digital_job.is_some()||a.update_busy||!a.dentaldb_cases.contains(id){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if account.role!=Role::Admin||!auth::current(&db,account.id).is_ok_and(|new|new.role==account.role&&new.session_version==account.session_version){return Task::none();}
        let Some(source)=a.dentaldb_source.clone()else{return Task::none();};
        let id=*id;let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        a.dentaldb_case=None;a.dentaldb_review_error.clear();
        let worker=std::thread::Builder::new().name("novalab-dentaldb-case".into()).spawn(move||{
            let result=crate::integrations::dentaldb::Snapshot::open(&source).and_then(|s|s.review_case(id)).map_err(|e|format!("Dossier non disponible : {e:?}."));
            let _=tx.send(result);
        });
        if worker.is_err(){a.dentaldb_review_error="Analyse indisponible.".into();return Task::none();}
        a.dentaldb_review_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Analyse interrompue.".into()))},move|result|Message::DentalDbCaseReviewed(token,result));
    }
    if let Message::MeshSceneSelect(order,id,selected)=&msg{
        if a.digital_preview_job.is_some()||!preview_visible(a,Some(*order),*id)||!a.digital_linked.iter().any(|f|f.id==*id&&crate::mesh_viewer::Format::from_name(&f.name).is_some()){return Task::none();}
        if *selected{
            if !a.mesh_scene_selection.contains(id){
                if a.mesh_scene_selection.len()>=crate::mesh_viewer::scene::MAX_MODELS{a.message="Huit modèles maximum par scène.".into();return Task::none();}
                a.mesh_scene_selection.push(*id);
            }
        }else{a.mesh_scene_selection.retain(|v|v!=id);}
        return Task::none();
    }
    if let Message::MeshSceneOpen(order)=&msg{
        if a.digital_preview_job.is_some()||a.digital_job.is_some()||a.backup_job.is_some()||a.documents.case_job.is_some()||a.update_busy{return Task::none();}
        let ids=a.mesh_scene_selection.clone();
        if ids.len()<2||!ids.iter().all(|id|preview_visible(a,Some(*order),*id)){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        let order=*order;let anchor=ids[0];let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let load_ids=ids.clone();
        let worker=std::thread::Builder::new().name("novalab-mesh-scene".into()).spawn(move||{
            let _=tx.send(crate::digital_storage::preview_scene(&db,&account,order,&load_ids));
        });
        if worker.is_err(){a.message="Scène 3D indisponible.".into();return Task::none();}
        a.digital_preview_job=Some((token,Some(order),anchor));
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Chargement de la scène interrompu.".into()))},move|result|Message::MeshSceneFinished(token,order,ids.clone(),result));
    }
    if let Message::MeshSceneFinished(token,order,ids,result)=&msg{
        let Some(&anchor)=ids.first()else{return Task::none();};
        if a.digital_preview_job!=Some((*token,Some(*order),anchor)){return Task::none();}
        a.digital_preview_job=None;
        if !ids.iter().all(|id|preview_visible(a,Some(*order),*id)){return Task::none();}
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(db,actor)|ids.iter().all(|id|database::linked_payload(db,actor,*order,*id).is_ok())){return Task::none();}
        match result{
            Ok(p)=>{a.mesh_section=Default::default();a.mesh_measurement=Default::default();a.mesh_inspection=Default::default();a.mesh_integrity=Default::default();a.digital_preview=Some((Some(*order),anchor,p.clone()));a.mesh_scene_ids=ids.clone();a.mesh_scene_styles=vec![Default::default();ids.len()];a.mesh_mode=crate::mesh_viewer::gpu::DisplayMode::ScanColors;},
            Err(e)=>a.message=e.clone(),
        }
        return Task::none();
    }
    if let Message::DigitalPreviewFinished(token,order,id,result)=&msg{
        if a.digital_preview_job!=Some((*token,*order,*id)){return Task::none();}
        a.digital_preview_job=None;
        if !preview_visible(a,*order,*id){a.digital_preview=None;return Task::none();}
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(db,actor)|{
            let current=match order{Some(order)=>database::linked_payload(db,actor,*order,*id),None=>database::inbox_payload(db,actor,*id)};
            current.is_ok_and(|identity|{
                let previous=a.digital_preview.as_ref().filter(|(o,i,_)|o==order&&i==id).and_then(|(_,_,p)|p.revision.as_ref());
                result.as_ref().ok().and_then(|p|p.revision.as_ref()).or(previous).map_or(true,|r|r==&identity)
            })
        }){a.digital_preview=None;return Task::none();}
        match result{
            Ok(p)=>{
                let mut p=p.clone();
                if let Some((o,i,previous))=a.digital_preview.as_ref().filter(|(o,i,_)|o==order&&i==id){
                    let _=(o,i);
                    p.bitmap_actual=previous.bitmap_actual;p.bitmap_expanded=previous.bitmap_expanded;
                }
                p.bitmap_epoch=*token;
                a.mesh_section=Default::default();a.mesh_measurement=Default::default();a.mesh_inspection=Default::default();a.mesh_integrity=Default::default();
                a.digital_preview=Some((*order,*id,p));
            },Err(e)=>a.message=e.clone()
        }
        return Task::none();
    }
    if matches!(&msg,Message::CloseDigitalPreview){a.digital_preview=None;a.digital_preview_job=None;a.mesh_expanded=false;a.mesh_mode=Default::default();a.mesh_projection=Default::default();a.mesh_section=Default::default();a.mesh_measurement=Default::default();a.mesh_inspection=Default::default();a.mesh_integrity=Default::default();a.mesh_scene_ids.clear();a.mesh_scene_styles.clear();return Task::none();}
    if let Message::MeshExpand|Message::MeshProjection(_)|Message::MeshSection(_)|Message::MeshMeasure(_)|Message::MeshInspect(_)|Message::MeshIntegrity|Message::MeshIntegrityFinished(..)|Message::MeshPick(..)|Message::MeshGesture(..)|Message::MeshMode(_)|Message::MeshVisible(..)|Message::MeshOpacity(..)|Message::MeshTint(..)|Message::MeshIsolate(_)|Message::MeshShowAll(_)|Message::MeshDrag(..)|Message::MeshWheel(..)|Message::RotateMesh(_)|Message::ZoomMesh(_)|Message::PanMesh(_,_)|Message::OrientMesh(_)|Message::ResetMesh=&msg{
        if let Some((order,id,_))=&a.digital_preview{
            if !preview_visible(a,*order,*id)||!pdf_session_valid(a)||!a.mesh_scene_ids.iter().all(|id|preview_visible(a,*order,*id)){a.digital_preview=None;a.mesh_expanded=false;a.mesh_mode=Default::default();a.mesh_projection=Default::default();a.mesh_section=Default::default();a.mesh_measurement=Default::default();a.mesh_inspection=Default::default();a.mesh_integrity=Default::default();a.mesh_scene_ids.clear();a.mesh_scene_styles.clear();return Task::none();}
            if let Message::MeshDrag(owner,asset,..)|Message::MeshWheel(owner,asset,..)|Message::MeshGesture(owner,asset,..)|Message::MeshPick(owner,asset,..)=&msg{
                if (order,id)!=(owner,asset){return Task::none();}
            }
        }
        if let Some((_,_,preview))=&mut a.digital_preview{
            if preview.mesh.is_some(){
                match &msg{
                    Message::MeshIntegrity=>{
                        if let Some(mesh)=preview.mesh.clone(){
                            if let Some((token,rx))=a.mesh_integrity.toggle(mesh){
                                return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Analyse interrompue.".into()))},move|result|Message::MeshIntegrityFinished(token,result));
                            }
                        }
                    },
                    Message::MeshIntegrityFinished(token,result)=>a.mesh_integrity.finish(*token,result.clone()),
                    Message::MeshExpand=>{a.mesh_expanded=!a.mesh_expanded;},
                    Message::MeshProjection(projection)=>{a.mesh_projection=*projection;},
                    Message::MeshInspect(event)=>{if let crate::mesh_viewer::inspection::Event::Backfaces(_)=event{a.mesh_measurement.clear();}a.mesh_inspection.update(*event);},
                    Message::MeshSection(event)=>{a.mesh_section.update(*event);if !matches!(event,crate::mesh_viewer::section::Event::Contour){a.mesh_measurement.clear();}},
                    Message::MeshMeasure(event)=>{if preview.mesh.as_ref().is_some_and(|m|m.members.is_empty())&&(a.mesh_mode!=crate::mesh_viewer::gpu::DisplayMode::Wireframe||matches!(event,crate::mesh_viewer::measurement::Event::Millimetres(_))){a.mesh_measurement.update(*event);}},
                    Message::MeshPick(_,_,hit)=>{if a.mesh_mode!=crate::mesh_viewer::gpu::DisplayMode::Wireframe&&preview.mesh.as_ref().is_some_and(|m|m.members.is_empty()){a.mesh_measurement.pick(*hit);}},
                    Message::MeshGesture(_,_,dx,dy,ratio,pan)=>{
                        let mut camera=crate::mesh_viewer::gpu::Camera{yaw:preview.yaw,pitch:preview.pitch,zoom:preview.zoom,pan:preview.pan};
                        camera.gesture(*dx,*dy,*ratio,*pan);
                        preview.yaw=camera.yaw;preview.pitch=camera.pitch;preview.zoom=camera.zoom;preview.pan=camera.pan;
                    },
                    Message::MeshVisible(id,value)=>{if let Some(i)=a.mesh_scene_ids.iter().position(|v|v==id){if let Some(s)=a.mesh_scene_styles.get_mut(i){s.visible=*value;}}},
                    Message::MeshOpacity(id,value)=>{if let Some(i)=a.mesh_scene_ids.iter().position(|v|v==id){if let Some(s)=a.mesh_scene_styles.get_mut(i){s.opacity=(*value).min(100);}}},
                    Message::MeshTint(id,value)=>{if let Some(i)=a.mesh_scene_ids.iter().position(|v|v==id){if let Some(s)=a.mesh_scene_styles.get_mut(i){s.tint=*value;}}},
                    Message::MeshIsolate(id)=>{if let Some(i)=a.mesh_scene_ids.iter().position(|v|v==id){crate::mesh_viewer::scene::isolate(&mut a.mesh_scene_styles,i);}},
                    Message::MeshShowAll(visible)=>{for s in &mut a.mesh_scene_styles{s.visible=*visible;}},
                    Message::MeshMode(mode)=>{if *mode!=crate::mesh_viewer::gpu::DisplayMode::ScanColors||preview.mesh.as_ref().is_some_and(|m|m.colors().is_some()){a.mesh_mode=*mode;if *mode==crate::mesh_viewer::gpu::DisplayMode::Wireframe{a.mesh_measurement.disable();}}},
                    Message::MeshDrag(_,_,dx,dy,pan)=>{
                        let mut camera=crate::mesh_viewer::gpu::Camera{yaw:preview.yaw,pitch:preview.pitch,zoom:preview.zoom,pan:preview.pan};
                        camera.drag(*dx,*dy,*pan);
                        preview.yaw=camera.yaw;preview.pitch=camera.pitch;preview.pan=camera.pan;
                    },
                    Message::MeshWheel(_,_,steps)=>{
                        let mut camera=crate::mesh_viewer::gpu::Camera{yaw:preview.yaw,pitch:preview.pitch,zoom:preview.zoom,pan:preview.pan};
                        camera.wheel(*steps);preview.zoom=camera.zoom;
                    },
                    Message::RotateMesh(step)=>preview.yaw=(preview.yaw+*step as f32*0.35).rem_euclid(std::f32::consts::TAU),
                    Message::ZoomMesh(step)=>preview.zoom=(preview.zoom*1.2f32.powi(*step as i32)).clamp(0.25,8.0),
                    Message::PanMesh(x,y)=>{preview.pan[0]=(preview.pan[0]+*x as f32*0.08).clamp(-0.4,0.4);preview.pan[1]=(preview.pan[1]+*y as f32*0.08).clamp(-0.4,0.4);},
                    Message::OrientMesh(axis)=>{if let Some((yaw,pitch))=crate::mesh_viewer::gpu::orientation(axis){preview.yaw=yaw;preview.pitch=pitch;preview.pan=[0.0,0.0];}},
                    Message::ResetMesh=>{preview.yaw=0.65;preview.pitch=0.38;preview.zoom=1.0;preview.pan=[0.0,0.0];},
                    _=>unreachable!(),
                }
                // Camera-only updates; the shader reuses the uploaded indexed geometry.
            }
        }
        return Task::none();
    }
    if let Message::DigitalTargetsFinished(token,query,page,result)=&msg{
        if a.digital_target_job!=Some(*token){return Task::none();}
        a.digital_target_job=None;
        // The worker may finish after a role/session change. Reauthorize before
        // displaying patient-bearing results, not only before their eventual use.
        let valid=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(db,account)|{
            auth::current(db,account.id).is_ok_and(|current|current.role==account.role&&current.session_version==account.session_version&&super::permissions::page_allowed(current.role,a.page))
        });
        if !valid{*a=start();a.message="Session expirée.".into();return Task::none();}
        if a.digital_target_query!=*query||a.digital_selected.is_none()&&a.digital_drop.is_empty(){return Task::none();}
        match result{Ok((rows,more))=>{a.digital_targets=rows.clone();a.digital_target_page=*page;a.digital_target_more=*more;},Err(e)=>a.message=e.clone()}
        return Task::none();
    }
    if matches!(&msg,Message::SearchDigitalTargets|Message::DigitalTargetPage(_)){
        if a.digital_target_job.is_some()||a.digital_selected.is_none()&&a.digital_drop.is_empty(){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if !super::permissions::allowed(account.role,&msg)||!super::permissions::workspace_allowed(a.page,&msg){return Task::none();}
        let page=match msg{Message::DigitalTargetPage(true) if a.digital_target_more=>a.digital_target_page.saturating_add(1),Message::DigitalTargetPage(false)=>a.digital_target_page.saturating_sub(1),_=>0};
        let query=a.digital_target_query.clone();let worker_query=query.clone();let token=crate::pdf_viewer::next_token();
        let(tx,rx)=futures_channel::oneshot::channel();
        if std::thread::Builder::new().name("novalab-destination-search".into()).spawn(move||{let _=tx.send(database::asset_target_page(&db,&account,&worker_query,page));}).is_err(){a.message="Recherche indisponible.".into();return Task::none();}
        a.digital_target_job=Some(token);a.digital_target=None;a.digital_targets.clear();
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Recherche interrompue.".into()))},move|result|Message::DigitalTargetsFinished(token,query.clone(),page,result));
    }
    if let Message::DigitalBitmapFit(order,id,_)|Message::DigitalBitmapExpand(order,id)=&msg{
        if !preview_visible(a,*order,*id)||!pdf_session_valid(a){a.digital_preview=None;return Task::none();}
        let Some((owner,asset,p))=a.digital_preview.as_ref()else{return Task::none();};
        if (owner,asset)!=(order,id)||p.image.is_none(){return Task::none();}
        if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(db,actor)|{
            let current=match order{Some(order)=>database::linked_payload(db,actor,*order,*id),None=>database::inbox_payload(db,actor,*id)};
            current.is_ok_and(|v|p.revision.as_ref()==Some(&v))
        }){a.digital_preview=None;return Task::none();}
        if let Some((_,_,p))=a.digital_preview.as_mut(){
            match &msg{
                Message::DigitalBitmapFit(_,_,actual)=>p.bitmap_actual=*actual,
                Message::DigitalBitmapExpand(..)=>p.bitmap_expanded=!p.bitmap_expanded,
                _=>{}
            }
            p.bitmap_epoch=crate::pdf_viewer::next_token();
        }
        return Task::none();
    }
    if let Message::DigitalPdfStep(order,id,delta)=&msg{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.digital_preview_job.is_some()||a.update_busy||
            !preview_visible(a,*order,*id){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        let Some((owner,asset,p))=a.digital_preview.as_ref()else{return Task::none();};
        if (owner,asset)!=(order,id){return Task::none();}
        let Some(pdf)=p.pdf.as_ref()else{return Task::none();};
        let Some(page)=pdf.step(*delta)else{return Task::none();};
        let revision=pdf.revision.clone();
        let order=*order;let id=*id;
        let current=match order{Some(order)=>database::linked_payload(&db,&account,order,id),None=>database::inbox_payload(&db,&account,id)};
        if !current.is_ok_and(|value|value==revision){a.digital_preview=None;return Task::none();}
        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-pdf-asset".into()).spawn(move||{
            let _=tx.send(crate::digital_storage::preview_pdf_page(&db,&account,order,id,page,&revision));
        });
        if worker.is_err(){a.message="Chargement PDF indisponible.".into();return Task::none();}
        a.digital_preview_job=Some((token,order,id));
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Aperçu interrompu.".into()))},move|result|Message::DigitalPreviewFinished(token,order,id,result));
    }
    let preview_request=match &msg{
        Message::PreviewDigitalAsset(id)=>Some((None,*id)),
        Message::PreviewLinkedAsset(order,id)=>Some((Some(*order),*id)),
        _=>None,
    };
    if let Some((order,id))=preview_request{
        if a.digital_job.is_some()||a.backup_job.is_some()||a.digital_preview_job.is_some()||!preview_visible(a,order,id){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        a.digital_preview=None;a.mesh_expanded=false;a.mesh_mode=Default::default();a.mesh_projection=Default::default();a.mesh_section=Default::default();a.mesh_measurement=Default::default();a.mesh_inspection=Default::default();a.mesh_integrity=Default::default();a.mesh_scene_ids.clear();a.mesh_scene_styles.clear();
        let worker=std::thread::Builder::new().name("novalab-file-preview".into()).spawn(move||{
            let result=match order{Some(order)=>crate::digital_storage::preview_linked(&db,&account,order,id),None=>crate::digital_storage::preview_inbox(&db,&account,id)};
            let _=tx.send(result);
        });
        if worker.is_err(){a.message="Aperçu indisponible.".into();return Task::none();}
        a.digital_preview_job=Some((token,order,id));
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Aperçu interrompu.".into()))},move|result|Message::DigitalPreviewFinished(token,order,id,result));
    }
    if let Message::DigitalRecoveryFinished(token,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        a.message=match result{
            Ok(r) if r.recovered+r.unresolved+r.orphaned==0=>"Base locale prête.".into(),
            Ok(r) if r.unresolved+r.orphaned==0=>"Récupération numérique terminée.".into(),
            Ok(_)=>"Récupération numérique : des éléments nécessitent une vérification. Données conservées.".into(),
            Err(_)=>"Vérification du stockage numérique indisponible. Données conservées.".into(),
        };
        return Task::none();
    }
    if let Message::DigitalReviewFinished(token,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.active&&new.session_version==old.session_version&&new.role==old.role));
        if !authorized{*a=start();return Task::none();}
        match result{
            Ok(reviews) if reviews.len()==a.digital_drop.len()=>{
                for (entry,review) in a.digital_drop.iter_mut().zip(reviews){
                    if review.category!=database::AssetCategory::Unclassified{entry.category=review.category;}
                    entry.review=Some(review.clone());
                }
                a.digital_error.clear();a.message="Examen terminé. Vérifiez le classement et la destination avant l’import.".into();
            },
            Ok(_)=>a.digital_error="La sélection a changé ; relancez son examen.".into(),
            Err(error)=>a.digital_error=error.clone(),
        }
        return Task::none();
    }
    if let Message::DigitalImportFinished(token,count,failures)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role));
        if !authorized{*a=start();return Task::none();}
        a.digital_drop=failures.iter().map(|(entry,_)|entry.clone()).collect();
        a.digital_error=failures.iter().map(|(entry,e)|format!("{} : {e}",entry.path.file_name().unwrap_or(entry.path.as_os_str()).to_string_lossy())).collect::<Vec<_>>().join("\n");
        if let Some(target)=a.digital_target.as_ref().filter(|_|!a.digital_drop_inbox){
            if case_order_selected(a,target.order){if let Some((db,account))=a.path.as_ref().zip(a.account.as_ref()){match database::linked_assets(db,account,target.order){Ok(rows)=>{a.digital_order=Some(target.order);a.digital_linked=rows;},Err(_)=>{a.digital_order=None;a.digital_linked.clear();}}}}
            a.message=format!("{count} élément(s) associé(s) à {}. {} échec(s).",target.label,failures.len());
        }else{a.message=format!("{count} élément(s) importé(s) dans À classer. {} échec(s).",failures.len());}
        if failures.is_empty(){a.digital_drop_order=None;a.digital_drop_inbox=false;a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();}
        let result=if matches!(a.page,Page::DigitalInbox|Page::Dossiers){refresh(a)}else{super::loading::refresh_shelf_count(a)};
        if let Err(e)=result{a.message.push_str(&format!(" | {e}"));}
        return Task::none();
    }
    if let Message::LinkedExportFinished(token,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role));
        if !authorized{*a=start();return Task::none();}
        a.message=match result{Ok(Some(path))=>format!("Copie vérifiée : {}",path.display()),Ok(None)=>"Export annulé.".into(),Err(e)=>format!("Export impossible : {e}")};return Task::none();
    }
    if let Message::BlenderHandoffFinished(token,result)=&msg{
        if a.digital_job!=Some(*token){return Task::none();}
        a.digital_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.active&&new.session_version==old.session_version&&new.role==old.role));
        if !authorized{*a=start();return Task::none();}
        a.message=match result{
            Ok(Some((session,true)))=>{a.blender_returns.retain(|s|!(s.order==session.order&&s.asset==session.asset));a.blender_returns.push(session.clone());"Blender : démarrage demandé. Utilisez Envoyer à Novalab, puis examinez le retour.".into()},
            Ok(Some((session,false)))=>format!("Blender n’a pas démarré ; copie conservée : {}",session.folder.display()),
            Ok(None)=>"Transfert annulé.".into(),Err(e)=>format!("Transfert Blender impossible : {e}")};return Task::none();
    }
    if a.digital_job.is_some(){return Task::none();}
    // Backup owns an exclusive UI operation until its worker returns.
    // In particular, restore, logout and installer launch cannot race it.
    if let Message::RecoveryFinished(token,result)=&msg{
        if a.backup_job!=Some(*token){return Task::none();}
        a.backup_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==Role::Admin));
        if !authorized{*a=start();return Task::none();}
        match result{Ok(Some(path))=>a.message=format!("Dossier de récupération vérifié : {}. Les données actives sont inchangées.",path.display()),Ok(None)=>{},Err(e)=>a.message=format!("Récupération impossible : {e}")}
        return Task::none();
    }
    if let Message::UpdatePrepared(token,result)=&msg{
        if a.backup_job!=Some(*token){return Task::none();}
        a.backup_job=None;a.update_busy=false;
        let Some((p,old))=a.path.as_ref().zip(a.account.as_ref()) else{return Task::none();};
        if !auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==Role::Admin){*a=start();return Task::none();}
        match result{
            Ok(saved)=>{
                if let Some(download)=&a.update_downloaded{
                    match updates::launch_prepared(p,download){
                        Ok(())=>return iced::exit(),
                        Err(e)=>a.update_status=format!("Installation impossible : {e}. Sauvegarde : {}",saved.display()),
                    }
                }
            },
            Err(e)=>a.update_status=format!("Installation annulée : {e}"),
        }
        return Task::none();
    }
    if let Message::BackupVerified(token,result)=&msg{
        if a.backup_job!=Some(*token){return Task::none();}
        a.backup_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|
            auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==Role::Admin));
        if !authorized{*a=start();return Task::none();}
        match result{Ok(Some(path))=>a.message=format!("Sauvegarde complète vérifiée : {}",path.display()),Ok(None)=>{},Err(e)=>a.message=format!("Vérification impossible : {e}")}
        return Task::none();
    }
    if let Message::BackupFinished(token,result)=&msg{
        if a.backup_job!=Some(*token){return Task::none();}
        a.backup_job=None;
        let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|
            auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role));
        if !authorized{*a=start();return Task::none();}
        match result{
            Ok(Some(path))=>a.message=format!("Sauvegarde vérifiée : {}",path.display()),
            Ok(None)=>{},
            Err(e)=>a.message=format!("Sauvegarde impossible : {e}"),
        }
        return Task::none();
    }
    if let Message::ProfilePhotoChosen(token,result)=&msg {
        if a.profile_photo_job!=Some(*token){return Task::none();}
        a.profile_photo_job=None;
        let Some((p,account))=a.path.as_ref().zip(a.account.as_ref()) else{return Task::none();};
        if !auth::current(p,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role){
            *a=start();return Task::none();
        }
        match result {
            Ok(Some(bytes))=>match crate::profiles::save_photo(p,account,Some(bytes)){
                Ok(())=>{a.profile_photo=crate::profiles::photo_handle(Some(bytes.clone()));a.message="Photo enregistrée.".into();},
                Err(e)=>a.message=e,
            },
            Ok(None)=>a.message="Sélection annulée.".into(),
            Err(e)=>a.message=e.clone(),
        }
        return Task::none();
    }
    if a.backup_job.is_some(){return Task::none();}
    if let Message::OpenLinkedInBlender(order,asset)=&msg{
        if !preview_visible(a,Some(*order),*asset)||a.update_busy||a.documents.case_job.is_some()||a.profile_photo_job.is_some()||a.documents.pdf_io_job.is_some()||a.documents.pdf_render_job.is_some()||a.digital_preview_job.is_some(){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
        if !matches!(account.role,Role::Admin|Role::Technician)||!auth::current(&db,account.id).is_ok_and(|new|new.active&&new.session_version==account.session_version&&new.role==account.role){return Task::none();}
        a.blender_returns.retain(|s|s.actor==account.id&&s.session_version==account.session_version);
        if a.blender_returns.len()>=32{a.message="Fermez un transfert Blender avant d’en ouvrir un autre (limite : 32).".into();return Task::none();}
        if a.blender_returns.iter().any(|s|s.order==*order&&s.asset==*asset&&s.actor==account.id&&s.session_version==account.session_version){a.message="Un transfert est déjà ouvert. Examinez le retour ou utilisez Fermer le transfert.".into();return Task::none();}
        let (order,asset)=(*order,*asset);let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-blender-handoff".into()).spawn(move||{
            let result=(||->Result<Option<(crate::integrations::blender::ReturnSession,bool)>,String>{
                use crate::integrations::blender;
                let original=database::linked_payload(&db,&account,order,asset)?;
                if blender::format(&original.1).is_none(){return Err("Format non pris en charge.".into());}
                let Some(exe)=rfd::FileDialog::new().set_title("Choisir blender.exe (installation de confiance)").add_filter("Blender",&["exe"]).pick_file()else{return Ok(None);};
                let app=blender::validate_executable(&exe)?;
                let Some(folder)=rfd::FileDialog::new().set_title("Choisir un dossier local protégé pour la copie de travail").pick_folder()else{return Ok(None);};
                if database::linked_payload(&db,&account,order,asset)?!=original{return Err("Association modifiée.".into());}
                let folder=blender::create_session_folder(&folder,&db)?;
                let (copy,kind)=match crate::digital_storage::export_blender_copy(&db,&account,order,asset,&folder){Ok(v)=>v,Err(e)=>{let _=std::fs::remove_dir(&folder);return Err(e);}};
                let launched=database::linked_payload(&db,&account,order,asset).is_ok_and(|v|v==original)&&blender::launch_copy(&app,&copy,kind).is_ok();
                let session=blender::ReturnSession{order,asset,actor:account.id,session_version:account.session_version,folder,kind,original};
                Ok(Some((session,launched)))
            })();let _=tx.send(result);
        });
        if worker.is_err(){a.message="Transfert Blender indisponible.".into();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Transfert interrompu.".into()))},move|result|Message::BlenderHandoffFinished(token,result));
    }
    if let Message::ExportLinkedAsset(order,asset)=&msg{
        let selected=selected_case_order(a);
        if !a.account.as_ref().is_some_and(|user|super::permissions::page_allowed(user.role,a.page)){return Task::none();}
        if selected!=Some(*order)||a.digital_order!=Some(*order)||!a.digital_linked.iter().any(|f|f.id==*asset)||a.update_busy||a.documents.case_job.is_some()||a.profile_photo_job.is_some()||a.documents.pdf_io_job.is_some()||a.documents.pdf_render_job.is_some(){return Task::none();}
        let Some((db,account))=a.path.clone().zip(a.account.clone()) else{return Task::none();};
        if !auth::current(&db,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role){return Task::none();}
        let (order,asset)=(*order,*asset);let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-digital-export".into()).spawn(move||{
            let result=(||->Result<Option<PathBuf>,String>{
                let (key,name,bytes,hash)=database::linked_payload(&db,&account,order,asset)?;
                let Some(folder)=rfd::FileDialog::new().set_title("Choisir un dossier local pour la copie").pick_folder() else{return Ok(None);};
                // Recheck the session and association after the dialog.
                if database::linked_payload(&db,&account,order,asset)?!=(key.clone(),name.clone(),bytes,hash.clone()){return Err("Association modifiée.".into());}
                crate::digital_storage::export_payload(&db,&key,&name,bytes,&hash,&folder).map(Some)
            })();let _=tx.send(result);
        });
        if let Err(e)=worker{a.message=e.to_string();return Task::none();}
        a.digital_job=Some(token);
        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Export interrompu.".into()))},move|result|Message::LinkedExportFinished(token,result));
    }
    // Capture the active order at first drop; never infer a destination at confirmation.
    match &msg{
        Message::PickReceptionFiles=>{
            if a.page!=Page::Orders || !a.rx.editor.is_new_order() || a.rx.cancel_confirm || a.rx.file_picker.is_some() || !pdf_session_valid(a){return Task::none();}
            let token=crate::pdf_viewer::next_token();
            let (sender,receiver)=futures_channel::oneshot::channel();
            let picker=std::thread::Builder::new().name("novalab-reception-files".into()).spawn(move||{
                let paths=rfd::FileDialog::new().set_title("Joindre des fichiers à la commande").pick_files().unwrap_or_default();
                let _=sender.send(paths);
            });
            if let Err(e)=picker{a.message=e.to_string();return Task::none();}
            a.rx.file_picker=Some(token);
            return Task::perform(async move{receiver.await.unwrap_or_default()},move|paths|Message::ReceptionFilesPicked(token,paths));
        },
        Message::ReceptionFilesPicked(token,paths)=>{
            if a.rx.file_picker==Some(*token) {
                a.rx.file_picker=None;
                if pdf_session_valid(a){super::prescription::stage_files(a,paths.iter().cloned());}
            }
            return Task::none();
        },
        Message::RemoveReceptionFile(index)=>{
            if a.page==Page::Orders && a.rx.editor.is_new_order() && !a.rx.cancel_confirm && *index<a.rx.staged_files.len(){
                a.rx.staged_files.remove(*index);
            }
            return Task::none();
        },
        Message::DroppedCaseFile(path)=>{
            if a.update_busy||a.documents.case_job.is_some()||a.profile_photo_job.is_some(){return Task::none();}
            let Some((db,account))=a.path.as_ref().zip(a.account.as_ref()) else{return Task::none();};
            if !allowed(account.role,&Message::ImportCaseFile)||!auth::current(db,account.id).is_ok_and(|new|new.active&&new.session_version==account.session_version&&new.role==account.role){return Task::none();}
            if a.page==Page::Orders && a.rx.editor.is_new_order(){
                super::prescription::stage_files(a,std::iter::once(path.clone()));
                return Task::none();
            }
            if a.rx.editor.is_open()||a.production.editor.is_open(){a.message="Terminez la saisie avant d’importer des fichiers.".into();return Task::none();}
            if a.digital_drop.is_empty(){
                let order=selected_case_order(a);
                a.digital_drop_order=match order{Some(id)=>match database::order_reference(db,id){Ok(reference)=>Some((id,reference)),Err(_)=>{a.message="Commande indisponible.".into();return Task::none();}},None=>None};
                a.digital_error.clear();a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();a.digital_drop_inbox=order.is_none();
                if let Some((id,reference))=a.digital_drop_order.as_ref(){
                    a.digital_target_query=reference.clone();
                    match database::asset_targets(db,account,reference){
                        Ok(rows)=>{let candidates:Vec<_>=rows.iter().filter(|target|target.order==*id).cloned().collect();if candidates.len()==1{a.digital_target=candidates.into_iter().next();}a.digital_targets=rows;if a.digital_target.is_none(){a.digital_error="Vérifiez la prothèse à associer, ou choisissez À classer.".into();}},
                        Err(error)=>{a.digital_error=error;a.digital_drop_inbox=false;}
                    }
                }
            }
            if !a.digital_drop.iter().any(|entry|&entry.path==path){if a.digital_drop.len()<crate::digital_storage::max_items(){a.digital_drop.push(crate::digital_storage::ImportEntry::new(path.clone()));}else{a.message="Limite de 500 éléments atteinte.".into();}}
            return Task::none();
        },
        Message::CancelDigitalDrop=>{a.digital_drop.clear();a.digital_drop_order=None;a.digital_drop_inbox=false;a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();a.digital_error.clear();return Task::none();},
        Message::RemoveDigitalDrop(i)=>{if *i<a.digital_drop.len(){a.digital_drop.remove(*i);}if a.digital_drop.is_empty(){a.digital_drop_order=None;a.digital_drop_inbox=false;a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();a.digital_error.clear();}return Task::none();},
        Message::DigitalAllowDuplicate(i,allow)=>{if let Some(entry)=a.digital_drop.get_mut(*i){if entry.duplicate_detected{entry.allow_duplicate=*allow;}}return Task::none();},
        Message::DigitalCategory(i,category)=>{if let Some(entry)=a.digital_drop.get_mut(*i){entry.category=*category;}return Task::none();},
        Message::ConfirmDigitalImport=>{
            if a.digital_drop.is_empty()||a.update_busy||a.digital_job.is_some()||a.documents.case_job.is_some()||a.profile_photo_job.is_some()||a.documents.pdf_io_job.is_some()||a.documents.pdf_render_job.is_some(){return Task::none();}
            let Some((db,account))=a.path.clone().zip(a.account.clone()) else{return Task::none();};
            if !auth::current(&db,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role){a.digital_error="Session indisponible.".into();return Task::none();}
            let entries=a.digital_drop.clone();let token=crate::pdf_viewer::next_token();
            if entries.iter().any(|entry|entry.review.is_none()){
                let(tx,rx)=futures_channel::oneshot::channel();
                let worker=std::thread::Builder::new().name("novalab-import-review".into()).spawn(move||{let _=tx.send(super::import_intake::review(&db,&account,&entries));});
                if let Err(error)=worker{a.digital_error=format!("Examen impossible : {error}");return Task::none();}
                a.digital_job=Some(token);
                return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Examen interrompu.".into()))},move|result|Message::DigitalReviewFinished(token,result));
            }
            if entries.iter().any(|entry|entry.review.as_ref().is_some_and(|review|!review.can_import)){
                a.digital_error="Retirez les éléments non vérifiés ou choisissez une source compatible.".into();return Task::none();
            }
            if !a.digital_drop_inbox&&a.digital_target.is_none(){a.digital_error="Choisissez une commande ou À classer comme destination.".into();return Task::none();}
            let target=if a.digital_drop_inbox{None}else{a.digital_target.clone()};
            let(tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-digital-import".into()).spawn(move||{let result=match target{Some(target)=>crate::digital_storage::import_target_batch(&db,&account,&target,entries),None=>crate::digital_storage::import_batch(&db,&account,entries)};let _=tx.send(result);});
            if let Err(e)=worker{a.digital_error=e.to_string();return Task::none();}
            a.digital_job=Some(token);a.digital_error.clear();
            let retry=a.digital_drop.clone();
            return Task::perform(async move{rx.await.unwrap_or_else(|_|(0,retry.into_iter().map(|entry|(entry,"Import interrompu : vérifiez la boîte avant de réessayer.".into())).collect()))},move|(count,failures)|Message::DigitalImportFinished(token,count,failures));
        },
        _=>{}
    }
    if matches!(&msg,Message::RestoreBackup){a.inventory.online_job=None;a.inventory.online_result=None;a.inventory.online_source=None;}
    if matches!(&msg,Message::LookupProductOnline|Message::CancelProductLookup|Message::ProductLookupFinished(..)|Message::UseProductCandidate(_)){
        let Some((db,account))=a.path.as_ref().zip(a.account.as_ref()) else{return Task::none();};
        if a.page!=Page::Stock||!a.inventory.scan_open||!auth::current(db,account.id).is_ok_and(|new|new.role==Role::Admin&&new.session_version==account.session_version){return Task::none();}
        let Some(found)=a.inventory.scan_match.as_ref().filter(|m|m.item_id.is_none()) else{return Task::none();};
        match msg{
            Message::LookupProductOnline=>{
                if a.inventory.online_job.is_some(){return Task::none();}
                let Some(di)=crate::product_lookup::identifier(&found.code) else{a.inventory.online_result=Some(Err("GTIN non pris en charge. Utilisez la saisie manuelle.".into()));return Task::none();};
                let token=crate::pdf_viewer::next_token();let (sender,receiver)=futures_channel::oneshot::channel();
                let cache_path=db.parent().unwrap_or_else(||std::path::Path::new(".")).join("product-discovery-cache.db");
                let worker=std::thread::Builder::new().name("novalab-product-lookup".into()).spawn(move||{let _=sender.send(crate::product_lookup::lookup(&di,&cache_path));});
                if let Err(e)=worker{a.inventory.online_result=Some(Err(e.to_string()));return Task::none();}
                a.inventory.online_job=Some(token);a.inventory.online_result=None;
                return Task::perform(async move{receiver.await.unwrap_or_else(|_|Err("Recherche interrompue.".into()))},move|result|Message::ProductLookupFinished(token,result));
            },
            Message::CancelProductLookup=>{a.inventory.online_job=None;},
            Message::ProductLookupFinished(token,result)=>{if a.inventory.online_job==Some(token){a.inventory.online_job=None;a.inventory.online_result=Some(result);}},
            Message::UseProductCandidate(index)=>{
                let Some(Ok(crate::product_lookup::Lookup::Found(candidates)))=a.inventory.online_result.as_ref() else{return Task::none();};
                if let Some(c)=candidates.get(index).cloned(){
                    // Never overwrite an existing selected article or manually entered identity.
                    if a.inventory.receipt_item.is_some()||!a.inventory.receipt_name.trim().is_empty()||!a.inventory.receipt_manufacturer.trim().is_empty()||!a.inventory.product.reference.trim().is_empty()||!a.inventory.product.brand.trim().is_empty()||!a.inventory.product.line.trim().is_empty()||!a.inventory.product.attributes.is_empty(){a.message="Des données sont déjà saisies. Vérifiez-les ou recommencez le scan avant l’import.".into();return Task::none();}
                    a.inventory.receipt_new=true;a.inventory.receipt_name=c.name.clone();a.inventory.receipt_manufacturer.clear();a.inventory.product.brand=c.brand.clone();a.inventory.product.reference=c.reference.clone();
                    a.inventory.online_source=Some(c);a.message="Vérifiez les données proposées et choisissez la famille et l’unité.".into();
                }
            },
            _=>{}
        }
        return Task::none();
    }
    if a.profile_photo_job.is_some() && matches!(&msg,Message::ChooseProfilePhoto|Message::RemoveProfilePhoto|Message::Logout|Message::RestoreBackup|Message::SavePassword|Message::BackupNow|Message::BackupExternal|Message::VerifyBackup|Message::RecoverComplete|Message::InstallUpdate){
        a.message="Fermez la sélection de photo avant cette opération.".into();return Task::none();
    }
    if matches!(&msg,Message::ChooseProfilePhoto){
        let Some((p,account))=a.path.as_ref().zip(a.account.as_ref()) else{return Task::none();};
        if a.page!=Page::MyAccount||!auth::current(p,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role){return Task::none();}
        let token=crate::pdf_viewer::next_token();
        let (sender,receiver)=futures_channel::oneshot::channel();
        let worker=std::thread::Builder::new().name("novalab-profile-photo".into()).spawn(move||{
            let result=rfd::FileDialog::new().set_title("Choisir une photo de profil")
                .add_filter("Image PNG ou JPEG",&["png","jpg","jpeg"]).pick_file()
                .map(|path|crate::profiles::decode_photo(&path)).transpose();
            let _=sender.send(result);
        });
        if let Err(e)=worker{a.message=format!("Sélection impossible : {e}");return Task::none();}
        a.profile_photo_job=Some(token);
        a.message="Sélection de la photo en cours…".into();
        return Task::perform(async move{receiver.await.unwrap_or_else(|_|Err("Sélection interrompue.".into()))},move|result|Message::ProfilePhotoChosen(token,result));
    }
    if matches!(&msg,Message::BackupNow|Message::BackupExternal|Message::VerifyBackup|Message::RecoverComplete){
        let Some((p,account))=a.path.clone().zip(a.account.as_ref()) else{return Task::none();};
        if a.page!=Page::Settings||!auth::current(&p,account.id).is_ok_and(|new|new.role==Role::Admin&&new.session_version==account.session_version){return Task::none();}
        if a.documents.case_job.is_some()||a.documents.pdf_io_job.is_some()||a.documents.pdf_render_job.is_some()||a.update_busy{
            a.message="Terminez les opérations en cours avant la sauvegarde.".into();return Task::none();
        }
        if matches!(&msg,Message::RecoverComplete){
            let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-recovery".into()).spawn(move||{
                let result=(||->Result<Option<PathBuf>,String>{
                    let Some(source)=rfd::FileDialog::new().set_title("Choisir une sauvegarde complète de confiance").pick_folder() else{return Ok(None);};
                    let Some(destination)=rfd::FileDialog::new().set_title("Choisir le dossier de récupération distinct").pick_folder() else{return Ok(None);};
                    let root=p.parent().and_then(std::path::Path::parent).ok_or("Dossier Novalab indisponible.")?.canonicalize().map_err(|e|e.to_string())?;
                    let target=destination.canonicalize().map_err(|e|e.to_string())?;
                    if target.starts_with(&root){return Err("Choisissez un dossier extérieur à Novalab.".into());}
                    backup::recover_complete(&source,&destination).map(Some)
                })();let _=tx.send(result);
            });
            if let Err(e)=worker{a.message=format!("Récupération impossible : {e}");return Task::none();}
            a.backup_job=Some(token);
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Récupération interrompue.".into()))},move|result|Message::RecoveryFinished(token,result));
        }
        if matches!(&msg,Message::BackupExternal|Message::VerifyBackup){
            let verify=matches!(&msg,Message::VerifyBackup);
            let token=crate::pdf_viewer::next_token();
            let (tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-backup-destination".into()).spawn(move||{
                let selected=rfd::FileDialog::new().set_title(if verify{"Choisir le dossier .novalab-backup à vérifier"}else{"Choisir un dossier local ou un support externe protégé"}).pick_folder();
                let result=match selected{None=>Ok(None),Some(dir)=>if verify{backup::verify_complete(&dir).map(|_|Some(dir))}else{backup::create_complete_at(&p,&dir).map(Some)}};
                let _=tx.send(result);
            });
            if let Err(e)=worker{a.message=format!("Opération impossible : {e}");return Task::none();}
            a.backup_job=Some(token);
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Opération interrompue.".into()))},move|result|if verify{Message::BackupVerified(token,result)}else{Message::BackupFinished(token,result)});
        }
        return start_backup(a,p,false);
    }
    if matches!(&msg,Message::Login){
        let was_logged_in=a.account.is_some();
        update_state(a,msg);
        if !was_logged_in&&a.account.is_some(){
            if let Some(p)=a.path.clone(){return start_backup(a,p,true);}
        }
        return Task::none();
    }

    if let Message::CommercialChoice(field, None) = &msg {
        let field = *field;
        update_state(a, msg);
        if a.rx.editor.is_open() && !a.rx.cancel_confirm && a.rx.custom_commercial.contains(field) {
            return iced::widget::operation::focus(iced::widget::Id::new(field));
        }
        return Task::none();
    }
    if matches!(&msg,Message::CustomKind|Message::CustomMaterial){
        let kind=matches!(&msg,Message::CustomKind);
        update_state(a,msg);
        if a.rx.editor.is_open()&&!a.rx.cancel_confirm&&if kind{a.rx.rx_custom_kind}else{a.rx.rx_custom_material}{
            return iced::widget::operation::focus(iced::widget::Id::new(if kind{"rx-custom-kind"}else{"rx-custom-material"}));
        }
        return Task::none();
    }
    if matches!(&msg,Message::OpenConsumption(_)){
        update_state(a,msg);
        return if a.production.consumption.is_some(){iced::widget::operation::focus(iced::widget::Id::new("production-material-scanner"))}else{Task::none()};
    }
    if matches!(&msg,Message::ToggleStockScan){
        update_state(a,msg);
        return if a.inventory.scan_open{iced::widget::operation::focus(iced::widget::Id::new("stock-scanner"))}else{Task::none()};
    }
    if matches!(&msg,Message::ToggleScan){
        update_state(a,msg);
        return if a.scan_open{iced::widget::operation::focus(iced::widget::Id::new("order-scanner"))}else{Task::none()};
    }
    if let Message::FocusTab(backwards) = msg {
        return if backwards { iced::widget::operation::focus_previous() } else { iced::widget::operation::focus_next() };
    }
    // Restore the linked preview through the normal permission-checked worker.
    if matches!(&msg,Message::Navigate(Page::Dossiers))&&a.page!=Page::Dossiers{
        update_state(a,msg);
        if a.page==Page::Dossiers{
            if let Some((order,asset))=a.inspected_order.zip(a.dossier_resume.as_ref().and_then(|s|s.asset)){
                if preview_visible(a,Some(order),asset){return Task::batch([schedule_pdf(a),update_inner(a,Message::PreviewLinkedAsset(order,asset))]);}
            }
        }
        return schedule_pdf(a);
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
                Message::InstallUpdate=>{
                    if a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some()||a.documents.pdf_io_job.is_some()||a.documents.pdf_render_job.is_some()||a.production.cost_draft_pending()||a.plan_editor.dirty||a.plan_editor.overhead_dirty||a.resource_editor.dirty||a.inventory.recipe.dirty||super::commercial::receipt_dirty(a){
                        a.update_status="Terminez les imports et les brouillons avant l’installation.".into();return Task::none();
                    }
                    if let Some(download)=a.update_downloaded.clone(){
                        let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
                        let worker=std::thread::Builder::new().name("novalab-update-backup".into()).spawn(move||{let _=tx.send(updates::prepare_install(&p,&download));});
                        if let Err(e)=worker{a.update_status=format!("Préparation impossible : {e}");return Task::none();}
                        a.backup_job=Some(token);a.update_busy=true;a.update_status="Sauvegarde complète avant installation…".into();
                        return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Préparation interrompue.".into()))},move|result|Message::UpdatePrepared(token,result));
                    }
                },
                _=>{}
            }
            return Task::none();
        },
        Message::UpdatesChecked(result)=>{a.update_busy=false;match result{Ok(Some(v))=>{a.update_status=format!("Build {} disponible",v.build);a.update_available=Some(v);},Ok(None)=>a.update_status="Aucune mise à jour disponible sur ce canal.".into(),Err(e)=>a.update_status=e}return Task::none();},
        Message::UpdateDownloaded(result)=>{a.update_busy=false;match result{Ok(v)=>{a.update_downloaded=Some(v);a.update_status="Téléchargement vérifié. Confirmez l’installation.".into();},Err(e)=>a.update_status=e}return Task::none();},
        Message::MigrateLegacy(folder,name)=>return super::documents::migrate_legacy(a,folder,name),
        Message::LegacyMigrated(token,order,result)=>{
            if a.documents.case_job!=Some(token){return Task::none();}
            a.documents.case_job=None;
            if !a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(db,old)|auth::current(db,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role)){return Task::none();}
            if case_order_selected(a,order){if let Some((db,actor))=a.path.as_ref().zip(a.account.as_ref()){match database::linked_assets(db,actor,order){Ok(rows)=>{a.digital_order=Some(order);a.digital_linked=rows;},Err(_)=>{a.digital_order=None;a.digital_linked.clear();}}}}
            a.message=match result{Ok(true)=>"Copie enregistrée dans le dossier numérique ; original conservé.".into(),Ok(false)=>"Ce contenu est déjà enregistré dans la commande.".into(),Err(e)=>e};
            return Task::none();
        },
        Message::CaseFilesPicked(token,order,reference,paths)=>{
            if a.documents.case_job!=Some(token){return Task::none();}
            a.documents.case_job=None;
            if !case_order_selected(a,order)||a.rx.editor.is_open()||a.production.editor.is_open()||!a.digital_drop.is_empty(){return Task::none();}
            let Some((db,account))=a.path.as_ref().zip(a.account.as_ref())else{return Task::none();};
            if !auth::current(db,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role)||database::order_reference(db,order).ok().as_deref()!=Some(reference.as_str()){return Task::none();}
            if paths.is_empty(){return Task::none();}
            if paths.len()>crate::digital_storage::max_items(){a.message="Limite de 500 éléments par import.".into();return Task::none();}
            a.digital_drop_order=Some((order,reference.clone()));a.digital_error.clear();a.digital_drop_inbox=false;a.digital_target=None;a.digital_target_query=reference.clone();
            match database::asset_targets(db,account,&reference){Ok(rows)=>{let candidates:Vec<_>=rows.iter().filter(|target|target.order==order).cloned().collect();if candidates.len()==1{a.digital_target=candidates.into_iter().next();}a.digital_targets=rows;if a.digital_target.is_none(){a.digital_error="Vérifiez la prothèse à associer avant l’import.".into();}},Err(error)=>a.digital_error=error}
            for path in paths{if !a.digital_drop.iter().any(|e|e.path==path){a.digital_drop.push(crate::digital_storage::ImportEntry::new(path));}}
            return Task::none();
        },
        Message::PickCaseFiles=>return start_case_job(a,None),
        Message::ImportCaseFile=>return start_case_job(a,Some(vec![PathBuf::from(a.documents.case_source.trim().trim_matches('"'))])),
        Message::ExportLinkedAsset(..)|Message::LinkedExportFinished(..)|Message::DroppedCaseFile(_)|Message::CancelDigitalDrop|Message::RemoveDigitalDrop(_)|Message::DigitalCategory(..)|Message::DigitalAllowDuplicate(..)|Message::ConfirmDigitalImport|Message::DigitalReviewFinished(..)|Message::DigitalImportFinished(..)|Message::DigitalRecoveryFinished(..)=>return Task::none(),
        Message::CaseJobFinished(token,order,folder,result)=>{
            if a.documents.case_job!=Some(token){return Task::none();}
            a.documents.case_job=None;
            let authorized=a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&allowed(new.role,&Message::ImportCaseFile)));
            if !authorized{*a=start();return Task::none();}
            if a.documents.case_order==Some(order){reload_case(a);}
            if case_order_selected(a,order){if let Some((db,account))=a.path.as_ref().zip(a.account.as_ref()){match database::linked_assets(db,account,order){Ok(rows)=>{a.digital_order=Some(order);a.digital_linked=rows;},Err(_)=>{a.digital_order=None;a.digital_linked.clear();}}}}
            a.message=match result{
                Ok((0,errors)) if errors.is_empty()=>"Import annulé.".into(),
                Ok((n,errors))=>format!("{n} fichier(s) associé(s) à la commande. {}",errors.join(" | ")),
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
        Message::OpenPrintChooser(order,prosthesis)=>{
            if !pdf_session_valid(a)||!matches!(a.page,Page::Orders|Page::Production|Page::Deliveries)||!case_order_selected(a,order)||!thermal_target(a,order,prosthesis)||a.documents.pdf_io_job.is_some()||a.documents.case_job.is_some()||a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.production.editor.is_open(){return Task::none();}
            a.documents.print_choice=Some((order,prosthesis,crate::pdf_viewer::PrintFormat::A4));
            return Task::none();
        },
        Message::ClosePrintChooser=>{a.documents.print_choice=None;return Task::none();},
        Message::ChoosePrintFormat(format)=>{if let Some(choice)=a.documents.print_choice.as_mut(){choice.2=format;}return Task::none();},
        Message::PreviewPrintChoice=>{
            let Some((order,prosthesis,format))=a.documents.print_choice.take()else{return Task::none();};
            if !pdf_session_valid(a)||!case_order_selected(a,order)||!thermal_target(a,order,prosthesis)||a.documents.pdf_io_job.is_some(){return Task::none();}
            let action=match format{crate::pdf_viewer::PrintFormat::Ticket=>Message::ExportThermal(order,prosthesis),crate::pdf_viewer::PrintFormat::A4=>Message::ExportNavette(order,prosthesis),crate::pdf_viewer::PrintFormat::Barcode=>Message::ExportLabel(order)};
            if !allowed(a.account.as_ref().unwrap().role,&action)||!super::permissions::workspace_allowed(a.page,&action){return Task::none();}
            a.documents.pdf=None;
            update_state(a,action);
            if let Some(v)=a.documents.pdf.as_mut(){v.actual_size=a.path.as_ref().map(|db|crate::pdf_viewer::saved_actual(db,&v.path)).unwrap_or(true);}
            return schedule_pdf(a);
        },
        Message::PrintThermal(order,prosthesis)=>{
            if !pdf_session_valid(a)||!allowed(a.account.as_ref().unwrap().role,&msg)||!super::permissions::workspace_allowed(a.page,&msg)||!thermal_target(a,order,prosthesis)||a.documents.pdf_io_job.is_some(){return Task::none();}
            let settings=a.thermal_saved.clone();
            if settings.printer.trim().is_empty(){
                // The same primary action previews the ticket when no printer is configured.
                match thermal_ticket(a,order,prosthesis){Ok(path)=>{show_pdf(a,path);a.message="Imprimante non configurée : aperçu du ticket. Configurez la file Windows dans Paramètres.".into();return schedule_pdf(a);},Err(e)=>a.message=e}
                return Task::none();
            }
            let path=match thermal_ticket(a,order,prosthesis){Ok(p)=>p,Err(e)=>{a.message=e;return Task::none();}};
            let token=crate::pdf_viewer::next_token();
            let (tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-thermal-dispatch".into()).spawn(move||{let _=tx.send(crate::thermal::print(&path,&settings.printer,settings.width));});
            if let Err(e)=worker{a.message=e.to_string();return Task::none();}
            a.documents.pdf_io_job=Some(token);a.message="Envoi du ticket à l’imprimante…".into();
            return Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Impression interrompue ; vérifiez la file Windows.".into()))},move|r|Message::PdfIoDone(token,r));
        },
        Message::PdfPrint|Message::PdfSave|Message::PdfShare|Message::PdfOpen=>{
            if !pdf_session_valid(a)||a.documents.pdf_io_job.is_some(){return Task::none();}
            let Some(v)=&a.documents.pdf else{return Task::none();};
            let path=v.path.clone();let actual=v.actual_size;let db=a.path.clone();let token=crate::pdf_viewer::next_token();
            if matches!(&msg,Message::PdfPrint){if let Some(db)=a.path.as_ref(){if let Err(e)=crate::pdf_viewer::save_actual(db,&path,actual){a.message=format!("Préférence d’impression non enregistrée : {e}");}}}
            let (tx,rx)=futures_channel::oneshot::channel();
            let worker=std::thread::Builder::new().name("novalab-pdf-action".into()).spawn(move||{
                let result=match msg{Message::PdfPrint=>crate::pdf_viewer::print(&path,actual,db.as_deref()),Message::PdfSave=>crate::pdf_viewer::save_copy(&path,false),Message::PdfShare=>crate::pdf_viewer::save_copy(&path,true),_=>crate::pdf_viewer::open(&path)};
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
        Message::WindowResized(width)=>{a.window_width=width.max(320.0);return;},
        Message::ToggleNavigation=>{a.compact_nav=!a.compact_nav;return;},
        Message::ToggleNavGroup(group)=>{
            if a.account.is_some(){
                if a.compact_nav{a.compact_nav=false;a.nav_expanded|=group.bit();}
                else{a.nav_expanded^=group.bit();}
            }
            return;
        },
        Message::SelectLogin(id)=>{
            if a.account.is_none()&&!a.setup{if let Some(i)=a.remembered_accounts.iter().find(|i|i.id==*id){
                a.selected_login=Some(i.id);a.login_name=i.username.clone();a.password.clear();a.confirm.clear();a.remember_login=true;a.message.clear();
            }}return;
        },
        Message::OtherLogin=>{if a.account.is_none()&&!a.setup{a.selected_login=None;a.login_name.clear();a.password.clear();a.confirm.clear();a.remember_login=false;a.message.clear();}return;},
        Message::RememberLogin(value)=>{if a.account.is_none(){a.remember_login=*value;}return;},
        Message::ForgetLogin(id)=>{
            if a.account.is_none()&&!a.setup&&a.remembered_accounts.iter().any(|i|i.id==*id){
                if let Some(p)=a.path.as_ref(){match crate::login_memory::forget(p,*id){
                    Ok(())=>{a.remembered_accounts.retain(|i|i.id!=*id);if a.selected_login==Some(*id){a.selected_login=None;a.login_name.clear();a.password.clear();a.confirm.clear();a.remember_login=false;if let Some(i)=a.remembered_accounts.first(){a.selected_login=Some(i.id);a.login_name=i.username.clone();a.remember_login=true;}}a.message="Compte oublié sur cet appareil.".into();},
                    Err(_)=>a.message="Impossible de retirer le compte mémorisé.".into(),
                }}
            }return;
        },
        Message::LoginName(s)=>{if a.account.is_none()&&a.selected_login.is_none(){a.login_name=s.clone();}return;},
        Message::Password(s)=>{a.password=s.clone();return;},
        Message::Confirm(s)=>{a.confirm=s.clone();return;},
        Message::Logout=>{if a.plan_editor.dirty||a.plan_editor.overhead_dirty{a.message="Enregistrez ou annulez le modèle de production.".into();return;}if a.production.cost_draft_pending(){a.message="Enregistrez ou annulez la saisie de coût.".into();return;}if a.resource_editor.dirty{a.message="Enregistrez ou annulez la ressource.".into();return;}if a.inventory.recipe.dirty{a.message="Enregistrez ou annulez le modèle de consommation.".into();return;}if a.rx.editor.is_open()||a.order_metadata_edit.is_some(){a.message="Enregistrez ou annulez la saisie avant de vous déconnecter.".into();return;}if a.update_busy{a.message="Mise à jour en cours.".into();return;}if a.documents.case_job.is_some(){a.message="Import en cours : attendez la fin de la copie.".into();return;}*a=start();return;},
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
                let account=auth::login(p,&a.login_name,&a.password)?;
                if a.selected_login.is_some_and(|id|id!=account.id){return Err("Identifiants invalides.".into());}
                Ok(account)
            })();
            a.password.clear();a.confirm.clear();
            match result{Ok(account)=>{
                let mut memory_failed=false;
                if let Some(p)=&a.path {
                    let _=database::audit(p,&account.username,"Connexion","");
                    if a.remember_login{memory_failed=crate::login_memory::remember(p,&account).is_err();}
                }
                a.account=Some(account);a.message="Connecté.".into();
                if let Err(e)=refresh(a){a.message=e.to_string();}
                if memory_failed{a.message.push_str(" | Impossible de mémoriser le compte sur cet appareil.");}
            },Err(e)=>{a.message=e;a.failed_until=Some(std::time::Instant::now()+std::time::Duration::from_secs(2));}}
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
    let draft_only=a.rx.editor.is_open()&&matches!(&msg,Message::ToothDragStart(_)|Message::ToothDragEnter(_)|Message::SelectArch(_)|Message::Kind(_)|Message::Material(_)|Message::ShadeSystem(_)|Message::Shade(_)|Message::Teeth(_)|Message::ToggleTooth(_)|Message::ClearTeeth|Message::ToothRole(_,_)|Message::ToothShade(_,_)|Message::ToothNotes(_,_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::ProductRange(_)|Message::ProductSeries(_)|Message::MaterialStructure(_)|Message::CommercialChoice(..)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Technician(_)|Message::CustomKind|Message::CustomMaterial|Message::CustomKindText(_)|Message::CustomMaterialText(_)|Message::ToggleRxAdvanced|Message::ToggleRxUnits|Message::Reference(_)|Message::Due(_)|Message::Notes(_)|Message::ClientQuery(_)|Message::Dentist(_)|Message::ShiftCalendar(_)|Message::CalendarDay(_));
    let account=if draft_only{a.account.as_ref().unwrap().clone()}else{match auth::current(p,id){Ok(u)=>u,Err(_)=>{*a=start();a.message="Session fermée.".into();return;}}};
    if a.account.as_ref().is_some_and(|u|u.session_version!=account.session_version||u.role!=account.role){*a=start();a.message="Session expirée.".into();return;}
    let role=account.role;
    a.account=Some(account);
    if a.documents.case_job.is_some() && matches!(&msg,Message::RestoreBackup|Message::SavePassword){a.message="Import en cours : opération indisponible.".into();return;}
    if !allowed(role,&msg)||!super::permissions::page_allowed(role,a.page)||!super::permissions::workspace_allowed(a.page,&msg){a.message="Accès refusé pour cette opération.".into();return;}
    if a.billing.receipt_discard&&!matches!(&msg,Message::PaymentKeep|Message::PaymentDiscard){return;}
    // Selected record checks apply equally to administrators and staff.
    let target=match &msg{
        Message::Advance(id,_)|Message::AssignStaff(id,_)|Message::SaveTrace(id,_)|Message::Approve(id)|Message::Rework(id,_,_)|Message::History(id)|Message::OpenCosting(id)=>Some(*id),
        _=>None,
    };
    if target.is_some_and(|id|!a.production.prostheses.iter().any(|p|p.id==id)){a.message="Sélectionnez la prothèse dans la commande ouverte.".into();return;}
    match msg {
        Message::InboxListScrolled(_)=>{},
        Message::PickReceptionFiles|Message::ReceptionFilesPicked(..)|Message::RemoveReceptionFile(_)|Message::DismissFeedback(_)|Message::OpenPrintChooser(..)|Message::ClosePrintChooser|Message::ChoosePrintFormat(_)|Message::PreviewPrintChoice=>{},
        Message::PdfClose=>a.documents.pdf=None,
        Message::PdfExpand=>{if let Some(v)=&mut a.documents.pdf{v.expanded=!v.expanded;}},
        Message::PdfResize(split,ratio)=>{if let Some(v)=&mut a.documents.pdf{v.layout.resize(split,ratio.clamp(0.20,0.80));}},
        Message::PdfPage(delta)=>{if let Some(v)=&mut a.documents.pdf{v.page_delta(delta);}},
        Message::PdfZoom(delta)=>{if let Some(v)=&mut a.documents.pdf{v.zoom_delta(delta);}},
        Message::PdfFit(width)=>{if let Some(v)=&mut a.documents.pdf{v.fit=if width{crate::pdf_viewer::Fit::Width}else{crate::pdf_viewer::Fit::Page};}},
        Message::PdfActualSize(value)=>{if let Some(v)=&mut a.documents.pdf{v.actual_size=value;}},
        Message::HomeNewOrder=>{
            if !super::permissions::page_allowed(role,Page::Orders)||!can_leave_editor(a){return;}
            leave_workspace(a);a.page=Page::Orders;a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;
            if let Err(e)=refresh(a){a.message=e.to_string();return;}
            super::prescription::handle_prescription(a,Message::OpenPrescription(true),role);
        },
        Message::HomeOpenOrder(order,prosthesis,destination)=>{
            if !matches!(destination,Page::Orders|Page::Production|Page::Deliveries)||!super::permissions::page_allowed(role,destination){return;}
            let db=p.clone();
            if !can_leave_editor(a){return;}
            let found=match database::load_orders(&db){Ok(rows)=>rows.into_iter().find(|o|o.id==order&&o.status!="cancelled"&&o.status!="delivered"),Err(e)=>{a.message=e.to_string();return;}};
            let Some(found)=found else{a.message="Commande indisponible ; actualisez les priorités.".into();return;};
            let items=match database::load_prostheses(&db,order){Ok(rows)=>rows,Err(e)=>{a.message=e.to_string();return;}};
            if prosthesis.is_some_and(|id|!items.iter().any(|p|p.id==id&&p.stage!="livree")){a.message="Prothèse indisponible ; actualisez les priorités.".into();return;}
            if destination==Page::Deliveries&&!items.iter().any(|p|p.stage=="prete"){a.message="Aucune prothèse prête à livrer.".into();return;}
            leave_workspace(a);a.page=destination;a.search=found.reference.clone();a.filter=if destination==Page::Deliveries{super::OrderFilter::Ready}else{super::OrderFilter::All};a.show_cancelled_orders=false;
            if destination==Page::Production{a.production.order=Some(order);a.production.revised_due=crate::order_tools::display_date(&found.due);super::navigation::select_case_order(a,order,super::state::CaseTab::Production);}
            else{a.inspected_order=Some(order);a.inspected_prostheses=items;super::navigation::select_case_order(a,order,if destination==Page::Orders{super::state::CaseTab::Prescription}else{super::state::CaseTab::Summary});}
            a.case.restoration=prosthesis;
            if let Err(e)=refresh(a){a.message=e.to_string();return;}
            if destination==Page::Production{a.production.detail_id=prosthesis;}
        },
        Message::HomeStock(item)=>{
            if !super::permissions::page_allowed(role,Page::Stock){return;}
            let db=p.clone();if !can_leave_editor(a){return;}
            if !database::stock_items(&db).is_ok_and(|rows|rows.iter().any(|r|r.id==item)){a.message="Article indisponible.".into();return;}
            leave_workspace(a);a.page=Page::Stock;a.inventory.stock_item=Some(item);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::HomeInvoice(order)=>{
            if !super::permissions::page_allowed(role,Page::Invoices){return;}
            let db=p.clone();if !can_leave_editor(a){return;}
            let candidate=match database::invoice_candidates(&db){Ok(rows)=>rows.into_iter().find(|r|r.order==order),Err(e)=>{a.message=e.to_string();return;}};
            let Some(candidate)=candidate else{a.message="Commande à facturer indisponible.".into();return;};
            leave_workspace(a);a.page=Page::Invoices;a.billing.invoice_tab=0;a.search=candidate.reference;
            if let Err(e)=refresh(a){a.message=e.to_string();return;}
            a.billing.invoice_order=Some(order);
        },
        Message::ShowArchivedDentists=>a.show_archived_dentists=!a.show_archived_dentists,
        Message::OpenProductionStep(order,prosthesis,step)=>{
            if a.page!=Page::Production||!can_leave_editor(a)||!a.registry_prostheses.get(&order).is_some_and(|ps|ps.iter().any(|p|p.id==prosthesis&&p.workflow.contains(&step))){return;}
            super::production::handle_production(a,Message::Order(order),role);
            if a.production.order==Some(order){super::production::handle_production(a,Message::InspectProductionStep(prosthesis,step),role);}
        },
        Message::OpenDelivery(order)=>{
            let db=p.clone();
            if role!=Role::Admin||a.page!=Page::Production||a.production.order!=Some(order)||!can_leave_editor(a){return;}
            let items=match database::load_prostheses(&db,order){Ok(items)=>items,Err(e)=>{a.message=e.to_string();return;}};
            leave_workspace(a);a.page=Page::Deliveries;a.filter=super::OrderFilter::Ready;a.inspected_order=Some(order);a.inspected_prostheses=items;super::navigation::select_case_order(a,order,super::state::CaseTab::Summary);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::ConfirmDelivery(order,prosthesis)=>{
            if role!=Role::Admin||a.page!=Page::Deliveries||a.inspected_order!=Some(order)||!a.registry_prostheses.get(&order).is_some_and(|ps|ps.iter().any(|p|p.id==prosthesis&&p.stage=="prete")){return;}
            let result=database::confirm_delivery(p,order,prosthesis,&a.account.as_ref().unwrap().username);
            match result{Ok(())=>{a.message="Remise confirmée.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},Err(e)=>a.message=format!("Remise impossible : {e}")}
        },
        Message::InspectOrderStep(order,prosthesis,step)=>{
            if a.page!=Page::Orders||a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some(){return;}
            if !a.orders.iter().any(|o|o.id==order)||!a.registry_prostheses.get(&order).is_some_and(|items|items.iter().any(|p|p.id==prosthesis&&p.workflow.contains(&step))){return;}
            let result=(||->rusqlite::Result<_>{let items=database::load_prostheses(p,order)?;if !items.iter().any(|item|item.id==prosthesis&&item.workflow.contains(&step)){return Err(rusqlite::Error::InvalidQuery);}let history=database::load_history(p,prosthesis)?;Ok((items,history))})();
            match result{Ok((items,history))=>{if a.inspected_order!=Some(order){a.documents.pdf=None;a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();}a.inspected_order=Some(order);a.inspected_prostheses=items;a.inspected_step=Some((prosthesis,step));a.inspected_history=history;super::navigation::select_case_order(a,order,super::state::CaseTab::Prescription);a.case.restoration=Some(prosthesis);},Err(e)=>a.message=e.to_string()}
        },
        Message::InspectOrder(id)=>{
            if !matches!(a.page,Page::Orders|Page::Deliveries)||a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some(){return;}
            if !a.orders.iter().any(|o|o.id==id){return;}
            match database::load_prostheses(p,id){Ok(items)=>{if a.inspected_order!=Some(id){a.documents.pdf=None;}a.inspected_order=Some(id);a.inspected_prostheses=items;a.inspected_step=None;a.inspected_history.clear();a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();super::navigation::select_case_order(a,id,if a.page==Page::Deliveries{super::state::CaseTab::Summary}else{super::state::CaseTab::Prescription});},Err(e)=>a.message=e.to_string()}
        },
        Message::CloseOrderInspection=>{
            if a.documents.case_job.is_some(){a.message="Import en cours.".into();return;}
            a.documents.pdf=None;a.inspected_order=None;a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();a.case=Default::default();a.documents.case_order=None;a.documents.case_folder=None;a.documents.case_entries.clear();a.documents.case_source.clear();
        },
        Message::ShowCancelledOrders=>{if a.page!=Page::Orders||a.documents.case_job.is_some()||a.rx.editor.is_open()||a.order_metadata_edit.is_some(){return;}a.show_cancelled_orders=true;a.list_extra=0;a.filter=super::OrderFilter::All;a.inspected_order=None;a.case=Default::default();a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();},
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
            if a.page!=Page::Orders||a.rx.editor.is_open(){a.message="Terminez la saisie en cours.".into();return;}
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
        action @ (Message::RepeatOrder(..)|Message::OpenPrescription(_)|Message::DentalDbPrefill(_)|Message::EditPrescription(_)|Message::PatientSearch(_)|Message::SelectOrderPatient(_)|Message::CreateOrderPatient|Message::ClearOrderPatient|Message::ToothRole(_,_)|Message::ToothShade(_,_)|Message::ToothNotes(_,_)|Message::ClosePrescription|Message::ConfirmCancelPrescription|Message::KeepEditingPrescription|Message::ToggleRxUnits|Message::ToggleRxAdvanced|Message::CustomKind|Message::CustomMaterial|Message::CustomKindText(_)|Message::CustomMaterialText(_)|Message::ApplyZirconiaPreference(_)|Message::SavePrescription|Message::Kind(_)|Message::Material(_)|Message::ShadeSystem(_)|Message::MaterialBrand(_)|Message::Manufacturer(_)|Message::ProductRange(_)|Message::ProductSeries(_)|Message::MaterialStructure(_)|Message::CommercialChoice(..)|Message::Translucency(_)|Message::ManufacturingMethod(_)|Message::PrescriptionInstructions(_)|Message::Teeth(_)|Message::Shade(_)|Message::RxPersonnel(_)|Message::Technician(_)|Message::SelectCatalogue(_)|Message::ToothDragStart(_)|Message::ToothDragEnter(_)|Message::SelectArch(_)|Message::ToothDragEnd|Message::ClearTeeth|Message::ToggleTooth(_))=>super::prescription::handle_prescription(a,action,role),
        Message::DossierPerspective(perspective)=>{
            if !dossier_can_switch(a)||a.page!=Page::Dossiers||!matches!(role,Role::Admin|Role::Secretary){return;}
            super::navigation::clear_dossier_selection(a);a.dossier_perspective=perspective;
            a.dossier_patient=None;a.dossier_patient_reference=None;a.dossier_unlinked=false;
            if perspective==super::state::DossierPerspective::ByPatient{a.dossier_dentist=None;}
        },
        Message::DossierDentist(id)=>{
            if !dossier_can_switch(a)||a.page!=Page::Dossiers||!a.orders.iter().any(|o|o.dentist_id==id){return;}
            super::navigation::clear_dossier_selection(a);a.dossier_perspective=super::state::DossierPerspective::ByDentist;
            a.dossier_dentist=Some(id);a.dossier_patient=None;a.dossier_patient_reference=None;a.dossier_unlinked=false;
        },
        Message::DossierPatient(patient)=>{
            if !dossier_can_switch(a)||a.page!=Page::Dossiers||!matches!(role,Role::Admin|Role::Secretary)||!a.orders.iter().any(|o|o.patient_id==Some(patient)&&(a.dossier_perspective==super::state::DossierPerspective::ByPatient||Some(o.dentist_id)==a.dossier_dentist)){return;}
            super::navigation::clear_dossier_selection(a);a.dossier_patient=Some(patient);a.dossier_patient_reference=None;a.dossier_unlinked=false;
        },
        Message::DossierPatientReference(reference)=>{
            if !dossier_can_switch(a)||a.page!=Page::Dossiers||role!=Role::Technician||a.dossier_perspective!=super::state::DossierPerspective::ByDentist||reference.trim().is_empty()||!a.orders.iter().any(|o|Some(o.dentist_id)==a.dossier_dentist&&o.patient_ref==reference){return;}
            super::navigation::clear_dossier_selection(a);a.dossier_patient=None;a.dossier_patient_reference=Some(reference);a.dossier_unlinked=false;
        },
        Message::DossierUnlinked=>{
            if !dossier_can_switch(a)||a.page!=Page::Dossiers||!a.orders.iter().any(|o|o.patient_id.is_none()&&(a.dossier_perspective==super::state::DossierPerspective::ByPatient||Some(o.dentist_id)==a.dossier_dentist)){return;}
            super::navigation::clear_dossier_selection(a);a.dossier_patient=None;a.dossier_patient_reference=None;a.dossier_unlinked=true;
        },
        Message::DossierOrder(id)=>{let dossier_path=p.clone();if !dossier_can_switch(a){return;}if a.page==Page::Dossiers&&a.orders.iter().any(|o|o.id==id&&super::navigation::dossier_order_matches(a,o)){match database::load_prostheses(&dossier_path,id){Ok(items)=>{super::navigation::clear_dossier_selection(a);super::navigation::select_case_order(a,id,super::state::CaseTab::Summary);a.inspected_order=Some(id);a.inspected_prostheses=items;},Err(e)=>a.message=e.to_string()}}},
        Message::DossierTab(tab)=>{
            let path=p.clone();let p=&path;
            if !dossier_can_switch(a){return;}
            let selected=selected_case_order(a);
            if matches!(a.page,Page::Orders|Page::Dossiers|Page::Production|Page::Deliveries)&&a.case.order==selected{
                if let Some(order)=selected{
                    a.case.tab=tab;
                    if tab==super::state::CaseTab::Files{
                        a.linked_category=None;
                        open_linked_case(a,order);
                    }else{
                        close_linked_case(a);
                        if tab==super::state::CaseTab::History{
                            let items=if a.page==Page::Production{&a.production.prostheses}else{&a.inspected_prostheses};
                            let records:rusqlite::Result<Vec<_>>=items.iter().map(|prosthesis|Ok(super::state::CaseHistoryRecord{
                                label:format!("{} · FDI {}",prosthesis.kind,crate::dental_catalogue::format_fdi(&prosthesis.teeth)),
                                entries:database::load_history(p,prosthesis.id)?,assignments:database::load_assignments(p,prosthesis.id)?,consumption:database::prosthesis_consumption(p,prosthesis.id)?,
                            })).collect();
                            a.case_history_order=Some(order);
                            match records{Ok(records)=>{a.case_history=records;a.case_history_error.clear();},Err(error)=>{a.case_history.clear();a.case_history_error=format!("Historique indisponible : {error}");}}
                        }
                    }
                }
            }
        },
        Message::Search(s)=>{if a.search!=s{a.search=s;a.list_extra=0;}},
        Message::EditExpense(id)=>{
            if role!=Role::Admin||a.page!=Page::Expenses{return;}
            if a.expense_edit_id.is_some_and(|editing|editing!=id){a.message="Enregistrez ou annulez la correction en cours avant d’en ouvrir une autre.".into();return;}
            if let Some(expense)=a.expenses.iter().find(|e|e.id==id){a.expense_edit_id=Some(id);a.expense_category=expense.category.clone();a.expense_description=expense.description.clone();a.expense_amount=super::commercial::price_input(Some(expense.amount));a.expense_date=expense.date.clone();}
        },
        Message::CancelExpenseEdit=>{if role==Role::Admin&&a.page==Page::Expenses{a.expense_edit_id=None;a.expense_category.clear();a.expense_description.clear();a.expense_amount.clear();a.expense_date.clear();}},
        Message::ExportExpensesCsv=>{
            if role!=Role::Admin||a.page!=Page::Expenses{return;}
            let Some(destination)=rfd::FileDialog::new().set_title("Exporter le registre interne des dépenses — CSV non fiscal").set_file_name("novalab-depenses.csv").add_filter("CSV",&["csv"]).save_file()else{return;};
            match std::fs::write(&destination,database::expenses_csv(&a.expenses)){
                Ok(())=>{
                    a.message=format!("Registre interne exporté : {} (document non fiscal).",destination.display());
                    if let Some(actor)=a.account.as_ref(){if let Err(e)=database::audit(p,&actor.username,"Registre des dépenses exporté",&format!("{} ligne(s)",a.expenses.len())){a.message.push_str(&format!(" Journal incomplet : {e}."));}}
                },
                Err(e)=>a.message=format!("Export CSV impossible : {e}"),
            }
        },
        Message::ExportSupplierFinanceCsv=>{
            if role!=Role::Admin||a.page!=Page::Stock||!a.inventory.supplier_obligations_open{return;}
            let Some(destination)=rfd::FileDialog::new().set_title("Exporter le registre interne des pièces fournisseurs — CSV non fiscal").set_file_name("novalab-fournisseurs.csv").add_filter("CSV",&["csv"]).save_file()else{return;};
            match std::fs::write(&destination,database::supplier_finance_csv(&a.inventory.supplier_obligations)){
                Ok(())=>{
                    a.message=format!("Registre interne des fournisseurs exporté : {} (document non fiscal).",destination.display());
                    if let Some(actor)=a.account.as_ref(){if let Err(e)=database::audit(p,&actor.username,"Registre des obligations fournisseurs exporté",&format!("{} pièce(s)",a.inventory.supplier_obligations.len())){a.message.push_str(&format!(" Journal incomplet : {e}."));}}
                },
                Err(e)=>a.message=format!("Export CSV impossible : {e}"),
            }
        },
        Message::ExportCashflowCsv=>{
            if role!=Role::Admin||a.page!=Page::Statistics||!crate::month_valid(&a.finance_month){return;}
            let filename=if a.finance_month.is_empty(){"novalab-tresorerie.csv".to_owned()}else{format!("novalab-tresorerie-{}.csv",a.finance_month)};
            let Some(destination)=rfd::FileDialog::new().set_title("Exporter le journal interne de trésorerie — CSV non fiscal").set_file_name(&filename).add_filter("CSV",&["csv"]).save_file()else{return;};
            match database::cashflow_csv(p,&a.finance_month){
                Ok(csv)=>match std::fs::write(&destination,csv){
                    Ok(())=>{
                        a.message=format!("Journal interne de trésorerie exporté : {} (document non fiscal).",destination.display());
                        if let Some(actor)=a.account.as_ref(){if let Err(e)=database::audit(p,&actor.username,"Journal interne de trésorerie exporté",if a.finance_month.is_empty(){"toutes les périodes"}else{&a.finance_month}){a.message.push_str(&format!(" Journal incomplet : {e}."));}}
                    },
                    Err(e)=>a.message=format!("Écriture du CSV impossible : {e}"),
                },
                Err(e)=>a.message=format!("Préparation du CSV impossible : {e}"),
            }
        },
        Message::ShowMoreRecords=>{a.list_extra=a.list_extra.saturating_add(50);},
        Message::ToggleScan=>{a.scan_open=!a.scan_open;a.barcode_input.clear();},
        Message::BarcodeInput(s)=>{if a.scan_open{a.barcode_input=s;}},
        Message::ScanOrder=>{let db=p.clone();if !a.scan_open||!can_leave_editor(a){return;}
            let reference=a.barcode_input.trim().to_string();
            if reference.is_empty(){a.message="Scannez ou saisissez une référence.".into();return;}
            match database::order_id_by_reference(&db,&reference){
                Ok(order)=>{
                    let found=match database::load_orders(&db){Ok(items)=>items.into_iter().find(|o|o.id==order),Err(e)=>{a.message=e.to_string();return;}};
                    let Some(found)=found else{a.message="Commande introuvable.".into();return;};
                    if found.status=="cancelled"{a.message="Commande annulée : réactivation requise.".into();return;}
                    let destination=match a.page{Page::Orders|Page::Production|Page::Deliveries=>a.page,_ if role==Role::Secretary=>Page::Orders,_=>Page::Production};
                    if !super::permissions::page_allowed(role,destination){return;}
                    let inspected_items=if destination==Page::Production{None}else{match database::load_prostheses(&db,order){Ok(items)=>Some(items),Err(e)=>{a.message=e.to_string();return;}}};
                    if destination==Page::Deliveries&&!inspected_items.as_ref().is_some_and(|items|items.iter().any(|p|matches!(p.stage.as_str(),"prete"|"livree"))){a.message="Aucune prothèse prête ou livrée pour cette commande.".into();return;}
                    leave_workspace(a);a.page=destination;a.search=reference;
                    if destination==Page::Production{a.production.order=Some(order);a.production.revised_due=crate::order_tools::display_date(&found.due);super::navigation::select_case_order(a,order,super::state::CaseTab::Production);}
                    else{a.inspected_order=Some(order);a.inspected_prostheses=inspected_items.unwrap_or_default();a.filter=super::OrderFilter::All;a.show_cancelled_orders=false;super::navigation::select_case_order(a,order,if destination==Page::Orders{super::state::CaseTab::Prescription}else{super::state::CaseTab::Summary});}
                    match refresh(a){Ok(())=>a.message="Commande retrouvée.".into(),Err(e)=>a.message=e.to_string()}
                },
                Err(rusqlite::Error::QueryReturnedNoRows)=>a.message="Aucune commande ne correspond à cette référence.".into(),
                Err(e)=>a.message=e.to_string()
            }
        },
        Message::ToggleRegistry(id)=>{
            let valid=match a.page{Page::Dentists=>a.dentists.iter().any(|d|d.id==id&&(role==Role::Admin||d.active)),Page::Personnel=>a.personnel.iter().any(|p|p.id==id),Page::Accounts=>a.accounts.iter().any(|u|u.id==id),Page::Catalogue=>a.catalog.catalogue.iter().any(|c|c.id==id),_=>false};
            if valid{a.expanded_registry=if a.expanded_registry==Some(id){None}else{Some(id)};}
        },
        Message::ThermalWidth(width)=>{if matches!(width,58|80){a.thermal.width=width;}},
        Message::ThermalPrinter(name)=>{if crate::thermal::valid_name(&name){a.thermal.printer=name;}},
        Message::SaveThermal=>{match crate::thermal::save(a.path.as_deref(),&a.thermal){Ok(())=>{a.thermal.printer=a.thermal.printer.trim().to_owned();a.thermal_saved=a.thermal.clone();a.message="Imprimante thermique configurée.".into();},Err(e)=>a.message=e}},
        Message::ExportThermal(order,prosthesis)=>{
            match thermal_ticket(a,order,prosthesis){Ok(path)=>{show_pdf(a,path);a.message="Ticket thermique créé — taille réelle, sans ajustement.".into();},Err(e)=>a.message=e}
        },
        Message::ExportNavette(order,prosthesis)=>{
            if !case_order_selected(a,order){return;}
            let result=(||->Result<std::path::PathBuf,String>{
                let o=database::load_orders(p).map_err(|e|e.to_string())?.into_iter().find(|o|o.id==order).ok_or("Commande introuvable")?;
                if o.status=="cancelled"{return Err("Commande annulée : fiche de production indisponible.".into());}
                let mut items=database::load_prostheses(p,order).map_err(|e|e.to_string())?;
                if let Some(id)=prosthesis{items.retain(|p|p.id==id);if items.is_empty(){return Err("Prothèse introuvable.".into());}}
                crate::barcode::export_navette(p,&o,&items)
            })();
            a.message=match result{Ok(path)=>{let status=format!("Fiche navette créée : {} — imprimer à 100 %.",path.display());show_pdf(a,path);status},Err(e)=>e};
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
        Message::RevealCaseFile(folder,name)=>{
            let result=(||->Result<Option<PathBuf>,String>{
                let order=a.documents.case_order.ok_or("Commande non sélectionnée")?;
                if !case_order_selected(a,order){return Err("Commande non sélectionnée".into());}
                let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;
                if name.to_lowercase().ends_with(".pdf"){return crate::case_files::pdf_path(p,order,&reference,folder,&name).map(Some);}
                if a.page==Page::Dossiers{return Err("Associez ce fichier au travail pour utiliser son aperçu interne.".into());}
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
        Message::ClientQuery(s)=>a.client_query=s,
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
        Message::ChooseProfilePhoto|Message::ProfilePhotoChosen(..)=>{},
        Message::RemoveProfilePhoto=>{
            if let Some(account)=a.account.as_ref(){match crate::profiles::save_photo(p,account,None){Ok(())=>{a.profile_photo=None;a.message="Photo retirée.".into();},Err(e)=>a.message=e}}
        },
        Message::IdentityName(s)=>a.identity_name=s,
        Message::IdentityFunction(s)=>a.identity_function=s,
        Message::SubmitIdentity=>{
            if let Some(account)=a.account.as_ref(){
                match crate::profiles::submit(p,account,&a.identity_name,&a.identity_function){
                    Ok(())=>{a.identity_name.clear();a.identity_function.clear();a.message=if role==Role::Admin{"Identité enregistrée."}else{"Demande envoyée."}.into();if role==Role::Admin{if let Ok(current)=auth::current(p,id){a.account=Some(current);}}if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},
                    Err(e)=>a.message=e,
                }
            }
        },
        Message::ReviewIdentity(target)=>{if role==Role::Admin&&a.pending_requests.iter().any(|r|r.id==target&&r.account_id!=id){a.review_request=Some(target);a.review_note.clear();}},
        Message::ReviewNote(s)=>{if a.review_request.is_some(){a.review_note=s;}},
        Message::CancelReviewIdentity=>{a.review_request=None;a.review_note.clear();},
        Message::DecideIdentity(approve)=>{
            if let Some(target)=a.review_request{
                if let Some(account)=a.account.as_ref(){
                    match crate::profiles::decide(p,account,target,approve,&a.review_note){
                        Ok(())=>{a.review_request=None;a.review_note.clear();a.message="Décision enregistrée.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | {e}"));}},
                        Err(e)=>a.message=e,
                    }
                }
            }
        },
        Message::OpenLotCase(prosthesis)=>{
            if role!=Role::Admin||a.page!=Page::Stock{return;}
            let path=p.clone();
            if !can_leave_editor(a){return;}
            let p=&path;
            let Some(lot)=a.inventory.stock_lot else{return;};
            let rows=match database::lot_uses(p,lot){Ok(r)=>r,Err(e)=>{a.message=e.to_string();return;}};
            let Some(r)=rows.iter().find(|r|r.prosthesis==prosthesis)else{return;};
            let (order,cancelled)=(r.order,r.cancelled);
            let items=match database::load_prostheses(p,order){Ok(items)=>items,Err(e)=>{a.message=e.to_string();return;}};
            if !items.iter().any(|p|p.id==prosthesis){return;}
            leave_workspace(a);a.page=Page::Orders;a.show_cancelled_orders=cancelled;a.filter=super::OrderFilter::All;a.inspected_order=Some(order);a.inspected_prostheses=items;super::navigation::select_case_order(a,order,super::state::CaseTab::Traceability);a.case.restoration=Some(prosthesis);
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::OpenStockNotice(id)=>{
            if a.page!=Page::Notifications||!super::permissions::page_allowed(role,Page::Stock){return;}
            let path=p.clone();
            if !can_leave_editor(a){return;}
            let p=&path;
            let Some((item,lot))=a.notices.iter().find(|n|n.id==id).and_then(|n|n.stock_item_id.map(|item|(item,n.stock_lot_id)))else{return;};
            let valid=database::stock_items(p).is_ok_and(|items|items.iter().any(|i|i.id==item));
            if !valid{return;}
            let lot=lot.filter(|id|database::stock_lots(p,item).is_ok_and(|lots|lots.iter().any(|l|l.id==*id)));
            if let Err(e)=crate::profiles::mark_read(p,a.account.as_ref().unwrap(),Some(id)){a.message=e;return;}
            leave_workspace(a);a.page=Page::Stock;a.inventory.stock_item=Some(item);a.inventory.stock_lot=lot;
            if let Err(e)=refresh(a){a.message=e.to_string();}
        },
        Message::MarkNoticeRead(target)=>{
            if let Some(account)=a.account.as_ref(){
                match crate::profiles::mark_read(p,account,target){
                    Ok(())=>match crate::profiles::notices(p,account){Ok((items,count))=>{a.notices=items;a.unread_notices=count;},Err(e)=>a.message=e.to_string()},
                    Err(e)=>a.message=e,
                }
            }
        },
        Message::ProfileEmail(s)=>{if a.profile_saved.is_some(){a.profile_email=s;}},
        Message::ProfilePhone(s)=>{if a.profile_saved.is_some(){a.profile_phone=s;}},
        Message::CancelProfileContact=>{if let Some(contact)=&a.profile_saved{a.profile_email=contact.email.clone();a.profile_phone=contact.phone.clone();}},
        Message::SaveProfileContact=>{
            if a.profile_saved.is_some(){
                if let Some(account)=a.account.as_ref(){
                    match auth::save_contact(p,account,&a.profile_email,&a.profile_phone){
                        Ok(contact)=>{a.profile_email=contact.email.clone();a.profile_phone=contact.phone.clone();a.profile_saved=Some(contact);a.message="Coordonnées enregistrées.".into();},
                        Err(e)=>a.message=e,
                    }
                }
            }
        },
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
        action @ (Message::CatalogueTab(_)|Message::EditRules(_)|Message::CloseRules|Message::RuleMin(_)|Message::RuleMax(_)|Message::RuleSides(_)|Message::RuleGroups(_)|Message::RulePrice(_)|Message::RuleReason(_)|Message::AddRule|Message::RemoveRule(_)|Message::SaveRules|Message::NewTariff|Message::TariffReason(_)|Message::ShowTariffHistory(_,_)|Message::CloseTariffHistory|Message::OpenClientTariffs(_)|Message::PriceDentist(_)|Message::PriceItem(_)|Message::CustomPrice(_)|Message::WorkflowKind(_)|Message::WorkflowReset|Message::WorkflowToggle(_)|Message::WorkflowMove(_,_)|Message::ReferenceCategory(_)|Message::ReferenceLabel(_)|Message::EditReference(_)|Message::CancelReference|Message::EditTariff(_)|Message::CancelTariff|Message::TariffUnit(_)|Message::TariffMaterialCost(_)|Message::TariffLabourCost(_)|Message::TariffFixedCost(_)|Message::CatKind(_)|Message::CatMaterial(_)|Message::CatPrice(_)|Message::SavePrice|Message::RemovePrice(_,_)|Message::SaveWorkflow|Message::SaveReference|Message::ReferenceActive(_,_)|Message::AddCatalogue|Message::CatalogueQuery(_))=>super::catalogue::handle(a,action,role),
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
        Message::BackupNow|Message::BackupExternal|Message::VerifyBackup|Message::RecoverComplete|Message::RecoveryFinished(_,_)|Message::UpdatePrepared(_,_)|Message::BackupVerified(_,_)|Message::BackupFinished(_,_)=>{},
        Message::RestoreBackup=>{
            if a.rx.editor.is_open()||a.order_metadata_edit.is_some()||a.documents.case_job.is_some()||a.update_busy||a.documents.pdf_io_job.is_some(){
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
        Message::NewName(s)=>a.new_name=s, Message::NewPassword(s)=>a.new_password=s, Message::NewPasswordConfirm(s)=>a.new_password_confirm=s, Message::NewRole(r)=>a.new_role=Some(r),
        Message::NewFirst(s)=>a.new_first=s,Message::NewLast(s)=>a.new_last=s,
        Message::NewFunction(choice)=>{a.new_function_custom=choice.is_none();a.new_function=choice.unwrap_or_default();},
        Message::NewCustomFunction(s)=>{if a.new_function_custom{a.new_function=s;}},
        Message::NewPersonnel(person)=>{
            if person.is_none()||a.personnel.iter().any(|p|Some(p.id)==person&&p.active&&!a.accounts.iter().any(|u|u.personnel_id==person)){
                a.new_personnel=person;a.new_first.clear();a.new_last.clear();a.new_function.clear();a.new_function_custom=false;
            }
        },
        Message::CancelNewAccount=>super::navigation::clear_account_draft(a),
        Message::CreateAccount=>{
            let result=(||->Result<(),String>{
                if a.new_password!=a.new_password_confirm{return Err("Les mots de passe diffèrent.".into());}
                let role=a.new_role.ok_or("Choisissez les droits d’accès.")?;
                let person=match a.new_personnel{
                    Some(person)=>auth::AccountPerson::Existing(person),
                    None=>auth::AccountPerson::New{first:&a.new_first,last:&a.new_last,function:&a.new_function,custom:a.new_function_custom},
                };
                auth::create_linked(p,id,&a.new_name,&a.new_password,role,person)
            })();
            a.new_password.clear();a.new_password_confirm.clear();
            match result{
                Ok(())=>{super::navigation::clear_account_draft(a);a.message="Compte et identité professionnelle enregistrés.".into();if let Err(e)=refresh(a){a.message.push_str(&format!(" | Actualisation impossible : {e}"));}},
                Err(e)=>a.message=e,
            }
        },
        Message::AccountActive(target,active)=>{
            a.message=match auth::set_active(a.path.as_ref().unwrap(),id,target,active){Ok(())=>{a.accounts=auth::list(a.path.as_ref().unwrap(),id).unwrap_or_default();"Compte modifié.".into()},Err(e)=>e};
        },
        Message::ShowLinkedAssets(order)=>open_linked_case(a,order),
        Message::CloseLinkedAssets=>close_linked_case(a),
        Message::LinkedCategory(category)=>{
            let selected=match a.page{Page::Orders|Page::Dossiers|Page::Deliveries=>a.inspected_order,Page::Production=>a.production.order,_=>None};
            if selected==a.digital_order&&selected.is_some()&&a.case.tab==super::state::CaseTab::Files&&category.is_none_or(|value|a.digital_linked.iter().any(|file|file.category==value.key())){a.linked_category=category;}
        },
        Message::RequestDigitalDiscard(asset)=>{if a.digital_job.is_some()||a.digital_preview_job.is_some(){a.message="Attendez la fin de l’import ou de l’aperçu.".into();return;}if a.page==Page::DigitalInbox&&a.digital_assets.iter().any(|f|f.id==asset){a.digital_selected=None;a.digital_target=None;a.digital_target_job=None;a.digital_discard=Some(asset);a.digital_preview=None;a.mesh_expanded=false;if a.digital_pdf_owner.take().is_some(){a.documents.pdf=None;}}},
        Message::CancelDigitalDiscard=>a.digital_discard=None,
        Message::ConfirmDigitalDiscard=>{
            if let Some(asset)=a.digital_discard.take(){
                if a.digital_job.is_some()||a.digital_preview_job.is_some(){a.message="Attendez la fin de l’import ou de l’aperçu.".into();return;}
                if a.page==Page::DigitalInbox&&a.digital_assets.iter().any(|f|f.id==asset){
                    if let Some(actor)=a.account.as_ref(){match database::discard_inbox_asset(p,actor,asset){
                        Ok(())=>{a.message="Fichier retiré de À classer. L’original est conservé.".into();a.digital_selected=None;a.digital_preview=None;if a.digital_pdf_owner.take().is_some(){a.documents.pdf=None;}if let Err(e)=refresh(a){a.message=e.to_string();}},
                        Err(e)=>a.message=e,
                    }}
                }
            }
        },
        Message::SelectDigitalAsset(asset)=>{a.digital_target_job=None;a.digital_discard=None;
            if a.digital_preview.as_ref().is_some_and(|(owner,id,_)|owner.is_none()&&*id!=asset){
                a.digital_preview=None;a.digital_preview_job=None;if a.digital_pdf_owner.take().is_some(){a.documents.pdf=None;}
            }
if a.digital_assets.iter().any(|f|f.id==asset){a.digital_selected=Some(asset);a.digital_target_page=0;a.digital_target_more=false;a.digital_target=None;a.digital_target_query.clear();a.digital_targets.clear();if let Some(account)=a.account.as_ref(){match database::asset_target_page(p,account,"",0){Ok((rows,more))=>{a.digital_targets=rows;a.digital_target_more=more;},Err(e)=>a.message=e}}}},
        Message::DigitalTargetsFinished(..)=>{},
        Message::DigitalTargetSearch(query)=>{a.digital_target_query=query.chars().take(120).collect();a.digital_target=None;a.digital_targets.clear();a.digital_target_page=0;a.digital_target_more=false;},
        Message::SearchDigitalTargets|Message::DigitalTargetPage(_)=>{},
        Message::MoveDigitalTarget(next)=>{
            if a.digital_target_job.is_none()&&(a.digital_selected.is_some()||!a.digital_drop.is_empty())&&!a.digital_targets.is_empty(){
                let index=a.digital_target.as_ref().and_then(|selected|a.digital_targets.iter().position(|t|t==selected));
                let index=match index{Some(i) if next=>(i+1).min(a.digital_targets.len()-1),Some(i)=>i.saturating_sub(1),None if next=>0,None=>a.digital_targets.len()-1};
                a.digital_target=Some(a.digital_targets[index].clone());a.digital_drop_inbox=false;
            }
        },
        Message::ChooseDigitalTarget(target)=>{if (a.digital_selected.is_some()||!a.digital_drop.is_empty())&&a.digital_targets.contains(&target){a.digital_target=Some(target);a.digital_drop_inbox=false;}},
        Message::DigitalDropInbox=>{a.digital_target_job=None;if !a.digital_drop.is_empty(){a.digital_target=None;a.digital_drop_inbox=true;a.digital_targets.clear();a.digital_target_query.clear();}},
        Message::CancelDigitalLink=>{a.digital_target_job=None;a.digital_selected=None;a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();},
        Message::ConfirmDigitalLink=>{if let (Some(asset),Some(target),Some(account))=(a.digital_selected,a.digital_target.as_ref(),a.account.as_ref()){if a.digital_assets.iter().any(|f|f.id==asset)&&a.digital_targets.contains(target){match database::link_inbox_asset(p,account,asset,target){Ok(())=>{a.digital_selected=None;a.digital_target=None;a.digital_targets.clear();a.digital_target_query.clear();a.message="Fichier associé.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e}}}},
        Message::DigitalInboxSearch(value)=>{a.digital_query=value;a.digital_offset=0;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::DigitalInboxFilter(value)=>{a.digital_filter=value;a.digital_offset=0;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::DigitalInboxPage(next)=>{if next{if a.digital_offset.saturating_add(50)<a.digital_total{a.digital_offset+=50;}}else{a.digital_offset=a.digital_offset.saturating_sub(50);}if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::ClassifyInboxAsset(asset,category)=>{if let Some(account)=a.account.as_ref(){match database::classify_inbox_asset(p,account,asset,category){Ok(())=>{a.message="Classement enregistré.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e}}},
        Message::ChooseWorkspace(tab)=>{
            use super::{WorkspaceTab,StockTab};
            if a.page!=tab.page()||!tab.allowed(role){return;}
            match tab{
                WorkspaceTab::Catalogue(n) if a.catalog.catalogue_tab!=n=>{
                    super::catalogue::handle(a,Message::CatalogueTab(n),role);
                },
                WorkspaceTab::Stock(next) if a.stock_tab!=next=>{
                    if !can_leave_editor(a){return;}
                    if a.inventory.scan_open||a.inventory.create_item_open||a.inventory.recipe.open||a.plan_editor.open{
                        a.message="Terminez ou fermez le formulaire du stock avant de changer de section.".into();return;
                    }
                    a.stock_tab=next;
                    a.list_extra=0;a.search.clear();
                },
                WorkspaceTab::Cheques|WorkspaceTab::Page(Page::Payments)=>{
                    let next=matches!(tab,WorkspaceTab::Cheques);
                    if next!=a.cheques_only{
                        if !can_leave_editor(a){return;}
                        super::commercial::clear_receipt(a);a.billing.payment_customer=None;a.billing.invoice_id=None;
                        a.cheques_only=next;a.search.clear();a.list_extra=0;
                    }
                },
                WorkspaceTab::Deliveries(history)=>{
                    let filter=if history{super::OrderFilter::Delivered}else{super::OrderFilter::Ready};
                    if !can_leave_editor(a){return;}
                    a.filter=filter;a.list_extra=0;a.inspected_order=None;a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();a.documents.pdf=None;super::navigation::clear_case_selection(a);
                },
                _=>{}
            }
        },
        Message::Navigate(page)=>{
            if a.page==page{
                return;
            }
            if !can_leave_editor(a){return;}
            leave_workspace(a);a.page=page;
            if page==Page::Payments{a.cheques_only=false;}if page==Page::Stock{a.stock_tab=Default::default();}
            if page==Page::Deliveries{a.filter=super::OrderFilter::Ready;}else if page==Page::Orders{a.filter=super::OrderFilter::All;}
            if let Err(e)=refresh(a){a.message=e.to_string();}
            else if page==Page::Dossiers{super::navigation::restore_dossier(a);}
        },
        Message::ExpenseCategory(s)=>a.expense_category=s.chars().take(120).collect(), Message::ExpenseDescription(s)=>a.expense_description=s.chars().take(500).collect(), Message::ExpenseAmount(s)=>a.expense_amount=s.chars().take(32).collect(), Message::ExpenseDate(s)=>a.expense_date=s.chars().take(10).collect(),
        Message::FinanceMonth(s)=>{a.finance_month=s.chars().take(7).collect();},
        action @ (Message::ToggleResources|Message::ResourceKind(_)|Message::ResourceName(_)|Message::ResourcePerson(_)|Message::CreateResource|Message::SelectResource(_)|Message::ResourceMode(_)|Message::ResourceField(_,_)|Message::SaveResourceRate|Message::ResourceActive(_,_)|Message::CancelResourceEdit)=>super::resources::handle(a,action,role),
        Message::StaffFromAccount(account)=>{a.staff_account=account; if let Some(u)=a.accounts.iter().find(|u|Some(u.id)==account){if a.staff_name.trim().is_empty(){a.staff_name=u.username.clone();}}},
        Message::LinkPersonnel(account,person)=>{match auth::link_personnel(p,id,account,person){Ok(())=>{a.account=auth::current(p,id).ok();a.message="Identité associée.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e}},
        Message::AddStaff if a.staff_account.is_some()=>{let account=a.staff_account.unwrap();match auth::create_personnel_for_account(p,id,account,&a.staff_name,&a.staff_specialty){Ok(())=>{a.staff_account=None;a.staff_name.clear();a.staff_specialty.clear();a.staff_custom_function=false;a.account=auth::current(p,id).ok();a.message="Membre ajouté et compte associé.".into();if let Err(e)=refresh(a){a.message=e.to_string();}},Err(e)=>a.message=e}},
        Message::StaffName(s)=>a.staff_name=s, Message::StaffSpecialty(s)=>a.staff_specialty=s,
        Message::StaffFunctionChoice(choice)=>{if a.page==Page::Personnel{a.staff_custom_function=choice.is_none();a.staff_specialty=choice.unwrap_or_default();}},
        action @ (Message::PayInvoice(_)|Message::CloseBillingDetail|Message::ExportStatement(_)|Message::ExportInvoice(_)|Message::ExportWorkStatement|Message::InvoiceTab(_)|Message::OpenCustomerAccount(_)|Message::SelectPaymentCustomer(_)|Message::FinanceTab(_)|Message::ProfitDentist(_)|Message::ProfitOrder(_)|Message::InvoiceDiscount(_)|Message::PaymentSelectInvoice(_)|Message::PaymentAllowAdvance(_)|Message::PaymentBack|Message::PaymentCancel|Message::PaymentKeep|Message::PaymentDiscard|Message::PaymentFinish|Message::PaymentUseCredit(_)|Message::PaymentCreditMax|Message::PaymentRefundMode|Message::PaymentRefundReason(_)|Message::PaymentToCustomer|Message::PreviewCustomerPayment|Message::RecordCustomerPayment|Message::InvoiceOrder(_)|Message::ToggleInvoiceOrder(_)|Message::SelectInvoiceDentist(_)|Message::ClearInvoiceSelection|Message::IssueInvoice|Message::InvoiceNumber(_)|Message::OpenInvoice(_)|Message::PaymentAmount(_)|Message::PaymentMethod(_)|Message::PaymentReference(_)|Message::PaymentDate(_)|Message::PaymentEvidenceChoose|Message::PaymentEvidenceRemove|Message::ChequeInstitution(_)|Message::ChequeSeries(_)|Message::ChequeHolder(_)|Message::ChequeIssued(_)|Message::ChequeAction(_)|Message::ChequeDate(_)|Message::ChequeReason(_)|Message::ChequeConfirm|Message::ChequeClose|Message::ChequeOpen(_))=>super::commercial::handle_billing(a,action),
        action @ (Message::CancelManualCost|Message::TogglePriceRecommendation|Message::RecommendationMargin(_)|Message::RecommendationIncrement(_)|Message::RecommendationActual(_)|Message::EditActualOverhead|Message::ActualOverheadMinutes(_)|Message::ActualOverheadReason(_)|Message::SaveActualOverhead|Message::CancelActualOverhead|Message::UsageSelect(_,_)|Message::UsageMinutes(_)|Message::UsageDescription(_)|Message::RecordUsage|Message::CancelUsage|Message::RequestVoidUsage(_)|Message::ConfirmVoidUsage|Message::CancelVoidUsage|Message::ToggleManualCost|Message::OpenConsumption(_)|Message::CloseConsumption|Message::ConsumptionCode(_)|Message::LookupConsumption|Message::ConsumptionLot(_)|Message::ConsumptionQuantity(_)|Message::ConfirmConsumption|Message::CloseProductionHistory|Message::InspectProductionStep(_,_)|Message::ToggleProductionDetails(_)|Message::CloseTraceEditor|Message::ResolveMaterial(_)|Message::ResolveMaterialAmount(_)|Message::ResolveMaterialReason(_)|Message::CancelMaterialResolution|Message::SaveMaterialResolution|Message::OpenCosting(_)|Message::CloseCosting|Message::CostDescription(_)|Message::CostMinutes(_)|Message::CostAmount(_)|Message::AddRecordedCost|Message::VoidRecordedCost(_)|Message::ReviewRecordedCost|Message::CloseProductionOrder|Message::EditTrace(_)|Message::OpenQuality(_)|Message::OpenRework(_)|Message::QualityCheck(_,_)|Message::QualityAll|Message::RetouchCheck(_,_)|Message::ReworkTarget(_)|Message::EditBatch(_)|Message::EditTech(_)|Message::Reason(_)|Message::History(_)|Message::RevisedDue(_)|Message::Order(_)|Message::AssignStaff(_,_)|Message::SaveDue|Message::SaveTrace(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::Advance(_,_))=>super::production::handle_production(a,action,role),
        action @ (Message::ToggleProductionPlan|Message::PlanKind(_)|Message::PlanMaterial(_)|Message::PlanMethod(_)|Message::LoadProductionPlan|Message::PlanAdd(_)|Message::PlanRemove(_)|Message::PlanTime(_,_,_)|Message::PlanComplete(_,_)|Message::PlanOverheadTime(_,_)|Message::PlanElements(_)|Message::PreviewProductionPlan|Message::SaveProductionPlan|Message::CancelProductionPlan|Message::OverheadAnnual(_)|Message::OverheadHours(_)|Message::SaveOverheadRate|Message::CancelOverheadRate)=>super::plans::handle(a,action,role),
        action @ (Message::StartInventoryCount|Message::InventoryCountQuantity(_,_)|Message::InventoryCountReason(_)|Message::SaveInventoryCount|Message::ConfirmInventoryCount|Message::RequestCancelInventoryCount|Message::KeepInventoryCount|Message::CancelInventoryCount)=>super::inventory::handle(a,action,role),
        action @ (Message::ReceiptDeliveryReference(_)|Message::ReceiptSupplierInvoiceReference(_)|Message::ReceiptReceivedOn(_))=>super::inventory::handle(a,action,role),
        action @ (Message::RecipePriceMargin(_)|Message::RecipePriceIncrement(_)|Message::RecipeCadQuery(_)|Message::RecipeCadSearch|Message::RecipeCadAdd(_)|Message::ToggleRecipe|Message::RecipeKind(_)|Message::RecipeMaterial(_)|Message::RecipeMethod(_)|Message::LoadRecipe|Message::RecipeQuery(_)|Message::RecipeAdd(_)|Message::RecipeRemove(_)|Message::RecipeQty(_,_)|Message::RecipeWaste(_,_)|Message::RecipePerElement(_,_)|Message::RecipeElements(_)|Message::PreviewRecipe|Message::SaveRecipe|Message::DisableRecipe|Message::CancelRecipe|Message::ProductTemplateQuery(_)|Message::UseProductTemplate(_)|Message::StartStockTemplate(_)|Message::InitialStockQuantity(_)|Message::InitialStockBatch(_)|Message::InitialStockExpiry(_)|Message::ProductFamily(_)|Message::ProductBrand(_)|Message::ProductLine(_)|Message::ProductReference(_)|Message::ProductManufacturer(_)|Message::ProductAttribute(_,_)|Message::ToggleSuppliers|Message::SelectSupplier(_)|Message::NewSupplier|Message::SupplierName(_)|Message::SupplierContact(_)|Message::SupplierPhone(_)|Message::SupplierEmail(_)|Message::SupplierAddress(_)|Message::SupplierRegistration(_)|Message::SupplierNotes(_)|Message::SaveSupplier|Message::CancelSupplier|Message::ToggleSupplierObligations|Message::FilterSupplierObligations(_)|Message::ObligationSupplier(_)|Message::ObligationReference(_)|Message::ObligationIssued(_)|Message::ObligationDue(_)|Message::ObligationTotal(_)|Message::ObligationNote(_)|Message::SaveSupplierObligation|Message::CancelSupplierObligationDraft|Message::OpenSupplierPayment(_)|Message::SupplierPaymentAmount(_)|Message::SupplierPaymentDate(_)|Message::SupplierPaymentMethod(_)|Message::SupplierPaymentReference(_)|Message::RecordSupplierPayment|Message::CancelSupplierPayment|Message::RequestVoidSupplierSettlement(_)|Message::RequestVoidSupplierObligation(_)|Message::SupplierVoidReason(_)|Message::CancelSupplierVoid|Message::ConfirmSupplierVoid|Message::StockFilter(_)|Message::ToggleStockCreate|Message::CloseStockLot|Message::ToggleStockScan|Message::StockScanCode(_)|Message::LookupStockBarcode|Message::ReceiptItem(_)|Message::ReceiptName(_)|Message::ReceiptUnit(_)|Message::ReceiptThreshold(_)|Message::ReceiptBatch(_)|Message::ReceiptExpiry(_)|Message::ReceiptQuantity(_)|Message::ReceiptSupplier(_)|Message::ReceiptManufacturer(_)|Message::ReceiptPackSize(_)|Message::ReceiptPackCount(_)|Message::ReceiptPurchaseTotal(_)|Message::ReceiptPackages(_)|Message::ConfirmStockReceipt|Message::StockName(_)|Message::StockUnit(_)|Message::StockThreshold(_)|Message::LotBatch(_)|Message::LotExpiry(_)|Message::StockQuantity(_)|Message::StockReason(_)|Message::StockProsthesis(_)|Message::CloseStockDetail|Message::SelectStockItem(_)|Message::SelectStockLot(_)|Message::LotCost(_)|Message::SaveLotCost|Message::AddStockItem|Message::AddStockLot|Message::MoveStock(_))=>super::inventory::handle(a,action,role),
        Message::Filter(f)=>{if matches!(a.page,Page::Orders|Page::Deliveries)&&!can_leave_editor(a){return;}a.filter=f;a.list_extra=0;if matches!(a.page,Page::Orders|Page::Deliveries){a.show_cancelled_orders=false;a.inspected_order=None;a.inspected_prostheses.clear();a.inspected_step=None;a.inspected_history.clear();a.documents.pdf=None;super::navigation::clear_case_selection(a);}},
        Message::Refresh=>{if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::Theme=>{a.dark=!a.dark;a.appearance_mode=if a.dark{"dark"}else{"light"}.into();if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}},
        Message::DentistTitle(s)=>{if a.page==Page::Dentists&&["","Dr","Pr","M.","Mme"].contains(&s.as_str()){a.dentist_title=Some(s);}},Message::FirstName(s)=>a.first_name=s,Message::Practice(s)=>a.practice=s,Message::DentistEmail(s)=>a.email=s,Message::DentistPhone(s)=>a.phone=s,
        Message::EditDentist(id)=>{if let Some(d)=a.dentists.iter().find(|d|d.id==id){a.edit_dentist=Some(id);a.dentist_title=Some(d.title.clone());a.name=if d.last_name.is_empty(){d.name.clone()}else{d.last_name.clone()};a.first_name=d.first_name.clone();a.practice=d.practice.clone();a.email=d.email.clone();a.phone=d.phone.clone();}},
        Message::CancelDentistEdit=>clear_dentist(a),
        Message::GenerateReference=>{if let Ok(s)=crate::order_tools::reference(p){a.rx.reference=s;}},
        Message::AppearanceMode(mode)=>{if ["light","dark","auto"].contains(&mode.as_str()){a.appearance_mode=mode;a.dark=appearance::is_dark(&a.appearance_mode);if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Accent(accent)=>{if ["teal","blue","purple","green","slate"].contains(&accent.as_str()){a.accent=accent;if let Err(e)=appearance::save_preferences(a.path.as_deref(),&a.appearance_mode,&a.accent){a.message=e;}}},
        Message::Name(s)=>a.name=s, Message::Reference(s)=>a.rx.reference=s,
        Message::Due(s)=>a.rx.due=s, Message::Notes(s)=>a.rx.notes=s,
        Message::Received(s)=>a.rx.received=s,Message::PatientRef(s)=>a.rx.patient_ref=s,Message::AgreedPrice(s)=>a.rx.agreed_price=s,
        Message::Dentist(id)=>{a.rx.dentist=Some(id);a.client_query.clear();},
        action => {
            let Some(p)=a.path.clone() else {a.message="Base indisponible.".into();return;};
            let result=match &action {
                Message::AddAgenda=>crate::order_tools::date_or_today(&p,&a.agenda_date).and_then(|date|database::add_agenda(&p,&a.agenda_title,&date,&a.agenda_time)),
                Message::CompleteAgenda(id,done)=>database::complete_agenda(&p,*id,*done),
                Message::AddStaff=>database::add_personnel(&p,&a.staff_name,&a.staff_specialty),
                Message::StaffActive(id,active)=>database::set_personnel_active(&p,*id,*active),
                Message::AddExpense if date_valid(a.expense_date.trim()) && database::parse_price(&a.expense_amount).is_some()=>database::add_expense(&p,&a.expense_category,&a.expense_description,database::parse_price(&a.expense_amount).unwrap(),&a.expense_date),
                Message::SaveExpenseEdit if role==Role::Admin&&a.page==Page::Expenses&&date_valid(a.expense_date.trim())&&database::parse_price(&a.expense_amount).is_some()=>match a.expense_edit_id{Some(id)=>database::update_expense(&p,id,&a.expense_category,&a.expense_description,database::parse_price(&a.expense_amount).unwrap(),&a.expense_date,&a.account.as_ref().unwrap().username),None=>Err(rusqlite::Error::InvalidQuery)},
                Message::MoneyMode(s)=>database::set_money_mode(&p,s),
                Message::AddDentist if !a.name.trim().is_empty()=>database::save_titled_dentist(&p,a.edit_dentist,a.dentist_title.as_deref().unwrap_or("Dr"),&a.name,&a.first_name,&a.practice,&a.email,&a.phone),

                _=>{a.message="Vérifiez les champs obligatoires et la date.".into();return;}
            };
            super::mutation::finish(a,&p,&action,result,|a|{match &action {Message::AddAgenda=>{a.agenda_title.clear();a.agenda_date.clear();a.agenda_time.clear();a.calendar=None;},Message::AddStaff=>{a.staff_name.clear();a.staff_specialty.clear();a.staff_custom_function=false;},Message::AddExpense|Message::SaveExpenseEdit=>{a.expense_edit_id=None;a.expense_description.clear();a.expense_amount.clear();a.expense_date.clear();},Message::AddDentist=>clear_dentist(a),_=>{}}});
        }
    }
}

fn clear_dentist(a:&mut App){a.edit_dentist=None;a.dentist_title=None;a.name.clear();a.first_name.clear();a.practice.clear();a.email.clear();a.phone.clear();}

fn set_calendar_date(a:&mut App,target:crate::calendar::Target,date:String){match target{crate::calendar::Target::Reception=>a.rx.received=date,crate::calendar::Target::Order=>a.rx.due=date,crate::calendar::Target::Revision=>a.production.revised_due=date,crate::calendar::Target::Agenda=>a.agenda_date=date};a.calendar=None;}


fn start_backup(a:&mut App,p:PathBuf,daily:bool)->Task<Message>{
    let token=crate::pdf_viewer::next_token();
    let (tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-backup".into()).spawn(move||{
        let result=if daily{backup::daily(&p)}else{backup::create_complete(&p).map(Some)};
        let _=tx.send(result);
    });
    if let Err(e)=worker{a.message=format!("Sauvegarde impossible : {e}");return Task::none();}
    a.backup_job=Some(token);
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Sauvegarde interrompue.".into()))},move|result|Message::BackupFinished(token,result))
}

fn thermal_target(a:&App,order:i64,prosthesis:Option<i64>)->bool{
    if a.page==Page::Home{return prosthesis.is_some_and(|id|a.orders.iter().any(|o|o.id==order&&!matches!(o.status.as_str(),"cancelled"|"delivered"))&&a.registry_prostheses.get(&order).is_some_and(|ps|ps.iter().any(|p|p.id==id&&p.stage!="livree")));}
    case_order_selected(a,order)
}
fn thermal_ticket(a:&App,order:i64,prosthesis:Option<i64>)->Result<PathBuf,String>{
    if !thermal_target(a,order,prosthesis){return Err("Commande non sélectionnée.".into());}
    let db=a.path.as_ref().ok_or("Base indisponible.")?;
    let o=database::load_orders(db).map_err(|e|e.to_string())?.into_iter().find(|o|o.id==order).ok_or("Commande introuvable.")?;
    if o.status=="cancelled"{return Err("Commande annulée.".into());}
    let mut items=database::load_prostheses(db,order).map_err(|e|e.to_string())?;
    if let Some(id)=prosthesis{items.retain(|p|p.id==id);if items.is_empty(){return Err("Prothèse introuvable.".into());}}
    crate::barcode::export_thermal(db,&o,&items,a.thermal_saved.width)
}

#[cfg(test)]
mod dentaldb_context_tests{
    use super::*;
    #[test]
    fn dentaldb_case_review_is_scoped_to_settings_or_new_order_entry(){
        let mut app=App::default();
        assert!(!dentaldb_context_valid(&app));
        app.page=Page::Settings;assert!(dentaldb_context_valid(&app));
        app.page=Page::Orders;assert!(!dentaldb_context_valid(&app));
        app.rx.editor=super::super::state::PrescriptionEditor::Editing(super::super::state::PrescriptionTask::NewOrder);
        assert!(dentaldb_context_valid(&app));
        app.rx.editor=super::super::state::PrescriptionEditor::Editing(super::super::state::PrescriptionTask::AddProsthesis);
        assert!(!dentaldb_context_valid(&app));
        app.page=Page::Dossiers;assert!(!dentaldb_context_valid(&app));
    }
}
