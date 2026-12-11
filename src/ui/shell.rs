//! Task-oriented navigation: group presentation without changing Page or permissions.
use crate::{Message,Page,auth::Role};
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
const BILLING:Group=Group{label:"Comptes clients",icon:"invoice",pages:&[
    (Page::Payments,"wallet","Comptes clients"),(Page::Invoices,"invoice","Factures (comptabilité)")
]};
const MANAGEMENT:Group=Group{label:"Gestion",icon:"catalogue",pages:&[
    (Page::Dentists,"users","Dentistes"),(Page::Catalogue,"catalogue","Catalogue"),
    (Page::Prices,"price","Tarifs clients"),(Page::Stock,"stock","Stock"),
    (Page::Personnel,"users","Équipe"),(Page::Agenda,"calendar","Agenda"),
    (Page::Expenses,"expense","Dépenses"),(Page::Statistics,"chart","Statistiques")
]};
const SETTINGS:Group=Group{label:"Paramètres",icon:"settings",pages:&[
    (Page::Appearance,"sun","Apparence"),(Page::MyAccount,"user","Mon compte"),
    (Page::Accounts,"users","Comptes"),(Page::Settings,"settings","Général et données"),
    (Page::Audit,"audit","Journal"),(Page::About,"info","À propos")
]};
pub(super) const MAIN:&[Group]=&[
    Group{label:"Accueil",icon:"home",pages:&[(Page::Home,"home","Accueil")]},
    Group{label:"Dossiers",icon:"folder",pages:&[(Page::Dossiers,"folder","Dossiers")]},
    Group{label:"Commandes",icon:"list",pages:&[(Page::Orders,"list","Commandes")]},
    Group{label:"Production",icon:"tooth",pages:&[(Page::Production,"tooth","Production")]},
    Group{label:"Livraisons",icon:"truck",pages:&[(Page::Deliveries,"truck","Livraisons")]},
    Group{label:"Boîte numérique",icon:"folder",pages:&[(Page::DigitalInbox,"folder","Boîte numérique")]},
    BILLING,MANAGEMENT,
];
pub(super) fn section(page:Page)->Option<Group>{
    [BILLING,MANAGEMENT,SETTINGS].into_iter().find(|g|g.contains(page))
}
pub(super) fn section_tabs(group:Group,role:Role,current:Page,dark:bool)->Element<'static,Message>{
    let mut tabs=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    for &(page,icon,label) in group.pages{
        if page_allowed(role,page){
            tabs=tabs.push(controls::action_kind(label,icon,dark,if page==current{controls::ActionKind::Primary}else{controls::ActionKind::Quiet}).on_press(Message::Navigate(page)));
        }
    }
    container(crate::ui::controls::horizontal(tabs))
        .padding([4,theme::PAGE_PADDING]).width(Length::Fill).into()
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
            for group in MAIN.iter().copied().chain(std::iter::once(SETTINGS)){
                for &(page,_,_) in group.pages{
                    if page_allowed(role,page){assert_eq!(group.destination(role,page),Some(page));}
                }
                if let Some(target)=group.destination(role,Page::Home){assert!(page_allowed(role,target));assert!(group.contains(target));}
            }
        }
        assert_eq!(MANAGEMENT.destination(Role::Technician,Page::Home),Some(Page::Stock));
        assert_eq!(BILLING.destination(Role::Technician,Page::Home),None);
        assert_eq!(MANAGEMENT.destination(Role::Secretary,Page::Home),Some(Page::Dentists));
    }
}
