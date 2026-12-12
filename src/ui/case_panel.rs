use crate::{App,Message};
use iced::{Element,Length,widget::{column,container,row,text}};
pub(crate) fn panel(a:&App,order:i64)->Element<'_,Message>{
    let mut list=column![].spacing(6);
    for entry in &a.documents.case_entries{
        let size=if entry.directory{"Dossier".into()}else if entry.bytes>=1024*1024{format!("{:.1} Mio",entry.bytes as f64/1048576.0)}else{format!("{:.1} Kio",entry.bytes as f64/1024.0)};
        list=list.push(row![text(format!("{} · {}",entry.name,entry.folder.label())).size(14).width(Length::Fill),text(size).size(12),
            crate::ui::controls::action("Importer une copie","upload",a.dark,false).on_press_maybe(a.documents.case_job.is_none().then_some(Message::MigrateLegacy(entry.folder,entry.name.clone()))),
            crate::ui::controls::icon_action("Afficher l’original","open",a.dark,Some(Message::RevealCaseFile(entry.folder,entry.name.clone())))].spacing(6).align_y(iced::Alignment::Center));
    }
    let panel=column![row![text("Fichiers d’anciens dossiers à importer").size(16).width(Length::Fill),crate::ui::controls::icon_action("Actualiser","refresh",a.dark,Some(Message::RefreshCase))].align_y(iced::Alignment::Center),
        text("Ces fichiers ne sont pas encore dans le dossier Novalab. Importer crée une copie vérifiée ; l’original reste en place.").size(12),crate::ui::controls::vertical(list).height((a.documents.case_entries.len().max(1).min(6)*40) as f32)].spacing(8);
    let _=order;
    container(panel).width(Length::Fill).into()
}
