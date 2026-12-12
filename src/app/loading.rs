use crate::{auth,auth::Role,database,appearance};
use super::{App,Page};

/// The shelf counter is global navigation state, independent of inbox filters.
pub(super) fn refresh_shelf_count(a:&mut App)->rusqlite::Result<()>{
    let count=match a.path.as_ref().zip(a.account.as_ref()){
        Some((db,account))=>database::digital_inbox_page(db,account,"",None,0,1).map_err(|_|rusqlite::Error::InvalidQuery)?.1,
        None=>0,
    };
    a.shelf_pending=count;
    Ok(())
}
pub(crate) fn refresh(a:&mut App)->rusqlite::Result<()>{
    refresh_shelf_count(a)?;
    let Some(p)=&a.path else{return Ok(());};
    let page=a.page;
    if page!=Page::Expenses{a.expense_edit_id=None;}
    let role=a.account.as_ref().map(|u|u.role);
    a.digital_assets.clear();a.digital_total=0;
    if page==Page::DigitalInbox&&role.is_some(){
        let account=a.account.as_ref().unwrap();
        let (mut rows,total)=database::digital_inbox_page(p,account,&a.digital_query,a.digital_filter,a.digital_offset,50).map_err(|_|rusqlite::Error::InvalidQuery)?;
        if a.digital_offset>=total&&a.digital_offset!=0{a.digital_offset=total.saturating_sub(1)/50*50;rows=database::digital_inbox_page(p,account,&a.digital_query,a.digital_filter,a.digital_offset,50).map_err(|_|rusqlite::Error::InvalidQuery)?.0;}
        a.digital_assets=rows;a.digital_total=total;
    }
    a.home_date=if page==Page::Home{crate::order_tools::date_or_today(p,"")?}else{String::new()};
    if let Some(old)=a.account.as_ref(){
        if let Ok(current)=auth::current(p,old.id){if current.active&&current.session_version==old.session_version&&current.role==old.role{a.account=Some(current);}}
    }
    if let Some(account)=a.account.as_ref(){
        a.profile_photo=crate::profiles::load_photo(p,account)?;
        database::sync_stock_alerts(p,account)?;
        let (notices,count)=crate::profiles::notices(p,account)?;a.notices=notices;a.unread_notices=count;
        a.own_requests=if page==Page::MyAccount{crate::profiles::own_requests(p,account)?}else{vec![]};
        a.pending_requests=if page==Page::Notifications&&account.role==Role::Admin{crate::profiles::pending_requests(p,account)?}else{vec![]};
    }
    if page==Page::MyAccount{
        if let Some(account)=a.account.as_ref(){
            let contact=auth::contact_details(p,account)?;
            a.profile_email=contact.email.clone();a.profile_phone=contact.phone.clone();a.profile_saved=Some(contact);
        }
    }
    a.money_mode=database::get_money_mode(p)?;
    if page==Page::Catalogue{a.catalog.workflows=database::templates(p)?;}else{a.catalog.workflows.clear();}
    if (matches!(page,Page::Catalogue|Page::Production|Page::Dossiers|Page::Orders|Page::Prices|Page::Personnel|Page::Accounts|Page::Stock)||a.rx.editor.is_open()){a.catalog.dental_references=database::reference_entries(p)?;}else{a.catalog.dental_references.clear();}
    if matches!(page,Page::Home|Page::Dossiers|Page::Orders|Page::Production|Page::Deliveries|Page::Invoices){a.orders=database::load_orders(p)?;}else{a.orders.clear();}
    if matches!(page,Page::Home|Page::Dossiers|Page::Dentists|Page::Orders|Page::Prices|Page::Statistics){a.dentists=database::load_dentists(p)?;}else{a.dentists.clear();}
    if matches!(page,Page::Dossiers|Page::Orders)&&role.is_some_and(|r|matches!(r,Role::Admin|Role::Secretary)){
        a.patients=database::load_patients(p)?;a.patient_aliases=database::load_patient_aliases(p,None)?;
    }else{a.patients.clear();a.patient_aliases.clear();}
    if matches!(page,Page::Catalogue|Page::Dossiers|Page::Production|Page::Prices|Page::Orders|Page::Dentists|Page::Home){a.catalog.catalogue=database::load_catalogue(p)?;}else{a.catalog.catalogue.clear();}
    a.registry_prostheses=if matches!(page,Page::Home|Page::Dossiers|Page::Orders|Page::Deliveries|Page::Production){database::registry_prostheses(p)?}else{Default::default()};
    a.inspected_step=None;a.inspected_history.clear();
    a.inspected_prostheses=if matches!(page,Page::Dossiers|Page::Orders|Page::Deliveries){match a.inspected_order{Some(id)=>database::load_prostheses(p,id)?,None=>vec![]}}else{vec![]};
    if page==Page::Production{
        a.production.prostheses=match a.production.order{Some(id)=>database::load_prostheses(p,id)?,None=>vec![]};
        a.production.history=match a.production.history_id{Some(id)=>database::load_history(p,id)?,None=>vec![]};
        a.production.assignments=match a.production.history_id{Some(id)=>database::load_assignments(p,id)?,None=>vec![]};
    }else{a.production.prostheses.clear();a.production.history.clear();a.production.assignments.clear();}
    a.production.cost_history=if role==Some(Role::Admin)&&matches!(page,Page::Dossiers|Page::Orders|Page::Production){database::historical_costs(p)?}else{vec![]};
    if page==Page::Production&&role==Some(Role::Admin)&&a.production.costing_id.is_some_and(|id|a.production.prostheses.iter().any(|p|p.id==id)){a.production.costing=database::recorded_cost(p,a.production.costing_id.unwrap())?;}else{a.production.reset_cost_workspace();}
    if matches!(page,Page::Personnel|Page::Accounts|Page::Production|Page::Dossiers|Page::Orders|Page::Settings|Page::Home)||a.account.as_ref().is_some_and(|u|u.personnel_id.is_some()){a.personnel=database::load_personnel(p)?;}else{a.personnel.clear();}
    a.resources=if role==Some(Role::Admin)&&matches!(page,Page::Personnel|Page::Production|Page::Stock){database::cost_resources(p)?}else{vec![]};
    a.staff_workload=if page==Page::Personnel&&role==Some(Role::Admin){database::staff_workload(p)?}else{vec![]};
    if page==Page::Stock||(page==Page::Home&&matches!(role,Some(Role::Admin|Role::Technician))){
        a.inventory.stock=database::stock_items(p)?;
        a.inventory.suppliers=if role==Some(Role::Admin){database::supplier_names(p)?}else{vec![]};
        a.inventory.supplier_records=if role==Some(Role::Admin)&&page==Page::Stock{database::stock_suppliers(p)?}else{vec![]};
        a.inventory.supplier_obligations=if role==Some(Role::Admin)&&page==Page::Stock{database::supplier_obligations(p)?}else{vec![]};
        if role==Some(Role::Admin)&&page==Page::Stock{
            let session=database::open_inventory_count(p)?;
            if let Some(session)=session{
                if a.inventory.count_session.as_ref().map(|old|old.id)!=Some(session.id){
                    a.inventory.count_lines=database::inventory_count_lines(p,session.id)?;a.inventory.count_session=Some(session);
                    a.inventory.count_values=a.inventory.count_lines.iter().map(|line|(line.id,line.counted.map(crate::validation::quantity_label).unwrap_or_default())).collect();
                    a.inventory.count_reason.clear();a.inventory.count_cancel_confirm=false;
                }else{a.inventory.count_lines=database::inventory_count_lines(p,session.id)?;}
            }else{
                a.inventory.count_session=None;a.inventory.count_lines.clear();a.inventory.count_values.clear();a.inventory.count_reason.clear();a.inventory.count_cancel_confirm=false;
            }
        }else{a.inventory.count_session=None;a.inventory.count_lines.clear();a.inventory.count_values.clear();a.inventory.count_reason.clear();a.inventory.count_cancel_confirm=false;}
        a.inventory.purchases=if role==Some(Role::Admin){match a.inventory.stock_lot{Some(id)=>database::stock_purchases(p,id)?,None=>vec![]}}else{vec![]};
        a.inventory.lots=match a.inventory.stock_item{Some(id)=>database::stock_lots(p,id)?,None=>vec![]};
        a.inventory.lot_uses=match a.inventory.stock_lot{Some(id)=>database::lot_uses(p,id)?,None=>vec![]};
        a.inventory.movements=match a.inventory.stock_lot{Some(id)=>database::stock_movements(p,id)?,None=>vec![]};
    }else{a.inventory.lot_uses.clear();a.inventory.stock.clear();a.inventory.lots.clear();a.inventory.movements.clear();a.inventory.suppliers.clear();a.inventory.supplier_records.clear();a.inventory.supplier_obligations.clear();a.inventory.purchases.clear();}
    if matches!(page,Page::Orders|Page::Invoices|Page::Payments)&&matches!(role,Some(Role::Admin|Role::Secretary)){
        a.billing.invoices=database::load_invoices(p)?;
        a.billing.issued_discount=match a.billing.invoice_id{Some(id)=>database::invoice_discount(p,id)?,None=>0};
        a.billing.invoice_lines=match a.billing.invoice_id{Some(id)=>database::invoice_details(p,id)?,None=>vec![]};
        a.billing.payments=match a.billing.invoice_id{Some(id)=>database::load_payments(p,id)?,None=>vec![]};
    }else{a.billing.invoices.clear();a.billing.invoice_lines.clear();a.billing.payments.clear();}
    a.billing.cheques=if matches!(role,Some(Role::Admin|Role::Secretary))&&matches!(page,Page::Home|Page::Payments){database::cheques(p)?}else{vec![]};
    a.billing.customer_balances=if matches!(role,Some(Role::Admin|Role::Secretary))&&matches!(page,Page::Dentists|Page::Invoices|Page::Payments){database::customer_balances(p)?}else{vec![]};
    a.billing.invoiced_order_ids=if matches!(page,Page::Dossiers|Page::Orders|Page::Production)&&matches!(role,Some(Role::Admin|Role::Secretary)){database::invoiced_order_ids(p)?}else{vec![]};
    a.billing.invoice_candidates=if matches!(page,Page::Home|Page::Invoices)&&matches!(role,Some(Role::Admin|Role::Secretary)){database::invoice_candidates(p)?}else{vec![]};
    // Never silently change a selected invoice group when a candidate disappears.
    if page!=Page::Invoices{a.billing.invoice_selection.clear();a.billing.invoice_order=None;a.billing.invoice_number.clear();a.billing.invoice_discount.clear();}
    else if a.billing.invoice_selection.iter().any(|id|!a.billing.invoice_candidates.iter().any(|c|c.order==*id&&c.blocker.is_none())){
        a.billing.invoice_selection.clear();a.billing.invoice_number.clear();a.billing.invoice_discount.clear();a.message="Sélection devenue indisponible : sélectionner de nouveau.".into();
    }
    a.billing.suggested_invoice_number=if page==Page::Invoices&&matches!(role,Some(Role::Admin|Role::Secretary)){database::next_invoice_number(p)?}else{String::new()};
    if matches!(page,Page::Home|Page::Agenda)&&matches!(role,Some(Role::Admin|Role::Secretary)){a.agenda=database::load_agenda(p)?;}else{a.agenda.clear();}
    if matches!(role,Some(Role::Admin|Role::Secretary))&&matches!(page,Page::Dossiers|Page::Orders|Page::Production|Page::Prices|Page::Catalogue|Page::Dentists){a.catalog.prices=database::client_prices(p)?;}else{a.catalog.prices.clear();}
    a.organization=database::lab_organization(p)?;
    if role==Some(Role::Admin){
        if page==Page::Home{a.issuer=database::invoice_identity(p)?;}
        if matches!(page,Page::Accounts|Page::Personnel){if let Some(u)=&a.account{a.accounts=auth::list(p,u.id).map_err(|_|rusqlite::Error::InvalidQuery)?;}}else{a.accounts.clear();}
        if page==Page::Audit{a.audit_entries=database::audit_entries(p)?;}else{a.audit_entries.clear();}
        if page==Page::Settings{a.daily_backup=database::daily_backup_enabled(p)?;a.issuer=database::invoice_identity(p)?;}
        if matches!(page,Page::Catalogue|Page::Prices|Page::Dentists){a.catalog.tariff_history=database::tariff_history(p)?;}else{a.catalog.tariff_history.clear();a.catalog.tariff_history_target=None;}
        if page==Page::Expenses{a.expenses=database::load_expenses(p)?;}else{a.expenses.clear();}
        if page==Page::Statistics{a.finance=database::finance(p,&a.finance_month)?;}else{a.finance=database::Finance::default();}
    }
    Ok(())
}
pub(crate) fn start() -> App {
    let mut a = App { path: database::database_path().ok(), ..App::default() };
    a.window_width=1024.0;
    (a.compact_nav,a.nav_expanded)=appearance::navigation(a.path.as_deref());
    a.update_dev=crate::updates::development_channel(a.path.as_deref());
    let (mode,accent)=appearance::preferences(a.path.as_deref());a.dark=appearance::is_dark(&mode);a.appearance_mode=mode;a.accent=accent;
    a.thermal=crate::thermal::load(a.path.as_deref());a.thermal_saved=a.thermal.clone();
    let result = match &a.path {
        Some(p) => database::initialize(p).map_err(|e|e.to_string()).and_then(|_|auth::needs_setup(p)).map(|setup|a.setup=setup),
        None => Err("Dossier LOCALAPPDATA introuvable".into()),
    };
    a.message = match result { Ok(()) => "Base locale prête.".into(), Err(e) => { a.path=None; format!("Erreur : {e}") } };
    if !a.setup {
        if let Some(p)=a.path.as_ref(){match crate::login_memory::load(p){
            Ok(items)=>{a.remembered_accounts=items;if let Some(i)=a.remembered_accounts.first(){a.selected_login=Some(i.id);a.login_name=i.username.clone();a.remember_login=true;}},
            Err(_)=>a.message="Comptes mémorisés indisponibles. Saisissez votre identifiant.".into(),
        }}
    }
    a
}
