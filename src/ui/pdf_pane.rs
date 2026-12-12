use crate::{App,Message,pdf_viewer::{Viewer,Fit}};
use iced::{Element,Length,ContentFit,widget::{column,container,row,text,image,checkbox}};
use super::{controls,theme};

pub(crate) fn pane<'a>(a:&'a App,p:&'a Viewer)->Element<'a,Message>{
    let busy=a.documents.pdf_io_job.is_some();
    let action=|label,icon,message|controls::icon_action(label,icon,a.dark,message);
    let filename=a.digital_pdf_owner.and_then(|(owner,id)|{
        if owner.is_none(){a.digital_assets.iter().find(|asset|asset.id==id).map(|asset|asset.original_name.as_str())}else{None}
    }).unwrap_or_else(||p.path.file_name().and_then(|s|s.to_str()).unwrap_or("PDF"));
    let title=row![text(filename).size(15).width(Length::Fill),
        action(if p.expanded{"Réduire l’aperçu"}else{"Agrandir l’aperçu"},"expand",Some(Message::PdfExpand)),
        action("Fermer l’aperçu","close",Some(Message::PdfClose))].align_y(iced::Alignment::Center);
    let tools=row![
        action("Imprimer…","print",(!busy).then_some(Message::PdfPrint)),
        action("Enregistrer une copie…","save",(!busy).then_some(Message::PdfSave)),
        action("Exporter pour partager…","share",(!busy).then_some(Message::PdfShare)),
        action("Ouvrir dans l’application par défaut","external",(!busy).then_some(Message::PdfOpen)),
    ].spacing(2).align_y(iced::Alignment::Center);
    let navigation=row![
        action("Page précédente","back",(p.page>0).then_some(Message::PdfPage(-1))),
        text(if p.count>0{format!("{} / {}",p.page+1,p.count)}else{"— / —".into()}).size(13),
        action("Page suivante","forward",(p.count>0&&p.page+1<p.count).then_some(Message::PdfPage(1)))
    ].spacing(2).align_y(iced::Alignment::Center);
    let zoom=row![
        action("Zoom arrière","minus",(p.zoom>25||p.fit!=Fit::Zoom).then_some(Message::PdfZoom(-25))),
        text(if p.fit==Fit::Zoom{format!("{} %",p.zoom)}else if p.fit==Fit::Width{"Largeur".into()}else{"Page".into()}).size(13),
        action("Zoom avant","add",(p.zoom<300||p.fit!=Fit::Zoom).then_some(Message::PdfZoom(25))),
        action("Ajuster à la page","fit_page",Some(Message::PdfFit(false))),
        action("Ajuster à la largeur","fit_width",Some(Message::PdfFit(true))),
    ].spacing(2).align_y(iced::Alignment::Center);
    let horizontal=|r:iced::widget::Row<'a,Message>|crate::ui::controls::horizontal(r);
    let mut bar=column![title,horizontal(tools),horizontal(row![navigation,zoom].spacing(10).align_y(iced::Alignment::Center)),checkbox(p.actual_size).label("Imprimer à 100 % (taille réelle)").size(16).text_size(12).on_toggle(Message::PdfActualSize)].spacing(4).padding(8);
    if p.actual_size{bar=bar.push(text("Choisissez le format papier exact dans le dialogue Windows. Les marges matérielles peuvent rogner le document.").size(11));}
    if !p.io_status.is_empty(){bar=bar.push(text(&p.io_status).size(12));}
    let document:Element<'a,Message>=if let Some(bitmap)=&p.bitmap{
        match p.fit{
            Fit::Page=>container(image(bitmap.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Contain)).padding(8).width(Length::Fill).height(Length::Fill).into(),
            Fit::Width=>crate::ui::controls::vertical(container(image(bitmap.clone()).width(Length::Fill).height(Length::Shrink).content_fit(ContentFit::Contain)).padding(8).width(Length::Fill)).width(Length::Fill).height(Length::Fill).into(),
            Fit::Zoom=>{
                let scale=p.zoom as f32/100.0;
                controls::document_scroll(container(image(bitmap.clone()).width((p.width*scale).max(1.0)).height((p.height*scale).max(1.0))).padding(8)).into()
            }
        }
    }else{container(column![text(&p.status).size(14),text(if p.error{"Vous pouvez toujours ouvrir le PDF dans votre application habituelle."}else{""}).size(12)].spacing(6)).padding(12).center_x(Length::Fill).center_y(Length::Fill).into()};
    container(column![bar,iced::widget::rule::horizontal(1),container(document).style(theme::table_heading).width(Length::Fill).height(Length::Fill)].height(Length::Fill).width(Length::Fill)).style(theme::panel).height(Length::Fill).width(Length::Fill).into()
}
