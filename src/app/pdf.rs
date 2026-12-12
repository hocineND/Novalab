//! PDF preview lifecycle and background rendering.
use std::path::PathBuf;
use crate::{auth,database,invoice_pdf};
use super::{App,Message};
use iced::Task;

pub(super) fn pdf_session_valid(a:&App)->bool{
    if let Some((order,id))=a.digital_pdf_owner{
        if !a.digital_preview.as_ref().is_some_and(|(o,i,_)|*o==order&&*i==id){return false;}
        let Some((db,actor))=a.path.as_ref().zip(a.account.as_ref())else{return false;};
        let authorized=match order{Some(order)=>database::linked_payload(db,actor,order,id),None=>database::inbox_payload(db,actor,id)};
        if authorized.is_err(){return false;}
    }
    a.path.as_ref().zip(a.account.as_ref()).is_some_and(|(p,old)|auth::current(p,old.id).is_ok_and(|new|new.session_version==old.session_version&&new.role==old.role&&super::permissions::page_allowed(new.role,a.page)))
}
pub(super) fn invoice_preview_path(db:&std::path::Path,id:i64)->Result<PathBuf,String>{
    let invoice=database::load_invoices(db).map_err(|e|e.to_string())?.into_iter().find(|i|i.id==id).ok_or("Facture introuvable")?;
    let lines=database::invoice_document(db,id).map_err(|e|e.to_string())?;
    let base=db.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
    invoice_pdf::preview_export(&base.join("exports"),&invoice,&lines).map_err(|e|e.to_string())
}
pub(super) fn show_pdf(a:&mut App,path:PathBuf){a.digital_pdf_owner=None;let actual=a.path.as_ref().map(|db|crate::pdf_viewer::saved_actual(db,&path)).unwrap_or_else(||crate::pdf_viewer::is_label(&path));if let Some(v)=&mut a.documents.pdf{v.replace(path);v.actual_size=actual;}else{let mut v=crate::pdf_viewer::Viewer::new(path);v.actual_size=actual;a.documents.pdf=Some(v);}}
pub(super) fn schedule_pdf(a:&mut App)->Task<Message>{
    if a.documents.pdf_render_job.is_some(){return Task::none();}
    let Some(v)=a.documents.pdf.as_mut().filter(|v|v.pending)else{return Task::none();};
    let (path,page,token)=(v.path.clone(),v.page,v.token);v.pending=false;
    let (tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-pdf-render".into()).spawn(move||{let _=tx.send(crate::pdf_viewer::render(&path,page));});
    if let Err(e)=worker{v.accept(Err(e.to_string()));return Task::none();}
    a.documents.pdf_render_job=Some(token);
    Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Rendu PDF interrompu.".into()))},move|r|Message::PdfRendered(token,r))
}
