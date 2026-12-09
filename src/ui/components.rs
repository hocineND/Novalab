use crate::{App,Message,database};
use crate::database::Order;
use super::theme::{self,Tone};
use iced::{Element,Length};
use iced::widget::{button,column,container,row,scrollable,text};

pub(crate) fn odontogram(a: &App) -> Element<'_,Message> {
    let selected: std::collections::BTreeSet<u8>=a.rx.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
    let mut chart=column![row![text("Odontogramme FDI").size(19).width(Length::Fill),text("Dentition permanente").size(13)],row![text("Droite du patient").size(12).width(Length::Fill),text("Gauche du patient").size(12)]].spacing(8);
    for (label,arch) in [("Maxillaire",[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28]),("Mandibule",[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38])] {
        let mut line=row![].spacing(3);
        for (i,n) in arch.into_iter().enumerate() {
            if i==8{line=line.push(iced::widget::Space::with_width(8));}
            let active=selected.contains(&n);
            let image=iced::widget::image(crate::raster_icons::tooth(n,active,label=="Mandibule")).width(Length::Fill).height(48);
            let tile=container(column![image,text(n.to_string()).size(12)].align_x(iced::Alignment::Center).spacing(3))
                .padding([4,2]).width(Length::Fill)
                .style(move|theme:&iced::Theme|{
                    let palette=theme.extended_palette();
                    let pair=if active{palette.primary.strong}else{palette.background.weak};
                    container::Style{background:Some(pair.color.into()),text_color:Some(pair.text),border:iced::Border{radius:4.0.into(),..Default::default()},..Default::default()}
                });
            let area=iced::widget::mouse_area(tile).on_press(Message::ToothDragStart(n)).on_enter(Message::ToothDragEnter(n)).interaction(iced::mouse::Interaction::Pointer);
            line=line.push(area);
        }
        chart=chart.push(line);if label=="Maxillaire"{chart=chart.push(iced::widget::horizontal_rule(1));}
    }
    let summary=if selected.is_empty(){"Aucune dent sélectionnée".to_string()}else{format!("{} dent(s) : {}",selected.len(),selected.iter().map(u8::to_string).collect::<Vec<_>>().join(" "))};
    container(chart.push(row![button("Maxillaire").style(crate::ui::theme::quiet).on_press(Message::SelectArch(false)),button("Mandibule").style(crate::ui::theme::quiet).on_press(Message::SelectArch(true))].spacing(6)).push(row![text(summary).size(13).width(Length::Fill),button("Effacer").style(crate::ui::theme::quiet).on_press(Message::ClearTeeth)].align_y(iced::Alignment::Center))).style(super::theme::panel).padding(10).width(Length::Fill).into()
}

