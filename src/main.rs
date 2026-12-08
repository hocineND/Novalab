#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod database;
mod auth;
mod backup;
mod brand;
mod appearance;
mod teeth_art;
mod nav_icons;
mod raster_icons;
mod updates;
mod migration;
use auth::Role;
mod invoice_pdf;
use database::{Dentist, Order, Prosthesis, CatalogueItem};
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task, Theme};
use std::path::PathBuf;

pub fn main() -> iced::Result {
    iced::application("Novalab — Laboratoire dentaire", update, view)
        .subscription(|_: &App| iced::keyboard::on_key_press(|key, modifiers| {
            match key {
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab) if !modifiers.control() && !modifiers.alt() && !modifiers.logo() => Some(Message::FocusTab(modifiers.shift())),
                _ => None,
            }
        }))
        .window(iced::window::Settings { icon: iced::window::icon::from_rgba(brand::rgba(64),64,64).ok(), ..Default::default() })
        .theme(|a: &App| if a.dark { Theme::Dark } else { Theme::Light })
        .run_with(|| (start(), Task::none()))
}

#[derive(Default)]
struct App {
    compact_nav:bool, client_query:String, catalogue_query:String,
    update_file:String, update_hash:String,
    agenda:Vec<database::AgendaEntry>, agenda_title:String, agenda_date:String, agenda_time:String,
    reconciliation:Vec<String>,
    import_dataset:migration::Dataset,
    import_file:String, import_source:String, import_confirm:String,
    audit_entries:Vec<String>, daily_backup:bool, old_password:String, change_password:String, change_confirm:String,
    backup_source:String, backup_confirmation:String, backup_password:String,
    account:Option<auth::Account>, setup:bool, login_name:String, password:String, confirm:String, new_name:String, new_password:String, new_role:Option<Role>, accounts:Vec<auth::Account>, failed_until:Option<std::time::Instant>,
    path: Option<PathBuf>, dentists: Vec<Dentist>, orders: Vec<Order>,
    prostheses: Vec<Prosthesis>, page: Page, dark: bool, message: String,
    name: String, reference: String, due: String, notes: String,
    dentist: Option<i64>, order: Option<i64>,
    kind: String, material: String, teeth: String, shade: String, technician: String,
    edit_id: Option<i64>, edit_batch: String, edit_tech: String, reason: String,
    history_id: Option<i64>, history: Vec<database::HistoryEntry>, revised_due: String, filter: OrderFilter,
    invoices: Vec<database::Invoice>, invoice_id: Option<i64>, invoice_order: Option<i64>,
    invoice_number: String, invoice_lines: Vec<database::InvoiceDetail>, payments: Vec<database::Payment>,
    payment_amount:String, payment_method:String, payment_reference:String, money_mode:String,
    prices:Vec<database::ClientPrice>, price_dentist:Option<i64>, price_item:Option<i64>, custom_price:String,
    expenses:Vec<database::Expense>, expense_category:String, expense_description:String, expense_amount:String, expense_date:String,
    finance:database::Finance, finance_month:String,
    stock:Vec<database::StockItem>, lots:Vec<database::StockLot>, movements:Vec<database::StockMovement>,
    stock_item:Option<i64>, stock_lot:Option<i64>, stock_name:String, stock_unit:String, stock_threshold:String,
    lot_batch:String, lot_expiry:String, stock_quantity:String, stock_reason:String, stock_prosthesis:String,
    personnel:Vec<database::Personnel>, staff_name:String, staff_specialty:String, assignments:Vec<database::Assignment>,
    search: String, catalogue: Vec<CatalogueItem>, cat_kind: String, cat_material: String, cat_price: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Page { #[default] Home, Dentists, Orders, Production, Catalogue, Deliveries, Invoices, Payments, Settings, Prices, Expenses, Statistics, Stock, Personnel, Accounts, Audit, MyAccount, Agenda, About }
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum OrderFilter { #[default] All, Overdue, Today, Ready, Delivered }
#[derive(Debug, Clone)]
enum Message {
    FocusTab(bool),
    ToggleNavigation, ClientQuery(String), CatalogueQuery(String),
    OpenReleases, UpdateFile(String), UpdateHash(String), VerifyUpdate,
    AgendaTitle(String), AgendaDate(String), AgendaTime(String), AddAgenda, CompleteAgenda(i64,bool),
    LoginName(String), Password(String), Confirm(String), Login, Logout, NewName(String), NewPassword(String), NewRole(Role), CreateAccount, AccountActive(i64,bool),
    OldPassword(String), ChangePassword(String), ChangeConfirm(String), SavePassword, DailyBackup(bool),
    ImportDataset(migration::Dataset), ImportFile(String), ImportSource(String), ImportConfirm(String), PreviewImport, ApplyImport,
    BackupNow, BackupSource(String), BackupConfirmation(String), BackupPassword(String), RestoreBackup,
    Navigate(Page), Theme, Name(String), AddDentist, Reference(String), Due(String),
    Notes(String), Dentist(i64), AddOrder, Order(i64), Kind(String), Material(String),
    Teeth(String), Shade(String), Technician(String), AddProsthesis, Advance(i64,String),
    EditTrace(i64), EditBatch(String), EditTech(String), Reason(String), SaveTrace(i64,String), Approve(i64), Rework(i64,String,String),
    StockName(String), StockUnit(String), StockThreshold(String), AddStockItem, SelectStockItem(i64), LotBatch(String), LotExpiry(String), AddStockLot, SelectStockLot(i64), StockQuantity(String), StockReason(String), StockProsthesis(String), MoveStock(bool),
    StaffName(String), StaffSpecialty(String), AddStaff, StaffActive(i64,bool), AssignStaff(i64,i64),
    ExportInvoice(i64),
    InvoiceOrder(i64), InvoiceNumber(String), IssueInvoice, OpenInvoice(i64), PaymentAmount(String), PaymentMethod(String), PaymentReference(String), RecordPayment, MoneyMode(String),
    PriceDentist(i64), PriceItem(i64), CustomPrice(String), SavePrice, RemovePrice(i64,i64), ExpenseCategory(String), ExpenseDescription(String), ExpenseAmount(String), ExpenseDate(String), AddExpense, FinanceMonth(String),
    History(i64), RevisedDue(String), SaveDue, Filter(OrderFilter), Refresh,
    Search(String), CatKind(String), CatMaterial(String), CatPrice(String), AddCatalogue, SelectCatalogue(i64), ToggleTooth(u8), ClearTeeth,
}
fn refresh(a:&mut App)->rusqlite::Result<()>{
    let Some(p)=&a.path else{return Ok(());};
    let page=a.page;
    let role=a.account.as_ref().map(|u|u.role);
    a.money_mode=database::get_money_mode(p)?;
    if matches!(page,Page::Home|Page::Orders|Page::Production|Page::Deliveries|Page::Invoices){a.orders=database::load_orders(p)?;}else{a.orders.clear();}
    if matches!(page,Page::Home|Page::Dentists|Page::Orders|Page::Prices){a.dentists=database::load_dentists(p)?;}else{a.dentists.clear();}
    if matches!(page,Page::Catalogue|Page::Production|Page::Prices){a.catalogue=database::load_catalogue(p)?;}else{a.catalogue.clear();}
    if page==Page::Production{
        a.prostheses=match a.order{Some(id)=>database::load_prostheses(p,id)?,None=>vec![]};
        a.history=match a.history_id{Some(id)=>database::load_history(p,id)?,None=>vec![]};
        a.assignments=match a.history_id{Some(id)=>database::load_assignments(p,id)?,None=>vec![]};
    }else{a.prostheses.clear();a.history.clear();a.assignments.clear();}
    if matches!(page,Page::Personnel|Page::Production){a.personnel=database::load_personnel(p)?;}else{a.personnel.clear();}
    if page==Page::Stock{
        a.stock=database::stock_items(p)?;
        a.lots=match a.stock_item{Some(id)=>database::stock_lots(p,id)?,None=>vec![]};
        a.movements=match a.stock_lot{Some(id)=>database::stock_movements(p,id)?,None=>vec![]};
    }else{a.stock.clear();a.lots.clear();a.movements.clear();}
    if matches!(page,Page::Invoices|Page::Payments)&&matches!(role,Some(Role::Admin|Role::Secretary)){
        a.invoices=database::load_invoices(p)?;
        a.invoice_lines=match a.invoice_id{Some(id)=>database::invoice_details(p,id)?,None=>vec![]};
        a.payments=match a.invoice_id{Some(id)=>database::load_payments(p,id)?,None=>vec![]};
    }else{a.invoices.clear();a.invoice_lines.clear();a.payments.clear();}
    if page==Page::Agenda{a.agenda=database::load_agenda(p)?;}else{a.agenda.clear();}
    if role==Some(Role::Admin){
        if page==Page::Accounts{if let Some(u)=&a.account{a.accounts=auth::list(p,u.id).map_err(|_|rusqlite::Error::InvalidQuery)?;}}else{a.accounts.clear();}
        if page==Page::Audit{a.audit_entries=database::audit_entries(p)?;}else{a.audit_entries.clear();}
        if page==Page::Settings{a.daily_backup=database::daily_backup_enabled(p)?;a.reconciliation=migration::reconciliation(p).map_err(|_|rusqlite::Error::InvalidQuery)?;}else{a.reconciliation.clear();}
        if page==Page::Prices{a.prices=database::client_prices(p)?;}else{a.prices.clear();}
        if page==Page::Expenses{a.expenses=database::load_expenses(p)?;}else{a.expenses.clear();}
        if page==Page::Statistics{a.finance=database::finance(p,&a.finance_month)?;}else{a.finance=database::Finance::default();}
    }
    Ok(())
}
fn start() -> App {
    let mut a = App { path: database::database_path().ok(), ..App::default() };
    a.dark=appearance::load(a.path.as_deref());
    let result = match &a.path {
        Some(p) => database::initialize(p).map_err(|e|e.to_string()).and_then(|_|auth::needs_setup(p)).map(|setup|a.setup=setup),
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
fn update(a: &mut App, msg: Message) -> Task<Message> {
    if let Message::FocusTab(backwards) = msg {
        return if backwards { iced::widget::focus_previous() } else { iced::widget::focus_next() };
    }
    update_state(a,msg);
    Task::none()
}
fn update_state(a: &mut App, msg: Message) {
    match &msg {
        Message::ToggleNavigation=>{a.compact_nav=!a.compact_nav;return;},
        Message::LoginName(s)=>{a.login_name=s.clone();return;},
        Message::Password(s)=>{a.password=s.clone();return;},
        Message::Confirm(s)=>{a.confirm=s.clone();return;},
        Message::Logout=>{*a=start();return;},
        Message::Login=>{
            if a.account.is_some(){return;}
            if a.failed_until.is_some_and(|t|t>std::time::Instant::now()){a.message="Patientez quelques secondes avant de réessayer.".into();return;}
            let result=(||->Result<auth::Account,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                if a.setup {
                    if a.password!=a.confirm{return Err("Les mots de passe diffèrent.".into());}
                    auth::create(p,None,&a.login_name,&a.password,Role::Admin)?;
                    a.setup=false;
                }
                auth::login(p,&a.login_name,&a.password)
            })();
            a.password.clear();a.confirm.clear();
            match result{Ok(account)=>{if let Some(p)=&a.path {let _=database::audit(p,&account.username,"Connexion","");}a.account=Some(account);a.message="Connecté.".into();if let Err(e)=refresh(a){a.message=e.to_string();}if let Some(p)=&a.path{if let Err(e)=backup::daily(p){a.message=format!("Sauvegarde automatique impossible : {e}");}}},Err(e)=>{a.message=e;a.failed_until=Some(std::time::Instant::now()+std::time::Duration::from_secs(2));}}
            return;
        },
        _=>{}
    }
    let Some(id)=a.account.as_ref().map(|u|u.id) else{return;};
    let Some(p)=a.path.as_ref() else{return;};
    let account=match auth::current(p,id){Ok(u)=>u,Err(_)=>{*a=start();a.message="Session fermée.".into();return;}};
    if a.account.as_ref().is_some_and(|u|u.session_version!=account.session_version){*a=start();a.message="Session expirée.".into();return;}
    let role=account.role;
    a.account=Some(account);
    if !allowed(role,&msg){a.message="Accès refusé.".into();return;}
    match msg {
        Message::ClientQuery(s)=>a.client_query=s,Message::CatalogueQuery(s)=>a.catalogue_query=s,
        Message::OpenReleases=>{a.message=match updates::open_releases(){Ok(())=>"Publications ouvertes dans le navigateur.".into(),Err(e)=>e};},
        Message::UpdateFile(s)=>a.update_file=s,Message::UpdateHash(s)=>a.update_hash=s,
        Message::VerifyUpdate=>{a.message=match updates::verify(std::path::Path::new(a.update_file.trim()),&a.update_hash){Ok(())=>"SHA-256 correspondant. Vérifiez aussi l’origine du fichier ; aucune installation automatique.".into(),Err(e)=>e};},
        Message::OldPassword(s)=>a.old_password=s,Message::ChangePassword(s)=>a.change_password=s,Message::ChangeConfirm(s)=>a.change_confirm=s,
        Message::SavePassword=>{
            let result=if a.change_password!=a.change_confirm{Err("Les mots de passe diffèrent.".into())}else{auth::change_password(a.path.as_ref().unwrap(),id,&a.old_password,&a.change_password)};
            a.old_password.clear();a.change_password.clear();a.change_confirm.clear();
            match result{Ok(())=>{*a=start();a.message="Mot de passe modifié. Reconnectez-vous.".into();},Err(e)=>a.message=e}
        },
        Message::DailyBackup(enabled)=>{
            let p=a.path.as_ref().unwrap();
            match database::set_daily_backup(p,enabled){Ok(())=>{a.daily_backup=enabled;a.message="Préférence enregistrée.".into();},Err(e)=>a.message=e.to_string()}
        },
        Message::AgendaTitle(s)=>a.agenda_title=s,Message::AgendaDate(s)=>a.agenda_date=s,Message::AgendaTime(s)=>a.agenda_time=s,
        Message::ImportDataset(dataset)=>{a.import_dataset=dataset;a.import_file.clear();a.import_confirm.clear();},
        Message::ImportFile(s)=>a.import_file=s,Message::ImportSource(s)=>a.import_source=s,Message::ImportConfirm(s)=>a.import_confirm=s,
        Message::PreviewImport|Message::ApplyImport=>{
            let apply=matches!(msg,Message::ApplyImport);
            let result=(||->Result<migration::Report,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                let f=std::path::Path::new(a.import_file.trim());
                if apply{
                    if a.import_confirm!="IMPORTER"{return Err("Saisissez IMPORTER pour confirmer.".into());}
                    let u=a.account.as_ref().ok_or("Session indisponible")?;
                    migration::import_dataset(p,f,a.import_source.trim(),&u.username,a.import_dataset)
                }else{migration::preview_dataset(p,f,a.import_source.trim(),a.import_dataset)}
            })();
            a.import_confirm.clear();
            a.message=match result{Ok(report)=>format!("{} : {}",if apply{"Import terminé"}else{"Simulation uniquement"},report.summary()),Err(e)=>format!("Import impossible : {e}")};
            if apply{if let Err(e)=refresh(a){a.message.push_str(&format!(" | Actualisation : {e}"));}}
        },
        Message::BackupSource(s)=>a.backup_source=s,
        Message::BackupConfirmation(s)=>a.backup_confirmation=s,
        Message::BackupPassword(s)=>a.backup_password=s,
        Message::BackupNow=>{
            let result=(||{let p=a.path.as_ref().ok_or("Base indisponible")?;backup::create(p,&backup::directory(p)?)})();
            a.message=match result{Ok(p)=>format!("Sauvegarde vérifiée : {}",p.display()),Err(e)=>format!("Échec : {e}")};
        },
        Message::RestoreBackup=>{
            let result=(||->Result<PathBuf,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                if a.backup_confirmation!="RESTAURER"{return Err("Saisissez RESTAURER pour confirmer.".into());}
                let u=a.account.as_ref().ok_or("Session indisponible")?;
                auth::login(p,&u.username,&a.backup_password)?;
                backup::restore(p,std::path::Path::new(a.backup_source.trim()),&backup::directory(p)?)
            })();
            a.backup_password.clear();a.backup_confirmation.clear();
            match result{Ok(p)=>{*a=start();a.message=format!("Base restaurée. Reconnectez-vous. Copie de sécurité : {}",p.display());},Err(e)=>a.message=format!("Restauration impossible : {e}")}
        },
        Message::NewName(s)=>a.new_name=s, Message::NewPassword(s)=>a.new_password=s, Message::NewRole(r)=>a.new_role=Some(r),
        Message::CreateAccount=>{
            let result=auth::create(a.path.as_ref().unwrap(),Some(id),&a.new_name,&a.new_password,a.new_role.unwrap_or(Role::Technician));
            a.new_password.clear();
            a.message=match result{Ok(())=>{a.new_name.clear();a.accounts=auth::list(a.path.as_ref().unwrap(),id).unwrap_or_default();"Compte créé.".into()},Err(e)=>e};
        },
        Message::AccountActive(target,active)=>{
            a.message=match auth::set_active(a.path.as_ref().unwrap(),id,target,active){Ok(())=>{a.accounts=auth::list(a.path.as_ref().unwrap(),id).unwrap_or_default();"Compte modifié.".into()},Err(e)=>e};
        },
        Message::Navigate(p) => {a.page=p; a.search.clear();a.client_query.clear();a.catalogue_query.clear(); if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::PriceDentist(id)=>a.price_dentist=Some(id), Message::PriceItem(id)=>a.price_item=Some(id), Message::CustomPrice(s)=>a.custom_price=s,
        Message::ExpenseCategory(s)=>a.expense_category=s, Message::ExpenseDescription(s)=>a.expense_description=s, Message::ExpenseAmount(s)=>a.expense_amount=s, Message::ExpenseDate(s)=>a.expense_date=s,
        Message::FinanceMonth(s)=>{a.finance_month=s;},
        Message::StaffName(s)=>a.staff_name=s, Message::StaffSpecialty(s)=>a.staff_specialty=s,
        Message::StockName(s)=>a.stock_name=s, Message::StockUnit(s)=>a.stock_unit=s, Message::StockThreshold(s)=>a.stock_threshold=s,
        Message::LotBatch(s)=>a.lot_batch=s, Message::LotExpiry(s)=>a.lot_expiry=s, Message::StockQuantity(s)=>a.stock_quantity=s, Message::StockReason(s)=>a.stock_reason=s, Message::StockProsthesis(s)=>a.stock_prosthesis=s,
        Message::SelectStockItem(id)=>{a.stock_item=Some(id);a.stock_lot=None;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::SelectStockLot(id)=>{a.stock_lot=Some(id);a.stock_quantity.clear();a.stock_reason.clear();a.stock_prosthesis.clear();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::ExportInvoice(id)=>{
            let result=(||->Result<PathBuf,String>{
                let p=a.path.as_ref().ok_or("Base indisponible")?;
                let invoice=database::load_invoices(p).map_err(|e|e.to_string())?.into_iter().find(|i|i.id==id).ok_or("Facture introuvable")?;
                let lines=database::invoice_details(p,id).map_err(|e|e.to_string())?;
                let base=p.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?;
                invoice_pdf::export(&base.join("exports"),&invoice,&lines).map_err(|e|e.to_string())
            })();
            a.message=match result{Ok(p)=>format!("PDF enregistré : {}",p.display()),Err(e)=>format!("Export impossible : {e}")};
        },
        Message::InvoiceOrder(id)=>a.invoice_order=Some(id),
        Message::InvoiceNumber(s)=>a.invoice_number=s,
        Message::OpenInvoice(id)=>{a.invoice_id=Some(id);a.payment_amount.clear();a.payment_reference.clear();a.payment_method="Espèces".into();if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::PaymentAmount(s)=>a.payment_amount=s, Message::PaymentMethod(s)=>a.payment_method=s, Message::PaymentReference(s)=>a.payment_reference=s,
        Message::EditTrace(id)=>{a.edit_id=Some(id);a.reason.clear();if let Some(p)=a.prostheses.iter().find(|p|p.id==id){a.edit_batch=p.batch.clone();a.edit_tech=p.technician.clone();}},
        Message::EditBatch(s)=>a.edit_batch=s, Message::EditTech(s)=>a.edit_tech=s, Message::Reason(s)=>a.reason=s,
        Message::Filter(f)=>a.filter=f,
        Message::Refresh=>{if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::History(id)=>{a.history_id=if a.history_id==Some(id){None}else{Some(id)};if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::RevisedDue(s)=>a.revised_due=s,
        Message::Theme=>{a.dark=!a.dark; if let Err(e)=appearance::save(a.path.as_deref(),a.dark){a.message=e;}},
        Message::Name(s)=>a.name=s, Message::Reference(s)=>a.reference=s,
        Message::Due(s)=>a.due=s, Message::Notes(s)=>a.notes=s,
        Message::Dentist(id)=>a.dentist=Some(id),
        Message::Order(id)=>{a.order=Some(id);a.history_id=None;a.edit_id=None;a.reason.clear();a.revised_due=a.orders.iter().find(|o|o.id==id).map(|o|o.due.clone()).unwrap_or_default();a.page=Page::Production;if let Err(e)=refresh(a){a.message=e.to_string();}},
        Message::Kind(s)=>a.kind=s, Message::Material(s)=>a.material=s,
        Message::Teeth(s)=>a.teeth=s,Message::Shade(s)=>a.shade=s,
        Message::Technician(s)=>a.technician=s,Message::Search(s)=>a.search=s,
        Message::CatKind(s)=>a.cat_kind=s, Message::CatMaterial(s)=>a.cat_material=s, Message::CatPrice(s)=>a.cat_price=s,
        Message::SelectCatalogue(id)=>{if let Some(c)=a.catalogue.iter().find(|c|c.id==id){a.kind=c.kind.clone();a.material=c.material.clone();}},
        Message::ClearTeeth=>a.teeth.clear(),
        Message::ToggleTooth(n)=>{
            let mut selected: std::collections::BTreeSet<u8>=a.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
            if !selected.insert(n){selected.remove(&n);}
            a.teeth=selected.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
        },
        action => {
            let Some(p)=a.path.clone() else {a.message="Base indisponible.".into();return;};
            let result=match &action {
                Message::AddAgenda=>database::add_agenda(&p,&a.agenda_title,&a.agenda_date,&a.agenda_time),
                Message::CompleteAgenda(id,done)=>database::complete_agenda(&p,*id,*done),
                Message::AddStaff=>database::add_personnel(&p,&a.staff_name,&a.staff_specialty),
                Message::StaffActive(id,active)=>database::set_personnel_active(&p,*id,*active),
                Message::AssignStaff(prosthesis,person)=>database::assign_personnel(&p,*prosthesis,*person),
                Message::AddStockItem if quantity(&a.stock_threshold).is_some()=>database::add_stock_item(&p,&a.stock_name,&a.stock_unit,quantity(&a.stock_threshold).unwrap()),
                Message::AddStockLot if a.stock_item.is_some() && date_valid(a.lot_expiry.trim())=>database::add_stock_lot(&p,a.stock_item.unwrap(),&a.lot_batch,&a.lot_expiry),
                Message::MoveStock(inbound) if a.stock_lot.is_some() && quantity(&a.stock_quantity).is_some() && (a.stock_prosthesis.trim().is_empty() || a.stock_prosthesis.trim().parse::<i64>().is_ok())=>{
                    let n=quantity(&a.stock_quantity).unwrap();
                    database::move_stock(&p,a.stock_lot.unwrap(),if *inbound{n}else{-n},&a.stock_reason,a.stock_prosthesis.trim().parse().ok())
                },
                Message::SavePrice if a.price_dentist.is_some() && a.price_item.is_some() && database::parse_price(&a.custom_price).is_some()=>database::save_client_price(&p,a.price_dentist.unwrap(),a.price_item.unwrap(),database::parse_price(&a.custom_price).unwrap()),
                Message::RemovePrice(d,c)=>database::remove_client_price(&p,*d,*c),
                Message::AddExpense if date_valid(a.expense_date.trim()) && database::parse_price(&a.expense_amount).is_some()=>database::add_expense(&p,&a.expense_category,&a.expense_description,database::parse_price(&a.expense_amount).unwrap(),&a.expense_date),
                Message::IssueInvoice if a.invoice_order.is_some() && !a.invoice_number.trim().is_empty()=>database::issue_invoice(&p,a.invoice_order.unwrap(),&a.invoice_number),
                Message::RecordPayment if a.invoice_id.is_some() && database::parse_price(&a.payment_amount).is_some()=>database::record_payment(&p,a.invoice_id.unwrap(),database::parse_price(&a.payment_amount).unwrap(),&a.payment_method,&a.payment_reference),
                Message::MoneyMode(s)=>database::set_money_mode(&p,s),
                Message::AddDentist if !a.name.trim().is_empty()=>database::add_dentist(&p,&a.name),
                Message::AddOrder if !a.reference.trim().is_empty() && a.dentist.is_some() && date_valid(a.due.trim())=>database::add_order(&p,&a.reference,a.dentist.unwrap(),&a.due,&a.notes),
                Message::AddProsthesis if !a.kind.trim().is_empty() && a.order.is_some() && database::fdi_valid(&a.teeth)=>database::add_prosthesis(&p,a.order.unwrap(),&a.kind,&a.material,&a.teeth,&a.shade,&a.technician),
                Message::AddCatalogue if !a.cat_kind.trim().is_empty() && database::parse_price(&a.cat_price).is_some()=>database::add_catalogue(&p,&a.cat_kind,&a.cat_material,database::parse_price(&a.cat_price).unwrap()),
                Message::SaveDue if a.order.is_some() && date_valid(a.revised_due.trim())=>database::revise_due(&p,a.order.unwrap(),&a.revised_due),
                Message::SaveTrace(id,stage)=>database::save_trace(&p,*id,stage,&a.edit_batch,&a.edit_tech),
                Message::Approve(id)=>database::quality_approve(&p,*id,&a.reason),
                Message::Rework(id,from,to)=>database::rework(&p,*id,from,to,&a.reason),
                Message::Advance(id,stage)=>database::advance(&p,*id,stage),
                _=>{a.message="Vérifiez les champs obligatoires et la date (AAAA-MM-JJ).".into();return;}
            };
            match result {
                Ok(())=>{
                    let audit_result=if let Some(u)=&a.account{database::audit(&p,&u.username,audit_action(&action),"")}else{Ok(())};
                    match action {Message::AddAgenda=>{a.agenda_title.clear();a.agenda_date.clear();a.agenda_time.clear();},Message::AddStaff=>{a.staff_name.clear();a.staff_specialty.clear();},Message::AssignStaff(_,_)=>{a.edit_id=None;a.reason.clear();},Message::AddStockItem=>{a.stock_name.clear();a.stock_unit.clear();a.stock_threshold.clear();},Message::AddStockLot=>{a.lot_batch.clear();a.lot_expiry.clear();},Message::MoveStock(_)=>{a.stock_quantity.clear();a.stock_reason.clear();a.stock_prosthesis.clear();},Message::SavePrice=>a.custom_price.clear(),Message::AddExpense=>{a.expense_description.clear();a.expense_amount.clear();},Message::IssueInvoice=>{a.invoice_order=None;a.invoice_number.clear();},Message::RecordPayment=>{a.payment_amount.clear();a.payment_reference.clear();},Message::Approve(_)|Message::Rework(_,_,_)|Message::SaveTrace(_,_)=>{a.edit_id=None;a.reason.clear();},Message::AddCatalogue=>{a.cat_kind.clear();a.cat_material.clear();a.cat_price.clear();},Message::AddDentist=>a.name.clear(),Message::AddOrder=>{a.reference.clear();a.due.clear();a.notes.clear();},Message::AddProsthesis=>{a.kind.clear();a.material.clear();a.teeth.clear();a.shade.clear();a.technician.clear();},_=>{}}
                    a.message=match refresh(a){Ok(())=>if let Err(e)=audit_result{format!("Enregistré, mais journal incomplet : {e}")}else{"Enregistré.".into()},Err(e)=>format!("Enregistré, mais actualisation impossible : {e}")};
                },
                Err(e)=>a.message=format!("Erreur : {e}"),
            }
        }
    }
}
fn view(a: &App) -> Element<'_,Message> {
    let Some(user)=&a.account else{
        let form=column![text("Novalab").size(34),text(if a.setup{"Créer le premier administrateur"}else{"Connexion"}).size(22),text(&a.message),text_input("Identifiant",&a.login_name).on_input(Message::LoginName).on_submit(Message::FocusTab(false)),text_input("Mot de passe",&a.password).secure(true).on_input(Message::Password).on_submit(if a.setup{Message::FocusTab(false)}else{Message::Login})].spacing(14).padding(24).width(400);
        let form=if a.setup{form.push(text_input("Confirmer le mot de passe",&a.confirm).secure(true).on_input(Message::Confirm).on_submit(Message::Login))}else{form};
        return container(container(form.push(button(if a.setup{"Créer le compte"}else{"Se connecter"}).padding(12).width(Length::Fill).on_press(Message::Login))).style(container::rounded_box)).center_x(Length::Fill).center_y(Length::Fill).into();
    };
    let nav_width=if a.compact_nav{64}else{230};
    let mut nav=column![button(nav_icons::icon("menu",a.dark,false)).style(button::text).on_press(Message::ToggleNavigation)].spacing(5).padding(8).width(nav_width);
    if !a.compact_nav{nav=nav.push(text("Novalab").size(28)).push(text("LABORATOIRE DENTAIRE").size(11));}
    let groups:&[(&str,&[(Page,&str,&str)])]=&[
        ("ESPACE DE TRAVAIL",&[(Page::Home,"home","Accueil"),(Page::Agenda,"calendar","Agenda"),(Page::Dentists,"users","Dentistes"),(Page::Orders,"list","Commandes"),(Page::Production,"tooth","Suivi des prothèses"),(Page::Deliveries,"truck","Livraisons")]),
        ("GESTION",&[(Page::Catalogue,"catalogue","Catalogue"),(Page::Stock,"stock","Stock"),(Page::Personnel,"users","Personnel"),(Page::Invoices,"invoice","Facturation"),(Page::Payments,"wallet","Règlements"),(Page::Prices,"price","Tarifs clients"),(Page::Expenses,"expense","Dépenses"),(Page::Statistics,"chart","Statistiques")]),
        ("SYSTÈME",&[(Page::Settings,"settings","Paramètres"),(Page::Accounts,"users","Comptes"),(Page::Audit,"audit","Journal"),(Page::MyAccount,"user","Mon compte"),(Page::About,"info","À propos")])
    ];
    for (heading,items) in groups {
        if !items.iter().any(|(page,_,_)|page_allowed(user.role,*page)){continue;}
        nav=nav.push(iced::widget::Space::with_height(8));
        if !a.compact_nav{nav=nav.push(text(*heading).size(11));}
        for (page,icon,label) in *items {
            if page_allowed(user.role,*page){
                let mut content=row![nav_icons::icon(icon,a.dark,a.page==*page)].spacing(8).align_y(iced::Alignment::Center);
                if !a.compact_nav{content=content.push(text(*label).size(14));}
                nav=nav.push(button(content)
                    .style(if a.page==*page{button::primary}else{button::text}).padding([8,10]).width(Length::Fill).on_press(Message::Navigate(*page)));
            }
        }
    }
    let mut footer=column![iced::widget::horizontal_rule(1)].spacing(6).padding(8);
    if !a.compact_nav{footer=footer.push(text(&user.username).size(14)).push(text(user.role.label()).size(12));}
    let mut theme_row=row![nav_icons::icon(if a.dark{"sun"}else{"moon"},a.dark,false)].spacing(8);
    let mut logout_row=row![nav_icons::icon("logout",a.dark,false)].spacing(8);
    if !a.compact_nav{theme_row=theme_row.push(text(if a.dark{"Mode clair"}else{"Mode sombre"}).size(14));logout_row=logout_row.push(text("Déconnexion").size(14));}
    footer=footer.push(button(theme_row).style(button::text).width(Length::Fill).on_press(Message::Theme)).push(button(logout_row).style(button::text).width(Length::Fill).on_press(Message::Logout));
    let nav=container(column![scrollable(nav).height(Length::Fill),footer].height(Length::Fill)).style(container::rounded_box).width(nav_width).height(Length::Fill);
    let mut body=column![text(match a.page {Page::Home=>"Accueil",Page::Dentists=>"Dentistes",Page::Orders=>"Commandes",Page::Production=>"Suivi des prothèses",Page::Catalogue=>"Catalogue",Page::Deliveries=>"Livraisons",Page::Invoices=>"Facturation",Page::Payments=>"Règlements",Page::Settings=>"Paramètres",Page::Prices=>"Tarifs clients",Page::Expenses=>"Dépenses",Page::Statistics=>"Statistiques financières",Page::Stock=>"Stock et matériaux",Page::Personnel=>"Personnel",Page::Accounts=>"Comptes utilisateurs",Page::Audit=>"Journal d’audit",Page::MyAccount=>"Mon compte",Page::Agenda=>"Agenda du laboratoire",Page::About=>"À propos de Novalab"}).size(28),text(&a.message).size(14)].spacing(14);
    match a.page {
        Page::Home=>{
            body=body.push(text("Vue d’ensemble du laboratoire").size(17))
                .push(row![metric("En cours",a.orders.iter().filter(|o|o.status=="active" || o.status=="empty").count()),metric("Prêtes",a.orders.iter().filter(|o|o.status=="ready").count()),metric("En retard",a.orders.iter().filter(|o|o.overdue).count())].spacing(12))
                .push(row![metric("Échéances du jour",a.orders.iter().filter(|o|o.today).count()),metric("Livrées",a.orders.iter().filter(|o|o.status=="delivered").count()),metric("Dentistes",a.dentists.len())].spacing(12))
                .push(button("Actualiser").on_press(Message::Refresh))
                .push(text("Commandes prioritaires").size(20));
            if !a.orders.iter().any(|o|o.overdue||o.today){body=body.push(text("Aucune commande prioritaire.").size(14));}
            if a.orders.iter().any(|o|o.overdue||o.today){body=body.push(order_header());}
            for o in a.orders.iter().filter(|o|o.overdue || o.today){body=body.push(order_line(o));}
        },
        Page::Agenda=>{
            body=body.push(text("Nouvel événement").size(20))
                .push(text_input("Intitulé (sans données patient)",&a.agenda_title).on_input(Message::AgendaTitle))
                .push(text_input("Date AAAA-MM-JJ",&a.agenda_date).on_input(Message::AgendaDate))
                .push(text_input("Heure HH:MM (facultative)",&a.agenda_time).on_input(Message::AgendaTime))
                .push(button("Ajouter").on_press(Message::AddAgenda));
            for e in &a.agenda {
                body=body.push(row![text(format!("{} {} | {}",e.date,e.time,e.title)).width(Length::Fill),button(if e.done{"Rouvrir"}else{"Terminer"}).on_press(Message::CompleteAgenda(e.id,!e.done))].spacing(8));
            }
        },
        Page::About=>{
            body=body.push(text("Novalab").size(34))
                .push(text(format!("Version {}",env!("CARGO_PKG_VERSION"))).size(20))
                .push(text("Windows x64 • Rust • Iced • SQLite"))
                .push(text("Prototype — données fictives uniquement"))
                .push(button("Consulter les versions GitHub").on_press(Message::OpenReleases));
            if user.role==Role::Admin{
                body=body.push(text("Vérifier un installateur téléchargé").size(20))
                    .push(text("Copier le SHA-256 depuis la publication GitHub authentifiée. Une somme identique ne remplace pas une signature numérique."))
                    .push(text_input("Chemin de l’installateur",&a.update_file).on_input(Message::UpdateFile))
                    .push(text_input("SHA-256 attendu",&a.update_hash).on_input(Message::UpdateHash))
                    .push(button("Vérifier le fichier").on_press(Message::VerifyUpdate));
            }
        },
        Page::Audit=>{
            body=body.push(text("200 dernières opérations").size(20)).push(button("Actualiser").on_press(Message::Refresh));
            for entry in &a.audit_entries{body=body.push(text(entry).size(14));}
        },
        Page::MyAccount=>{
            body=body.push(text("Modifier mon mot de passe").size(20))
                .push(text_input("Mot de passe actuel",&a.old_password).secure(true).on_input(Message::OldPassword).on_submit(Message::FocusTab(false)))
                .push(text_input("Nouveau mot de passe",&a.change_password).secure(true).on_input(Message::ChangePassword).on_submit(Message::FocusTab(false)))
                .push(text_input("Confirmer",&a.change_confirm).secure(true).on_input(Message::ChangeConfirm).on_submit(Message::SavePassword))
                .push(button("Modifier").on_press(Message::SavePassword));
        },
        Page::Accounts=>{
            body=body.push(text("Nouveau compte").size(20)).push(text_input("Identifiant",&a.new_name).on_input(Message::NewName).on_submit(Message::FocusTab(false))).push(text_input("Mot de passe initial",&a.new_password).secure(true).on_input(Message::NewPassword));
            for r in [Role::Admin,Role::Secretary,Role::Technician]{body=body.push(button(text(format!("{} {}",if a.new_role.unwrap_or(Role::Technician)==r{"✓"}else{"○"},r.label()))).on_press(Message::NewRole(r)));}
            body=body.push(button("Créer le compte").on_press(Message::CreateAccount));
            for u in &a.accounts{let mut line=row![text(format!("{} — {} — {}",u.username,u.role.label(),if u.active{"Actif"}else{"Inactif"})).width(Length::Fill)].spacing(8);
                if u.id!=user.id{line=line.push(button(if u.active{"Désactiver"}else{"Réactiver"}).on_press(Message::AccountActive(u.id,!u.active)));}body=body.push(line);}
        },
        Page::Personnel=>{
            body=body.push(text("Nouveau collaborateur").size(20))
                .push(text_input("Nom complet",&a.staff_name).on_input(Message::StaffName))
                .push(text_input("Spécialité / fonction",&a.staff_specialty).on_input(Message::StaffSpecialty))
                .push(button("Ajouter").on_press(Message::AddStaff))
                .push(text("Annuaire du laboratoire").size(20));
            for p in &a.personnel{
                body=body.push(row![text(format!("#{} | {} | {} | {}",p.id,p.name,p.specialty,if p.active{"Actif"}else{"Inactif"})).width(Length::Fill),
                    button(if p.active{"Désactiver"}else{"Réactiver"}).on_press(Message::StaffActive(p.id,!p.active))].spacing(8));
            }
        },
        Page::Stock=>{
            body=body.push(text("Nouvel article").size(20))
                .push(text_input("Nom du matériau",&a.stock_name).on_input(Message::StockName))
                .push(text_input("Unité (g, ml, pièce…)",&a.stock_unit).on_input(Message::StockUnit))
                .push(text_input("Seuil d’alerte (ex. 2,500)",&a.stock_threshold).on_input(Message::StockThreshold))
                .push(button("Créer l’article").on_press(Message::AddStockItem))
                .push(text("Inventaire — hors lots expirés").size(20));
            for i in &a.stock{
                body=body.push(button(text(format!("{} {} | {} {} | {}",if a.stock_item==Some(i.id){"✓"}else{"○"},i.name,quantity_label(i.balance),i.unit,if i.balance<=i.threshold{"STOCK BAS"}else{"Disponible"}))).on_press(Message::SelectStockItem(i.id)));
            }
            if a.stock_item.is_some(){
                body=body.push(text("Lots").size(20))
                    .push(text_input("Numéro du lot",&a.lot_batch).on_input(Message::LotBatch))
                    .push(text_input("Expiration AAAA-MM-JJ (facultative)",&a.lot_expiry).on_input(Message::LotExpiry))
                    .push(button("Créer le lot").on_press(Message::AddStockLot));
                for l in &a.lots{
                    body=body.push(button(text(format!("{} {} | {} | {} {}",if a.stock_lot==Some(l.id){"✓"}else{"○"},l.batch,quantity_label(l.balance),l.expiry,if l.expired{"EXPIRÉ"}else{""}))).on_press(Message::SelectStockLot(l.id)));
                }
            }
            if a.stock_lot.is_some(){
                body=body.push(text("Mouvement de stock").size(20))
                    .push(text_input("Quantité (3 décimales maximum)",&a.stock_quantity).on_input(Message::StockQuantity))
                    .push(text_input("Motif obligatoire",&a.stock_reason).on_input(Message::StockReason))
                    .push(text_input("ID prothèse pour consommation (facultatif)",&a.stock_prosthesis).on_input(Message::StockProsthesis))
                    .push(row![button("Entrée").on_press(Message::MoveStock(true)),button("Sortie").on_press(Message::MoveStock(false))].spacing(8));
                for m in &a.movements{body=body.push(text(format!("{} | {} | {} | {}",m.date,quantity_label(m.delta),m.reason,m.prosthesis.map(|p|format!("Prothèse #{p}")).unwrap_or_default())));}
            }
        },
        Page::Prices=>{
            body=body.push(text("Tarif spécifique par dentiste et prestation").size(20));
            body=body.push(text_input("Rechercher un dentiste",&a.client_query).on_input(Message::ClientQuery)).push(selector(a.dentists.iter().map(|d|(d.id,d.name.clone())).collect(),&a.client_query,a.price_dentist,Message::PriceDentist));
            body=body.push(text_input("Rechercher une prestation",&a.catalogue_query).on_input(Message::CatalogueQuery)).push(selector(a.catalogue.iter().map(|c|(c.id,format!("{} / {}",c.kind,c.material))).collect(),&a.catalogue_query,a.price_item,Message::PriceItem));
            body=body.push(text_input("Tarif personnalisé (DA)",&a.custom_price).on_input(Message::CustomPrice)).push(button("Enregistrer le tarif").on_press(Message::SavePrice));
            for p in &a.prices{body=body.push(row![text(format!("{} | {} | {}",p.dentist,p.item,database::money(p.amount,&a.money_mode))).width(Length::Fill),button("Revenir au tarif catalogue").on_press(Message::RemovePrice(p.dentist_id,p.catalogue_id))].spacing(8));}
        },
        Page::Expenses=>{
            body=body.push(text("Nouvelle dépense").size(20))
                .push(text_input("Catégorie (matériaux, loyer, transport…)",&a.expense_category).on_input(Message::ExpenseCategory))
                .push(text_input("Description",&a.expense_description).on_input(Message::ExpenseDescription))
                .push(text_input("Montant (DA)",&a.expense_amount).on_input(Message::ExpenseAmount))
                .push(text_input("Date AAAA-MM-JJ (vide = aujourd’hui)",&a.expense_date).on_input(Message::ExpenseDate))
                .push(button("Enregistrer").on_press(Message::AddExpense));
            for e in &a.expenses{body=body.push(text(format!("{} | {} | {} | {}",e.date,e.category,e.description,database::money(e.amount,&a.money_mode))));}
        },
        Page::Statistics=>{
            body=body.push(text_input("Mois AAAA-MM (vide = tout)",&a.finance_month).on_input(Message::FinanceMonth)).push(button("Actualiser").on_press(Message::Refresh));
            for (label,amount) in [("Montant facturé",a.finance.billed),("Encaissements",a.finance.received),("Solde actuel des factures de la période",a.finance.outstanding),("Dépenses",a.finance.expenses),("Flux net de trésorerie",a.finance.received-a.finance.expenses)]{
                body=body.push(text(label).size(14)).push(text(database::money(amount,&a.money_mode)).size(25));
            }
            body=body.push(text("Flux net = encaissements − dépenses enregistrées. Ce n’est pas le bénéfice comptable.").size(13));
        },
        Page::Settings=>{
            body=body.push(text(format!("Novalab — version {}",env!("CARGO_PKG_VERSION"))).size(20))
                .push(text("Application native Windows x64 · Rust / SQLite"))
                .push(text("Mises à jour : télécharger un installateur approuvé depuis les publications GitHub privées."))
                .push(text("Affichage monétaire").size(20));
            for (mode,label) in [("dzd","Dinars uniquement"),("centimes","Centimes uniquement"),("both","Dinars + centimes")] {
                body=body.push(button(text(format!("{} {}",if a.money_mode==mode{"✓"}else{"○"},label))).on_press(Message::MoneyMode(mode.into())));
            }
            body=body.push(text(database::money(1500000,&a.money_mode)).size(24)).push(text("Les montants des factures et la saisie restent en DA."))
                .push(text("Sauvegarde et restauration").size(22))
                .push(button(if a.daily_backup{"Sauvegarde quotidienne : activée"}else{"Sauvegarde quotidienne : désactivée"}).on_press(Message::DailyBackup(!a.daily_backup)))
                .push(button("Créer une sauvegarde vérifiée").on_press(Message::BackupNow))
                .push(text("La restauration remplace les données et les comptes. Fermez les autres instances. Une copie de sécurité est créée avant restauration."))
                .push(text_input("Chemin complet du fichier SQLite",&a.backup_source).on_input(Message::BackupSource))
                .push(text_input("Saisir RESTAURER",&a.backup_confirmation).on_input(Message::BackupConfirmation))
                .push(text_input("Mot de passe administrateur",&a.backup_password).secure(true).on_input(Message::BackupPassword))
                .push(button("Restaurer la sauvegarde").on_press(Message::RestoreBackup))
                .push(text("Migration ProLab").size(22))
                .push(row![button("Clients").on_press(Message::ImportDataset(migration::Dataset::Clients)),button("Catalogue").on_press(Message::ImportDataset(migration::Dataset::Products)),button("Commandes").on_press(Message::ImportDataset(migration::Dataset::Orders))].spacing(8))
                .push(row![button("Factures historiques").on_press(Message::ImportDataset(migration::Dataset::Invoices)),button("Règlements historiques").on_press(Message::ImportDataset(migration::Dataset::Payments))].spacing(8))
                .push(row![button("Dépenses historiques").on_press(Message::ImportDataset(migration::Dataset::Expenses)),button("Stock historique").on_press(Message::ImportDataset(migration::Dataset::Stock))].spacing(8))
                .push(row![button("Détails prothèses").on_press(Message::ImportDataset(migration::Dataset::Prostheses)),button("Agenda").on_press(Message::ImportDataset(migration::Dataset::Agenda))].spacing(8))
                .push(text(format!("{} — CSV UTF-8 : {}",a.import_dataset.label(),a.import_dataset.header())))
                .push(text("Importer clients, catalogue puis commandes. Facturation des commandes historiques bloquée jusqu’au rapprochement."))
                .push(text_input("Chemin du CSV",&a.import_file).on_input(Message::ImportFile))
                .push(text_input("Identifiant de source (ex. prolab)",&a.import_source).on_input(Message::ImportSource))
                .push(button("Simuler l’import").on_press(Message::PreviewImport))
                .push(text_input("Saisir IMPORTER",&a.import_confirm).on_input(Message::ImportConfirm))
                .push(button("Importer les données").on_press(Message::ApplyImport))
                .push(text("Rapprochement des soldes historiques").size(20));
            for entry in &a.reconciliation{body=body.push(text(entry).size(13));}
        },
        Page::Invoices=>{
            body=body.push(text("Nouvelle facture — commandes livrées").size(20))
                .push(text("Une facture par commande. Chaque prothèse doit avoir un tarif au catalogue.").size(13));
            for o in a.orders.iter().filter(|o|o.status=="delivered" && !a.invoices.iter().any(|i|i.order_id==o.id)){
                body=body.push(button(text(format!("{} {} — {}",if a.invoice_order==Some(o.id){"✓"}else{"○"},o.reference,o.dentist))).on_press(Message::InvoiceOrder(o.id)));
            }
            body=body.push(text_input("Numéro de facture unique",&a.invoice_number).on_input(Message::InvoiceNumber))
                .push(button("Créer la facture").on_press(Message::IssueInvoice))
                .push(text("Factures enregistrées").size(20));
            body=body.push(text_input("Rechercher facture ou client",&a.search).on_input(Message::Search)).push(invoice_header());
            for i in &a.invoices{if format!("{} {} {}",i.number,i.client,i.reference).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(invoice_row(i,&a.money_mode));}}
            if let Some(i)=a.invoices.iter().find(|i|Some(i.id)==a.invoice_id){
                body=body.push(text(format!("Facture {} — {}",i.number,i.date)).size(20));
                for l in &a.invoice_lines{body=body.push(text(format!("{} — {}",l.description,database::money(l.amount,"dzd"))));}
                body=body.push(text(format!("Total : {}",database::money(i.total,"dzd"))).size(20)).push(button("Exporter le PDF (prototype)").on_press(Message::ExportInvoice(i.id)));
            }
        },
        Page::Payments=>{
            body=body.push(text("Sélectionner une facture").size(20));
            body=body.push(text_input("Rechercher facture ou client",&a.search).on_input(Message::Search)).push(invoice_header());
            for i in &a.invoices {if format!("{} {} {}",i.number,i.client,i.reference).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(invoice_row(i,&a.money_mode));}}
            if let Some(i)=a.invoices.iter().find(|i|Some(i.id)==a.invoice_id){
                body=body.push(text(format!("Solde restant : {}",database::money(i.total-i.paid,&a.money_mode))).size(20));
                if i.paid<i.total{
                    body=body.push(text_input("Montant du règlement (DA)",&a.payment_amount).on_input(Message::PaymentAmount));
                    for method in ["Espèces","Virement","Chèque","Autre"]{body=body.push(button(text(format!("{} {}",if a.payment_method==method{"✓"}else{"○"},method))).on_press(Message::PaymentMethod(method.into())));}
                    body=body.push(text_input("Référence du règlement",&a.payment_reference).on_input(Message::PaymentReference))
                        .push(button("Enregistrer le règlement").on_press(Message::RecordPayment));
                }
                body=body.push(text("Historique des règlements").size(20));
                for p in &a.payments{body=body.push(text(format!("{} | {} | {} | {}",p.date,p.method,p.reference,database::money(p.amount,&a.money_mode))));}
            }
        },
        Page::Deliveries=>{
            body=body.push(row![button("Toutes").on_press(Message::Filter(OrderFilter::All)),button("Retards").on_press(Message::Filter(OrderFilter::Overdue)),button("Aujourd’hui").on_press(Message::Filter(OrderFilter::Today)),button("Prêtes").on_press(Message::Filter(OrderFilter::Ready)),button("Livrées").on_press(Message::Filter(OrderFilter::Delivered))].spacing(6))
                .push(text_input("Référence ou dentiste",&a.search).on_input(Message::Search));
            for o in &a.orders {
                let show=match a.filter {OrderFilter::All=>true,OrderFilter::Overdue=>o.overdue,OrderFilter::Today=>o.today,OrderFilter::Ready=>o.status=="ready",OrderFilter::Delivered=>o.status=="delivered"};
                if show && format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(order_line(o));}
            }
        },
        Page::Dentists=>{
            body=body.push(row![text_input("Nom du dentiste",&a.name).on_input(Message::Name).padding(10),button("Ajouter").on_press(Message::AddDentist)].spacing(8));
            body=body.push(text_input("Rechercher",&a.search).on_input(Message::Search));
            for d in &a.dentists {if d.name.to_lowercase().contains(&a.search.to_lowercase()){body=body.push(text(format!("#{}  {}",d.id,d.name)));}}
        },
        Page::Orders=>{
            body=body.push(text("Nouvelle commande").size(20)).push(text_input("Référence unique",&a.reference).on_input(Message::Reference)).push(text_input("Date de livraison (AAAA-MM-JJ)",&a.due).on_input(Message::Due)).push(text_input("Observations",&a.notes).on_input(Message::Notes));
            body=body.push(text("Sélectionner un dentiste")).push(text_input("Rechercher un dentiste",&a.client_query).on_input(Message::ClientQuery));
            body=body.push(selector(a.dentists.iter().map(|d|(d.id,d.name.clone())).collect(),&a.client_query,a.dentist,Message::Dentist));
            body=body.push(button("Enregistrer la commande").on_press(Message::AddOrder)).push(text("Commandes enregistrées").size(20)).push(text_input("Référence ou dentiste",&a.search).on_input(Message::Search));
            body=body.push(order_header());
            for o in &a.orders {if format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(order_line(o));}}
        },
        Page::Catalogue=>{
            body=body.push(text("Nouvelle prestation").size(20))
                .push(text_input("Type de prothèse",&a.cat_kind).on_input(Message::CatKind))
                .push(text_input("Matériau",&a.cat_material).on_input(Message::CatMaterial))
                .push(text_input("Prix unitaire (DZD)",&a.cat_price).on_input(Message::CatPrice))
                .push(button("Ajouter au catalogue").on_press(Message::AddCatalogue))
                .push(text_input("Rechercher",&a.search).on_input(Message::Search));
            for c in &a.catalogue {
                if format!("{} {}",c.kind,c.material).to_lowercase().contains(&a.search.to_lowercase()){
                    body=body.push(text(format!("{} — {} | {}",c.kind,c.material,database::money(c.price_minor,&a.money_mode))));
                }
            }
        },
        Page::Production=>{
            body=body.push(text_input("Rechercher une commande",&a.search).on_input(Message::Search));
            for o in &a.orders {if a.order==Some(o.id)||format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(button(text(format!("{} {} — {}",if a.order==Some(o.id){"✓"}else{"○"},o.reference,o.dentist))).style(if a.order==Some(o.id){button::primary}else{button::secondary}).width(Length::Fill).on_press(Message::Order(o.id)));}}
            if a.order.is_some(){
                body=body.push(row![text_input("Échéance AAAA-MM-JJ",&a.revised_due).on_input(Message::RevisedDue),button("Modifier l’échéance").on_press(Message::SaveDue)].spacing(8)).push(text("Ajouter une prothèse").size(20));
                body=body.push(text_input("Rechercher une prestation",&a.catalogue_query).on_input(Message::CatalogueQuery));
                let selected=a.catalogue.iter().find(|c|c.kind==a.kind&&c.material==a.material).map(|c|c.id);
                body=body.push(selector(a.catalogue.iter().map(|c|(c.id,format!("{} — {}",c.kind,c.material))).collect(),&a.catalogue_query,selected,Message::SelectCatalogue));
                body=body
                    .push(text_input("Type (couronne, bridge…)",&a.kind).on_input(Message::Kind))
                    .push(text_input("Matériau",&a.material).on_input(Message::Material))
                    .push(odontogram(a))
                    .push(text_input("Dents FDI séparées par des espaces",&a.teeth).on_input(Message::Teeth))
                    .push(text_input("Teinte",&a.shade).on_input(Message::Shade))
                    .push(text_input("Technicien",&a.technician).on_input(Message::Technician))
                    .push(button("Ajouter la prothèse").on_press(Message::AddProsthesis));
                for p in &a.prostheses {
                    let mut line=row![text(format!("#{} | {} | {} | {} | {} | {} — {}",p.id,p.kind,p.material,p.teeth,p.shade,p.technician,database::stage_label(&p.stage))).width(Length::Fill)].spacing(8);
                    if p.stage!="livree" && p.stage!="finition"{line=line.push(button(if p.stage=="prete"{"Confirmer livraison"}else{"Étape suivante"}).on_press(Message::Advance(p.id,p.stage.clone())));}
                    if p.stage!="livree"{line=line.push(button("Contrôle / retouche").on_press(Message::EditTrace(p.id)));}
                    body=body.push(line.push(button("Historique").on_press(Message::History(p.id))));
                    body=body.push(text(format!("Lot : {}",if p.batch.is_empty(){"Non renseigné"}else{&p.batch})).size(13));
                    if a.edit_id==Some(p.id){
                        if p.stage!="prete" && p.stage!="livree"{
                            body=body.push(text_input("Lot matière",&a.edit_batch).on_input(Message::EditBatch))
                                 .push(if p.personnel_id.is_none(){text_input("Technicien (ancien champ)",&a.edit_tech).on_input(Message::EditTech)}else{text_input("Technicien affecté",&p.technician)})
                                .push(button("Enregistrer la traçabilité").on_press(Message::SaveTrace(p.id,p.stage.clone())));
                        }
                        if p.stage!="prete" && p.stage!="livree"{
                            body=body.push(text("Affectation du technicien").size(16));
                            for person in a.personnel.iter().filter(|x|x.active){
                                body=body.push(button(text(format!("{} {}",if p.personnel_id==Some(person.id){"✓"}else{"○"},person.name))).on_press(Message::AssignStaff(p.id,person.id)));
                            }
                        }
                        body=body.push(text_input("Motif de retouche / résultat du contrôle",&a.reason).on_input(Message::Reason));
                        if p.stage=="finition"{body=body.push(button("Valider le contrôle qualité").on_press(Message::Approve(p.id)));}
                        if let Some(i)=database::STAGES.iter().position(|s|*s==p.stage){
                            if i<6 {for target in database::STAGES.iter().take(i).skip(1){
                                body=body.push(button(text(format!("Retour : {}",database::stage_label(target)))).on_press(Message::Rework(p.id,p.stage.clone(),target.to_string())));
                            }}
                        }
                    }
                    if a.history_id==Some(p.id){for x in &a.assignments{body=body.push(text(format!("{} : affectation à {}",x.date,x.name)).size(13));} for h in &a.history{body=body.push(text(format!("{} : {} → {} | {}",h.changed_at,h.previous.as_deref().map(database::stage_label).unwrap_or("Création"),database::stage_label(&h.next),h.reason)).size(13));}}
                }
            }else{body=body.push(text("Sélectionnez une commande."));}
        }
    }
    container(row![nav,scrollable(body.padding(24)).width(Length::Fill).height(Length::Fill)].spacing(8).height(Length::Fill)).padding(8).into()
}

fn odontogram(a: &App) -> Element<'_,Message> {
    let selected: std::collections::BTreeSet<u8>=a.teeth.split_whitespace().filter_map(|s|s.parse().ok()).collect();
    let mut chart=column![text("Odontogramme FDI").size(18),text("Dentition permanente • droite du patient à gauche").size(12)].spacing(8);
    for (label,arch) in [("Maxillaire",[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28]),("Mandibule",[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38])] {
        let mut line=row![].spacing(3);
        for (i,n) in arch.into_iter().enumerate() {
            if i==8{line=line.push(iced::widget::Space::with_width(8));}
            let active=selected.contains(&n);
            let shape=teeth_art::svg(n,active,label=="Mandibule");
            let image=iced::widget::image(crate::raster_icons::handle(&shape,80,92)).width(Length::Fill).height(36);
            line=line.push(button(column![image,text(n.to_string()).size(12)].align_x(iced::Alignment::Center).spacing(3))
                .style(move |theme,status|if active{button::primary(theme,status)}else{button::secondary(theme,status)})
                .padding([4,2]).width(Length::Fill).on_press(Message::ToggleTooth(n)));
        }
        chart=chart.push(text(label).size(12)).push(line);
    }
    let summary=if selected.is_empty(){"Aucune dent sélectionnée".to_string()}else{format!("{} dent(s) : {}",selected.len(),selected.iter().map(u8::to_string).collect::<Vec<_>>().join(" "))};
    container(chart.push(row![text(summary).size(13).width(Length::Fill),button("Effacer").style(button::text).on_press(Message::ClearTeeth)].align_y(iced::Alignment::Center))).style(container::rounded_box).padding(10).width(Length::Fill).into()
}

fn metric(label: &str, count: usize) -> Element<'_,Message> {
    container(column![text(label).size(13),text(count.to_string()).size(32)].spacing(7)).style(container::rounded_box).padding(16).width(Length::Fill).into()
}
fn order_header()->Element<'static,Message>{
    container(row![text("Référence / Dentiste").size(12).width(Length::FillPortion(3)),text("Échéance").size(12).width(100),text("État / Livrées").size(12).width(Length::FillPortion(2)),text("").width(75)].spacing(8)).style(container::rounded_box).padding(8).into()
}
fn order_line(o: &Order) -> Element<'_,Message> {
    let urgency=if o.overdue {"En retard"}else if o.today {"Aujourd’hui"}else{database::order_label(&o.status)};
    let color=if o.overdue{iced::Color::from_rgb8(210,62,62)}else if o.today{iced::Color::from_rgb8(190,126,30)}else{iced::Color::from_rgb8(40,140,130)};
    column![row![column![text(&o.reference).size(14),text(&o.dentist).size(12)].width(Length::FillPortion(3)),
        text(if o.due.is_empty(){"—"}else{&o.due}).size(13).width(100),
        column![text(urgency).size(13).color(color),text(format!("{}/{}",o.delivered,o.total)).size(12)].width(Length::FillPortion(2)),
        button("Ouvrir").style(button::secondary).padding(6).width(75).on_press(Message::Order(o.id))].spacing(8).align_y(iced::Alignment::Center),iced::widget::horizontal_rule(1)].spacing(5).into()
}
fn invoice_header()->Element<'static,Message>{
    container(row![text("Facture / Client").size(12).width(Length::FillPortion(3)),text("Total").size(12).width(Length::FillPortion(2)),text("Reste dû").size(12).width(Length::FillPortion(2)),text("").width(75)].spacing(8)).style(container::rounded_box).padding(8).into()
}
fn invoice_row(i:&database::Invoice,mode:&str)->Element<'static,Message>{
    column![row![column![text(format!("{} — {}",i.number,i.date)).size(14),text(i.client.clone()).size(12)].width(Length::FillPortion(3)),text(database::money(i.total,mode)).size(13).width(Length::FillPortion(2)),text(database::money(i.total-i.paid,mode)).size(13).width(Length::FillPortion(2)),button("Ouvrir").style(button::secondary).padding(6).width(75).on_press(Message::OpenInvoice(i.id))].spacing(8).align_y(iced::Alignment::Center),iced::widget::horizontal_rule(1)].spacing(5).into()
}

