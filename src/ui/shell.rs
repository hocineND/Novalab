//! Task-oriented navigation: group presentation without changing Page or permissions.
use crate::{App,Message,Page,auth::Role,app::{NavGroup,SettingsTab,WorkspaceTab,StockTab}};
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
const DOSSIERS:Group=Group{label:"Dossiers",icon:"folder",pages:&[(Page::Dossiers,"folder","Dossiers"),(Page::DigitalInbox,"inbox","À classer")]};
const ATELIER:Group=Group{label:"Atelier",icon:"workflow",pages:&[(Page::Orders,"list","Commandes"),(Page::Production,"tooth","Production"),(Page::Deliveries,"truck","À livrer")]};
const MANAGEMENT:Group=Group{label:"Gestion",icon:"catalogue",pages:&[
    (Page::Catalogue,"catalogue","Catalogue"),(Page::Dentists,"users","Dentistes"),(Page::Prices,"price","Tarifs clients"),(Page::Personnel,"users","Équipe"),(Page::Agenda,"calendar","Agenda")
]};
const STOCK:Group=Group{label:"NovaStock",icon:"novastock",pages:&[(Page::Stock,"stock","Stock et matériaux")]};
const BILLING:Group=Group{label:"NovaDoro",icon:"novadoro",pages:&[
    (Page::Invoices,"invoice","Factures"),(Page::Payments,"wallet","Règlements"),(Page::Expenses,"expense","Dépenses"),(Page::Statistics,"chart","Statistiques")
]};
pub(super) const TOP:&[Group]=&[Group{label:"Accueil",icon:"home",pages:&[(Page::Home,"home","Accueil")]},DOSSIERS,ATELIER];
pub(super) const BOTTOM:&[Group]=&[MANAGEMENT,STOCK,BILLING];

pub(super) fn shelf_visible(role:Role,pending:usize)->bool{
    pending>0&&page_allowed(role,Page::DigitalInbox)
}

pub(super) fn workspace_choices(a:&App,role:Role)->Option<(&'static str,Vec<WorkspaceTab>,WorkspaceTab)>{
    use WorkspaceTab as W;
    let (label,tabs,current)=if MANAGEMENT.contains(a.page){
        ("Gestion",vec![W::Catalogue(0),W::Page(Page::Dentists),W::Page(Page::Prices),W::Page(Page::Personnel),W::Catalogue(1),W::Catalogue(2),W::Page(Page::Agenda)],
            if a.page==Page::Catalogue{W::Catalogue(a.catalog.catalogue_tab)}else{W::Page(a.page)})
    }else if STOCK.contains(a.page){
        ("NovaStock",vec![W::Stock(StockTab::Products),W::Stock(StockTab::Lots),W::Stock(StockTab::Receipts),W::Stock(StockTab::Suppliers),W::Stock(StockTab::Movements)],W::Stock(a.stock_tab))
    }else if BILLING.contains(a.page){
        ("NovaDoro",vec![W::Page(Page::Invoices),W::Page(Page::Payments),W::Page(Page::Expenses),W::Cheques,W::Page(Page::Statistics)],
            if a.page==Page::Payments&&(a.cheques_only||a.billing.cheque_selected.is_some()){W::Cheques}else{W::Page(a.page)})
    }else{return None;};
    let tabs=tabs.into_iter().filter(|tab|tab.allowed(role)).collect::<Vec<_>>();
    Some((label,tabs,current))
}
pub(super) fn workspace_navigation(a:&App,label:&'static str,tabs:Vec<WorkspaceTab>,current:WorkspaceTab,wide:bool)->Element<'static,Message>{
    if wide{
        let heading:Element<'static,Message>=match label {
            "NovaStock"=>row![crate::nav_icons::icon("novastock",a.dark,false),iced::widget::text(label).size(theme::HEADING)].spacing(6).align_y(iced::Alignment::Center).into(),
            "NovaDoro"=>row![crate::nav_icons::icon("novadoro",a.dark,false),iced::widget::text(label).size(theme::HEADING)].spacing(6).align_y(iced::Alignment::Center).into(),
            _=>iced::widget::text(label).size(theme::HEADING).into(),
        };
        let mut menu=iced::widget::column![heading].spacing(4).padding(8).width(Length::Fill);
        for tab in tabs{menu=menu.push(controls::navigation(tab.label(),tab.icon(),a.dark,tab==current,false,Message::ChooseWorkspace(tab)));}
        container(controls::vertical(menu).height(Length::Fill)).style(theme::sidebar).width(192).height(Length::Fill).into()
    }else{
        container(iced::widget::pick_list(tabs,Some(current),Message::ChooseWorkspace).style(theme::dropdown).width(Length::Fill))
            .padding([6,theme::PAGE_PADDING]).width(Length::Fill).into()
    }
}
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
        Page::Dossiers=>"Dossiers",Page::DigitalInbox=>"À classer",Page::Home=>"Accueil",Page::Dentists=>"Dentistes",Page::Orders=>"Commandes",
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
    #[test]fn shelf_only_appears_with_authorized_pending_files(){
        for role in [Role::Admin,Role::Secretary,Role::Technician]{
            assert!(!shelf_visible(role,0));
            assert_eq!(shelf_visible(role,1),page_allowed(role,Page::DigitalInbox));
            assert_eq!(shelf_visible(role,500),page_allowed(role,Page::DigitalInbox));
        }
    }
    #[test]fn hybrid_navigation_preserves_role_access(){
        for role in [Role::Admin,Role::Secretary,Role::Technician]{
            for group in TOP.iter().chain(BOTTOM).copied(){
                for &(page,_,_) in group.pages{if page_allowed(role,page){assert_eq!(group.destination(role,page),Some(page));}}
                if let Some(target)=group.destination(role,Page::Home){assert!(page_allowed(role,target));assert!(group.contains(target));}
            }
            for tab in SettingsTab::ALL{if tab.allowed(role){assert!(page_allowed(role,tab.page()));assert_eq!(SettingsTab::current(tab.page(),tab),Some(tab));}}
        }
        assert_eq!(DOSSIERS.destination(Role::Technician,Page::Home),Some(Page::DigitalInbox));
        assert_eq!(ATELIER.destination(Role::Technician,Page::Home),Some(Page::Production));
        assert_eq!(MANAGEMENT.destination(Role::Technician,Page::Home),None);
        assert_eq!(STOCK.destination(Role::Technician,Page::Home),Some(Page::Stock));
        assert_eq!(BILLING.destination(Role::Technician,Page::Home),None);
        assert!(!WorkspaceTab::Stock(StockTab::Suppliers).allowed(Role::Technician));
        assert!(!WorkspaceTab::Stock(StockTab::Receipts).allowed(Role::Technician));
        assert!(WorkspaceTab::Cheques.allowed(Role::Secretary));
        assert!(!SettingsTab::Updates.allowed(Role::Secretary));
        assert!(!SettingsTab::Backup.allowed(Role::Technician));
        assert_eq!(SettingsTab::current(Page::MyAccount,SettingsTab::MyAccount),None);
    }
}