pub(crate) fn metric(label: &str, count: usize) -> Element<'_,Message> {
    container(column![text(label).size(theme::CAPTION).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))}),text(count.to_string()).size(26)].spacing(4)).style(theme::panel).padding(theme::SECTION).width(Length::Fill).into()
}
pub(crate) fn order_header()->Element<'static,Message>{
    container(row![text("Référence / Dentiste").size(theme::CAPTION).width(Length::FillPortion(3)),text("Échéance").size(12).width(100),text("État / Livrées").size(12).width(Length::FillPortion(2)),text("").width(96)].spacing(8)).style(theme::table_heading).padding(theme::SPACE).into()
}
pub(crate) fn order_line(o: &Order) -> Element<'_,Message> {order_line_action(o,Message::Order(o.id))}
pub(crate) fn order_status(o:&Order)->Element<'_,Message>{
    let urgency=if o.status=="cancelled"{"Annulée"}else if o.overdue {"En retard"}else if o.today {"Aujourd’hui"}else{database::order_label(&o.status)};
    let tone=if o.overdue||o.status=="cancelled"{Tone::Danger}else if o.today{Tone::Warning}else if matches!(o.status.as_str(),"ready"|"delivered"){Tone::Success}else{Tone::Neutral};
    container(text(urgency).size(theme::CAPTION)).padding([3,6]).style(move|t|theme::status_surface(t,tone)).into()
}
pub(crate) fn order_line_action(o: &Order,action:Message) -> Element<'_,Message> {
    let status=order_status(o);
    column![row![column![text(&o.reference).size(theme::BODY),text(&o.dentist).size(theme::CAPTION),text(if o.patient_ref.is_empty(){"".to_owned()}else{format!("Patient : {}",o.patient_ref)}).size(theme::CAPTION)].spacing(2).width(Length::FillPortion(3)),
        text(if o.due.is_empty(){"—".into()}else{crate::order_tools::display_date(&o.due)}).size(13).width(100),
        column![status,text(format!("{}/{}",o.delivered,o.total)).size(theme::CAPTION)].spacing(3).width(Length::FillPortion(2)),
        button(row![text("Ouvrir").size(theme::BODY),text("›").size(18)].spacing(6).align_y(iced::Alignment::Center)).style(theme::secondary).padding(theme::CONTROL_PADDING).width(96).on_press(action)].spacing(8).align_y(iced::Alignment::Center),iced::widget::horizontal_rule(1)].spacing(5).into()
}
pub(crate) fn invoice_header()->Element<'static,Message>{
    container(row![text("Facture / Client").size(theme::CAPTION).width(Length::FillPortion(3)),text("Total").size(12).width(Length::FillPortion(2)),text("Reste dû").size(12).width(Length::FillPortion(2)),text("").width(96)].spacing(8)).style(theme::table_heading).padding(theme::SPACE).into()
}
pub(crate) fn invoice_row<'a>(i:&'a database::Invoice,mode:&str)->Element<'a,Message>{
    column![row![column![text(format!("{} — {}",i.number,i.date)).size(14),text(&i.client).size(12)].width(Length::FillPortion(3)),text(database::money(i.total,mode)).size(13).width(Length::FillPortion(2)),text(database::money(i.total-i.paid,mode)).size(13).width(Length::FillPortion(2)),button(row![text("Ouvrir").size(theme::BODY),text("›").size(18)].spacing(6).align_y(iced::Alignment::Center)).style(theme::secondary).padding(theme::CONTROL_PADDING).width(96).on_press(Message::OpenInvoice(i.id))].spacing(8).align_y(iced::Alignment::Center),iced::widget::horizontal_rule(1)].spacing(5).into()
}

pub(crate) fn selector(items:Vec<(i64,String)>,query:&str,selected:Option<i64>,message:fn(i64)->Message)->Element<'static,Message>{
    let query=query.trim().to_lowercase();
    let mut list=column![].spacing(3);
    let mut count=0usize;
    for (id,label) in items{
        if selected!=Some(id)&&!label.to_lowercase().contains(&query){continue;}
        count+=1;
        let active=selected==Some(id);
        let mut line=row![].spacing(6).align_y(iced::Alignment::Center);
        if active{line=line.push(iced::widget::image(crate::nav_icons::handle("check","#ffffff")).width(14).height(14));}
        line=line.push(text(label).size(14));
        list=list.push(button(line).style(if active{crate::ui::theme::primary}else{crate::ui::theme::quiet}).width(Length::Fill).padding(6).on_press(message(id)));
    }
    if count==0{list=list.push(text("Aucun résultat").size(theme::CAPTION).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))}));}
    container(scrollable(list).height(144).spacing(6)).style(super::theme::panel).padding(5).width(Length::Fill).into()
}

pub(crate) fn management_panel<'a>(content:iced::widget::Column<'a,Message>)->Element<'a,Message>{
    container(content.spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill).into()
}
pub(crate) fn management_heading<'a>(label:&'a str,count:usize)->Element<'a,Message>{
    row![text(label).size(theme::HEADING).width(Length::Fill),text(format!("{count} résultat(s)")).size(theme::CAPTION).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))})].spacing(theme::SPACE).align_y(iced::Alignment::Center).into()
}
pub(crate) fn management_status(label:impl Into<String>,tone:Tone)->Element<'static,Message>{
    container(text(label.into()).size(theme::CAPTION)).padding([3,6]).style(move|t|theme::status_surface(t,tone)).into()
}
pub(crate) fn management_row<'a>(line:iced::widget::Row<'a,Message>)->Element<'a,Message>{
    column![line.spacing(theme::SPACE).align_y(iced::Alignment::Center),iced::widget::horizontal_rule(1)].spacing(5).into()
}
pub(crate) fn matches_query(query:&str,fields:&[&str])->bool{
    let haystack=fields.join(" ").to_lowercase();
    query.split_whitespace().all(|word|haystack.contains(&word.to_lowercase()))
}
#[cfg(test)]
mod management_tests{
    use super::*;
    #[test]fn query_matches_multiple_fields(){
        assert!(matches_query(" ALI  cabinet ",&["Ali","Cabinet Nord"]));
        assert!(matches_query("",&[]));
        assert!(!matches_query("sud",&["Ali","Cabinet Nord"]));
    }
}
