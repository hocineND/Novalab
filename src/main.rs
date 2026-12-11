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
mod mesh_viewer;
mod viewer_utility;
mod integrations;
mod order_tools;
mod calendar;
mod barcode;
mod thermal;
mod dental_catalogue;
mod product_lookup;
mod product_templates;
use iced::Task;

pub fn main() -> iced::Result {
    if let Some(code)=pdf_viewer::print_worker_entry(){std::process::exit(code);}
    if let Some(code)=thermal::worker_entry(){std::process::exit(code);}
    // Utility mode uses the same executable/renderer and never starts App or opens a dossier.
    let mut args=std::env::args_os().skip(1);
    if args.next().is_some_and(|arg|arg=="--viewer"){
        return viewer_utility::run(args.take(mesh_viewer::scene::MAX_MODELS+1).map(std::path::PathBuf::from).collect());
    }
    iced::application(boot, update, view)
        .title("Novalab")
        .subscription(|_: &App| iced::event::listen_with(|event,status,_|match event{
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed{key:iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),modifiers,..})
                if status==iced::event::Status::Ignored&&!modifiers.control()&&!modifiers.alt()&&!modifiers.logo()=>Some(Message::FocusTab(modifiers.shift())),
            iced::Event::Window(iced::window::Event::Resized(size))=>Some(Message::WindowResized(size.width)),
            iced::Event::Window(iced::window::Event::FileDropped(path))=>Some(Message::DroppedCaseFile(path)),
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))|iced::Event::Mouse(iced::mouse::Event::CursorLeft)|iced::Event::Window(iced::window::Event::Unfocused)=>Some(Message::ToothDragEnd),
            _=>None,
        }))
        .window(iced::window::Settings { icon: iced::window::icon::from_rgba(brand::rgba(64),64,64).ok(), ..Default::default() })
        .default_font(iced::Font::with_name("Segoe UI"))
        .theme(|a: &App| ui::theme::palette(a.dark,&a.accent))
        .run()
}

fn boot()->(App,Task<Message>){
    let mut a=start();
    let Some(db)=a.path.clone() else{return (a,Task::none());};
    let token=crate::pdf_viewer::next_token();
    let (tx,rx)=futures_channel::oneshot::channel();
    let worker=std::thread::Builder::new().name("novalab-digital-recovery".into()).spawn(move||{
        let _=tx.send(digital_storage::reconcile(&db));
    });
    if worker.is_err(){a.message="Vérification du stockage numérique indisponible.".into();return (a,Task::none());}
    a.digital_job=Some(token);
    a.message="Vérification du stockage numérique…".into();
    (a,Task::perform(async move{rx.await.unwrap_or_else(|_|Err("Vérification interrompue.".into()))},move|result|Message::DigitalRecoveryFinished(token,result)))
}

mod app;
mod ui;
mod validation;
pub(crate) use app::{App,Message,Page,OrderFilter};
pub(crate) use validation::{date_valid,quantity,valid_time};
use app::{start,update};
use ui::view;