fn quantity(s:&str)->Option<i64>{
    let s=s.trim().replace(',',".");
    let (w,f)=s.split_once('.').unwrap_or((&s,""));
    if w.is_empty() || !w.bytes().all(|b|b.is_ascii_digit()) || f.len()>3 || !f.bytes().all(|b|b.is_ascii_digit()){return None;}
    let whole=w.parse::<i64>().ok()?.checked_mul(1000)?;
    let frac=if f.is_empty(){0}else{f.parse::<i64>().ok()? * 10i64.pow(3-f.len() as u32)};
    whole.checked_add(frac)
}
fn quantity_label(n:i64)->String{
    let v=n.unsigned_abs();
    format!("{}{},{}",if n<0{"-"}else{""},v/1000,format!("{:03}",v%1000))
}

fn page_allowed(role:Role,page:Page)->bool {
    role==Role::Admin || matches!(page,Page::MyAccount|Page::About) || match role {
        Role::Secretary=>matches!(page,Page::Home|Page::Dentists|Page::Orders|Page::Deliveries|Page::Invoices|Page::Payments|Page::Agenda),
        Role::Technician=>matches!(page,Page::Home|Page::Production|Page::Stock),
        Role::Admin=>true
    }
}
fn allowed(role:Role,msg:&Message)->bool{
    if let Message::Navigate(page)=msg{return page_allowed(role,*page);}
    if role==Role::Admin{return true;}
    match msg {
        Message::ClientQuery(_)|Message::CatalogueQuery(_)|Message::OpenReleases|Message::Theme|Message::Search(_)|Message::Refresh|Message::OldPassword(_)|Message::ChangePassword(_)|Message::ChangeConfirm(_)|Message::SavePassword=>true,
        Message::Order(_)=>role==Role::Technician,
        Message::AgendaTitle(_)|Message::AgendaDate(_)|Message::AgendaTime(_)|Message::AddAgenda|Message::CompleteAgenda(_,_)|Message::Name(_)|Message::AddDentist|Message::Reference(_)|Message::Due(_)|Message::Notes(_)|Message::Dentist(_)|Message::AddOrder|Message::Filter(_)|Message::InvoiceOrder(_)|Message::InvoiceNumber(_)|Message::IssueInvoice|Message::OpenInvoice(_)|Message::PaymentAmount(_)|Message::PaymentMethod(_)|Message::PaymentReference(_)|Message::RecordPayment|Message::ExportInvoice(_)=>role==Role::Secretary,
        Message::Kind(_)|Message::Material(_)|Message::Teeth(_)|Message::Shade(_)|Message::Technician(_)|Message::AddProsthesis|Message::Advance(_,_)|Message::EditTrace(_)|Message::EditBatch(_)|Message::EditTech(_)|Message::Reason(_)|Message::SaveTrace(_,_)|Message::Approve(_)|Message::Rework(_,_,_)|Message::AssignStaff(_,_)|Message::History(_)|Message::SelectCatalogue(_)|Message::ToggleTooth(_)|Message::ClearTeeth|Message::SelectStockItem(_)|Message::SelectStockLot(_)|Message::StockQuantity(_)|Message::StockReason(_)|Message::StockProsthesis(_)|Message::MoveStock(false)=>role==Role::Technician,
        _=>false
    }
}

