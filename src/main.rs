#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod database;
use database::{Dentist, Order, Prosthesis};
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task, Theme};
use std::path::PathBuf;

pub fn main() -> iced::Result {
    iced::application("Novalab — Laboratoire dentaire", update, view)
        .theme(|a: &App| if a.dark { Theme::Dark } else { Theme::Light })
        .run_with(|| (start(), Task::none()))
}

#[derive(Default)]
struct App {
    path: Option<PathBuf>, dentists: Vec<Dentist>, orders: Vec<Order>,
    prostheses: Vec<Prosthesis>, page: Page, dark: bool, message: String,
    name: String, reference: String, due: String, notes: String,
    dentist: Option<i64>, order: Option<i64>,
    kind: String, material: String, teeth: String, shade: String, technician: String,
    search: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Page { #[default] Home, Dentists, Orders, Production }
#[derive(Debug, Clone)]
enum Message {
    Navigate(Page), Theme, Name(String), AddDentist, Reference(String), Due(String),
    Notes(String), Dentist(i64), AddOrder, Order(i64), Kind(String), Material(String),
    Teeth(String), Shade(String), Technician(String), AddProsthesis, Advance(i64,String),
    Search(String),
}
fn refresh(a: &mut App) -> rusqlite::Result<()> {
    if let Some(p) = &a.path {
        a.dentists = database::load_dentists(p)?;
        a.orders = database::load_orders(p)?;
        a.prostheses = match a.order { Some(id) => database::load_prostheses(p,id)?, None => vec![] };
    }
    Ok(())
}
fn start() -> App {
    let mut a = App { path: database::database_path().ok(), ..App::default() };
    let result = match &a.path {
        Some(p) => database::initialize(p).and_then(|_| refresh(&mut a)).map_err(|e| e.to_string()),
        None => Err("Dossier LOCALAPPDATA introuvable".into()),
    };
    a.message = match result { Ok(()) => "Base locale prête.".into(), Err(e) => { a.path=None; format!("Erreur : {e}") } };
    a
}
fn date_valid(s: &str) -> bool {
    if s.is_empty() { return true; }
    let b=s.as_bytes();
    if b.len()!=10 || b[4]!=b'-' || b[7]!=b'-' || !b.iter().enumerate().all(|(i,x)| i==4 || i==7 || x.is_ascii_digit()) { return false; }
    let y=s[..4].parse::<u32>().unwrap_or(0);
    let m=s[5..7].parse::<u32>().unwrap_or(0);
    let d=s[8..].parse::<u32>().unwrap_or(0);
    let max=match m {1|3|5|7|8|10|12=>31,4|6|9|11=>30,2 if y%4==0 && (y%100!=0 || y%400==0)=>29,2=>28,_=>0};
    y>0 && d>0 && d<=max
}
fn update(a: &mut App, msg: Message) {
    match msg {
        Message::Navigate(p) => {a.page=p; a.search.clear();},
        Message::Theme => a.dark=!a.dark,
        Message::Name(s)=>a.name=s, Message::Reference(s)=>a.reference=s,
        Message::Due(s)=>a.due=s, Message::Notes(s)=>a.notes=s,
        Message::Dentist(id)=>a.dentist=Some(id),
        Message::Order(id)=>{a.order=Some(id);a.page=Page::Production;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::Kind(s)=>a.kind=s, Message::Material(s)=>a.material=s,
        Message::Teeth(s)=>a.teeth=s,Message::Shade(s)=>a.shade=s,
        Message::Technician(s)=>a.technician=s,Message::Search(s)=>a.search=s,
        action => {
            let Some(p)=a.path.clone() else {a.message="Base indisponible.".into();return;};
            let result=match &action {
                Message::AddDentist if !a.name.trim().is_empty()=>database::add_dentist(&p,&a.name),
                Message::AddOrder if !a.reference.trim().is_empty() && a.dentist.is_some() && date_valid(a.due.trim())=>database::add_order(&p,&a.reference,a.dentist.unwrap(),&a.due,&a.notes),
                Message::AddProsthesis if !a.kind.trim().is_empty() && a.order.is_some()=>database::add_prosthesis(&p,a.order.unwrap(),&a.kind,&a.material,&a.teeth,&a.shade,&a.technician),
                Message::Advance(id,stage)=>database::advance(&p,*id,stage),
                _=>{a.message="Vérifiez les champs obligatoires et la date (AAAA-MM-JJ).".into();return;}
            };
            match result {
                Ok(())=>{
                    match action {Message::AddDentist=>a.name.clear(),Message::AddOrder=>{a.reference.clear();a.due.clear();a.notes.clear();},Message::AddProsthesis=>{a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();},_=>{}}
                    a.message=match refresh(a){Ok(())=>"Enregistré.".into(),Err(e)=>format!("Enregistré, mais actualisation impossible : {e}")};
                },
                Err(e)=>a.message=format!("Erreur : {e}"),
            }
        }
    }
}
fn view(a: &App) -> Element<'_,Message> {
    let nav=column![text("Novalab").size(30),text("Laboratoire dentaire").size(13),
        button("Accueil").on_press(Message::Navigate(Page::Home)).width(Length::Fill),
        button("Dentistes").on_press(Message::Navigate(Page::Dentists)).width(Length::Fill),
        button("Commandes").on_press(Message::Navigate(Page::Orders)).width(Length::Fill),
        button("Suivi des prothèses").on_press(Message::Navigate(Page::Production)).width(Length::Fill),
        button(if a.dark {"Mode clair"}else{"Mode sombre"}).on_press(Message::Theme),
        text("Prototype · données fictives").size(12)].spacing(12).padding(18).width(210);
    let mut body=column![text(match a.page {Page::Home=>"Accueil",Page::Dentists=>"Dentistes",Page::Orders=>"Commandes",Page::Production=>"Suivi des prothèses"}).size(28),text(&a.message).size(14)].spacing(14);
    match a.page {
        Page::Home=>{body=body.push(text(format!("{} dentistes  •  {} commandes",a.dentists.len(),a.orders.len())).size(22));},
        Page::Dentists=>{
            body=body.push(row![text_input("Nom du dentiste",&a.name).on_input(Message::Name).padding(10),button("Ajouter").on_press(Message::AddDentist)].spacing(8));
            body=body.push(text_input("Rechercher",&a.search).on_input(Message::Search));
            for d in &a.dentists {if d.name.to_lowercase().contains(&a.search.to_lowercase()){body=body.push(text(format!("#{}  {}",d.id,d.name)));}}
        },
        Page::Orders=>{
            body=body.push(text("Nouvelle commande").size(20)).push(text_input("Référence unique",&a.reference).on_input(Message::Reference)).push(text_input("Date de livraison (AAAA-MM-JJ)",&a.due).on_input(Message::Due)).push(text_input("Observations",&a.notes).on_input(Message::Notes));
            body=body.push(text("Sélectionner un dentiste"));
            for d in &a.dentists {body=body.push(button(text(format!("{} {}",if a.dentist==Some(d.id){"✓"}else{"○"},d.name))).on_press(Message::Dentist(d.id)));}
            body=body.push(button("Enregistrer la commande").on_press(Message::AddOrder)).push(text("Commandes enregistrées").size(20)).push(text_input("Référence ou dentiste",&a.search).on_input(Message::Search));
            for o in &a.orders {if format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(row![text(format!("{}  |  {}  |  {}",o.reference,o.dentist,o.due)).width(Length::Fill),button("Ouvrir").on_press(Message::Order(o.id))].spacing(8));}}
        },
        Page::Production=>{
            for o in &a.orders {body=body.push(button(text(format!("{} {} — {}",if a.order==Some(o.id){"✓"}else{"○"},o.reference,o.dentist))).on_press(Message::Order(o.id)));}
            if a.order.is_some(){
                body=body.push(text("Ajouter une prothèse").size(20))
                    .push(text_input("Type (couronne, bridge…)",&a.kind).on_input(Message::Kind))
                    .push(text_input("Matériau",&a.material).on_input(Message::Material))
                    .push(text_input("Dents (FDI)",&a.teeth).on_input(Message::Teeth))
                    .push(text_input("Teinte",&a.shade).on_input(Message::Shade))
                    .push(text_input("Technicien",&a.technician).on_input(Message::Technician))
                    .push(button("Ajouter la prothèse").on_press(Message::AddProsthesis));
                for p in &a.prostheses {
                    let mut line=row![text(format!("{} | {} | {} | {} | {} — {}",p.kind,p.material,p.teeth,p.shade,p.technician,database::stage_label(&p.stage))).width(Length::Fill)].spacing(8);
                    if p.stage!="livree"{line=line.push(button("Étape suivante").on_press(Message::Advance(p.id,p.stage.clone())));}
                    body=body.push(line);
                }
            }else{body=body.push(text("Sélectionnez une commande."));}
        }
    }
    container(row![nav,scrollable(body.padding(24)).width(Length::Fill).height(Length::Fill)].height(Length::Fill)).into()
}
