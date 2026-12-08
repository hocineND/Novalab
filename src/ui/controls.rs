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
