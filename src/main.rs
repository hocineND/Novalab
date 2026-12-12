#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod database;
mod auth;
mod login_memory;
mod backup;
mod brand;
mod appearance;
mod teeth_art;
mod nav_icons;
mod product_icons;
mod raster_icons;
mod restoration_icons;
mod material_icons;
mod workflow_icons;
mod profession_icons;
mod profiles;
mod updates;
mod invoice_pdf;
mod work_statement_pdf;
mod pdf_viewer;
mod case_files;
mod digital_storage;
mod mesh_viewer;
mod viewer_utility;
mod viewer_media;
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
    if let Some(code)=mesh_viewer::shell_preview::worker_entry(){std::process::exit(code);}
    if let Some(code)=pdf_viewer::print_worker_entry(){std::process::exit(code);}
    if let Some(code)=thermal::worker_entry(){std::process::exit(code);}
    // Utility mode uses the same executable/renderer and never starts App or opens a dossier.
    if let Some(paths)=viewer_arguments(std::env::args_os().skip(1)){
        return viewer_utility::run(paths);
    }
    iced::application(boot, update, view)
        .title("Novalab")
        .subscription(|_: &App| iced::event::listen_with(|event,status,_|match event{
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed{key:iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),modifiers,..})
                if status==iced::event::Status::Ignored&&!modifiers.control()&&!modifiers.alt()&&!modifiers.logo()=>Some(Message::FocusTab(modifiers.shift())),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed{key:iced::keyboard::Key::Named(key),modifiers,..})
                if modifiers.alt()&&!modifiers.control()&&!modifiers.logo()&&matches!(key,iced::keyboard::key::Named::ArrowDown|iced::keyboard::key::Named::ArrowUp)=>Some(Message::MoveDigitalTarget(key==iced::keyboard::key::Named::ArrowDown)),
            iced::Event::Window(iced::window::Event::Resized(size))=>Some(Message::WindowResized(size.width)),
            iced::Event::Window(iced::window::Event::FileDropped(path))=>Some(Message::DroppedCaseFile(path)),
            iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))|iced::Event::Mouse(iced::mouse::Event::CursorLeft)|iced::Event::Touch(iced::touch::Event::FingerLifted{..}|iced::touch::Event::FingerLost{..})|iced::Event::Window(iced::window::Event::Unfocused)=>Some(Message::ToothDragEnd),
            _=>None,
        }))
        .window(iced::window::Settings { icon: iced::window::icon::from_rgba(brand::rgba(64),64,64).ok(), ..Default::default() })
        .default_font(iced::Font::with_name("Segoe UI"))
        .theme(|a: &App| ui::theme::palette(a.dark,&a.accent))
        .run()
}

/// Both registered Shell commands and manually choosing novalab.exe in
/// Windows Open with must bypass login/database startup for supported models.
fn viewer_arguments(args:impl IntoIterator<Item=std::ffi::OsString>)->Option<Vec<std::path::PathBuf>>{
    use std::path::PathBuf;
    let mut args=args.into_iter();
    let first=args.next()?;
    let limit=viewer_media::MAX_PHOTOS.max(mesh_viewer::scene::MAX_MODELS)+1;
    if first=="--viewer"{
        return Some(args.take(limit).map(PathBuf::from).collect());
    }
    let path=PathBuf::from(first);
    if mesh_viewer::Format::from_name(path.to_str().unwrap_or("")).is_none()&&viewer_media::kind(&path).is_none(){return None;}
    let mut paths=vec![path];
    paths.extend(args.take(limit-1).map(PathBuf::from));
    Some(paths)
}
#[cfg(test)]
mod viewer_launch_tests{
    use super::viewer_arguments;
    use std::{ffi::OsString,path::PathBuf};
    fn parse(args:&[&str])->Option<Vec<PathBuf>>{
        viewer_arguments(args.iter().map(|arg|OsString::from(*arg)))
    }
    #[test]fn explicit_and_windows_open_with_launches(){
        assert_eq!(parse(&["--viewer"]),Some(vec![]));
        assert_eq!(parse(&["--viewer","Maxillaire.stl","Mandibule.ply"]),
            Some(vec![PathBuf::from("Maxillaire.stl"),PathBuf::from("Mandibule.ply")]));
        assert_eq!(parse(&["Scan A.OBJ"]),Some(vec![PathBuf::from("Scan A.OBJ")]));
        assert_eq!(parse(&[]),None);
        assert_eq!(parse(&["report.pdf"]),Some(vec![PathBuf::from("report.pdf")]));
        assert_eq!(parse(&["Photo.JPG"]),Some(vec![PathBuf::from("Photo.JPG")]));
        assert_eq!(parse(&["unknown.docx"]),None);
        assert_eq!(parse(&["--unrelated"]),None);
    }
    #[test]fn shell_input_count_is_bounded(){
        let args=std::iter::once(OsString::from("--viewer")).chain(
            (0..100).map(|i|OsString::from(format!("{i}.stl"))));
        assert_eq!(viewer_arguments(args).unwrap().len(),crate::viewer_media::MAX_PHOTOS.max(crate::mesh_viewer::scene::MAX_MODELS)+1);
    }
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
pub(crate) use validation::{date_valid,month_valid,quantity,valid_time};
use app::{start,update};
use ui::view;
