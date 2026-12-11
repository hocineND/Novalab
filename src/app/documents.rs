//! Selected case and background import lifecycle.
use std::path::PathBuf;
use crate::{auth,database};
use super::{App,Page,Message,start};
use super::permissions::allowed;
use iced::Task;

pub(super) fn reload_case(a:&mut App){
    a.documents.case_entries.clear();
    let result=(||->Result<Vec<crate::case_files::CaseEntry>,String>{
        let p=a.path.as_ref().ok_or("Base indisponible")?;
        let order=a.documents.case_order.ok_or("Commande non sélectionnée")?;
        let folder=a.documents.case_folder.ok_or("Catégorie non sélectionnée")?;
        let reference=database::order_reference(p,order).map_err(|e|e.to_string())?;
        crate::case_files::list(p,order,&reference,folder)
    })();
    match result{Ok(entries)=>a.documents.case_entries=entries,Err(e)=>a.message=e}
}

pub(super) fn case_order_selected(a:&App,order:i64)->bool{
    match a.page{
        Page::Orders=>a.inspected_order==Some(order),
        Page::Production=>a.production.order==Some(order),
        _=>false,
    }
}
pub(super) fn start_case_job(a:&mut App,paths:Option<Vec<PathBuf>>)->Task<Message>{
    if a.documents.case_job.is_some()||a.digital_job.is_some()||a.backup_job.is_some()||a.update_busy||!a.digital_drop.is_empty()||a.rx.editor.is_open()||a.production.editor.is_open(){return Task::none();}
    let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
    let Some(order)=a.digital_order.filter(|id|case_order_selected(a,*id))else{a.message="Ouvrez le dossier numérique de la commande.".into();return Task::none();};
    if !auth::current(&db,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role&&allowed(new.role,&Message::ImportCaseFile)){return Task::none();}
    let Ok(reference)=database::order_reference(&db,order)else{return Task::none();};
    let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-order-file-picker".into()).spawn(move||{
        let selected=paths.unwrap_or_else(||rfd::FileDialog::new().set_title("Ajouter des fichiers").pick_files().unwrap_or_default());
        let _=tx.send(selected);
    });
    if let Err(e)=worker{a.message=e.to_string();return Task::none();}
    a.documents.case_job=Some(token);
    Task::perform(async move{rx.await.unwrap_or_default()},move|paths|Message::CaseFilesPicked(token,order,reference.clone(),paths))
}

pub(super) fn migrate_legacy(a:&mut App,name:String)->Task<Message>{
    if a.documents.case_job.is_some()||a.digital_job.is_some()||a.backup_job.is_some()||a.update_busy||a.rx.editor.is_open()||a.production.editor.is_open(){return Task::none();}
    let Some((db,account))=a.path.clone().zip(a.account.clone())else{return Task::none();};
    let Some((order,folder))=a.documents.case_order.zip(a.documents.case_folder)else{return Task::none();};
    if a.digital_order!=Some(order)||!case_order_selected(a,order)||!a.documents.case_entries.iter().any(|e|e.name==name){return Task::none();}
    if !auth::current(&db,account.id).is_ok_and(|new|new.session_version==account.session_version&&new.role==account.role&&allowed(new.role,&Message::ImportCaseFile)){return Task::none();}
    let Ok(reference)=database::order_reference(&db,order)else{return Task::none();};
    let token=crate::pdf_viewer::next_token();let(tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-legacy-migration".into()).spawn(move||{
        let result=crate::digital_storage::migrate_case_member(&db,&account,order,&reference,folder,&name);
        let _=tx.send(result);
    });
    if let Err(e)=worker{a.message=e.to_string();return Task::none();}
    a.documents.case_job=Some(token);a.message="Enregistrement d’une copie vérifiée…".into();
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Migration interrompue ; vérifiez le dossier et la boîte numérique.".into()))},move|result|Message::LegacyMigrated(token,order,result))
}
