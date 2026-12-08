use crate::{App,Message,Page,OrderFilter,auth::Role,database,migration,nav_icons};
use crate::app::permissions::page_allowed;
use crate::validation::quantity_label;
use iced::{Element,Length};
use iced::widget::{button,column,container,row,scrollable,text,text_input};
use super::components::*;

pub(crate) fn view(a: &App) -> Element<'_,Message> {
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
