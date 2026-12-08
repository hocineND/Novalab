//! Shared Fluent-inspired controls. Original vector symbols use the existing raster cache.
use crate::Message;
use iced::{Alignment,widget::{button,row,text,image}};
use super::theme;

pub(crate) fn action<'a>(label:&'static str,icon:&str,dark:bool,primary:bool)->button::Button<'a,Message>{
    let color=if primary{"#ffffff"}else if dark{"#e6e6e6"}else{"#323232"};
    let symbol=image(crate::nav_icons::handle(icon,color)).width(16).height(16);
    button(row![symbol,text(label).size(theme::BODY)].spacing(8).align_y(Alignment::Center))
        .padding(theme::CONTROL_PADDING)
        .style(if primary{theme::primary}else{theme::secondary})
}

pub(crate) fn icon_action<'a>(label:&'static str,icon:&str,dark:bool,message:Option<Message>)->iced::Element<'a,Message>{
    let color=if message.is_none(){if dark{"#777777"}else{"#999999"}}else if dark{"#e6e6e6"}else{"#323232"};
    let symbol=image(crate::nav_icons::handle(icon,color)).width(16).height(16);
    let control=button(iced::widget::container(symbol).center_x(iced::Length::Fill).center_y(iced::Length::Fill))
        .width(32).height(32).padding(0).style(theme::quiet).on_press_maybe(message);
    iced::widget::tooltip(control,text(label).size(theme::CAPTION),iced::widget::tooltip::Position::Top)
        .style(theme::panel).padding(6).into()
}

pub(crate) fn navigation<'a>(label:&'static str,icon:&str,dark:bool,selected:bool,compact:bool,message:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{container,Space,tooltip}};
    let indicator=container(Space::with_height(16)).width(3).style(move |t:&iced::Theme|container::Style{
        background:if selected{Some(t.palette().primary.into())}else{None},
        border:iced::Border{radius:2.0.into(),..Default::default()},..Default::default()
    });
    let mut content=row![indicator,crate::nav_icons::icon(icon,dark,false)].align_y(Alignment::Center).spacing(if compact{3}else{8});
    if !compact{content=content.push(text(label).size(theme::BODY));}
    let item=button(content).padding(if compact{[7,2]}else{[7,5]}).width(Length::Fill).style(move|t,s|theme::nav_button(t,s,selected)).on_press(message);
    if compact{tooltip(item,text(label).size(theme::CAPTION),tooltip::Position::Right).padding(6).style(theme::panel).into()}else{item.into()}
}

pub(crate) fn confirmation<'a>(title:impl Into<String>,description:String,details:&'a str,dark:bool,destructive:bool,cancel:Message,confirm:Message)->iced::Element<'a,Message>{
    use iced::{Length,widget::{column,container,Space}};
    let confirm_button=action(if destructive{"Confirmer la suppression"}else{"Confirmer"},if destructive{"trash"}else{"check"},dark,true)
        .style(if destructive{theme::danger}else{theme::primary}).on_press(confirm);
    let content=column![
        text(title.into()).size(22),
        text(description).size(16),
        text(details).size(theme::BODY),
        row![Space::with_width(Length::Fill),action("Annuler","close",dark,false).on_press(cancel),confirm_button].spacing(8).align_y(Alignment::Center)
    ].spacing(16);
    container(container(content).padding(24).width(Length::Fill).max_width(500).style(theme::panel))
        .padding(16).center_x(Length::Fill).center_y(Length::Fill).into()
}
