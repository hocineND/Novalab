use crate::{App,Message,case_files::Folder};
use iced::{Element,Length,widget::{button,column,container,row,text}};
pub(crate) fn panel(a:&App,order:i64)->Element<'_,Message>{
    let mut panel=column![text("Anciens dossiers de travail — fichiers non enregistrés").size(16),text("Les fichiers existants restent accessibles. Ajoutez les nouveaux fichiers au dossier numérique principal.").size(12)].spacing(8);
    for pair in Folder::ALL.chunks(3){
        let mut line=row![].spacing(5);
        for f in pair{
            let active=a.documents.case_order==Some(order)&&a.documents.case_folder==Some(*f);
            line=line.push(button(f.label()).style(if active{crate::ui::theme::primary}else{crate::ui::theme::secondary}).width(Length::Fill).on_press(Message::BrowseCase(order,*f)));
        }
        panel=panel.push(line);
    }
    if a.documents.case_order==Some(order){
        if let Some(folder)=a.documents.case_folder{
            panel=panel.push(row![text(folder.label()).size(18).width(Length::Fill),crate::ui::controls::action("Actualiser","refresh",a.dark,false).on_press(Message::RefreshCase),crate::ui::controls::action("Explorateur","open",a.dark,false).on_press(Message::OpenCaseFolder(order,folder)),crate::ui::controls::icon_action("Fermer le dossier","close",a.dark,Some(Message::CloseCase))].spacing(5));
            let mut list=column![].spacing(4);
            for entry in &a.documents.case_entries{
                let size=if entry.directory{"Dossier".into()}else if entry.bytes>=1024*1024{format!("{:.1} Mio",entry.bytes as f64/1048576.0)}else{format!("{:.1} Kio",entry.bytes as f64/1024.0)};
                list=list.push(row![text(&entry.name).size(14).width(Length::Fill),text(size).size(12),crate::ui::controls::action("Enregistrer une copie","upload",a.dark,false).on_press_maybe(a.documents.case_job.is_none().then_some(Message::MigrateLegacy(entry.name.clone()))),crate::ui::controls::icon_action(if !entry.directory&&entry.name.to_lowercase().ends_with(".pdf"){"Aperçu PDF"}else{"Afficher dans l’Explorateur"},if !entry.directory&&entry.name.to_lowercase().ends_with(".pdf"){"eye"}else{"open"},a.dark,Some(Message::RevealCaseFile(entry.name.clone())))].spacing(6));
            }
            if a.documents.case_entries.is_empty(){list=list.push(text("Aucun fichier").size(14));}
            panel=panel.push(crate::ui::controls::vertical(list).height((a.documents.case_entries.len().max(1).min(6)*36) as f32)).push(text("Enregistrez une copie dans le dossier numérique. Aucun fichier existant supprimé.").size(12));
        }
    }
    container(panel).style(super::theme::panel).padding(10).width(Length::Fill).into()
}
