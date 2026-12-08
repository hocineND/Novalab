use crate::{App,Message,Page,nav_icons};
use crate::app::permissions::page_allowed;
use iced::{Element,Length};
use iced::widget::{button,column,container,row,scrollable,text,text_input};
use super::{pages,theme};

pub(crate) fn view(a: &App) -> Element<'_,Message> {
    let Some(user)=&a.account else{
        let form=column![text("Novalab").size(34),text(if a.setup{"Créer le premier administrateur"}else{"Connexion"}).size(22),text(&a.message),text_input("Identifiant",&a.login_name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::LoginName).on_submit(Message::FocusTab(false)),text_input("Mot de passe",&a.password).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::Password).on_submit(if a.setup{Message::FocusTab(false)}else{Message::Login})].spacing(14).padding(24).width(400);
        let form=if a.setup{form.push(text_input("Confirmer le mot de passe",&a.confirm).padding([7,10]).size(14).style(crate::ui::theme::input).secure(true).on_input(Message::Confirm).on_submit(Message::Login))}else{form};
        return container(container(form.push(button(if a.setup{"Créer le compte"}else{"Se connecter"}).padding(12).width(Length::Fill).on_press(Message::Login))).style(theme::panel)).center_x(Length::Fill).center_y(Length::Fill).into();
    };
    if let Some(action)=a.record_action{
        let description=match action{
            crate::database::RecordAction::DeleteDentist(id)|crate::database::RecordAction::ArchiveDentist(id)|crate::database::RecordAction::RestoreDentist(id)=>a.dentists.iter().find(|d|d.id==id).map(|d|d.name.clone()).unwrap_or_default(),
            crate::database::RecordAction::CancelOrder(id)|crate::database::RecordAction::RecoverOrder(id)=>a.orders.iter().find(|o|o.id==id).map(|o|o.reference.clone()).unwrap_or_default(),
            crate::database::RecordAction::DeleteAgenda(id)=>a.agenda.iter().find(|d|d.id==id).map(|d|d.title.clone()).unwrap_or_default(),
            crate::database::RecordAction::DeletePrescription(id)=>a.prostheses.iter().find(|d|d.id==id).map(|d|format!("{} · {} · {}",d.kind,d.material,d.teeth)).unwrap_or_default()
        };
        let details=if action.deletes(){"Suppression définitive. Les dossiers liés ou déjà utilisés sont protégés. Aucun fichier numérique ne sera supprimé."}else{"L’historique, les commandes et les factures sont conservés."};
        return container(container(column![text(action.label()).size(24),text(description).size(18),text(details),row![crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelRecordAction),button(if action.deletes(){"Confirmer la suppression"}else{"Confirmer"}).on_press(Message::ConfirmRecordAction)].spacing(12)].spacing(16).padding(24).width(460)).style(theme::panel)).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    let nav_width=if a.compact_nav{56}else{210};
    let mut header=row![button(nav_icons::icon("menu",a.dark,false)).style(crate::ui::theme::quiet).on_press(Message::ToggleNavigation)].spacing(8).align_y(iced::Alignment::Center);
    if !a.compact_nav{header=header.push(text("Novalab").size(22));}
    let mut nav=column![].spacing(3).padding(8).width(nav_width);
    let groups:&[(&str,&[(Page,&str,&str)])]=&[
        ("ESPACE DE TRAVAIL",&[(Page::Home,"home","Accueil"),(Page::Agenda,"calendar","Agenda"),(Page::Dentists,"users","Dentistes"),(Page::Orders,"list","Commandes"),(Page::Production,"tooth","Suivi des prothèses"),(Page::Deliveries,"truck","Livraisons")]),
        ("GESTION",&[(Page::Catalogue,"catalogue","Catalogue"),(Page::Stock,"stock","Stock"),(Page::Personnel,"users","Personnel"),(Page::Invoices,"invoice","Facturation"),(Page::Payments,"wallet","Règlements"),(Page::Prices,"price","Tarifs clients"),(Page::Expenses,"expense","Dépenses"),(Page::Statistics,"chart","Statistiques")])
    ];
    for (heading,items) in groups {
        if !items.iter().any(|(page,_,_)|page_allowed(user.role,*page)){continue;}
        nav=nav.push(iced::widget::Space::with_height(8));
        if !a.compact_nav{nav=nav.push(text(*heading).size(11).style(|t:&iced::Theme|iced::widget::text::Style{color:Some(theme::muted(t))}));}
        for (page,icon,label) in *items {
            if page_allowed(user.role,*page){
                let mut content=row![nav_icons::icon(icon,a.dark,a.page==*page)].spacing(8).align_y(iced::Alignment::Center);
                if !a.compact_nav{content=content.push(text(*label).size(14));}
                nav=nav.push(button(content)
                    .style({let selected=a.page==*page;move|t,s|theme::nav_button(t,s,selected)}).padding(theme::CONTROL_PADDING).width(Length::Fill).on_press(Message::Navigate(*page)));
            }
        }
    }
    let mut footer=column![iced::widget::horizontal_rule(1)].spacing(6).padding(8);
    if !a.compact_nav{footer=footer.push(text(&user.username).size(14)).push(text(user.role.label()).size(12));}
    let mut theme_row=row![nav_icons::icon("settings",a.dark,false)].spacing(8);
    let mut logout_row=row![nav_icons::icon("logout",a.dark,false)].spacing(8);
    if !a.compact_nav{theme_row=theme_row.push(text("Paramètres").size(14));logout_row=logout_row.push(text("Déconnexion").size(14));}
    footer=footer.push(button(theme_row).style(crate::ui::theme::quiet).width(Length::Fill).on_press(Message::Navigate(Page::Appearance))).push(button(logout_row).style(crate::ui::theme::quiet).width(Length::Fill).on_press(Message::Logout));
    let nav=container(column![container(header).padding(8),scrollable(nav).height(Length::Fill),footer].height(Length::Fill)).style(theme::sidebar).width(nav_width).height(Length::Fill);
    let page_title=match a.page {Page::Home=>"Accueil",Page::Dentists=>"Dentistes",Page::Orders=>"Commandes",Page::Production=>"Suivi des prothèses",Page::Catalogue=>"Catalogue",Page::Deliveries=>"Livraisons",Page::Invoices=>"Facturation",Page::Payments=>"Règlements",Page::Settings=>"Paramètres",Page::Prices=>"Tarifs clients",Page::Expenses=>"Dépenses",Page::Statistics=>"Statistiques financières",Page::Stock=>"Stock et matériaux",Page::Personnel=>"Personnel",Page::Accounts=>"Comptes utilisateurs",Page::Audit=>"Journal d’audit",Page::MyAccount=>"Mon compte",Page::Agenda=>"Agenda du laboratoire",Page::About=>"À propos de Novalab",Page::Appearance=>"Apparence"};
    let page_header=container(row![text(page_title).size(theme::TITLE).width(Length::Fill),button("Actualiser").style(crate::ui::theme::quiet).padding(theme::CONTROL_PADDING).on_press(Message::Refresh)].align_y(iced::Alignment::Center).spacing(theme::SPACE)).style(theme::chrome).padding([12,theme::PAGE_PADDING]).width(Length::Fill);
    let mut body=column![].spacing(theme::SECTION);
    body=match a.page {
        Page::Home=>pages::workspace::home(a,body),
        Page::Agenda=>pages::workspace::agenda(a,body),
        Page::Dentists=>pages::workspace::dentists(a,body),
        Page::Orders=>pages::workspace::orders(a,body),
        Page::Production=>pages::workspace::production(a,body),
        Page::Deliveries=>pages::workspace::deliveries(a,body),
        Page::Personnel=>pages::management::personnel(a,body),
        Page::Stock=>pages::management::stock(a,body),
        Page::Prices=>pages::management::prices(a,body),
        Page::Expenses=>pages::management::expenses(a,body),
        Page::Statistics=>pages::management::statistics(a,body),
        Page::Invoices=>pages::management::invoices(a,body),
        Page::Payments=>pages::management::payments(a,body),
        Page::Catalogue=>pages::management::catalogue(a,body),
        Page::About=>pages::system::about(a,body,user),
        Page::Audit=>pages::system::audit(a,body),
        Page::MyAccount=>pages::system::my_account(a,body),
        Page::Accounts=>pages::system::accounts(a,body,user),
        Page::Settings=>pages::system::settings(a,body),
        Page::Appearance=>pages::system::appearance(a,body),
    };
    let mut content=column![page_header,iced::widget::horizontal_rule(1),scrollable(body.padding(theme::PAGE_PADDING)).spacing(theme::SPACE).width(Length::Fill).height(Length::Fill)].height(Length::Fill).width(Length::Fill);
    if !a.message.is_empty(){
        content=content.push(iced::widget::horizontal_rule(1)).push(container(scrollable(text(&a.message).size(theme::CAPTION)).height(Length::Shrink)).max_height(72).padding([8,theme::PAGE_PADDING]).width(Length::Fill).style(theme::chrome));
    }
    if matches!(a.page,Page::Settings|Page::Appearance|Page::Accounts|Page::Audit|Page::MyAccount|Page::About){
        let mut settings=column![text("Paramètres").size(21)].spacing(8).padding(12).width(190);
        for (page,icon,label) in [(Page::Appearance,"sun","Apparence"),(Page::MyAccount,"user","Mon compte"),(Page::Accounts,"users","Comptes utilisateurs"),(Page::Settings,"settings","Général et données"),(Page::Audit,"audit","Journal"),(Page::About,"info","À propos")]{
            if page_allowed(user.role,page){settings=settings.push(button(row![nav_icons::icon(icon,a.dark,a.page==page),text(label).size(14)].spacing(8).align_y(iced::Alignment::Center)).style({let selected=a.page==page;move|t,s|theme::nav_button(t,s,selected)}).padding(theme::CONTROL_PADDING).width(Length::Fill).on_press(Message::Navigate(page)));}
        }
        container(row![nav,container(settings).style(theme::sidebar).height(Length::Fill),content].height(Length::Fill)).into()
    }else{container(row![nav,content].height(Length::Fill)).into()}
}
