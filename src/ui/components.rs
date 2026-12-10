use crate::{App,Message,database};
use crate::database::Order;
use super::theme::{self,Tone};
use iced::{Element,Length};
use iced::widget::{button,column,container,row,pick_list,text};

pub(crate) fn odontogram(a: &App) -> Element<'_,Message> {
    let selected: std::collections::BTreeSet<u8>=a.rx.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
    let mut chart=column![row![text("Odontogramme FDI").size(theme::HEADING).width(Length::Fill),text("Dentition permanente").size(theme::CAPTION)]].spacing(theme::SPACE);
    let mut teeth_chart=column![row![text("Droite du patient").size(theme::CAPTION).width(Length::Fill),text("Gauche du patient").size(theme::CAPTION)]].spacing(theme::SPACE).width(630);
    for (label,arch) in [("Maxillaire",[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28]),("Mandibule",[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38])] {
        let mut line=row![].spacing(3);
        for (i,n) in arch.into_iter().enumerate() {
            if i==8{line=line.push(iced::widget::Space::with_width(8));}
            let active=selected.contains(&n);
            let image=iced::widget::image(crate::raster_icons::tooth(n,active,label=="Mandibule")).width(32).height(48);
            let tile=container(column![image,text(n.to_string()).size(12)].align_x(iced::Alignment::Center).spacing(3))
                .padding([4,2]).width(36)
                .style(move|theme:&iced::Theme|{
                    let palette=theme.extended_palette();
                    let pair=if active{palette.primary.strong}else{palette.background.weak};
                    container::Style{background:Some(pair.color.into()),text_color:Some(pair.text),border:iced::Border{radius:4.0.into(),..Default::default()},..Default::default()}
                });
            let area=iced::widget::mouse_area(tile).on_press(Message::ToothDragStart(n)).on_enter(Message::ToothDragEnter(n)).interaction(iced::mouse::Interaction::Pointer);
            line=line.push(area);
        }
        teeth_chart=teeth_chart.push(line);if label=="Maxillaire"{teeth_chart=teeth_chart.push(iced::widget::horizontal_rule(1));}
    }
    chart=chart.push(super::controls::horizontal(teeth_chart));
    let summary=if selected.is_empty(){"Aucune dent sélectionnée".to_string()}else{format!("{} dent(s) : {}",selected.len(),crate::dental_catalogue::format_fdi(&a.rx.teeth))};
    let choices:Vec<String>=crate::dental_catalogue::FDI_ARCHES.iter().flatten().map(|n|format!("{} · {}",n,if selected.contains(n){"Retirer"}else{"Ajouter"})).collect();
    chart=chart.push(super::controls::labelled("Sélection par numéro (clavier)",pick_list(choices,None::<String>,|value:String|Message::ToggleTooth(value.split_whitespace().next().and_then(|n|n.parse().ok()).unwrap_or(0))).placeholder("Choisir une dent FDI").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown).width(Length::Fill)));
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

