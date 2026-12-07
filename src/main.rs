mod database;

use database::Dentist;
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task, Theme};
use std::path::PathBuf;

pub fn main() -> iced::Result {
    iced::application("Novalab — Laboratoire dentaire", update, view)
        .theme(|_| Theme::Light)
        .run_with(|| (App::default(), Task::none()))
}

struct App {
    db_path: Option<PathBuf>,
    dentists: Vec<Dentist>,
    new_dentist: String,
    message: String,
}

impl Default for App {
    fn default() -> Self {
        match database::database_path() {
            Ok(path) => {
                match database::initialize(&path).and_then(|_| database::load_dentists(&path)) {
                    Ok(dentists) => Self {
                        db_path: Some(path),
                        dentists,
                        new_dentist: String::new(),
                        message: "Base SQLite initialisée localement.".into(),
                    },
                    Err(error) => Self {
                        db_path: Some(path),
                        dentists: vec![],
                        new_dentist: String::new(),
                        message: format!("Erreur de base de données : {error}"),
                    },
                }
            }
            Err(error) => Self {
                db_path: None,
                dentists: vec![],
                new_dentist: String::new(),
                message: error,
            },
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    DentistNameChanged(String),
    AddDentist,
}

fn update(app: &mut App, message: Message) {
    match message {
        Message::DentistNameChanged(value) => app.new_dentist = value,
        Message::AddDentist => {
            if app.new_dentist.trim().is_empty() {
                app.message = "Le nom du dentiste est obligatoire.".into();
                return;
            }
            if let Some(path) = &app.db_path {
                match database::add_dentist(path, &app.new_dentist)
                    .and_then(|_| database::load_dentists(path))
                {
                    Ok(dentists) => {
                        app.dentists = dentists;
                        app.new_dentist.clear();
                        app.message = "Dentiste enregistré.".into();
                    }
                    Err(error) => app.message = format!("Erreur : {error}"),
                }
            }
        }
    }
}

fn view(app: &App) -> Element<'_, Message> {
    let heading = column![
        text("Novalab").size(34),
        text("Gestion de laboratoire de prothèses dentaires").size(16),
        text("Prototype natif • v0.2.0-dev").size(13),
    ].spacing(8);

    let entry = row![
        text_input("Nom du dentiste", &app.new_dentist)
            .on_input(Message::DentistNameChanged)
            .padding(12)
            .width(Length::Fill),
        button("Ajouter").on_press(Message::AddDentist).padding(12)
    ].spacing(10);

    let mut dentists = column![text("Dentistes / Clients").size(22)].spacing(10);
    if app.dentists.is_empty() {
        dentists = dentists.push(text("Aucun dentiste enregistré."));
    } else {
        for dentist in &app.dentists {
            dentists = dentists.push(text(format!("#{}  {}", dentist.id, dentist.name)));
        }
    }

    let content = column![
        heading,
        text(&app.message).size(14),
        entry,
        scrollable(dentists).height(Length::Fill),
        text("Commandes et suivi des prothèses : prochaines étapes.").size(13),
    ]
    .spacing(22)
    .padding(28)
    .width(Length::Fill)
    .height(Length::Fill);

    container(content).width(Length::Fill).height(Length::Fill).into()
}