fn audit_action(msg:&Message)->&'static str {
    match msg{
        Message::AddAgenda=>"Événement créé",Message::CompleteAgenda(_,_)=>"État agenda modifié",Message::AddStaff=>"Personnel créé",Message::StaffActive(_,_)=>"Statut personnel modifié",Message::AssignStaff(_,_)=>"Affectation technicien",
        Message::AddStockItem=>"Article créé",Message::AddStockLot=>"Lot créé",Message::MoveStock(_)=>"Mouvement stock",
        Message::SavePrice=>"Tarif client enregistré",Message::RemovePrice(_,_)=>"Tarif client retiré",Message::AddExpense=>"Dépense enregistrée",
        Message::IssueInvoice=>"Facture créée",Message::RecordPayment=>"Règlement enregistré",Message::MoneyMode(_)=>"Affichage monétaire modifié",
        Message::AddDentist=>"Dentiste créé",Message::AddOrder=>"Commande créée",Message::AddProsthesis=>"Prothèse créée",Message::AddCatalogue=>"Prestation créée",
        Message::SaveDue=>"Échéance modifiée",Message::SaveTrace(_,_)=>"Traçabilité modifiée",Message::Approve(_)=>"Contrôle qualité validé",Message::Rework(_,_,_)=>"Retouche",Message::Advance(_,_)=>"Étape avancée",_=>"Opération"
    }
}

fn valid_time(s:&str)->bool{
    if s.is_empty(){return true;}
    let b=s.as_bytes();
    if b.len()!=5||b[2]!=b':'||!b.iter().enumerate().all(|(i,c)|i==2||c.is_ascii_digit()){return false;}
    s[..2].parse::<u8>().is_ok_and(|h|h<24)&&s[3..].parse::<u8>().is_ok_and(|m|m<60)
}

fn selector(items:Vec<(i64,String)>,query:&str,selected:Option<i64>,message:fn(i64)->Message)->Element<'static,Message>{
    let query=query.trim().to_lowercase();
    let mut list=column![].spacing(3);
    let mut count=0usize;
    for (id,label) in items{
        if selected!=Some(id)&&!label.to_lowercase().contains(&query){continue;}
        count+=1;
        list=list.push(button(text(if selected==Some(id){format!("✓ {label}")}else{label}).size(14)).style(if selected==Some(id){button::primary}else{button::text}).width(Length::Fill).padding(6).on_press(message(id)));
    }
    if count==0{list=list.push(text("Aucun résultat").size(13));}
    container(scrollable(list).height(144)).style(container::rounded_box).padding(5).width(Length::Fill).into()
}
