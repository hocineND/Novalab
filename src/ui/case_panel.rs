use crate::{App,Message};
use iced::{Element,Length,widget::{column,container,row,text}};
pub(crate) fn panel(a:&App,order:i64)->Element<'_,Message>{
    let mut list=column![].spacing(6);
    for entry in &a.documents.case_entries{
        let size=if entry.directory{"Dossier".into()}else if entry.bytes>=1024*1024{format!("{:.1} Mio",entry.bytes as f64/1048576.0)}else{format!("{:.1} Kio",entry.bytes as f64/1024.0)};
        let pdf=!entry.directory&&entry.name.to_ascii_lowercase().ends_with(".pdf");
        let preview=if pdf{Some(Message::RevealCaseFile(entry.folder,entry.name.clone()))}else{None};
        let label=column![text(&entry.name).size(14),text(format!("{} · {size}",entry.folder.label())).size(12)].spacing(2).width(Length::Fill);
        let mut item=column![].spacing(4);
        if pdf{item=item.push(iced::widget::button(label).width(Length::Fill).style(crate::ui::theme::quiet).on_press_maybe(preview));}else{item=item.push(label);}
        // Migration is optional for existing generated PDFs. No Explorer launch.
        if !pdf{item=item.push(crate::ui::controls::action("Associer au travail","upload",a.dark,false).on_press_maybe(a.documents.case_job.is_none().then_some(Message::MigrateLegacy(entry.folder,entry.name.clone()))));}
        list=list.push(item).push(iced::widget::rule::horizontal(1));
    }
    let panel=column![row![text("Documents existants").size(16).width(Length::Fill),crate::ui::controls::icon_action("Actualiser","refresh",a.dark,Some(Message::RefreshCase))].align_y(iced::Alignment::Center),
        text("Cliquez sur un PDF pour l’ouvrir ici. Les autres fichiers peuvent être associés au travail.").size(12),list].spacing(8);
    let _=order;
    container(panel).width(Length::Fill).into()
}
