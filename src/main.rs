#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod database;
mod auth;
mod login_memory;
mod backup;
mod brand;
mod appearance;
mod teeth_art;
mod nav_icons;
mod raster_icons;
mod restoration_icons;
mod material_icons;
mod workflow_icons;
mod profession_icons;
mod profiles;
mod updates;
mod invoice_pdf;
mod pdf_viewer;
mod case_files;
mod digital_storage;
mod order_tools;
mod calendar;
mod barcode;
mod thermal;
mod dental_catalogue;
mod product_lookup;
mod product_templates;
use iced::Task;

pub fn main() -> iced::Result {
    if let Some(code)=thermal::worker_entry(){std::process::exit(code);}
    iced::application("Novalab", update, view)
        .subscription(|_: &App| iced::Subscription::batch([iced::keyboard::on_key_press(|key, modifiers| {
            match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab) if !modifiers.control() && !modifiers.alt() && !modifiers.logo() => Some(Message::FocusTab(modifiers.shift())),
                _ => None,
            }
        }),iced::event::listen_with(|event,_,_|match event{iced::Event::Window(iced::window::Event::FileDropped(path))=>Some(Message::DroppedCaseFile(path)),iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))|iced::Event::Mouse(iced::mouse::Event::CursorLeft)|iced::Event::Window(iced::window::Event::Unfocused)=>Some(Message::ToothDragEnd),_=>None})]))
        .window(iced::window::Settings { icon: iced::window::icon::from_rgba(brand::rgba(64),64,64).ok(), ..Default::default() })
        .default_font(iced::Font::with_name("Segoe UI"))
        .theme(|a: &App| ui::theme::palette(a.dark,&a.accent))
        .run_with(|| (start(), Task::none()))
}

mod app;
mod ui;
mod validation;
pub(crate) use app::{App,Message,Page,OrderFilter};
pub(crate) use validation::{date_valid,quantity,valid_time};
use app::{start,update};
use ui::view;