#[derive(Debug,Clone,PartialEq,Eq)]
struct RecordChoice{id:i64,label:String}
impl std::fmt::Display for RecordChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}
}
fn record_choices(items:Vec<(i64,String)>,query:&str,selected:Option<i64>)->(Vec<RecordChoice>,Option<RecordChoice>){
    let mut labels=std::collections::BTreeMap::<&str,usize>::new();
    for (_,label) in &items{*labels.entry(label.as_str()).or_default()+=1;}
    let choices:Vec<_>=items.iter().map(|(id,label)|RecordChoice{id:*id,
        label:if labels[label.as_str()]>1{format!("{label} · #{id}")}else{label.clone()}})
        .filter(|item|Some(item.id)==selected||matches_query(query,&[&item.label])).collect();
    let current=choices.iter().find(|item|Some(item.id)==selected).cloned();
    (choices,current)
}
/// A filter must not silently change a selection; messages carry record IDs,
/// including when two records have the same visible label.
pub(crate) fn record_picker(items:Vec<(i64,String)>,query:&str,selected:Option<i64>,placeholder:&'static str,message:fn(i64)->Message)->Element<'static,Message>{
    let (choices,current)=record_choices(items,query,selected);
    let empty=choices.is_empty();
    let mut field=column![pick_list(choices,current,move|item:RecordChoice|message(item.id))
        .placeholder(placeholder).padding(theme::FIELD_PADDING).text_size(theme::BODY)
        .style(theme::dropdown).width(Length::Fill)].spacing(theme::FIELD_GAP);
    if empty{field=field.push(text(if query.trim().is_empty(){"Aucun choix disponible"}else{"Aucun résultat — modifiez le filtre"}).size(theme::CAPTION));}
    field.into()
}
pub(crate) fn dentist_picker(a:&App,selected:Option<i64>,message:fn(i64)->Message)->Element<'static,Message>{
    let items=a.dentists.iter().filter(|d|d.active).map(|d|(d.id,
        if d.practice.trim().is_empty(){d.name.clone()}else{format!("{} · {}",d.name,d.practice)})).collect();
    column![row![crate::profession_icons::dentist(a.dark,32),record_picker(items,&a.client_query,selected,"Choisir un dentiste",message)]
        .spacing(theme::SPACE).align_y(iced::Alignment::Center),
        super::controls::labelled("Filtrer les dentistes",super::controls::field("Nom ou cabinet",&a.client_query).on_input(Message::ClientQuery))
    ].spacing(theme::FIELD_GAP).into()
}
/// Client identity stays textual; the pictogram never indicates a specialty.
pub(crate) fn dentist_identity(name:impl Into<String>,detail:impl Into<String>,dark:bool)->Element<'static,Message>{
    row![crate::profession_icons::dentist(dark,32),column![text(name.into()).size(theme::BODY),
        text(detail.into()).size(theme::CAPTION).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))})]
        .spacing(theme::FIELD_GAP).width(Length::Fill)]
        .spacing(theme::SPACE).align_y(iced::Alignment::Center).width(Length::Fill).into()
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
    #[test]fn record_filter_preserves_identity_and_selection(){
        let items=vec![(1,"Dr Ali · Cabinet Nord".into()),(2,"Dr Ali · Cabinet Nord".into()),(3,"Dr Ben · Cabinet Sud".into())];
        let (choices,current)=record_choices(items.clone(),"cabinet sud",Some(2));
        assert_eq!(choices.iter().map(|c|c.id).collect::<Vec<_>>(),vec![2,3]);
        assert_eq!(current.unwrap().id,2);
        let (choices,current)=record_choices(items.clone()," ALI nord ",Some(99));
        assert_eq!(choices.iter().map(|c|c.id).collect::<Vec<_>>(),vec![1,2]);
        assert_ne!(choices[0].label,choices[1].label);
        assert!(current.is_none());
        let (choices,current)=record_choices(items,"absent",None);
        assert!(choices.is_empty());assert!(current.is_none());
    }
}

/// Shared registry header: only the header toggles expansion; nested actions
/// remain separate controls, so a destructive action never also toggles a row.
pub(crate) fn registry_header<'a>(header:iced::widget::Row<'a,Message>,expanded:bool,dark:bool,target:Option<Message>)->iced::widget::Column<'a,Message>{
    let header=header.push(crate::nav_icons::icon(if expanded{"chevron_up"}else{"chevron_down"},dark,false)).spacing(theme::SPACE).align_y(iced::Alignment::Center);
    column![button(header).style(theme::quiet).padding(theme::CONTROL_PADDING).width(Length::Fill).on_press_maybe(target)].spacing(theme::SPACE)
}
pub(crate) fn registry_panel<'a>(card:iced::widget::Column<'a,Message>)->Element<'a,Message>{
    container(card).style(theme::panel).padding(theme::SECTION).width(Length::Fill).into()
}
