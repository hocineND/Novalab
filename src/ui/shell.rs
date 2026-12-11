//! Task-oriented navigation: group presentation without changing Page or permissions.
use crate::{App,Message,Page,auth::Role,app::{NavGroup,SettingsTab}};
use crate::app::permissions::page_allowed;
use iced::{Element,Length,widget::{row,container}};
use super::{controls,theme};

#[derive(Clone,Copy)]
pub(super) struct Group {
    pub label:&'static str,
    pub icon:&'static str,
    pub pages:&'static [(Page,&'static str,&'static str)],
}
impl Group{
    pub fn contains(self,page:Page)->bool{self.pages.iter().any(|(p,_,_)|*p==page)}
    pub fn destination(self,role:Role,current:Page)->Option<Page>{
        if self.contains(current)&&page_allowed(role,current){return Some(current);}
        self.pages.iter().find(|(p,_,_)|page_allowed(role,*p)).map(|(p,_,_)|*p)
    }
}
const BILLING:Group=Group{label:"NovaDoro",icon:"coins",pages:&[
    (Page::Invoices,"invoice","Factures"),(Page::Payments,"wallet","Règlements"),(Page::Expenses,"expense","Dépenses"),(Page::Statistics,"chart","Statistiques")
]};
const MANAGEMENT:Group=Group{label:"Gestion",icon:"catalogue",pages:&[
    (Page::Dentists,"users","Dentistes"),(Page::Catalogue,"catalogue","Catalogue"),
    (Page::Prices,"price","Tarifs clients"),(Page::Personnel,"users","Équipe"),(Page::Agenda,"calendar","Agenda")
]};
pub(super) const MAIN:&[Group]=&[
    Group{label:"Accueil",icon:"home",pages:&[(Page::Home,"home","Accueil")]},
    Group{label:"Dossiers",icon:"folder",pages:&[(Page::Dossiers,"folder","Dossiers")]},
    Group{label:"Commandes",icon:"list",pages:&[(Page::Orders,"list","Commandes")]},
    Group{label:"Production",icon:"tooth",pages:&[(Page::Production,"tooth","Production")]},
    Group{label:"Livraisons",icon:"truck",pages:&[(Page::Deliveries,"truck","Livraisons")]},
    Group{label:"Boîte numérique",icon:"folder",pages:&[(Page::DigitalInbox,"folder","Boîte numérique")]},
    MANAGEMENT,
    Group{label:"NovaStock",icon:"stock",pages:&[(Page::Stock,"stock","Stock et matériaux")]},
    BILLING,
];
pub(super) fn group_kind(group:Group)->Option<NavGroup>{match group.label{"Gestion"=>Some(NavGroup::Management),"NovaDoro"=>Some(NavGroup::Finance),_=>None}}
pub(super) fn settings_navigation(a:&App,role:Role,current:SettingsTab,wide:bool)->Element<'static,Message>{
    let choices=SettingsTab::ALL.into_iter().filter(|tab|tab.allowed(role)).collect::<Vec<_>>();
    if wide{
        let mut menu=iced::widget::column![iced::widget::text("Paramètres").size(theme::HEADING)].spacing(4).padding(8).width(Length::Fill);
        for tab in choices{
            menu=menu.push(controls::navigation(tab.label(),tab.icon(),a.dark,tab==current,false,Message::ChooseSettings(tab)));
        }
        container(controls::vertical(menu).height(Length::Fill)).style(theme::sidebar).width(192).height(Length::Fill).into()
    }else{
        container(iced::widget::pick_list(choices,Some(current),Message::ChooseSettings).style(theme::dropdown).width(Length::Fill))
            .padding([6,theme::PAGE_PADDING]).width(Length::Fill).into()
    }
}
pub(super) fn page_title(page:Page)->&'static str{
    match page{
        Page::Dossiers=>"Dossiers",Page::DigitalInbox=>"Boîte numérique",Page::Home=>"Accueil",Page::Dentists=>"Dentistes",Page::Orders=>"Commandes",
        Page::Production=>"Production",Page::Catalogue=>"Catalogue",Page::Deliveries=>"Livraisons",
        Page::Invoices=>"Facturation",Page::Payments=>"Comptes clients",Page::Settings=>"Général et données",
        Page::Prices=>"Tarifs clients",Page::Expenses=>"Dépenses",Page::Statistics=>"Statistiques financières",
        Page::Stock=>"Stock et matériaux",Page::Personnel=>"Équipe du laboratoire",Page::Accounts=>"Comptes utilisateurs",
        Page::Audit=>"Journal d’audit",Page::MyAccount=>"Mon compte",Page::Agenda=>"Agenda du laboratoire",
        Page::About=>"À propos de Novalab",Page::Appearance=>"Apparence",Page::Notifications=>"Notifications",
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn groups_preserve_role_access(){
        for role in [Role::Admin,Role::Secretary,Role::Technician]{
            for group in MAIN.iter().copied(){
                for &(page,_,_) in group.pages{
                    if page_allowed(role,page){assert_eq!(group.destination(role,page),Some(page));}
                }
                if let Some(target)=group.destination(role,Page::Home){assert!(page_allowed(role,target));assert!(group.contains(target));}
            }
        }
        assert_eq!(MANAGEMENT.destination(Role::Technician,Page::Home),None);
        assert_eq!(MAIN.iter().find(|g|g.label=="NovaStock").unwrap().destination(Role::Technician,Page::Home),Some(Page::Stock));
        assert_eq!(BILLING.destination(Role::Technician,Page::Home),None);
        assert_eq!(MANAGEMENT.destination(Role::Secretary,Page::Home),Some(Page::Dentists));
        for group in MAIN.iter().copied(){for &(page,_,_) in group.pages{assert_eq!(group_kind(group),NavGroup::for_page(page));}}
        for role in [Role::Admin,Role::Secretary,Role::Technician]{for tab in SettingsTab::ALL{if tab.allowed(role){assert!(page_allowed(role,tab.page()));assert_eq!(SettingsTab::current(tab.page(),tab),Some(tab));}}}
        assert!(!SettingsTab::Updates.allowed(Role::Secretary));
        assert!(!SettingsTab::Backup.allowed(Role::Technician));
    }
}
