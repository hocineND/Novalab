use iced::widget::container;
use crate::{App,Message,database};
use crate::validation::quantity_label;
use iced::{Length,widget::{Column,button,row,text,text_input}};
use super::super::components::*;

pub(crate) fn personnel<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){
        if a.preparation.kind.is_some(){return body.push(preparation_panel(a));}
        if !a.resource_editor.open{
            body=body.push(row![button("Contrats").style(theme::secondary).on_press(Message::Prepare(database::Preparation::Contract)),
                button("Préparer la paie").style(theme::secondary).on_press(Message::Prepare(database::Preparation::Month))].spacing(theme::SPACE));
        }
        body=body.push(crate::ui::controls::action(if a.resource_editor.open{"Retour au personnel"}else{"Ressources et coûts horaires"},"edit",a.dark,false).on_press(Message::ToggleResources));
        if a.resource_editor.open{return body.push(resource_panel(a));}
    }
    let unassigned=a.staff_workload.iter().find(|w|w.personnel_id.is_none()).map(|w|w.pending).unwrap_or(0);
    body=body.push(row![metric("À affecter",unassigned as usize),metric("Techniciens actifs",a.personnel.iter().filter(|p|p.active).count())].spacing(theme::SPACE));
    let entries:Vec<_>=a.personnel.iter().filter(|p|matches_query(&a.search,&[&p.name,&p.specialty])).collect();
    let available:Vec<String>=std::iter::once("Sans compte existant".to_string()).chain(a.accounts.iter().filter(|u|u.personnel_id.is_none()).map(|u|format!("{} · #{}",u.username,u.id))).collect();
    let selected=a.accounts.iter().find(|u|Some(u.id)==a.staff_account).map(|u|format!("{} · #{}",u.username,u.id)).unwrap_or_else(||"Sans compte existant".into());
    // None represents the custom choice, not a stored professional function.
    #[derive(Debug,Clone,PartialEq,Eq)]
    enum FunctionChoice{Named(String),Custom}
    impl std::fmt::Display for FunctionChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Self::Named(s)=>f.write_str(s),Self::Custom=>f.write_str("Autre…")}}}
    let mut functions:Vec<FunctionChoice>=database::merge_reference(&a.catalog.dental_references,database::STAFF_FUNCTION_CATEGORY,&[]).into_iter().map(FunctionChoice::Named).collect();
    functions.push(FunctionChoice::Custom);
    let selected_function=if a.staff_custom_function{Some(FunctionChoice::Custom)}else{functions.iter().find(|f|matches!(f,FunctionChoice::Named(s) if s==&a.staff_specialty)).cloned()};
    let mut function_field=column![crate::ui::controls::labelled("Fonction professionnelle",iced::widget::pick_list(functions,selected_function,|choice|Message::StaffFunctionChoice(match choice{FunctionChoice::Named(s)=>Some(s),FunctionChoice::Custom=>None})).placeholder("Choisir une fonction").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))].spacing(theme::FIELD_GAP);
    if a.staff_custom_function{function_field=function_field.push(crate::ui::controls::labelled("Préciser la fonction",crate::ui::controls::field("",&a.staff_specialty).on_input(Message::StaffSpecialty)));}
    body=body.push(management_panel(column![text("Nouveau membre de l’équipe").size(theme::HEADING),
        text("Personnel interne du laboratoire. Le compte utilisateur permet l’accès à Novalab ; il est facultatif.").size(theme::CAPTION),
        iced::widget::pick_list(available,Some(selected),|s:String|Message::StaffFromAccount(s.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()))).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown),
        crate::ui::controls::labelled("Nom complet",crate::ui::controls::field("",&a.staff_name).on_input(Message::StaffName)),
        function_field,
        crate::ui::controls::action("Ajouter le membre","add",a.dark,true).on_press_maybe((!a.staff_name.trim().is_empty()&&(!a.staff_custom_function||!a.staff_specialty.trim().is_empty())).then_some(Message::AddStaff))]))
        .push(crate::ui::controls::field("Rechercher un collaborateur",&a.search).on_input(Message::Search))
        .push(management_heading("Annuaire du laboratoire",entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucun collaborateur","Ajoutez un collaborateur ou modifiez la recherche."));}
    for p in entries{
        let linked=a.accounts.iter().find(|u|u.personnel_id==Some(p.id));
        let account_text=linked.map(|u|format!("Compte : {} · {}",u.username,u.role.label())).unwrap_or_else(||"Sans compte utilisateur".into());
        let choices:Vec<String>=a.accounts.iter().filter(|u|u.personnel_id.is_none()).map(|u|format!("{} · #{}",u.username,u.id)).collect();
        let person=p.id;
        let mut identity=column![text(&p.name).size(theme::BODY),text(account_text).size(theme::CAPTION),text(&p.specialty).size(theme::CAPTION),text(format!("{} en cours · {} en réception",a.staff_workload.iter().find(|w|w.personnel_id==Some(p.id)).map(|w|w.pending).unwrap_or(0),a.staff_workload.iter().find(|w|w.personnel_id==Some(p.id)).map(|w|w.reception).unwrap_or(0))).size(theme::CAPTION)].width(Length::Fill);
        if linked.is_none()&&!choices.is_empty(){identity=identity.push(iced::widget::pick_list(choices,None::<String>,move|s:String|Message::LinkPersonnel(s.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()).unwrap_or(0),person)).placeholder("Associer un compte existant").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown));}
        let expanded=a.expanded_registry==Some(p.id);
        let mut card=registry_header(row![crate::profession_icons::staff(&p.specialty,a.dark,40),column![text(&p.name).size(theme::BODY),text(&p.specialty).size(theme::CAPTION)].width(Length::Fill),management_status(if p.active{"Actif"}else{"Inactif"},if p.active{Tone::Success}else{Tone::Neutral})],expanded,a.dark,Some(Message::ToggleRegistry(p.id)));
        if expanded{card=card.push(iced::widget::rule::horizontal(1)).push(identity).push(button(if p.active{"Désactiver"}else{"Réactiver"}).style(theme::secondary).on_press(Message::StaffActive(p.id,!p.active)));}
        list=list.push(registry_panel(card));
    }
    body.push(management_panel(list))
}

fn resource_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{theme,controls::{self,ActionKind}};
    let e=&a.resource_editor;
    let mut form=column![text("Ressources et coûts horaires").size(theme::HEADING),
        text("Taux internes du laboratoire. Les révisions ne modifient pas les imputations passées.").size(theme::CAPTION)].spacing(theme::SPACE);
    for r in &a.resources{
        form=form.push(row![column![text(&r.name),text(format!("{} · {} · {}",if r.kind=="labour"{"Main-d’œuvre"}else{"Équipement"},r.hourly.map(|v|format!("{} / h",database::money(v,&a.money_mode))).unwrap_or_else(||"Taux non renseigné".into()),if r.active{"Actif"}else{"Inactif"})).size(theme::CAPTION)].width(Length::Fill),
            controls::action("Configurer","edit",a.dark,false).on_press_maybe((!e.dirty).then_some(Message::SelectResource(r.id)))].spacing(theme::SPACE));
    }
    form=form.push(iced::widget::rule::horizontal(1));
    if let Some(id)=e.selected{
        let active=a.resources.iter().find(|r|r.id==id).is_some_and(|r|r.active);
        form=form.push(text(format!("Taux horaire — {}",e.name)).size(theme::HEADING));
        let calculated=if e.kind=="labour"{"Budget annuel de main-d’œuvre"}else{"Coût complet de la machine"};
        let options=vec!["Taux manuel".to_owned(),calculated.to_owned()];
        let selected=if e.mode=="manual"{"Taux manuel".to_owned()}else{calculated.to_owned()};
        let kind=e.kind.clone();
        form=form.push(controls::labelled("Mode de calcul",pick_list(options,Some(selected),move|v:String|Message::ResourceMode(if v=="Taux manuel"{"manual".into()}else if kind=="labour"{"labour_budget".into()}else{"machine_budget".into()})).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
        let fields:&[(&str,&str,&str)]=match e.mode.as_str(){
            "labour_budget"=>&[("budget","Coût employeur annuel (DA)","Salaire brut et charges employeur"),("hours","Heures productives annuelles","Hors absences et temps non productif")],
            "machine_budget"=>&[("acquisition","Acquisition (DA)","Prix"),("residual","Valeur résiduelle (DA)","0 si aucune"),("life","Durée d’amortissement (mois)","Ex. 60"),("maintenance","Maintenance annuelle (DA)","0 si aucune"),("hours","Heures productives annuelles","Heures de fonctionnement"),("power","Puissance moyenne (W)","Ex. 1000"),("energy","Électricité (DA/kWh)","Tarif réel")],
            _=>&[("hourly","Coût horaire (DA/h)","Montant")],
        };
        for &(key,label,hint) in fields{form=form.push(controls::labelled(label,controls::field(hint,e.field(key)).on_input(move|v|Message::ResourceField(key.to_owned(),v))));}
        let rate=e.basis().as_ref().and_then(database::calculate_resource_rate);
        if let Some(rate)=rate{
            if e.mode=="machine_budget"{form=form.push(text(format!("Amortissement : {} / h · Entretien : {} / h · Énergie : {} / h",database::money(rate.depreciation,&a.money_mode),database::money(rate.maintenance,&a.money_mode),database::money(rate.energy,&a.money_mode))).size(theme::CAPTION));}
            form=form.push(text(format!("Coût horaire : {} / h",database::money(rate.hourly,&a.money_mode))).size(theme::HEADING));
        }
        form=form.push(controls::action_kind("Enregistrer le taux","save",a.dark,ActionKind::Primary).on_press_maybe((active&&e.dirty&&rate.is_some()).then_some(Message::SaveResourceRate)))
            .push(controls::action(if active{"Désactiver la ressource"}else{"Réactiver la ressource"},"edit",a.dark,false).on_press_maybe((!e.dirty).then_some(Message::ResourceActive(id,!active))));
    }else{
        form=form.push(text("Nouvelle ressource").size(theme::HEADING))
            .push(controls::labelled("Type",pick_list(vec!["Équipement","Main-d’œuvre"],Some(if e.kind=="labour"{"Main-d’œuvre"}else{"Équipement"}),|v|Message::ResourceKind(if v=="Main-d’œuvre"{"labour".into()}else{"machine".into()})).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
        if e.kind=="labour"{
            let people:Vec<String>=std::iter::once("Sans association".to_owned()).chain(a.personnel.iter().filter(|p|p.active&&!a.resources.iter().any(|r|r.personnel_id==Some(p.id))).map(|p|format!("{} · #{}",p.name,p.id))).collect();
            let selected=a.personnel.iter().find(|p|Some(p.id)==e.person).map(|p|format!("{} · #{}",p.name,p.id)).unwrap_or_else(||"Sans association".into());
            form=form.push(controls::labelled("Collaborateur (facultatif)",pick_list(people,Some(selected),|v:String|Message::ResourcePerson(v.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()))).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
        }
        form=form.push(controls::labelled("Nom de la ressource",controls::field("Ex. Fraiseuse CFAO",&e.name).on_input(Message::ResourceName)))
            .push(controls::action_kind("Créer la ressource","add",a.dark,ActionKind::Primary).on_press_maybe((!e.name.trim().is_empty()).then_some(Message::CreateResource)));
    }
    form=form.push(controls::action(if e.dirty{"Annuler les modifications"}else{"Nouvelle ressource"},"close",a.dark,false).on_press(Message::CancelResourceEdit));
    management_panel(form)
}

pub(crate) fn stock<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container,pick_list};
    use super::super::{theme::{self,Tone},controls::{self,ActionKind}};
    use crate::app::StockFilter;
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    use crate::app::StockTab;
    let stock=&a.inventory.stock;
    if a.stock_tab==StockTab::Suppliers&&admin{
        body=body.push(controls::action(if a.inventory.suppliers_open{"Fermer les fiches"}else{"Gérer les fournisseurs"},"users",a.dark,false).on_press(Message::ToggleSuppliers));
        if !a.inventory.suppliers_open{
        if a.inventory.suppliers.is_empty(){return body.push(controls::empty_state("Aucun fournisseur","Les fournisseurs saisis lors d’une réception apparaîtront ici."));}
        for name in &a.inventory.suppliers{body=body.push(management_panel(column![text(name).size(theme::BODY)]));}
        return body;
        }
    }else{
    let low=stock.iter().filter(|i|i.balance>0&&i.balance<=i.threshold).count();
    let empty=stock.iter().filter(|i|i.balance==0).count();
    let expiry=stock.iter().filter(|i|i.expiring_lots>0||i.expired_lots>0).count();
    body=body.push(column![text(format!("{} matériaux · {} stock(s) bas · {} rupture(s)",stock.len(),low,empty)).size(theme::HEADING),
        text(format!("{expiry} article(s) avec des lots expirés ou à échéance sous 30 jours.")).size(theme::CAPTION)].spacing(4));
    let mut toolbar=row![crate::nav_icons::icon("search",a.dark,false),controls::field("Matériau, fabricant ou unité…",&a.search).on_input(Message::Search).width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    if a.stock_tab==StockTab::Receipts&&a.inventory.count_session.is_none()&&admin&&!a.inventory.scan_open{body=body.push(controls::action_kind("Réceptionner un achat","barcode",a.dark,ActionKind::Primary).on_press(Message::ToggleStockScan)).push(text("Sélectionnez un article puis un lot pour consulter ses achats enregistrés.").size(theme::CAPTION));}
    if matches!(a.stock_tab,StockTab::Lots|StockTab::Movements){body=body.push(text("Sélectionnez un article, puis un lot pour consulter sa traçabilité et ses mouvements.").size(theme::CAPTION));}
    if admin&&a.inventory.count_session.is_none(){toolbar=toolbar.push(controls::icon_action("Scanner un matériau","barcode",a.dark,Some(Message::ToggleStockScan))).push(controls::icon_action("Créer un article","add",a.dark,Some(Message::ToggleStockCreate))).push(controls::action("Fournisseurs","users",a.dark,false).on_press(Message::ToggleSuppliers));if !a.inventory.recipe.open&&!a.inventory.scan_open&&!a.inventory.create_item_open&&!a.plan_editor.open{toolbar=toolbar.push(controls::action("Inventaire physique","stock",a.dark,false).on_press(Message::StartInventoryCount));}}
    if admin&&a.plan_editor.open{return body.push(controls::action("Retour au stock","close",a.dark,false).on_press(Message::ToggleProductionPlan)).push(production_plan_panel(a));}
    if admin&&a.stock_tab==StockTab::Products&&!a.inventory.recipe.open&&!a.inventory.scan_open&&!a.inventory.create_item_open{body=body.push(controls::action("Modèles de production et charges","edit",a.dark,false).on_press(Message::ToggleProductionPlan));}
    if admin&&(a.stock_tab==StockTab::Products||a.inventory.recipe.open){body=body.push(controls::action(if a.inventory.recipe.open{"Fermer les modèles"}else{"Modèles de consommation"},"edit",a.dark,false).on_press(Message::ToggleRecipe));}
    if admin&&a.inventory.recipe.open{return body.push(recipe_panel(a));}
    body=body.push(toolbar);
    if admin&&a.inventory.count_session.is_some(){return body.push(inventory_count_panel(a));}
    }
    if admin&&a.inventory.suppliers_open{
        let i=&a.inventory;
        let choices:Vec<String>=i.supplier_records.iter().map(|s|format!("{} · #{}",s.name,s.id)).collect();
        let selected=i.supplier_id.and_then(|id|i.supplier_records.iter().find(|s|s.id==id).map(|s|format!("{} · #{}",s.name,s.id)));
        let mut supplier=column![row![text("Fournisseurs").size(theme::HEADING).width(Length::Fill),controls::action("Factures et règlements","payments",a.dark,false).on_press(Message::ToggleSupplierObligations),controls::action("Nouveau fournisseur","add",a.dark,false).on_press(Message::NewSupplier)].spacing(theme::SPACE).align_y(iced::Alignment::Center),
            text("Les fiches complètent les coordonnées sans modifier les noms ni l’historique des achats. Une référence légale n’est enregistrée que si elle est fournie par le fournisseur.").size(theme::CAPTION),
            controls::labelled("Fiche existante",pick_list(choices,selected,|v:String|Message::SelectSupplier(v.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()).unwrap_or(0))).placeholder("Choisir un fournisseur").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))].spacing(theme::SPACE);
        if i.supplier_id.is_none(){supplier=supplier.push(controls::labelled("Nom du fournisseur",controls::field("Nom indiqué sur ses documents",&i.supplier_name).on_input(Message::SupplierName)));}
        else if !i.supplier_name.is_empty(){supplier=supplier.push(text(&i.supplier_name).size(theme::BODY));}
        supplier=supplier.push(controls::labelled("Contact",controls::field("Nom de la personne (facultatif)",&i.supplier_contact).on_input(Message::SupplierContact)))
            .push(controls::labelled("Téléphone",controls::field("Téléphone fourni par le fournisseur",&i.supplier_phone).on_input(Message::SupplierPhone)))
            .push(controls::labelled("E-mail",controls::field("Adresse communiquée",&i.supplier_email).on_input(Message::SupplierEmail)))
            .push(controls::labelled("Adresse",controls::field("Adresse communiquée",&i.supplier_address).on_input(Message::SupplierAddress)))
            .push(controls::labelled("Identifiant légal ou fiscal (facultatif)",controls::field("Copié depuis un document vérifié",&i.supplier_registration).on_input(Message::SupplierRegistration)))
            .push(controls::labelled("Notes internes",controls::field("Conditions ou précisions utiles",&i.supplier_notes).on_input(Message::SupplierNotes)))
            .push(row![controls::action_kind("Enregistrer la fiche","save",a.dark,ActionKind::Primary).on_press_maybe((!i.supplier_name.trim().is_empty()).then_some(Message::SaveSupplier)),controls::action("Fermer","close",a.dark,false).on_press(Message::CancelSupplier)].spacing(theme::SPACE));
        body=body.push(management_panel(supplier));
        if i.supplier_obligations_open{
            let obligation_choices:Vec<String>=i.supplier_records.iter().map(|s|format!("{} · #{}",s.name,s.id)).collect();
            let selected_supplier=i.obligation_supplier.and_then(|id|i.supplier_records.iter().find(|s|s.id==id).map(|s|format!("{} · #{}",s.name,s.id)));
            let mut obligation_filters=vec!["Tous les fournisseurs".to_owned()];obligation_filters.extend(obligation_choices.iter().cloned());
            let selected_filter=i.supplier_obligation_filter.and_then(|id|i.supplier_records.iter().find(|s|s.id==id).map(|s|format!("{} · #{}",s.name,s.id))).unwrap_or_else(||"Tous les fournisseurs".to_owned());
            let total=database::parse_price(&i.obligation_total);
            let obligation_valid=i.obligation_supplier.is_some()&&!i.obligation_reference.trim().is_empty()&&!i.obligation_issued_on.is_empty()&&crate::date_valid(&i.obligation_issued_on)&&crate::date_valid(&i.obligation_due_on)&&total.is_some_and(|n|n>0)&&(i.obligation_due_on.is_empty()||i.obligation_due_on>=i.obligation_issued_on);
            let mut finance=column![text("Pièces fournisseur et règlements").size(theme::HEADING),
                text("Saisissez une pièce que vous avez réellement reçue. Cette obligation, ses règlements et les réceptions de stock restent des écritures distinctes ; aucun stock ni dépense n’est modifié ici. Suivi interne : aucun calcul de taxe ni document fiscal certifié.").size(theme::CAPTION),
                row![crate::ui::controls::action("Exporter le registre CSV","download",a.dark,false).on_press(Message::ExportSupplierFinanceCsv),text("Toutes les pièces et tous les règlements, y compris les corrections. Export interne, non fiscal.").size(theme::CAPTION)].spacing(theme::SPACE),
                crate::ui::controls::labelled("Afficher les pièces de",pick_list(obligation_filters,Some(selected_filter),|v:String|Message::FilterSupplierObligations(v.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()))).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)),
                crate::ui::controls::labelled("Fournisseur",pick_list(obligation_choices,selected_supplier,|v:String|Message::ObligationSupplier(v.rsplit_once(" · #").and_then(|(_,id)|id.parse().ok()).unwrap_or(0))).placeholder("Choisir un fournisseur").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)),
                crate::ui::controls::labelled("Référence de la pièce",crate::ui::controls::field("Référence exacte du document fournisseur",&i.obligation_reference).on_input(Message::ObligationReference)),
                row![crate::ui::controls::labelled("Date de la pièce (AAAA-MM-JJ)",crate::ui::controls::field("",&i.obligation_issued_on).on_input(Message::ObligationIssued)),crate::ui::controls::labelled("Échéance (facultative)",crate::ui::controls::field("AAAA-MM-JJ",&i.obligation_due_on).on_input(Message::ObligationDue))].spacing(theme::SPACE),
                crate::ui::controls::labelled("Montant total (DA)",crate::ui::controls::field("Montant indiqué sur la pièce",&i.obligation_total).on_input(Message::ObligationTotal)),
                crate::ui::controls::labelled("Note interne (facultative)",crate::ui::controls::field("",&i.obligation_note).on_input(Message::ObligationNote)),
                row![crate::ui::controls::action_kind("Enregistrer l’obligation","add",a.dark,ActionKind::Primary).on_press_maybe(obligation_valid.then_some(Message::SaveSupplierObligation)),crate::ui::controls::action("Effacer la saisie","close",a.dark,false).on_press(Message::CancelSupplierObligationDraft)].spacing(theme::SPACE),
                text("Suivi des pièces").size(theme::HEADING)];
            if i.supplier_payment_id.is_some(){
                let payment_valid=database::parse_price(&i.supplier_payment_amount).is_some_and(|n|n>0)&&!i.supplier_payment_date.is_empty()&&crate::date_valid(&i.supplier_payment_date);
                finance=finance.push(management_panel(column![text("Enregistrer un règlement fournisseur").size(theme::HEADING),
                    crate::ui::controls::labelled("Montant (DA)",crate::ui::controls::field("Paiement total ou partiel",&i.supplier_payment_amount).on_input(Message::SupplierPaymentAmount)),
                    row![crate::ui::controls::labelled("Date réelle (AAAA-MM-JJ)",crate::ui::controls::field("",&i.supplier_payment_date).on_input(Message::SupplierPaymentDate)),crate::ui::controls::labelled("Mode",pick_list(database::PAYMENT_METHODS.to_vec(),Some(i.supplier_payment_method.as_str()),|v|Message::SupplierPaymentMethod(v.into())).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))].spacing(theme::SPACE),
                    crate::ui::controls::labelled("Numéro de chèque ou référence de transaction",crate::ui::controls::field("Numéro obligatoire pour un chèque",&i.supplier_payment_reference).on_input(Message::SupplierPaymentReference)),
                    row![crate::ui::controls::action_kind("Enregistrer le règlement","save",a.dark,ActionKind::Primary).on_press_maybe(payment_valid.then_some(Message::RecordSupplierPayment)),crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelSupplierPayment)].spacing(theme::SPACE)]));
            }
            if i.supplier_void_payment.is_some()||i.supplier_void_obligation.is_some(){
                finance=finance.push(management_panel(column![text("Confirmer une correction fournisseur").size(theme::HEADING),text("L’écriture d’origine sera conservée et marquée comme annulée. Indiquez le motif.").size(theme::CAPTION),crate::ui::controls::labelled("Motif",crate::ui::controls::field("",&i.supplier_void_reason).on_input(Message::SupplierVoidReason)),row![crate::ui::controls::action_kind("Confirmer la correction","close",a.dark,ActionKind::Destructive).on_press_maybe((!i.supplier_void_reason.trim().is_empty()).then_some(Message::ConfirmSupplierVoid)),crate::ui::controls::action("Retour","back",a.dark,false).on_press(Message::CancelSupplierVoid)].spacing(theme::SPACE)]));
            }
            let visible_obligations:Vec<_>=i.supplier_obligations.iter().filter(|o|i.supplier_obligation_filter.map_or(true,|id|o.supplier_id==id)).collect();
            if visible_obligations.is_empty(){finance=finance.push(crate::ui::controls::empty_state("Aucune pièce fournisseur",if i.supplier_obligation_filter.is_some(){"Aucune pièce n’est enregistrée pour ce fournisseur."}else{"Les pièces enregistrées apparaîtront ici."}));}
            for o in visible_obligations{
                let status=if o.voided{"Annulée"}else if o.balance==0{"Réglée"}else if o.overdue&&o.settled>0{"En retard · partiellement réglée"}else if o.overdue{"En retard"}else if o.settled>0{"Partiellement réglée"}else{"À régler"};
                let due=if o.due_on.is_empty(){"non indiquée".to_owned()}else{o.due_on.clone()};
                let amounts=if o.voided{format!("Pièce annulée · montant d’origine {}",database::money(o.total,&a.money_mode))}else{format!("Total {} · réglé {} · reste {}",database::money(o.total,&a.money_mode),database::money(o.settled,&a.money_mode),database::money(o.balance,&a.money_mode))};
                let mut card=column![row![column![text(format!("{} · {}",o.supplier,o.reference)).size(theme::BODY),text(format!("Pièce du {} · échéance : {} · {}",o.issued_on,due,status)).size(theme::CAPTION)].width(Length::Fill),text(amounts)].spacing(theme::SPACE)];
                if !o.voided&&o.balance>0{card=card.push(row![crate::ui::controls::action("Enregistrer un règlement","payments",a.dark,false).on_press(Message::OpenSupplierPayment(o.id)),crate::ui::controls::action("Annuler la pièce…","close",a.dark,false).on_press_maybe((o.settled==0).then_some(Message::RequestVoidSupplierObligation(o.id)))].spacing(theme::SPACE));}
                for payment in &o.payments{
                    card=card.push(row![text(format!("{} · {} · {}{}",database::money(payment.amount,&a.money_mode),payment.paid_on,payment.method,if payment.reference.is_empty(){String::new()}else{format!(" · {}",payment.reference)})).size(theme::CAPTION).width(Length::Fill),text(if payment.voided{"Annulé"}else{"Enregistré"}).size(theme::CAPTION),crate::ui::controls::icon_action("Corriger ce règlement","close",a.dark,(!payment.voided).then_some(Message::RequestVoidSupplierSettlement(payment.id)))].spacing(theme::SPACE));
                }
                finance=finance.push(management_panel(card));
            }
            body=body.push(management_panel(finance));
        }
    }
    if admin&&a.stock_tab==StockTab::Suppliers{return body;}
    body=body.push(controls::labelled("État du stock",pick_list(vec![StockFilter::All,StockFilter::Low,StockFilter::Empty,StockFilter::Expiring,StockFilter::Expired],Some(a.inventory.filter),Message::StockFilter).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
    if admin&&a.inventory.scan_open{body=body.push(stock_receipt(a));}
    if admin&&a.inventory.create_item_open{
        body=body.push(management_panel(column![text("Créer un article").size(theme::HEADING),
            guided_product(a,false),
            controls::labelled("Seuil d’alerte",controls::field("Ex. 2,500",&a.inventory.stock_threshold).on_input(Message::StockThreshold)),
            text("Inventaire actuel (facultatif)").size(theme::HEADING),
            text("Comptez ce que vous avez réellement. Laissez vide pour créer l’article sans stock. Un lot est nécessaire si vous saisissez une quantité.").size(theme::CAPTION),
            controls::labelled("Quantité actuelle (dans l’unité choisie)",controls::field("Ex. 500 g ou 3 cartes",&a.inventory.initial_quantity).on_input(Message::InitialStockQuantity)),
            controls::labelled("Numéro de lot ou repère d’inventaire",controls::field("Inscrit sur l’emballage ou repère local",&a.inventory.initial_batch).on_input(Message::InitialStockBatch)),
            controls::labelled("Expiration (facultatif)",controls::field("AAAA-MM-JJ",&a.inventory.initial_expiry).on_input(Message::InitialStockExpiry)),
            controls::action_kind("Enregistrer l’article et le stock","add",a.dark,ActionKind::Primary).on_press_maybe((!a.inventory.stock_name.trim().is_empty()&&database::family(&a.inventory.product.family).is_some_and(|f|f.units.contains(&a.inventory.stock_unit.as_str()))&&crate::quantity(&a.inventory.stock_threshold).is_some()&&(a.inventory.initial_quantity.trim().is_empty()||crate::quantity(&a.inventory.initial_quantity).is_some_and(|n|n>0)&&!a.inventory.initial_batch.trim().is_empty()&&crate::date_valid(&a.inventory.initial_expiry))).then_some(Message::AddStockItem)),
            controls::action("Annuler","close",a.dark,false).on_press(Message::ToggleStockCreate)]));
    }
    let mut entries:Vec<_>=stock.iter().filter(|i|{
        Some(i.id)==a.inventory.stock_item||(matches_query(&a.search,&[&i.name,&i.unit,&i.manufacturer])&&match a.inventory.filter{
            StockFilter::All=>true,StockFilter::Low=>i.balance>0&&i.balance<=i.threshold,StockFilter::Empty=>i.balance==0,StockFilter::Expiring=>i.expiring_lots>0,StockFilter::Expired=>i.expired_lots>0,
        })
    }).collect();
    entries.sort_by_key(|i|(i.balance!=0,i.balance>i.threshold,i.expired_lots==0,i.expiring_lots==0));
    if entries.is_empty(){
        if stock.is_empty()&&a.search.trim().is_empty()&&a.inventory.filter==StockFilter::All{
            return body.push(stock_starter(a));
        }
        return body.push(controls::empty_state("Aucun matériau correspondant","Modifiez votre recherche ou le filtre."));
    }
    let (entries,total)=crate::ui::controls::record_window(entries,a.list_extra,|item|Some(item.id)==a.inventory.stock_item);
    let shown=entries.len();
    for i in entries{
        let expanded=a.inventory.stock_item==Some(i.id);
        let (status,tone)=if i.balance==0{("Rupture",Tone::Danger)}else if i.balance<=i.threshold{("Stock bas",Tone::Warning)}else{("Disponible",Tone::Success)};
        let mut labels=column![text(&i.name).size(theme::HEADING),text(format!("{} {} disponibles · seuil {}",quantity_label(i.balance),i.unit,quantity_label(i.threshold))).size(theme::CAPTION)].spacing(3).width(Length::Fill);
        if !i.manufacturer.is_empty(){labels=labels.push(text(&i.manufacturer).size(theme::CAPTION));}
        labels=labels.push(text(i.family.as_deref().and_then(database::family).map(|f|f.label).unwrap_or("Article non classé")).size(theme::CAPTION));
        let mut card=registry_header(row![crate::material_icons::icon(&i.name,a.dark,44),labels,management_status(status,tone)],expanded,a.dark,Some(if expanded{Message::CloseStockDetail}else{Message::SelectStockItem(i.id)}));
        if i.expired_lots>0{card=card.push(management_status(format!("{} lot(s) expiré(s)",i.expired_lots),Tone::Danger));}
        if i.expiring_lots>0{card=card.push(management_status(format!("{} lot(s) à échéance sous 30 jours",i.expiring_lots),Tone::Warning));}
        if expanded{card=card.push(stock_detail(a,column![].spacing(theme::SPACE)));}
        body=body.push(container(card).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

fn stock_starter(a:&App)->iced::Element<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls};
    let mut start=column![
        text("Préparer le stock du laboratoire").size(theme::HEADING),
        text("Choisissez les gammes réellement utilisées. Ces références du catalogue sont des exemples à vérifier sur l’emballage ; aucun article ni aucune quantité n’est créé sans validation.").size(theme::CAPTION),
    ].spacing(theme::SPACE);
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    for key in ["silky-rock","geo-classic","vivodent-dcl","palapress","elite-double32","katana-yml","emax-cad","vita-vm9","wiron99","formlabs-denture"]{
        if let Some(t)=crate::product_templates::get(key){
            let label=database::family(t.family).map(|f|f.label).unwrap_or("Matériau");
            let mut item=row![crate::material_icons::icon(t.name,a.dark,32),column![text(t.name).size(theme::BODY),text(format!("{} · {}",label,t.brand)).size(theme::CAPTION)].width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
            if admin{item=item.push(controls::action("Préparer l’article","add",a.dark,false).on_press(Message::StartStockTemplate(key.into())));}
            start=start.push(container(item).style(theme::panel).padding(theme::SPACE).width(Length::Fill));
        }
    }
    start.into()
}

fn inventory_count_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    let Some(session)=a.inventory.count_session.as_ref() else{return column![].into();};
    let mut panel=column![text("Inventaire physique en cours").size(theme::HEADING),
        text(format!("Session #{} · démarrée le {}",session.id,session.started)).size(theme::CAPTION),
        text("Comptez chaque lot dans son unité de stock. Enregistrer le comptage ne change rien au stock ; seuls les écarts confirmés créent des mouvements traçables.").size(theme::CAPTION)].spacing(theme::SPACE);
    let mut complete=!a.inventory.count_lines.is_empty();
    for line in &a.inventory.count_lines{
        let value=a.inventory.count_values.get(&line.id).map(String::as_str).unwrap_or("");
        let parsed=if value.trim().is_empty(){None}else{crate::quantity(value)};
        if parsed.is_none_or(|n|n<0||n.checked_sub(line.expected).is_none()){complete=false;}
        let detail=format!("Lot {} · {} · Attendu : {} {}",line.batch,if line.expiry.is_empty(){"expiration non renseignée"}else{&line.expiry},quantity_label(line.expected),line.unit);
        let line_id=line.id;
        let mut line_row=row![column![text(&line.item).size(theme::BODY),text(detail).size(theme::CAPTION)].spacing(3).width(Length::Fill),
            controls::labelled("Compté",controls::field("Quantité réelle",value).on_input(move|v|Message::InventoryCountQuantity(line_id,v)))].spacing(theme::SPACE);
        if let Some(counted)=parsed{
            if let Some(delta)=counted.checked_sub(line.expected){line_row=line_row.push(text(format!("Écart : {}{} {}",if delta>=0{"+"}else{""},quantity_label(delta),line.unit)).size(theme::CAPTION));}
        }
        panel=panel.push(management_row(line_row));
    }
    panel=panel.push(controls::labelled("Motif de l’inventaire",controls::field("Ex. contrôle périodique ou correction après comptage",&a.inventory.count_reason).on_input(Message::InventoryCountReason)))
        .push(row![controls::action("Enregistrer le comptage","save",a.dark,false).on_press(Message::SaveInventoryCount),
            controls::action_kind("Confirmer les écarts","check",a.dark,ActionKind::Primary).on_press_maybe((complete&&!a.inventory.count_reason.trim().is_empty()).then_some(Message::ConfirmInventoryCount))].spacing(theme::SPACE));
    if a.inventory.count_cancel_confirm{
        panel=panel.push(text("Annuler cette session abandonne ses comptages ; aucun ajustement de stock ne sera créé.").size(theme::CAPTION))
            .push(row![controls::action_kind("Confirmer l’annulation","trash",a.dark,ActionKind::Secondary).on_press(Message::CancelInventoryCount),controls::action("Continuer l’inventaire","close",a.dark,false).on_press(Message::KeepInventoryCount)].spacing(theme::SPACE));
    }else{panel=panel.push(controls::action("Annuler la session…","close",a.dark,false).on_press(Message::RequestCancelInventoryCount));}
    management_panel(panel)
}

fn production_plan_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list,checkbox};
    use super::super::{theme,controls::{self,ActionKind}};
    let e=&a.plan_editor;
    let fmt=|v:Option<i64>|v.map(|n|database::money(n,&a.money_mode)).unwrap_or_else(||"Non renseigné".into());
    let mut form=column![text("Modèles de production et charges").size(theme::HEADING),
        text("Configurez les durées prévisionnelles et le coût indirect. Les prescriptions déjà confirmées conservent leurs estimations.").size(theme::CAPTION)].spacing(theme::SPACE);
    let mut overhead=column![text("Charges indirectes annuelles").size(theme::HEADING),
        text("Loyer, administration et autres charges non déjà imputées aux matières, aux salaires ou aux machines. Ne comptez pas deux fois l’électricité, l’entretien ou l’amortissement.").size(theme::CAPTION),
        controls::labelled("Budget annuel (DA)",controls::field("Total des charges indirectes",&e.annual).on_input(Message::OverheadAnnual)),
        controls::labelled("Capacité annuelle d’allocation (heures)",controls::field("Heures productives du laboratoire",&e.hours).on_input(Message::OverheadHours))].spacing(theme::FIELD_GAP);
    let hourly=e.overhead_input().and_then(|(annual,minutes)|database::proportional_cost(annual,60,minutes));
    overhead=overhead.push(text(format!("Taux : {} / h",fmt(hourly))).size(theme::BODY));
    if let Some(rate)=&e.overhead{overhead=overhead.push(text(format!("Taux enregistré : {} / h · révision {}",fmt(Some(rate.hourly)),rate.id)).size(theme::CAPTION));}
    overhead=overhead.push(row![controls::action_kind("Enregistrer le taux","save",a.dark,ActionKind::Primary).on_press_maybe((e.overhead_dirty&&hourly.is_some()).then_some(Message::SaveOverheadRate)),
        controls::action("Annuler","close",a.dark,false).on_press_maybe(e.overhead_dirty.then_some(Message::CancelOverheadRate))].spacing(theme::SPACE));
    form=form.push(management_panel(overhead));
    if !e.loaded{
        let kinds=database::merge_reference(&a.catalog.dental_references,"Type de restauration",crate::dental_catalogue::TYPES);
        let materials=database::merge_reference(&a.catalog.dental_references,"Matériau",crate::dental_catalogue::MATERIALS);
        let methods:Vec<String>=std::iter::once("Non spécifié".to_owned()).chain(crate::dental_catalogue::METHODS.iter().map(|s|s.to_string())).collect();
        form=form.push(controls::labelled("Type de restauration",pick_list(kinds,(!e.kind.is_empty()).then(||e.kind.clone()),Message::PlanKind).placeholder("Choisir").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::labelled("Matériau principal",pick_list(materials,(!e.material.is_empty()).then(||e.material.clone()),Message::PlanMaterial).placeholder("Choisir").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::labelled("Procédé",pick_list(methods,Some(if e.method.is_empty(){"Non spécifié".into()}else{e.method.clone()}),|v:String|Message::PlanMethod(if v=="Non spécifié"{String::new()}else{v})).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::action_kind("Ouvrir le modèle","open",a.dark,ActionKind::Primary).on_press_maybe((!e.kind.is_empty()&&!e.material.is_empty()).then_some(Message::LoadProductionPlan)));
        return management_panel(form);
    }
    form=form.push(text(format!("{} · {} · {}",e.kind,e.material,if e.method.is_empty(){"Non spécifié"}else{&e.method})).size(theme::HEADING))
        .push(text(e.revision.map(|id|format!("Révision {id}")).unwrap_or_else(||"Nouveau modèle".into())).size(theme::CAPTION));
    for (i,line) in e.rows.iter().enumerate(){
        let name=a.resources.iter().find(|r|r.id==line.resource).map(|r|format!("{} · {} / h{}",r.name,fmt(r.hourly),if r.active{""}else{" · Inactif"})).unwrap_or_else(||"Ressource indisponible".into());
        form=form.push(management_panel(column![row![text(name).width(Length::Fill),controls::icon_action("Retirer la ressource","trash",a.dark,Some(Message::PlanRemove(i)))].spacing(theme::SPACE),
            controls::labelled("Minutes fixes par prothèse",controls::field("0",&line.fixed).on_input(move|v|Message::PlanTime(i,false,v))),
            controls::labelled("Minutes par élément",controls::field("0",&line.element).on_input(move|v|Message::PlanTime(i,true,v)))].spacing(theme::FIELD_GAP)));
    }
    #[derive(Debug,Clone,PartialEq,Eq)]struct Choice(i64,String);
    impl std::fmt::Display for Choice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.1)}}
    let choices:Vec<_>=a.resources.iter().filter(|r|r.active&&!e.rows.iter().any(|x|x.resource==r.id)).map(|r|Choice(r.id,format!("{} · {}",if r.kind=="labour"{"Main-d’œuvre"}else{"Machine"},r.name))).collect();
    form=form.push(pick_list(choices,None::<Choice>,|c:Choice|Message::PlanAdd(c.0)).placeholder("Ajouter une ressource").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown));
    form=form.push(text("Composantes renseignées").size(theme::HEADING))
        .push(text("Cocher signifie que toutes les ressources de cette catégorie sont prévues, ou qu’aucune n’est nécessaire. Sinon le coût reste inconnu.").size(theme::CAPTION))
        .push(checkbox(e.labour_complete).label("Main-d’œuvre complète").on_toggle(|v|Message::PlanComplete("labour".into(),v)))
        .push(checkbox(e.machine_complete).label("Machines complètes").on_toggle(|v|Message::PlanComplete("machine".into(),v)))
        .push(checkbox(e.overhead_complete).label("Charges indirectes complètes").on_toggle(|v|Message::PlanComplete("overhead".into(),v)))
        .push(controls::labelled("Minutes d’allocation fixes",controls::field("0",&e.overhead_fixed).on_input(|v|Message::PlanOverheadTime(false,v))))
        .push(controls::labelled("Minutes d’allocation par élément",controls::field("0",&e.overhead_element).on_input(|v|Message::PlanOverheadTime(true,v))))
        .push(text("La base d’allocation est définie par le laboratoire ; elle n’est pas la somme automatique des temps machine et personnel.").size(theme::CAPTION))
        .push(iced::widget::rule::horizontal(1))
        .push(controls::labelled("Nombre d’éléments pour la simulation",controls::field("1–32",&e.elements).on_input(Message::PlanElements)))
        .push(controls::action("Calculer l’aperçu","check",a.dark,false).on_press_maybe((e.draft().is_some()&&!e.overhead_dirty).then_some(Message::PreviewProductionPlan)));
    if let Some(preview)=&e.preview{match preview{
        Err(err)=>form=form.push(controls::feedback(err.clone(),controls::FeedbackKind::Error,a.dark)),
        Ok(est)=>{
            for (name,value) in [("Matières",est.material),("Main-d’œuvre",est.labour),("Machines",est.machine),("Charges indirectes",est.overhead)]{form=form.push(text(format!("{name} : {}",fmt(value))));}
            form=form.push(text(format!("Coût complet : {}",fmt(est.total()))).size(theme::HEADING));
            if est.total().is_none(){form=form.push(text(format!("Sous-total connu : {} — incomplet",fmt(est.known_subtotal()))).size(theme::CAPTION));}
            for line in &est.lines{form=form.push(text(format!("{} · {} min · {}",line.name,line.minutes,fmt(line.amount))).size(theme::CAPTION));}
        }
    }}
    form=form.push(controls::save_actions(a.dark,Some((if e.dirty{"Annuler les modifications"}else{"Changer de modèle"},Some(Message::CancelProductionPlan))),"Enregistrer le modèle",(e.dirty&&e.draft().is_some()).then_some(Message::SaveProductionPlan)));
    management_panel(form)
}

fn recipe_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{theme,controls::{self,ActionKind}};
    let r=&a.inventory.recipe;
    let mut form=column![text("Modèles de consommation").size(theme::HEADING),text("Définissez les quantités habituelles du laboratoire. Aucun stock n’est réservé ni consommé.").size(theme::CAPTION)].spacing(theme::SPACE);
    if !r.loaded{
        let kinds=database::merge_reference(&a.catalog.dental_references,"Type de restauration",crate::dental_catalogue::TYPES);
        let materials=database::merge_reference(&a.catalog.dental_references,"Matériau",crate::dental_catalogue::MATERIALS);
        let methods:Vec<String>=std::iter::once("Non spécifié".to_owned()).chain(crate::dental_catalogue::METHODS.iter().map(|s|s.to_string())).collect();
        form=form.push(controls::labelled("Type de restauration",pick_list(kinds,(!r.kind.is_empty()).then(||r.kind.clone()),Message::RecipeKind).placeholder("Choisir").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::labelled("Matériau principal",pick_list(materials,(!r.material.is_empty()).then(||r.material.clone()),Message::RecipeMaterial).placeholder("Choisir").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::labelled("Procédé de fabrication",pick_list(methods,Some(if r.method.is_empty(){"Non spécifié".into()}else{r.method.clone()}),|v:String|Message::RecipeMethod(if v=="Non spécifié"{String::new()}else{v})).width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::action_kind("Ouvrir le modèle","open",a.dark,ActionKind::Primary).on_press_maybe((!r.kind.is_empty()&&!r.material.is_empty()).then_some(Message::LoadRecipe)));
    }else{
        form=form.push(text(format!("{} · {} · {}",r.kind,r.material,if r.method.is_empty(){"Non spécifié"}else{&r.method})).size(theme::HEADING))
            .push(text(r.revision.map(|id|format!("Révision {id}")).unwrap_or_else(||"Nouveau modèle".into())).size(theme::CAPTION));
        for (index,line) in r.rows.iter().enumerate(){
            let item=a.inventory.stock.iter().find(|i|i.id==line.item);
            let name=item.map(|i|i.name.as_str()).unwrap_or("Article indisponible");
            let unit=item.map(|i|i.unit.as_str()).unwrap_or("?");
            let mut row_form=column![row![text(name).width(Length::Fill),controls::icon_action("Retirer la matière","trash",a.dark,Some(Message::RecipeRemove(index)))].spacing(theme::SPACE),
                controls::labelled("Quantité nette",controls::field(unit,&line.quantity).on_input(move|v|Message::RecipeQty(index,v))),
                controls::labelled("Pertes supplémentaires (%)",controls::field("0–100",&line.waste).on_input(move|v|Message::RecipeWaste(index,v))),
                row![iced::widget::radio("Par prothèse",false,Some(line.per_element),move|v|Message::RecipePerElement(index,v)),iced::widget::radio("Par élément",true,Some(line.per_element),move|v|Message::RecipePerElement(index,v))].spacing(theme::SPACE)].spacing(theme::FIELD_GAP);
            if let Some(mapping)=line.cad_mapping{row_form=row_form.push(text(format!("Origine : correspondance CAO revue #{mapping}")).size(theme::CAPTION));}
            form=form.push(management_panel(row_form));
        }
        form=form.push(controls::labelled("Ajouter une matière du stock",controls::field("Rechercher par nom ou fabricant",&r.query).on_input(Message::RecipeQuery)));
        if !r.query.trim().is_empty(){
            for i in a.inventory.stock.iter().filter(|i|matches_query(&r.query,&[&i.name,&i.manufacturer,&i.unit])).take(12){
                form=form.push(row![text(format!("{} · {}",i.name,i.unit)).width(Length::Fill),controls::action("Ajouter","add",a.dark,false).on_press_maybe((!r.rows.iter().any(|x|x.item==i.id&&!x.per_element)).then_some(Message::RecipeAdd(i.id)))].spacing(theme::SPACE));
            }
        }
        form=form.push(text("Correspondances CAO enregistrées").size(theme::HEADING))
            .push(text("Références historiques du catalogue : vérifiez la révision, le matériau, la teinte et le procédé. Le choix reste manuel ; aucune quantité n’est déduite du code CAO.").size(theme::CAPTION))
            .push(row![controls::field("Code CAO ou nom du produit",&r.cad_query).on_input(Message::RecipeCadQuery),controls::action("Rechercher","search",a.dark,false).on_press_maybe((!r.cad_query.trim().is_empty()).then_some(Message::RecipeCadSearch))].spacing(theme::SPACE));
        for candidate in &r.cad_candidates{
            form=form.push(row![text(&candidate.label).width(Length::Fill).size(theme::CAPTION),controls::action("Ajouter","add",a.dark,false).on_press_maybe((!r.rows.iter().any(|x|x.item==candidate.item&&!x.per_element)).then_some(Message::RecipeCadAdd(candidate.mapping_id)))].spacing(theme::SPACE));
        }
        form=form.push(iced::widget::rule::horizontal(1)).push(text("Simulation du coût de production").size(theme::HEADING))
            .push(controls::labelled("Nombre d’éléments FDI",controls::field("1–32",&r.elements).on_input(Message::RecipeElements)))
            .push(controls::action("Calculer l’aperçu","check",a.dark,false).on_press_maybe((!r.rows.is_empty()).then_some(Message::PreviewRecipe)));
        if let Some(preview)=&r.preview{
            match preview{
                Err(e)=>form=form.push(text(e).size(theme::CAPTION)),
                Ok((est,production))=>{
                    for line in &est.lines{
                        form=form.push(text(format!("{} : {} {} · disponible {} · {}",line.name,quantity_label(line.quantity),line.unit,quantity_label(line.available),line.amount.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||if line.available<line.quantity{"Stock insuffisant".into()}else{"Coût inconnu".into()}))).size(theme::BODY));
                    }
                    form=form.push(text(format!("{} : {}",if est.missing==0{"Coût matière"}else{"Sous-total matière (incomplet)"},database::money(est.subtotal,&a.money_mode))).size(theme::HEADING));
                    let fmt=|v:Option<i64>|v.map(|n|database::money(n,&a.money_mode)).unwrap_or_else(||"Non renseigné".into());
                    form=form.push(text(production.recipe.map(|id|format!("Modèle de production enregistré · révision {id}")).unwrap_or_else(||"Aucun modèle de production pour ce type, matériau et procédé.".into())).size(theme::CAPTION));
                    for (label,value) in [("Main-d’œuvre",production.labour),("Machines",production.machine),("Charges indirectes",production.overhead)]{form=form.push(text(format!("{label} : {}",fmt(value))));}
                    form=form.push(text(format!("Coût complet : {}",fmt(production.total()))).size(theme::HEADING));
                    if production.total().is_none(){form=form.push(text("Estimation incomplète : vérifiez les matières, ressources et charges dans les modèles de production.").size(theme::CAPTION));}
                    if let Some(cost)=production.total(){
                        let target=database::parse_price(&r.price_margin).filter(|v|*v<10000);
                        let increment=database::parse_price(&r.price_increment).filter(|v|*v>0);
                        let mut pricing=column![text("Simulation du prix de vente").size(theme::HEADING),
                            text("Marge sur le prix de vente, et non majoration du coût. Base hors taxes cohérente avec les coûts. Aucun tarif enregistré n’est modifié.").size(theme::CAPTION),
                            controls::labelled("Marge cible (%)",controls::field("Ex. 35",&r.price_margin).on_input(Message::RecipePriceMargin)),
                            controls::labelled("Pas d’arrondi supérieur (DA)",controls::field("Ex. 100 ou 0,01",&r.price_increment).on_input(Message::RecipePriceIncrement))].spacing(theme::SPACE);
                        if let Some(rec)=target.zip(increment).and_then(|(t,i)|database::recommend_price(cost,t,i)){
                            pricing=pricing.push(text(format!("Prix conseillé : {}",fmt(Some(rec.price)))).size(theme::HEADING))
                                .push(text(format!("Marge brute estimée : {}",fmt(Some(rec.profit)))))
                                .push(text(format!("Taux obtenu : {}",database::sale_margin_bps(cost,rec.price).map(|v|format!("{:.2} %",v as f64/100.0)).unwrap_or_else(||"Non défini".into()))).size(theme::CAPTION));
                        }else if !r.price_margin.is_empty()&&!r.price_increment.is_empty(){
                            pricing=pricing.push(text("Marge de 0 à 99,99 %, pas positif et résultat dans les limites requis.").size(theme::CAPTION));
                        }
                        form=form.push(management_panel(pricing));
                    }else{form=form.push(text("Prix conseillé indisponible tant que le coût de production est incomplet.").size(theme::CAPTION));}
                    form=form.push(text("Simulation uniquement : les quantités du brouillon et les taux enregistrés ne modifient ni le stock ni les prescriptions existantes.").size(theme::CAPTION));
                }
            }
        }
        if r.rows.is_empty()&&r.revision.is_some()&&r.dirty{
            form=form.push(text("La désactivation conserve les anciennes révisions.").size(theme::CAPTION)).push(controls::action_kind("Désactiver le modèle","trash",a.dark,ActionKind::Destructive).on_press(Message::DisableRecipe));
        }else{
            form=form.push(controls::action_kind("Enregistrer le modèle","save",a.dark,ActionKind::Primary).on_press_maybe((r.dirty&&!r.rows.is_empty()&&r.lines().is_ok()).then_some(Message::SaveRecipe)));
        }
    }
    form=form.push(controls::action(if r.dirty{"Annuler les modifications"}else{"Fermer"},"close",a.dark,false).on_press(Message::CancelRecipe));
    management_panel(form)
}

fn stock_detail<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::{theme::{self,Tone},controls::{self,ActionKind}};
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    if let Some(item)=a.inventory.stock.iter().find(|i|Some(i.id)==a.inventory.stock_item){
        let mut lots=column![text(format!("{} — lots",item.name)).size(theme::HEADING),text(format!("Disponible : {} {}",quantity_label(item.balance),item.unit)).size(theme::BODY)];
        for l in &a.inventory.lots{
            lots=lots.push(management_row(row![column![text(&l.batch),text(format!("{} · {}",quantity_label(l.balance),l.expiry)).size(theme::CAPTION)].width(Length::Fill),
                management_status(if l.expired{"Expiré"}else if l.expiring{"Sous 30 jours"}else{"Disponible"},if l.expired{Tone::Danger}else if l.expiring{Tone::Warning}else{Tone::Neutral}),
                controls::icon_action(if a.inventory.stock_lot==Some(l.id){"Réduire le lot"}else{"Ouvrir le lot"},if a.inventory.stock_lot==Some(l.id){"chevron_up"}else{"chevron_down"},a.dark,Some(if a.inventory.stock_lot==Some(l.id){Message::CloseStockLot}else{Message::SelectStockLot(l.id)}))]));
        }
        if a.inventory.lots.is_empty(){lots=lots.push(controls::empty_state("Aucun lot","Les lots de ce matériau apparaîtront ici."));}
        body=body.push(management_panel(lots));
        if admin{body=body.push(management_panel(column![text("Créer un lot").size(theme::HEADING),
            controls::labelled("Numéro du lot",controls::field("Référence fournisseur",&a.inventory.lot_batch).on_input(Message::LotBatch)),
            controls::labelled("Expiration",controls::field("AAAA-MM-JJ, facultatif",&a.inventory.lot_expiry).on_input(Message::LotExpiry)),
            controls::action_kind("Créer le lot","add",a.dark,ActionKind::Secondary).on_press_maybe((!a.inventory.lot_batch.trim().is_empty()&&crate::date_valid(a.inventory.lot_expiry.trim())).then_some(Message::AddStockLot))]));}
    }
    if let Some(l)=a.inventory.lots.iter().find(|l|Some(l.id)==a.inventory.stock_lot){
        if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){
            body=body.push(management_panel(column![text(format!("Coût actuel par unité : {}",l.unit_cost.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))),
                row![text_input("Coût d’achat par unité (DA)",&a.inventory.lot_cost).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::LotCost),crate::ui::controls::action("Enregistrer","save",a.dark,true).on_press(Message::SaveLotCost)].spacing(theme::SPACE),
                text("Le nouveau coût s’applique aux sorties futures uniquement.").size(theme::CAPTION)]));
        }
        body=body.push(management_panel(column![text(format!("Mouvement de stock — {}",l.batch)).size(18),
            text_input("Quantité (3 décimales maximum)",&a.inventory.stock_quantity).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockQuantity),
            crate::ui::controls::field(if l.expired{"Motif obligatoire · ex. mise au rebut"}else{"Motif obligatoire"},&a.inventory.stock_reason).on_input(Message::StockReason),
            text_input("ID prothèse pour consommation (facultatif)",&a.inventory.stock_prosthesis).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockProsthesis),
            if l.expired{text("Lot expiré : vous pouvez consigner sa perte, mais pas le consommer pour une prothèse. Laissez le champ Prothèse vide.").size(theme::CAPTION)}else{text("Une sortie liée à une prothèse est enregistrée comme consommation réelle.").size(theme::CAPTION)},
            {let valid=crate::quantity(&a.inventory.stock_quantity).is_some_and(|n|n>0)&&!a.inventory.stock_reason.trim().is_empty();let can_remove=valid&&(!l.expired||a.inventory.stock_prosthesis.trim().is_empty());let mut actions=row![controls::action_kind(if l.expired{"Consigner la perte"}else{"Sortie de stock"},if l.expired{"warning"}else{"upload"},a.dark,ActionKind::Primary).on_press_maybe(can_remove.then_some(Message::MoveStock(false)))].spacing(theme::SPACE);if admin{actions=actions.push(controls::action_kind("Entrée de stock","add",a.dark,ActionKind::Secondary).on_press_maybe(valid.then_some(Message::MoveStock(true))));}actions}]));
        let uses=&a.inventory.lot_uses;
        let orders:std::collections::BTreeSet<_>=uses.iter().map(|u|u.order).collect();
        let mut trace=column![text("Traçabilité inverse — prothèses concernées").size(theme::HEADING),
            text(format!("{} prothèse(s) · {} commande(s)",uses.len(),orders.len())).size(theme::BODY),
            text("Consommations enregistrées pour ce lot, y compris les dossiers livrés ou annulés. Les sorties sans prothèse associée ne sont pas incluses.").size(theme::CAPTION)].spacing(theme::SPACE);
        if uses.is_empty(){trace=trace.push(text("Aucune consommation liée à une prothèse.").size(theme::CAPTION));}
        for u in uses{
            let mut labels=column![text(format!("{} · FDI {}",u.kind,crate::dental_catalogue::format_fdi(&u.teeth))).size(theme::BODY),
                text(format!("{} · {}",u.reference,u.dentist)).size(theme::CAPTION),
                text(format!("{} {} · {} mouvement(s)",quantity_label(u.quantity),u.unit,u.movements)).size(theme::BODY),
                text(if u.first_used==u.last_used{u.first_used.clone()}else{format!("{} → {}",u.first_used,u.last_used)}).size(theme::CAPTION),
                management_status(if u.cancelled{"Annulée"}else{database::stage_label(&u.stage)},if u.cancelled{Tone::Warning}else if u.stage=="livree"{Tone::Success}else{Tone::Neutral})].spacing(3).width(Length::Fill);
            if admin{labels=labels.push(controls::action("Consulter la commande","open",a.dark,false).on_press(Message::OpenLotCase(u.prosthesis)));}
            trace=trace.push(management_row(row![crate::restoration_icons::icon(&u.kind,a.dark,36),labels].spacing(theme::SPACE).align_y(iced::Alignment::Start)));
        }
        body=body.push(management_panel(trace));
        let mut history=column![text("Historique des mouvements").size(18)];
        for m in &a.inventory.movements{history=history.push(management_row(row![column![text(&m.reason),text(format!("{} · {}",m.date,m.prosthesis.map(|p|format!("Prothèse #{p}")).unwrap_or_default())).size(theme::CAPTION)].width(Length::Fill),text(quantity_label(m.delta))]));}
        body=body.push(management_panel(history));
        if admin&&!a.inventory.purchases.is_empty(){
            let mut purchases=column![text("Historique des achats").size(theme::HEADING)];
            for r in &a.inventory.purchases{
                let receipt_document=if r.delivery_reference.is_empty(){String::new()}else{format!(" · Bon : {}",r.delivery_reference)};
                let invoice_document=if r.supplier_invoice_reference.is_empty(){String::new()}else{format!(" · Facture fournisseur : {}",r.supplier_invoice_reference)};
                purchases=purchases.push(management_row(row![column![text(if r.supplier.is_empty(){"Fournisseur non renseigné"}else{&r.supplier}),text(format!("Réception {} · Quantité {} · saisie {}{}{}",if r.received_on.is_empty(){"date inconnue"}else{&r.received_on},quantity_label(r.quantity),r.date,receipt_document,invoice_document)).size(theme::CAPTION)].width(Length::Fill),
                    text(r.total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Coût inconnu".into()))]));
            }
            body=body.push(management_panel(purchases));
        }
    }
    body
}

fn guided_product(a:&App,scan:bool)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{theme,controls};
    let i=&a.inventory;let p=&i.product;
    let families:Vec<&'static str>=database::FAMILIES.iter().map(|f|f.label).collect();
    let selected=database::family(&p.family).map(|f|f.label);
    let mut form=column![controls::labelled("Famille de matériau",pick_list(families,selected,|label|Message::ProductFamily(database::FAMILIES.iter().find(|f|f.label==label).map(|f|f.key).unwrap_or("other").to_owned())).placeholder("Choisir une famille").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))].spacing(theme::SPACE);
    form=form.push(controls::labelled("Catalogue de gammes (facultatif)",controls::field("Nom ou marque : ex. Katana, Ivoclar",&p.template_query).on_input(Message::ProductTemplateQuery)));
    if !p.template_query.trim().is_empty(){
        let matches=crate::product_templates::search(&p.template_query,&p.family);
        if matches.is_empty(){form=form.push(text("Aucune gamme proposée. Continuez manuellement.").size(theme::CAPTION));}
        for t in matches{let key=t.key.to_owned();form=form.push(row![column![text(t.name),text(format!("{} · {}",t.brand,database::family(t.family).map(|f|f.label).unwrap_or(""))).size(theme::CAPTION)].width(Length::Fill),controls::action("Utiliser","check",a.dark,false).on_press(Message::UseProductTemplate(key))].spacing(theme::SPACE));}
    }
    if let Some(t)=p.template_key.as_deref().and_then(crate::product_templates::get){form=form.push(text(format!("Gamme proposée : {}. Source : {}",t.name,t.source)).size(theme::CAPTION));}
    if let Some(f)=database::family(&p.family){
        let name=if scan{&i.receipt_name}else{&i.stock_name};let unit=if scan{&i.receipt_unit}else{&i.stock_unit};
        let manufacturer=if scan{&i.receipt_manufacturer}else{&p.manufacturer};
        form=form.push(controls::labelled("Nom commercial",controls::field("Nom sur l’emballage",name).on_input(move|s|if scan{Message::ReceiptName(s)}else{Message::StockName(s)})))
            .push(controls::labelled("Fabricant (facultatif)",controls::field("",manufacturer).on_input(move|s|if scan{Message::ReceiptManufacturer(s)}else{Message::ProductManufacturer(s)})))
            .push(controls::labelled("Marque",controls::field("Facultatif",&p.brand).on_input(Message::ProductBrand)))
            .push(controls::labelled("Gamme",controls::field("Facultatif",&p.line).on_input(Message::ProductLine)))
            .push(controls::labelled("Référence fabricant (REF)",controls::field("Conserver les zéros initiaux",&p.reference).on_input(Message::ProductReference)))
            .push(text("Caractéristiques techniques — renseignez uniquement les données connues.").size(theme::CAPTION));
        for spec in f.attributes{
            let hint=match spec.kind{database::ValueKind::Text=>"Facultatif",database::ValueKind::PositiveMicrometres=>"mm, ex. 12,5",database::ValueKind::PositiveInteger=>"Nombre entier"};
            let key=spec.key;
            form=form.push(controls::labelled(spec.label,controls::field(hint,p.attributes.get(key).map(String::as_str).unwrap_or("")).on_input(move|v|Message::ProductAttribute(key.to_owned(),v))));
        }
        form=form.push(controls::labelled("Unité de stock",pick_list(f.units.to_vec(),f.units.iter().copied().find(|u|*u==unit.as_str()),move|u:&str|if scan{Message::ReceiptUnit(u.to_owned())}else{Message::StockUnit(u.to_owned())}).placeholder("Choisir l’unité").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
    }
    form.into()
}

fn stock_receipt(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{theme,controls::{self,ActionKind}};
    let i=&a.inventory;
    let mut form=column![row![text("Réception par code-barres").size(theme::HEADING).width(Length::Fill),controls::action("Terminer la réception","close",a.dark,false).on_press(Message::ToggleStockScan)].align_y(iced::Alignment::Center),
        text("Scannez et confirmez chaque article reçu. Après chaque ligne, le fournisseur et les références du document restent prêts pour l’article suivant. Chaque ligne est enregistrée séparément; aucun mouvement avant confirmation.").size(theme::CAPTION),
        row![controls::field("Code produit",&i.scan_code).id(iced::widget::Id::new("stock-scanner")).on_input(Message::StockScanCode).on_submit(Message::LookupStockBarcode),
            controls::action("Identifier","search",a.dark,false).on_press_maybe((!i.scan_code.trim().is_empty()).then_some(Message::LookupStockBarcode))].spacing(theme::SPACE)
    ];
    if let Some(found)=&i.scan_match{
        if let Some(gs)=&found.gs1{
            form=form.push(text(format!("GS1 · GTIN {}",gs.gtin)).size(theme::BODY));
            if let Some(serial)=&gs.serial{form=form.push(text(format!("Numéro de série : {serial} (informatif, non enregistré)")).size(theme::CAPTION));}
            form=form.push(text("Lot et expiration lus sur l’étiquette. Vérifiez les données avant validation.").size(theme::CAPTION));
        }
        if found.item_id.is_some(){
            if let Some(item)=i.stock.iter().find(|x|Some(x.id)==found.item_id){form=form.push(text(format!("Article reconnu : {} · {}",item.name,item.unit)).size(theme::BODY));}
        }else{
            form=form.push(text("Code inconnu — associez un article existant ou créez-en un.").size(theme::BODY));
            if crate::product_lookup::identifier(&found.code).is_some(){
                if i.online_job.is_some(){form=form.push(row![text("Recherche openFDA / AccessGUDID en cours…"),controls::action("Annuler","close",a.dark,false).on_press(Message::CancelProductLookup)].spacing(theme::SPACE));}
                else{form=form.push(controls::action("Rechercher en ligne","search",a.dark,false).on_press(Message::LookupProductOnline));}
                form=form.push(text("Seul le GTIN est envoyé aux bases publiques. Vérifiez les résultats sur l’emballage.").size(theme::CAPTION));
            }
            if let Some(result)=&i.online_result{
                match result{
                    Ok(crate::product_lookup::Lookup::NotFound)=>{form=form.push(text("Aucun résultat dans les bases interrogées. Créez l’article manuellement.").size(theme::CAPTION));},
                    Err(e)=>{form=form.push(text(e).size(theme::CAPTION));},
                    Ok(crate::product_lookup::Lookup::Found(candidates))=>{
                        for (index,c) in candidates.iter().enumerate(){
                            form=form.push(column![text(&c.name).size(theme::BODY),text(format!("{} · Société déclarée : {} · REF {} · Modèle {}",c.provider.label(),c.company,c.reference,c.model)).size(theme::CAPTION),text(&c.description).size(theme::CAPTION),controls::action("Utiliser comme proposition","check",a.dark,false).on_press(Message::UseProductCandidate(index))].spacing(theme::FIELD_GAP));
                        }
                    }
                }
            }
            form=form.push(text("Données publiques : NLM / NIH / HHS. Aucun soutien ni recommandation de Novalab par la NLM.").size(theme::CAPTION));
            if i.online_source.is_some(){form=form.push(text("Proposition importée — vérifiez le fabricant sur l’étiquette avant confirmation.").size(theme::CAPTION));}
            #[derive(Clone,Debug,PartialEq,Eq)]
            enum Choice{Existing(i64,String),New}
            impl std::fmt::Display for Choice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Self::Existing(_,s)=>f.write_str(s),Self::New=>f.write_str("Créer un nouvel article")}}}
            let mut options:Vec<_>=i.stock.iter().map(|x|Choice::Existing(x.id,format!("{} · {} · #{}",x.name,x.unit,x.id))).collect();
            options.push(Choice::New);
            let selected=if i.receipt_new{Some(Choice::New)}else{options.iter().find(|c|matches!(c,Choice::Existing(id,_) if Some(*id)==i.receipt_item)).cloned()};
            form=form.push(controls::labelled("Article",pick_list(options,selected,|c|Message::ReceiptItem(match c{Choice::Existing(id,_)=>Some(id),Choice::New=>None})).placeholder("Choisir un article").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
            if i.receipt_new{form=form.push(guided_product(a,true))
                .push(controls::labelled("Seuil d’alerte",controls::field("0",&i.receipt_threshold).on_input(Message::ReceiptThreshold)));}
        }
        let unit=i.stock.iter().find(|x|Some(x.id)==i.receipt_item).map(|x|x.unit.as_str()).unwrap_or(i.receipt_unit.as_str());
        let batch_field=controls::field("Référence fournisseur",&i.receipt_batch);
        let expiry_field=controls::field("AAAA-MM-JJ, facultatif",&i.receipt_expiry);
        let batch_field=if found.gs1.as_ref().is_some_and(|g|g.batch.is_some()){batch_field}else{batch_field.on_input(Message::ReceiptBatch)};
        let expiry_field=if found.gs1.as_ref().is_some_and(|g|g.expiry.is_some()){expiry_field}else{expiry_field.on_input(Message::ReceiptExpiry)};
        form=form.push(controls::labelled("Numéro du lot",batch_field))
            .push(controls::labelled("Expiration",expiry_field));
        if !i.receipt_new{form=form.push(controls::labelled("Fabricant (facultatif)",controls::field("Fabricant",&i.receipt_manufacturer).on_input(Message::ReceiptManufacturer)));}
        if !i.suppliers.is_empty(){
            form=form.push(controls::labelled("Fournisseur connu",pick_list(i.suppliers.clone(),i.suppliers.iter().find(|s|*s==&i.receipt_supplier).cloned(),Message::ReceiptSupplier).placeholder("Choisir un fournisseur").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)));
        }
        form=form.push(controls::labelled("Fournisseur (facultatif)",controls::field("Nom du fournisseur",&i.receipt_supplier).on_input(Message::ReceiptSupplier)))
            .push(iced::widget::checkbox(i.receipt_packages).label("Réception par conditionnement").on_toggle(Message::ReceiptPackages));
        let received=if i.receipt_packages{
            let size_field=controls::field(unit,&i.receipt_pack_size);
            let size_field=if found.package_quantity.is_some(){size_field}else{size_field.on_input(Message::ReceiptPackSize)};
            form=form.push(controls::labelled("Quantité par conditionnement",size_field))
                .push(controls::labelled("Nombre de conditionnements",controls::field("1, 2, 3…",&i.receipt_pack_count).on_input(Message::ReceiptPackCount)));
            crate::quantity(&i.receipt_pack_size).zip(i.receipt_pack_count.trim().parse::<i64>().ok()).and_then(|(size,count)|database::package_total(size,count))
        }else{
            form=form.push(controls::labelled("Quantité reçue (en unité de stock)",controls::field(unit,&i.receipt_quantity).on_input(Message::ReceiptQuantity)));
            crate::quantity(&i.receipt_quantity)
        };
        if let Some(q)=received.filter(|q|*q>0){form=form.push(text(format!("Total reçu : {} {}",quantity_label(q),unit)).size(theme::BODY));}
        form=form.push(controls::labelled("Coût total d’achat (DA, facultatif)",controls::field("Montant total pour cette réception",&i.receipt_purchase_total).on_input(Message::ReceiptPurchaseTotal)));
        form=form.push(controls::labelled("Référence du bon de livraison fournisseur (facultatif)",controls::field("Référence figurant sur le document",&i.receipt_delivery_reference).on_input(Message::ReceiptDeliveryReference)))
            .push(controls::labelled("Date de réception (facultatif)",controls::field("AAAA-MM-JJ · vide = aujourd’hui",&i.receipt_received_on).on_input(Message::ReceiptReceivedOn)))
            .push(controls::labelled("Référence de facture fournisseur (facultatif)",controls::field("Référence du document reçu",&i.receipt_supplier_invoice_reference).on_input(Message::ReceiptSupplierInvoiceReference)))
            .push(text("Ces références documentent la réception. Elles ne créent ni dette fournisseur ni paiement.").size(theme::CAPTION));
        let total=database::parse_price(&i.receipt_purchase_total);
        if let Some(rate)=total.zip(received).and_then(|(t,q)|database::purchase_unit_rate(t,q)){
            form=form.push(text(format!("Coût de cette réception : {} / {}",database::money(rate,&a.money_mode),unit)).size(theme::CAPTION));
        }
        form=form.push(text("Le coût moyen du stock restant est recalculé si les deux coûts sont connus. Sinon, le coût reste à vérifier.").size(theme::CAPTION));
        let valid=(i.receipt_item.is_some()||i.receipt_new&&!i.receipt_name.trim().is_empty()&&database::family(&i.product.family).is_some_and(|f|f.units.contains(&i.receipt_unit.as_str()))&&crate::quantity(&i.receipt_threshold).is_some())&&!i.receipt_batch.trim().is_empty()&&crate::date_valid(i.receipt_expiry.trim())&&crate::date_valid(i.receipt_received_on.trim())&&received.is_some_and(|q|q>0)&&(i.receipt_purchase_total.trim().is_empty()||total.is_some());
        form=form.push(controls::action_kind("Confirmer la réception","check",a.dark,ActionKind::Primary).on_press_maybe(valid.then_some(Message::ConfirmStockReceipt)));
    }
    management_panel(form)
}

fn standard_prices<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,pick_list};
    use super::super::theme::{self,Tone};
    let kinds=database::merge_reference(&a.catalog.dental_references,"Type de restauration",crate::dental_catalogue::TYPES);
    let materials=database::merge_reference(&a.catalog.dental_references,"Matériau",crate::dental_catalogue::MATERIALS);
    let identity:iced::Element<'_,Message>=if a.catalog.tariff_edit.is_some(){
        text(format!("{} / {}",a.catalog.cat_kind,a.catalog.cat_material)).size(17).into()
    }else{
        row![pick_list(kinds,(!a.catalog.cat_kind.is_empty()).then(||a.catalog.cat_kind.clone()),Message::CatKind).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Restauration").width(Length::Fill),
            pick_list(materials,(!a.catalog.cat_material.is_empty()).then(||a.catalog.cat_material.clone()),Message::CatMaterial).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Matériau").width(Length::Fill)].spacing(theme::SPACE).into()
    };
    let money=|v|database::money(v,&a.money_mode);
    let cost=|v:Option<i64>|v.map(money).unwrap_or_else(||"Non renseigné".into());
    body=body.push(row![text("Prestations et tarifs").size(theme::HEADING).width(Length::Fill),crate::ui::controls::action("Nouvelle prestation","add",a.dark,true).on_press(Message::NewTariff)]);
    if a.catalog.tariff_form{body=body.push(management_panel(column![text(if a.catalog.tariff_edit.is_some(){"Modifier le tarif standard"}else{"Nouveau tarif standard"}).size(18),identity,
        row![iced::widget::radio("Par restauration",false,Some(a.catalog.tariff_per_element),Message::TariffUnit).size(18).text_size(14),
            iced::widget::radio("Par élément FDI",true,Some(a.catalog.tariff_per_element),Message::TariffUnit).size(18).text_size(14)].spacing(theme::SPACE),
        crate::ui::controls::labelled("Prix de vente par unité choisie (DA)",crate::ui::controls::field("",&a.catalog.cat_price).on_input(Message::CatPrice)),
        text("Coût de production estimé — saisir 0 si aucun coût, laisser vide si inconnu").size(theme::CAPTION),
        crate::ui::controls::labelled("Matière par unité (DA)",crate::ui::controls::field("",&a.catalog.tariff_material_cost).on_input(Message::TariffMaterialCost)),
        crate::ui::controls::labelled("Main-d’œuvre par unité (DA)",crate::ui::controls::field("",&a.catalog.tariff_labour_cost).on_input(Message::TariffLabourCost)),
        crate::ui::controls::labelled("Frais fixes par restauration (DA)",crate::ui::controls::field("",&a.catalog.tariff_fixed_cost).on_input(Message::TariffFixedCost)),
        crate::ui::controls::labelled("Motif du changement (facultatif)",crate::ui::controls::field("",&a.catalog.tariff_reason).on_input(Message::TariffReason)),
        crate::ui::controls::save_actions(a.dark,Some(("Annuler",Some(Message::CancelTariff))),"Enregistrer le tarif",Some(Message::AddCatalogue))
    ]));}
    if let Some(item)=a.catalog.catalogue.iter().find(|c|Some(c.id)==a.catalog.rule_target){body=body.push(graduated_rules(a,item));}
    let standards:Vec<_>=a.catalog.catalogue.iter().filter(|c|Some(c.id)==a.catalog.tariff_edit||matches_query(&a.search,&[&c.kind,&c.material])).collect();
    body=body
        .push(crate::ui::controls::field("Rechercher une prestation ou un matériau",&a.search).on_input(Message::Search))
        .push(management_heading("Tarifs standards du laboratoire",standards.len()));
    let mut list=column![];
    if standards.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucun tarif standard","Créez une prestation ou modifiez la recherche."));}
    for c in standards{
        let complete=c.material_cost.is_some()&&c.labour_cost.is_some()&&c.fixed_cost.is_some();
        let expanded=a.expanded_registry==Some(c.id);
        let mut card=registry_header(row![crate::restoration_icons::icon(&c.kind,a.dark,40),column![text(format!("{} / {}",c.kind,c.material)).size(theme::BODY),text(if c.rules.is_empty(){format!("Vente : {} / {}",money(c.price_minor),if c.per_element{"élément"}else{"restauration"})}else{format!("Vente : grille de {} règle(s)",c.rules.len())}).size(theme::CAPTION)].spacing(3).width(Length::Fill),management_status(if complete{"Coûts renseignés"}else{"Coûts incomplets"},if complete{Tone::Success}else{Tone::Warning})],expanded,a.dark,Some(Message::ToggleRegistry(c.id)));
        if expanded{
            card=card.push(iced::widget::rule::horizontal(1)).push(text(format!("Matière : {} · Main-d’œuvre : {}",cost(c.material_cost),cost(c.labour_cost)))).push(text(format!("Frais fixes : {}",cost(c.fixed_cost))));
            for r in &c.rules{card=card.push(row![text(r.label()).width(Length::Fill),text(money(r.price))].spacing(theme::SPACE));}
            card=card.push(row![button("Grille tarifaire").style(theme::secondary).on_press_maybe((!c.per_element).then_some(Message::EditRules(c.id))),crate::ui::controls::icon_action("Modifier le tarif","edit",a.dark,Some(Message::EditTariff(c.id))),button("Historique").style(theme::quiet).on_press(Message::ShowTariffHistory(c.id,None))].spacing(theme::SPACE));
        }
        list=list.push(registry_panel(card));
    }
    body.push(management_panel(list))
}
pub(crate) fn prices<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    let money=|v|database::money(v,&a.money_mode);
    let negotiated:Vec<_>=a.catalog.prices.iter().filter(|p|a.catalog.price_dentist.is_none_or(|d|d==p.dentist_id)&&matches_query(&a.search,&[&p.dentist,&p.item])).collect();
    let item=a.catalog.catalogue.iter().find(|c|Some(c.id)==a.catalog.price_item);
    let valid=a.dentists.iter().any(|d|d.active&&Some(d.id)==a.catalog.price_dentist)&&item.is_some_and(|c|c.rules.is_empty())&&database::parse_price(&a.catalog.custom_price).is_some();
    let mut form=column![text("Tarif spécifique par dentiste et prestation").size(theme::HEADING),
            text("Le tarif négocié utilise la même unité de facturation que le tarif standard.").size(theme::CAPTION),
            controls::labelled("Dentiste",dentist_picker(a,a.catalog.price_dentist,Message::PriceDentist)),
            controls::labelled("Prestation",row![crate::restoration_icons::icon(item.map(|c|c.kind.as_str()).unwrap_or(""),a.dark,32),
                record_picker(a.catalog.catalogue.iter().map(|c|(c.id,format!("{} · {}",c.kind,c.material))).collect(),&a.catalog.catalogue_query,a.catalog.price_item,"Choisir une prestation",Message::PriceItem)
            ].spacing(theme::SPACE).align_y(iced::Alignment::Center)),
            controls::labelled("Filtrer les prestations",controls::field("Restauration ou matériau",&a.catalog.catalogue_query).on_input(Message::CatalogueQuery))];
    if let Some(item)=item{form=form.push(text(if item.rules.is_empty(){format!("Tarif standard : {} / {}",money(item.price_minor),if item.per_element{"élément FDI"}else{"restauration"})}else{"Grille graduée : tarif client forfaitaire indisponible. Utilisez un prix convenu explicite.".into()}).size(theme::CAPTION));}
    form=form.push(controls::labelled("Tarif personnalisé par unité (DA)",controls::field("",&a.catalog.custom_price).on_input(Message::CustomPrice)))
        .push(controls::labelled("Motif (facultatif)",controls::field("",&a.catalog.tariff_reason).on_input(Message::TariffReason)));
    if !valid{form=form.push(text("Choisissez un dentiste et une prestation, puis saisissez un tarif valide.").size(theme::CAPTION));}
    form=form.push(controls::action_kind("Enregistrer le tarif","save",a.dark,ActionKind::Primary).on_press_maybe(valid.then_some(Message::SavePrice)));
    body=body.push(controls::action_kind("Dentistes","back",a.dark,ActionKind::Quiet).on_press(Message::Navigate(crate::Page::Dentists)))
        .push(management_panel(form))
        .push(controls::labelled("Rechercher dans les tarifs négociés",controls::field("Dentiste, restauration ou matériau",&a.search).on_input(Message::Search)))
        .push(management_heading("Tarifs négociés",negotiated.len()));
    let mut list=column![];
    if negotiated.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucun tarif négocié","Les tarifs personnalisés apparaîtront ici."));}
    for p in negotiated{
        let kind=a.catalog.catalogue.iter().find(|c|c.id==p.catalogue_id).map(|c|c.kind.as_str()).unwrap_or("");
        list=list.push(management_row(row![crate::restoration_icons::icon(kind,a.dark,32),column![text(&p.dentist).size(theme::BODY),text(&p.item).size(theme::CAPTION)].width(Length::Fill),
            text(money(p.amount)),button("Historique").style(theme::quiet).on_press(Message::ShowTariffHistory(p.catalogue_id,Some(p.dentist_id))),button("Revenir au standard").style(crate::ui::theme::secondary).padding(theme::CONTROL_PADDING).on_press(Message::RemovePrice(p.dentist_id,p.catalogue_id))]));
    }
    history_panel(a,body.push(management_panel(list)))
}

fn history_panel<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme;
    if let Some((id,dentist))=a.catalog.tariff_history_target{
        let mut list=column![row![text("Historique des tarifs").size(18).width(Length::Fill),button("Fermer").style(theme::quiet).on_press(Message::CloseTariffHistory)]];
        let fmt=|p:Option<i64>|p.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Standard / non défini".into());
        for h in a.catalog.tariff_history.iter().filter(|h|h.catalogue_id==id&&h.dentist_id==dentist){
            list=list.push(management_row(row![column![text(format!("{} → {}",fmt(h.old_price),fmt(h.new_price))),text(format!("{} · {} · {}",h.date,h.actor,h.reason)).size(theme::CAPTION)].width(Length::Fill)]));
        }
        body=body.push(management_panel(list));
    }
    body
}

pub(crate) fn expenses<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme;
    let entries:Vec<_>=a.expenses.iter().filter(|e|matches_query(&a.search,&[&e.date,&e.category,&e.description])).collect();
    let total=entries.iter().try_fold(0i64,|sum,e|sum.checked_add(e.amount));
    let valid=!a.expense_category.trim().is_empty()&&!a.expense_description.trim().is_empty()&&database::parse_price(&a.expense_amount).is_some_and(|n|n>0)&&crate::date_valid(a.expense_date.trim());
    let mut form=column![text(if a.expense_edit_id.is_some(){"Corriger la dépense"}else{"Nouvelle dépense"}).size(theme::HEADING),
        crate::ui::controls::labelled("Catégorie (matériaux, loyer, transport…)",crate::ui::controls::field("",&a.expense_category).on_input(Message::ExpenseCategory)),
        crate::ui::controls::labelled("Description",crate::ui::controls::field("",&a.expense_description).on_input(Message::ExpenseDescription)),
        crate::ui::controls::labelled("Montant (DA)",crate::ui::controls::field("",&a.expense_amount).on_input(Message::ExpenseAmount)),
        crate::ui::controls::labelled(if a.expense_edit_id.is_some(){"Date AAAA-MM-JJ (vide = conserver la date actuelle)"}else{"Date AAAA-MM-JJ (vide = aujourd’hui)"},crate::ui::controls::field("",&a.expense_date).on_input(Message::ExpenseDate)),
        crate::ui::controls::action(if a.expense_edit_id.is_some(){"Enregistrer la correction"}else{"Enregistrer la dépense"},"save",a.dark,true).padding(theme::CONTROL_PADDING).on_press_maybe(valid.then_some(if a.expense_edit_id.is_some(){Message::SaveExpenseEdit}else{Message::AddExpense}))];
    if a.expense_edit_id.is_some(){form=form.push(crate::ui::controls::action("Annuler la correction","close",a.dark,false).on_press(Message::CancelExpenseEdit));}
    body=body.push(management_panel(form))
        .push(crate::ui::controls::field("Rechercher par catégorie, description ou date",&a.search).on_input(Message::Search))
        .push(management_heading("Dépenses enregistrées",entries.len()))
        .push(text(format!("Total des résultats : {}",total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Hors limites".into()))).size(18))
        .push(row![crate::ui::controls::action("Exporter tout le registre (CSV)","download",a.dark,false).on_press(Message::ExportExpensesCsv),text("Export interne non fiscal · contient toutes les dépenses, même si une recherche filtre l’écran.").size(theme::CAPTION)].spacing(theme::SPACE));
    let mut list=column![];
    if entries.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucune dépense","Ajoutez une dépense ou modifiez la recherche."));}
    let mut by_category=std::collections::BTreeMap::<String,Option<i64>>::new();
    for e in &entries{
        let total=by_category.entry(e.category.clone()).or_insert(Some(0));
        *total=(*total).and_then(|value|value.checked_add(e.amount));
    }
    if !by_category.is_empty(){
        let mut categories=column![text("Total par catégorie").size(theme::HEADING)];
        for (category,amount) in by_category{
            categories=categories.push(row![text(category).width(Length::Fill),text(amount.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Hors limites".into()))].spacing(theme::SPACE));
        }
        list=list.push(management_panel(categories));
    }
    for e in entries{
        list=list.push(management_row(row![column![text(&e.description).size(theme::BODY),text(format!("{} · {}",e.date,e.category)).size(theme::CAPTION)].width(Length::Fill),text(database::money(e.amount,&a.money_mode)),crate::ui::controls::icon_action("Modifier la dépense","edit",a.dark,Some(Message::EditExpense(e.id)))]));
    }
    body.push(management_panel(list))
}

pub(crate) fn statistics<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    if a.preparation.kind.is_some(){return body.push(preparation_panel(a));}
    let f=&a.finance;
    let money=|v|database::money(v,&a.money_mode);
    let metric=|label:&'static str,value:String|container(column![text(label).size(13),text(value).size(23)].spacing(5)).style(theme::panel).padding(12).width(Length::Fill);
    let mut tabs=row![].spacing(6);
    for (tab,label) in [(0,"Vue d’ensemble"),(1,"Rentabilité"),(2,"Détail clients"),(3,"Rapprochement")]{
        tabs=tabs.push(button(label).style(if a.finance_tab==tab{theme::primary}else{theme::secondary}).on_press(Message::FinanceTab(tab)));
    }
    tabs=tabs.push(button("Fiscalité").style(theme::secondary).on_press(Message::Prepare(database::Preparation::Issuer)));
    let month_valid=crate::month_valid(&a.finance_month);
    body=body.push(tabs).push(row![text_input("Mois AAAA-MM (vide = tout)",&a.finance_month).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::FinanceMonth),crate::ui::controls::action("Actualiser","refresh",a.dark,false).on_press_maybe(month_valid.then_some(Message::Refresh))].spacing(8));
    if !month_valid{body=body.push(text("Période invalide : utilisez AAAA-MM, par exemple 2026-12.").size(theme::CAPTION));}
    if !month_valid{return body;}
    if a.finance_month!=f.period{
        return body.push(text("Actualisez pour afficher les chiffres de la période choisie."));
    }
    if a.finance_tab==3{
        body=body.push(text("Journal interne par mode de règlement").size(theme::HEADING))
            .push(text("Les montants enregistrés sont comparés aux totaux de la période. Vérifiez séparément vos relevés et votre caisse.").size(theme::CAPTION));
        if f.by_method.is_empty(){return body.push(text("Aucun mouvement sur cette période."));}
        for m in &f.by_method{
            let label=if m.method.is_empty(){"Mode non renseigné"}else{m.method.as_str()};
            body=body.push(management_panel(column![
                text(format!("{label} · {} mouvement(s) · {} annulation(s)",m.entries,m.cancelled)),
                text(format!("Entrées {}   ·   Sorties {}   ·   Net {}",money(m.inflow),money(m.outflow),money(m.inflow-m.outflow)))
            ].spacing(4)));
        }
        return body.push(text(if f.reconciled{"Les entrées et sorties concordent avec la vue d’ensemble."}else{"Écart ou dépassement de capacité. Vérifiez le journal avant transmission."}))
            .push(crate::ui::controls::action("Exporter les mouvements (CSV non fiscal)","download",a.dark,false).on_press(Message::ExportCashflowCsv));
    }
    if a.finance_tab==0{
        let mut overview=body
        .push(text("Facturation et trésorerie — période sélectionnée").size(20))
        .push(row![metric("Facturé",money(f.billed)),metric("Encaissé",money(f.received))].spacing(8))
        .push(row![metric("Solde actuel des factures émises sur la période",money(f.outstanding)),metric("Reste dû aux fournisseurs",money(f.supplier_outstanding))].spacing(8))
        .push(row![metric("Pièces fournisseur en retard",format!("{} · {}",f.supplier_overdue_count,money(f.supplier_overdue))),text("Échéances dépassées et solde restant ; situation actuelle, indépendante du mois filtré.").size(12)].spacing(8))
        .push(row![metric("Dépenses enregistrées",money(f.expenses)),metric("Règlements fournisseurs",money(f.supplier_paid))].spacing(8))
        .push(row![metric("Avances remboursées",money(f.refunded)),metric("Encaissements nets des remboursements",f.received.checked_sub(f.refunded).map(money).unwrap_or_else(||"Hors limites".into()))].spacing(8))
        .push(metric("Flux net de trésorerie",f.received.checked_sub(f.refunded).and_then(|v|v.checked_sub(f.expenses)).and_then(|v|v.checked_sub(f.supplier_paid)).map(money).unwrap_or_else(||"Hors limites".into())))
        .push(text("Flux net = encaissements − remboursements − dépenses − règlements fournisseurs de la période. Les obligations ouvertes sont un solde actuel ; ce n’est pas le bénéfice comptable.").size(12))
        .push(crate::ui::controls::action("Exporter le journal de trésorerie (CSV non fiscal)","download",a.dark,false).on_press_maybe(month_valid.then_some(Message::ExportCashflowCsv)))
        .push(text("Mouvements récents de la période").size(20));
        if f.recent_cashflow.is_empty(){overview=overview.push(crate::ui::controls::empty_state("Aucun mouvement","Aucun encaissement ou décaissement pour cette période."));}
        for entry in &f.recent_cashflow{
            let amount=if entry.inflow>0{format!("+{}",money(entry.inflow))}else if entry.outflow>0{format!("−{}",money(entry.outflow))}else{"Aucun mouvement".into()};
            overview=overview.push(management_row(row![column![text(format!("{} · {}",entry.kind,entry.party)).size(14),text(format!("{} · {}{}",entry.date,entry.method,if entry.reference.is_empty(){String::new()}else{format!(" · {}",entry.reference)})).size(12)].width(Length::Fill),text(amount),text(&entry.status).size(12)].spacing(8)));
        }
        return overview
        .push(text("Commandes livrées — situation actuelle").size(20))
        .push(row![metric("Prêtes à facturer",money(f.pending_billing)),metric("Commandes à régulariser",f.blocked_orders.to_string())].spacing(8))
        .push(crate::ui::controls::action("Ouvrir la facturation","open",a.dark,false).on_press(Message::Navigate(crate::Page::Invoices)));
    }
    if a.finance_tab==1{
        let g=&f.comparison;
        let show=|v:Option<i64>|v.map(money).unwrap_or_else(||"Non disponible".into());
        let coverage=|n:usize|if g.lines==0{"—".to_owned()}else{format!("{:.1} %",100.0*n as f64/g.lines as f64)};
        body=body.push(text("Rentabilité de production — ventes facturées nettes de remises").size(20))
            .push(row![metric("Prothèses facturées",g.lines.to_string()),metric("Couverture des coûts vérifiés",coverage(g.verified))].spacing(8))
            .push(text(format!("{} / {} prothèses avec coût complet vérifié · {} hors cohorte vérifiée",g.verified,g.lines,g.lines.saturating_sub(g.verified))).size(13))
            .push(text("Coûts complets vérifiés").size(20))
            .push(row![metric("Ventes correspondantes",show((g.verified>0).then_some(g.verified_sale))),metric("Coûts vérifiés",show((g.verified>0).then_some(g.verified_cost)))].spacing(8))
            .push(row![metric("Marge de production",show(g.margin())),metric("Marge sur vente",g.margin_bps().map(|n|format!("{:.2} %",n as f64/100.0)).unwrap_or_else(||"Non disponible".into()))].spacing(8))
            .push(metric("Prothèses vendues à perte",g.loss_cases.to_string()))
            .push(text("Prévisions complètes historiques").size(20))
            .push(row![metric("Ventes correspondantes",show((g.planned>0).then_some(g.planned_sale))),metric("Coûts prévus",show((g.planned>0).then_some(g.planned_cost)))].spacing(8))
            .push(metric("Marge prévisionnelle",show(g.planned_margin())))
            .push(text(format!("{} / {} prothèses avec prévision complète ({})",g.planned,g.lines,coverage(g.planned))).size(13))
            .push(text("Cohortes distinctes : ne pas soustraire les deux marges. Les frais indirects sont imputés ; ce résultat n’est pas le bénéfice comptable ni la trésorerie. Les détails historiques non liés sont exclus.").size(12));
    }
    let optional=|v:Option<i64>|v.map(money).unwrap_or_else(||"Non disponible".into());
    let summary=|g:&database::ProfitGroup|format!(
        "{} / {} prothèses vérifiées · Facturé : {} · Marge vérifiée : {} · Écart comparable : {}",
        g.verified,g.lines,money(g.sale),optional(g.margin()),optional(g.variance()));
    let g=&f.comparison;
    if a.finance_tab==1{return body.push(text("Écart de production — mêmes prothèses facturées").size(20))
        .push(row![metric("Prévision comparable",if g.comparable==0{"Non disponible".into()}else{money(g.comparable_estimated)}),
            metric("Réel comparable",if g.comparable==0{"Non disponible".into()}else{money(g.comparable_actual)})].spacing(8))
        .push(metric("Écart réel − prévision",optional(g.variance())))
        .push(text(format!("{} / {} prothèses avec prévision et coût vérifié. Écart positif = surcoût.",g.comparable,g.lines)).size(12));}
    body=body.push(text("Détail par dentiste et commande").size(20))
        .push(text("Période de facturation sélectionnée. Ventes nettes de remises ; seuls les coûts complets participent aux marges. Hors détails historiques sans lien prothétique.").size(12));
    let mut dentists=std::collections::BTreeMap::<(String,i64),std::collections::BTreeMap<(String,i64),Vec<&database::ProfitLine>>>::new();
    for l in &f.profitability {
        dentists.entry((l.dentist.clone(),l.dentist_id)).or_default()
            .entry((l.reference.clone(),l.order_id)).or_default().push(l);
    }
    if dentists.is_empty(){body=body.push(text("Aucune ligne de facture prothétique pour cette période."));}
    for ((dentist,dentist_id),orders) in dentists {
        let mut group=database::ProfitGroup::default();
        let valid=orders.values().flatten().all(|l|group.add(l).is_some());
        let expanded=a.profit_dentist==Some(dentist_id);
        let mut panel=column![row![dentist_identity(dentist,"Détail de rentabilité",a.dark),button(if expanded{"Réduire"}else{"Détails"}).style(theme::quiet).on_press(Message::ProfitDentist(dentist_id))],text(if valid{summary(&group)}else{"Total hors limites".into()}).size(13)].spacing(theme::SPACE);
        if expanded{for ((reference,order_id),lines) in orders {
            let mut subtotal=database::ProfitGroup::default();
            let valid=lines.iter().all(|l|subtotal.add(l).is_some());
            panel=panel.push(iced::widget::rule::horizontal(1))
                .push(row![text(reference).size(16).width(Length::Fill),button(if a.profit_order==Some(order_id){"Réduire"}else{"Prothèses"}).style(theme::quiet).on_press(Message::ProfitOrder(order_id))])
                .push(text(if valid{summary(&subtotal)}else{"Total hors limites".into()}).size(12));
            if a.profit_order==Some(order_id){for l in lines {
                let status=if l.actual.is_some(){"Vérifié".to_owned()}else if l.unknown_material>0{
                    format!("Incomplet · {} sortie(s) sans coût",l.unknown_material)
                }else if !l.overhead_recorded{"Charges indirectes non imputées".into()}else if !l.reviewed{"À vérifier".into()}else{"Coût complet indisponible".into()};
                panel=panel.push(column![
                    text(l.description.clone()).size(14),
                    text(format!("Facturé : {} · Prévu : {} · Enregistré : {}",money(l.sale),optional(l.estimated),money(l.recorded))).size(12),
                    text(format!("{} · Réel vérifié : {} · Écart : {} · Marge : {}",status,optional(l.actual),optional(l.variance()),optional(l.margin()))).size(12)
                ].spacing(3));
            }}
        }}
        body=body.push(container(panel).style(theme::panel).padding(10).width(Length::Fill));
    }
    body
}

pub(crate) fn invoices<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::{theme,controls::{self,ActionKind}};
    let unpaid=a.billing.invoices.iter().filter(|i|i.paid<i.total).count();
    let outstanding=a.billing.invoices.iter().try_fold(0i64,|sum,i|sum.checked_add(i.total-i.paid));
    let paid=a.billing.invoices.len()-unpaid;
    let mut tabs=row![].spacing(6);
    for (tab,label) in [(0,format!("À facturer ({})",a.billing.invoice_candidates.iter().filter(|c|c.blocker.is_none()).count())),(1,format!("Factures ({})",a.billing.invoices.len())),(2,format!("Impayés ({unpaid})")),(3,format!("Réglées ({paid})"))]{
        tabs=tabs.push(button(text(label)).style(if a.billing.invoice_tab==tab{theme::primary}else{theme::secondary}).on_press(Message::InvoiceTab(tab)));
    }
    body=body.push(row![container(column![text("À facturer").size(theme::CAPTION),text(a.billing.invoice_candidates.iter().filter(|c|c.blocker.is_none()).count().to_string()).size(theme::TITLE)].spacing(4)).style(theme::panel).padding(theme::SECTION).width(Length::Fill),container(column![text("Reste à encaisser").size(theme::CAPTION),text(outstanding.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"—".into())).size(theme::TITLE)].spacing(4)).style(theme::panel).padding(theme::SECTION).width(Length::Fill)].spacing(theme::SPACE))
        .push(crate::ui::controls::horizontal(tabs));
    body=body.push(controls::labelled("Rechercher",controls::field("Client, facture ou référence",&a.search).on_input(Message::Search)));
    if a.billing.invoice_tab==0{
    let ready=a.billing.invoice_candidates.iter().filter(|c|c.blocker.is_none()).count();
    let selected:Vec<_>=a.billing.invoice_selection.iter().filter_map(|id|a.billing.invoice_candidates.iter().find(|c|c.order==*id)).collect();
    let selected_dentist=selected.first().map(|c|c.dentist);
    body=body.push(text(format!("{} prête(s) à facturer · {} à régulariser",ready,a.billing.invoice_candidates.len()-ready)).size(theme::HEADING))
        .push(text("Sélectionnez une ou plusieurs commandes livrées du même dentiste. Vérifiez les prix avant émission.").size(13));
    if a.billing.invoice_candidates.is_empty(){return body.push(controls::empty_state("Rien à facturer","Les commandes à facturer apparaîtront ici."));}
    let mut groups=std::collections::BTreeMap::<(String,i64),Vec<&database::InvoiceCandidate>>::new();
    for c in &a.billing.invoice_candidates{if !matches_query(&a.search,&[&c.client,&c.reference]){continue;}groups.entry((c.client.clone(),c.dentist)).or_default().push(c);}
    if groups.is_empty(){body=body.push(controls::empty_state("Aucun résultat","Modifiez votre recherche."));}
    let mut registry=column![].spacing(theme::SECTION);
    for ((client,dentist),candidates) in groups{
        let eligible=candidates.iter().filter(|c|c.blocker.is_none()).count();
        let same=selected_dentist.is_none_or(|id|id==dentist);
        let mut group=column![row![dentist_identity(client,format!("{} commande(s)",candidates.len()),a.dark),
            button("Toutes les commandes éligibles").style(theme::secondary).on_press_maybe((same&&eligible>0&&eligible<=100).then_some(Message::SelectInvoiceDentist(dentist)))].spacing(8)].spacing(6);
        for c in candidates{
            let status=c.blocker.as_deref().unwrap_or("Prête à facturer");
            let amount=c.total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into());
            let checked=a.billing.invoice_selection.contains(&c.order);
            group=group.push(row![iced::widget::checkbox(checked).label("").size(18).on_toggle_maybe((checked||(same&&c.blocker.is_none()&&a.billing.invoice_selection.len()<100)).then_some({let order=c.order;move |_|Message::ToggleInvoiceOrder(order)})),
                column![text(c.reference.clone()).size(15),text(status).size(12)].spacing(3).width(Length::Fill),text(amount),
                crate::ui::controls::icon_action("Détails de la commande","eye",a.dark,Some(Message::InvoiceOrder(c.order)))].spacing(8).align_y(iced::Alignment::Center));
        }
        registry=registry.push(container(group).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    if let Some(c)=a.billing.invoice_candidates.iter().find(|c|Some(c.order)==a.billing.invoice_order){
        let mut detail=column![text(format!("Détails — {}",c.reference)).size(17)].spacing(5);
        for line in &c.lines{detail=detail.push(row![text(&line.description).width(Length::Fill),text(line.amount.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Tarif manquant".into()))].spacing(8));}
        if let Some(reason)=&c.blocker{detail=detail.push(text(reason));}
        body=body.push(container(detail).style(theme::panel).padding(10).width(Length::Fill));
    }
    if !selected.is_empty(){
        let total=selected.iter().try_fold(0i64,|sum,c|sum.checked_add(c.total?));
        let valid=selected.len()==a.billing.invoice_selection.len()&&selected.iter().all(|c|c.blocker.is_none()&&Some(c.dentist)==selected_dentist)&&total.is_some();
        let discount=if a.billing.invoice_discount.trim().is_empty(){Some(0)}else{database::parse_price(&a.billing.invoice_discount)};
        let net=total.zip(discount).and_then(|(t,d)|(d<=t).then_some(t-d));
        let valid=valid&&net.is_some();
        let mut detail=column![row![text(if selected.len()==1{"Projet de facture"}else{"Projet de facture groupée"}).size(20).width(Length::Fill),button("Vider la sélection").style(crate::ui::theme::quiet).on_press(Message::ClearInvoiceSelection)].spacing(8),
            dentist_identity(selected[0].client.as_str(),format!("{} commande(s)",selected.len()),a.dark)].spacing(theme::SPACE);
        for c in selected{
            detail=detail.push(iced::widget::rule::horizontal(1)).push(text(c.reference.clone()).size(16));
            for line in &c.lines{
                detail=detail.push(row![column![text(&line.description),text(if line.provisional{"Tarif actuel à confirmer"}else{"Prix convenu enregistré"}).size(12)].width(Length::Fill),text(line.amount.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Tarif manquant".into()))].spacing(8));
            }
        }
        detail=detail.push(iced::widget::rule::horizontal(1)).push(text(format!("Sous-total : {}",total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Incomplet".into()))))
            .push(controls::labelled("Remise globale (DA)",controls::field("Facultatif",&a.billing.invoice_discount).on_input(Message::InvoiceDiscount)))
            .push(text(format!("Total net : {}",net.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Remise invalide".into()))).size(22))
            .push(text(format!("Numéro automatique proposé : {}",a.billing.suggested_invoice_number)).size(14))
            .push(controls::labelled("Numéro manuel",controls::field("Facultatif",&a.billing.invoice_number).on_input(Message::InvoiceNumber)))
            .push(text("Le numéro définitif est attribué lors de la confirmation.").size(12))
            .push(text("Le relevé reprend les montants sélectionnés avant remise éventuelle. Il reste interne; les tarifs actuels sont signalés comme indicatifs.").size(theme::CAPTION))
            .push(controls::action_kind("Aperçu du relevé de travaux","print",a.dark,ActionKind::Secondary).on_press_maybe(valid.then_some(Message::ExportWorkStatement)))
            .push(controls::review_actions(a.dark,None,"Confirmer et créer la facture",valid.then_some(Message::IssueInvoice)));
        body=body.push(container(detail).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill));
    }
    return body.push(registry);
    }
    let visible:Vec<_>=a.billing.invoices.iter().filter(|i|Some(i.id)==a.billing.invoice_id||((a.billing.invoice_tab==1||(a.billing.invoice_tab==2&&i.paid<i.total)||(a.billing.invoice_tab==3&&i.paid>=i.total))&&matches_query(&a.search,&[&i.number,&i.client,&i.reference]))).collect();
    if visible.is_empty(){return body.push(controls::empty_state("Aucune facture","Modifiez la recherche ou le filtre."));}
    let (visible,total)=crate::ui::controls::record_window(visible,a.list_extra,|item|Some(item.id)==a.billing.invoice_id);
    let shown=visible.len();
    for i in visible{
        let expanded=a.billing.invoice_id==Some(i.id);
        let mut card=invoice_registry(a,i,expanded);
        if expanded{
            card=card.push(iced::widget::rule::horizontal(1))
                .push(row![column![text("Total").size(theme::CAPTION),text(database::money(i.total,&a.money_mode)).size(theme::HEADING)].width(Length::Fill),column![text("Encaissé").size(theme::CAPTION),text(database::money(i.paid,&a.money_mode)).size(theme::HEADING)].width(Length::Fill),column![text("Reste dû").size(theme::CAPTION),text(database::money(i.total-i.paid,&a.money_mode)).size(theme::HEADING)].width(Length::Fill)].spacing(theme::SPACE))
                .push(text(format!("Commandes : {}",i.reference)).size(theme::BODY));
            for line in &a.billing.invoice_lines{card=card.push(row![text(&line.description).width(Length::Fill),text(database::money(line.amount,&a.money_mode))].spacing(8));}
            if a.billing.issued_discount>0{card=card.push(text(format!("Remise appliquée : {} (lignes nettes)",database::money(a.billing.issued_discount,&a.money_mode))).size(theme::CAPTION));}
            card=card.push(text("Historique des règlements").size(theme::BODY));
            if a.billing.payments.is_empty(){card=card.push(text("Aucun règlement enregistré.").size(theme::CAPTION));}
            for p in &a.billing.payments{card=card.push(row![text(crate::order_tools::display_date(&p.date)).width(Length::Fill),text(&p.method),text(database::money(p.amount,&a.money_mode))].spacing(theme::SPACE));if !p.reference.is_empty(){card=card.push(text(&p.reference).size(theme::CAPTION));}}
            card=card.push(row![controls::action_kind("Aperçu PDF","eye",a.dark,ActionKind::Secondary).on_press(Message::ExportInvoice(i.id)),controls::action_kind("Règlement","wallet",a.dark,ActionKind::Primary).on_press_maybe((i.paid<i.total).then_some(Message::PayInvoice(i.id)))].spacing(theme::SPACE));
        }
        body=body.push(registry_panel(card));
    }
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

fn payment_form(a:&App,remaining:i64)->Column<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    let b=&a.billing;let money=|v|database::money(v,&a.money_mode);
    if b.refund_mode||b.refund_completed.is_some(){return refund_form(a);}
    if b.cheque_registered.is_some()||b.cheque_registration.is_some(){return cheque_registration_form(a);}
    let step=if b.receipt_completed.is_some(){2}else if b.receipt_plan.is_some(){1}else{0};
    let mut form=column![controls::task_stepper(&["Saisie","Vérification","Confirmation"],step,a.dark)].spacing(theme::SECTION);
    if !b.receipt_error.is_empty(){form=form.push(controls::feedback(b.receipt_error.clone(),controls::FeedbackKind::Error,a.dark));}
    if let Some(plan)=&b.receipt_completed{
        if let Some(id)=b.completed_transaction_id{form=form.push(text(format!("Reçu interne : REC-{id:06}")).size(theme::HEADING));}
        return form.push(container(column![crate::nav_icons::icon("check",a.dark,false),text(if b.credit_completed{"Avance affectée"}else{"Règlement enregistré"}).size(theme::TITLE),text(money(plan.received)).size(26),text(if b.credit_completed{"Aucun nouvel encaissement".into()}else{format!("Affecté : {}  ·  Avance : {}",money(plan.received-plan.advance),money(plan.advance))}).size(theme::BODY),text(format!("{} facture(s) concernée(s)",plan.allocations.len())).size(theme::CAPTION)].spacing(8).align_x(iced::Alignment::Center)).center_x(Length::Fill).padding(18).style(|t|theme::status_surface(t,theme::Tone::Success)));
    }
    if let Some(plan)=&b.receipt_plan{
        form=form.push(text("Vérifiez les informations du règlement").size(theme::HEADING))
            .push(management_panel(column![text(if b.use_credit{"Montant prélevé sur l’avance"}else{"Montant reçu"}).size(theme::CAPTION),text(money(plan.received)).size(26),text(if b.use_credit{"Mode : Avance client".into()}else{format!("Mode : {}",b.payment_method)}),text(if let Some(credit)=&b.credit_plan{format!("Avance restante : {}",money(credit.available-plan.received))}else{format!("Référence : {}",if b.payment_reference.trim().is_empty(){"—"}else{&b.payment_reference})})].spacing(6)))
            .push(text("Affectation aux factures").size(theme::HEADING));
        if !b.use_credit{form=form.push(transaction_review(a));}
        for part in &plan.allocations{
            form=form.push(management_panel(column![row![text(&part.number).width(Length::Fill),text(money(part.amount)).size(theme::HEADING)].spacing(8),text(format!("Avant : {}  →  Après : {}",money(part.due),money(part.due-part.amount))).size(theme::CAPTION)].spacing(4)));
        }
        if plan.allocations.is_empty(){form=form.push(text("Aucune facture affectée — avance intégrale.").size(theme::BODY));}
        form=form.push(row![text("Total affecté").width(Length::Fill),text(money(plan.received-plan.advance)).size(theme::HEADING)]);
        if plan.advance>0{
            form=form.push(container(column![text(format!("Excédent : {}",money(plan.advance))).size(theme::HEADING),text("Le montant reçu sera conservé intégralement. Cet excédent ne règle aucune facture.").size(theme::BODY),iced::widget::checkbox(b.receipt_advance).label("Conserver cet excédent comme avance client").on_toggle(Message::PaymentAllowAdvance)].spacing(8)).width(Length::Fill).padding(12).style(|t|theme::status_surface(t,theme::Tone::Warning)));
        }
        return form.push(text("Aucune transaction n’a encore été enregistrée. Confirmez dans la barre d’action ci-dessous.").size(theme::CAPTION));
    }
    let amount=database::parse_price(&b.payment_amount);
    let selected_due=if b.payment_customer.is_some(){b.receipt_choices.iter().filter(|p|b.receipt_selection.contains(&p.invoice)).map(|p|p.due).fold(0i64,i64::saturating_add)}else{remaining};
    form=form.push(text(format!("Reste à régler : {}",money(remaining))).size(theme::HEADING));
    if b.cheque_action.is_empty()&&b.payment_customer.is_some()&&b.credit_available>0&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin)&&b.payment_amount.trim().is_empty()&&b.payment_reference.trim().is_empty(){form=form.push(controls::action_kind("Rembourser une avance","wallet",a.dark,ActionKind::Secondary).on_press(Message::PaymentRefundMode));}
    if b.cheque_action.is_empty()&&(b.credit_available>0||b.use_credit){
        form=form.push(container(column![text(format!("Avance disponible : {}",money(b.credit_available))).size(theme::HEADING),iced::widget::checkbox(b.use_credit).label("Utiliser une avance déjà encaissée").on_toggle(Message::PaymentUseCredit)].spacing(8)).padding(10).width(Length::Fill).style(|t|theme::status_surface(t,theme::Tone::Neutral)));
    }
    if b.cheque_action=="cleared"{form=form.push(text(format!("Montant du chèque : {}",money(amount.unwrap_or(0)))).size(24)).push(controls::labelled("Date d’encaissement (AAAA-MM-JJ)",controls::field("AAAA-MM-JJ",&b.cheque_date).on_input(Message::ChequeDate)));}else{form=form.push(controls::labelled(if b.use_credit{"Montant à affecter (DA)"}else{"Montant reçu (DA)"},controls::field("Saisir le montant",&b.payment_amount).on_input(Message::PaymentAmount)));}
    if !b.payment_amount.trim().is_empty()&&amount.is_none_or(|v|v<=0){form=form.push(management_status("Saisissez un montant positif valide.",theme::Tone::Danger));}
    if b.use_credit&&amount.is_some_and(|v|v>b.credit_available){form=form.push(management_status("Le montant dépasse l’avance disponible.",theme::Tone::Danger));}
    if let Some(v)=amount.filter(|v|*v>selected_due){
        form=form.push(management_status(&format!("Excédent : {}",money(v-selected_due)),theme::Tone::Warning));
        if b.invoice_id.is_some(){form=form.push(controls::action_kind("Répartir sur le compte client","users",a.dark,ActionKind::Secondary).on_press(Message::PaymentToCustomer));}
        else if b.use_credit{form=form.push(text("Une avance existante ne peut pas être affectée au-delà du solde sélectionné.").size(theme::CAPTION));}else{form=form.push(text("L’excédent doit être explicitement accepté comme avance à l’étape suivante.").size(theme::CAPTION));}
    }
    if b.use_credit{form=form.push(controls::action_kind("Utiliser le maximum disponible","check",a.dark,ActionKind::Secondary).on_press(Message::PaymentCreditMax));}
    else if selected_due>0{form=form.push(controls::action_kind("Utiliser le montant du solde sélectionné","check",a.dark,ActionKind::Secondary).on_press(Message::PaymentAmount(format!("{}.{:02}",selected_due/100,selected_due%100))));}
    if !b.use_credit&&b.cheque_action!="cleared"{
    form=form.push(controls::labelled("Mode de règlement",iced::widget::pick_list(database::PAYMENT_METHODS.to_vec(),Some(b.payment_method.as_str()),|v|Message::PaymentMethod(v.into())).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown).width(Length::Fill)));
    let reference_required=b.payment_method=="Chèque";
    form=form.push(controls::labelled(match b.payment_method.as_str(){"Chèque"=>"Numéro du chèque","BaridiMob"=>"Identifiant de transaction Algérie Poste (facultatif)","Versement CCP"=>"Numéro du justificatif CCP (facultatif)","Virement"=>"Référence bancaire (facultative)",_=>"Référence facultative"},controls::field(if reference_required{"Obligatoire"}else{"Facultatif"},&b.payment_reference).on_input(Message::PaymentReference)));
    if reference_required&&b.payment_reference.trim().is_empty(){form=form.push(text("Le numéro du chèque est obligatoire.").size(theme::CAPTION));}
    if b.payment_method=="BaridiMob"{form=form.push(text("Identifiant généré par Algérie Poste, disponible sur le justificatif si accessible.").size(theme::CAPTION));}
    form=form.push(transaction_fields(a));
    if b.payment_method=="Chèque"{
        form=form.push(controls::labelled("Établissement émetteur",controls::field("Algérie Poste ou banque",&b.cheque_draft.institution).on_input(Message::ChequeInstitution)))
            .push(controls::labelled("Série (facultative)",controls::field("AP",&b.cheque_draft.series).on_input(Message::ChequeSeries)))
            .push(controls::labelled("Titulaire (facultatif)",controls::field("Si différent du client",&b.cheque_draft.holder).on_input(Message::ChequeHolder)))
            .push(controls::labelled("Date d’émission (AAAA-MM-JJ)",controls::field("AAAA-MM-JJ",&b.cheque_draft.issued_on).on_input(Message::ChequeIssued)))
            .push(text("À la réception, aucune facture n’est réglée.").size(theme::CAPTION));
    }
    }else if b.use_credit{form=form.push(text("Aucun nouvel encaissement : les fonds ont déjà été reçus.").size(theme::CAPTION));}
    if b.payment_customer.is_some()&&(b.payment_method!="Chèque"||b.cheque_action=="cleared"||b.use_credit){
        form=form.push(text("Factures à régler").size(theme::HEADING)).push(text("Affectation chronologique aux factures sélectionnées.").size(theme::CAPTION));
        for part in &b.receipt_choices{form=form.push(iced::widget::checkbox(b.receipt_selection.contains(&part.invoice)).label(format!("{} · {}",part.number,money(part.due))).on_toggle(move |_|Message::PaymentSelectInvoice(part.invoice)));}
        if b.receipt_choices.is_empty(){form=form.push(text(if b.use_credit{"Aucune facture impayée à régler avec cette avance."}else{"Aucune facture impayée : versement intégral en avance."}).size(theme::CAPTION));}
        form=form.push(text(format!("Solde sélectionné : {}",money(selected_due))).size(theme::BODY));
    }
    form
}
fn cheque_registration_form(a:&App)->Column<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls};
    let b=&a.billing;
    if let Some(id)=b.cheque_registered{return column![controls::task_stepper(&["Saisie","Vérification","Confirmation"],2,a.dark),management_status("Chèque enregistré — en attente d’encaissement",theme::Tone::Success),text(format!("CHQ-{id:06}")),text("Aucun règlement de facture enregistré.")].spacing(theme::SECTION);}
    let amount=b.cheque_registration.map_or(0,|(_,n)|n);
    column![controls::task_stepper(&["Saisie","Vérification","Confirmation"],1,a.dark),text("Vérifiez le chèque").size(theme::HEADING),text(database::money(amount,&a.money_mode)).size(26),text(format!("{} · {} {}",b.cheque_draft.institution,b.cheque_draft.series,b.payment_reference)),text(format!("Émission : {} · Réception : {}",b.cheque_draft.issued_on,b.transaction.date)),transaction_review(a),text("Le chèque est enregistré en attente. Aucun fonds ni règlement de facture n’est comptabilisé.")].spacing(theme::SECTION)
}
fn cheque_detail<'a>(a:&'a App,q:&'a database::Cheque)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    let b=&a.billing;
    let mut form=column![row![controls::icon_action("Retour","back",a.dark,Some(Message::ChequeClose)),text(format!("CHQ-{:06} · {}",q.id,q.client)).size(theme::TITLE)].align_y(iced::Alignment::Center),text(database::money(q.amount,&a.money_mode)).size(26),text(format!("{} · {} {}",q.institution,q.series,q.number)),management_status(q.label(),if q.state=="cleared"{theme::Tone::Success}else if q.state=="rejected"{theme::Tone::Danger}else{theme::Tone::Warning}),text(format!("Dernier état : {}",q.event_date))].spacing(theme::SECTION);
    if !b.receipt_error.is_empty(){form=form.push(crate::ui::controls::feedback(b.receipt_error.clone(),crate::ui::controls::FeedbackKind::Error,a.dark));}
    if !q.reason.is_empty(){form=form.push(text(&q.reason));}
    if b.cheque_action=="cleared"{return form.push(payment_form(a,a.billing.customer_balances.iter().find(|v|v.dentist_id==q.dentist).map_or(0,|v|v.billed-v.paid)));}
    if matches!(b.cheque_action.as_str(),"deposited"|"rejected"){
        form=form.push(controls::labelled("Date (AAAA-MM-JJ)",controls::field("AAAA-MM-JJ",&b.cheque_date).on_input(Message::ChequeDate)));
        if b.cheque_action=="rejected"{form=form.push(controls::labelled("Motif du rejet",controls::field("Motif obligatoire",&b.cheque_reason).on_input(Message::ChequeReason)));}
        return form.push(controls::form_actions(a.dark,Some(("Annuler",Some(Message::PaymentCancel))),None,"Confirmer","check",ActionKind::Primary,Some(Message::ChequeConfirm)));
    }
    if q.state=="received"{form=form.push(controls::action_kind("Remettre à l’encaissement","wallet",a.dark,ActionKind::Primary).on_press(Message::ChequeAction("deposited".into())));}
    if q.state=="deposited"{form=form.push(row![controls::action_kind("Confirmer l’encaissement","check",a.dark,ActionKind::Primary).on_press(Message::ChequeAction("cleared".into())),controls::action_kind("Signaler un rejet","close",a.dark,ActionKind::Secondary).on_press(Message::ChequeAction("rejected".into()))].spacing(theme::SPACE));}
    form
}
fn transaction_fields(a:&App)->iced::Element<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    let mut fields=column![controls::labelled(if a.billing.payment_method=="Chèque"{"Date de réception (AAAA-MM-JJ)"}else{"Date de transaction (AAAA-MM-JJ)"},controls::field("AAAA-MM-JJ",&a.billing.transaction.date).on_input(Message::PaymentDate))].spacing(theme::SPACE);
    if let Some(e)=&a.billing.transaction.evidence{
        fields=fields.push(row![text(format!("Justificatif : {}",e.filename)).width(Length::Fill),controls::icon_action("Retirer le justificatif","close",a.dark,Some(Message::PaymentEvidenceRemove))]);
    }else{fields=fields.push(controls::action_kind("Ajouter un justificatif (facultatif)","folder",a.dark,ActionKind::Secondary).on_press(Message::PaymentEvidenceChoose));}
    fields.push(text("PDF, JPEG ou PNG · 8 Mio maximum").size(theme::CAPTION)).into()
}
fn transaction_review(a:&App)->iced::Element<'_,Message>{
    use iced::widget::column;
    use super::super::theme;
    column![text(format!("Date de transaction : {}",a.billing.transaction.date)),text(format!("Justificatif : {}",a.billing.transaction.evidence.as_ref().map(|e|e.filename.as_str()).unwrap_or("Aucun")))].spacing(theme::SPACE).into()
}
fn refund_form(a:&App)->Column<'_,Message>{
    use iced::widget::column;
    use super::super::{theme,controls};
    let b=&a.billing;let money=|v|database::money(v,&a.money_mode);
    let step=if b.refund_completed.is_some(){2}else if b.refund_plan.is_some(){1}else{0};
    let mut form=column![controls::task_stepper(&["Saisie","Vérification","Confirmation"],step,a.dark),text("Remboursement d’une avance").size(theme::TITLE)].spacing(theme::SECTION);
    if !b.receipt_error.is_empty(){form=form.push(crate::ui::controls::feedback(b.receipt_error.clone(),crate::ui::controls::FeedbackKind::Error,a.dark));}
    if let Some(plan)=&b.refund_completed{if let Some(id)=b.completed_transaction_id{form=form.push(text(format!("Remboursement : REM-{id:06}")).size(theme::HEADING));}return form.push(management_status("Remboursement enregistré",theme::Tone::Success)).push(text(money(plan.amount)).size(26)).push(text(format!("Avance restante : {}",money(plan.available-plan.amount))));}
    if let Some(plan)=&b.refund_plan{
        return form.push(text(format!("Montant à rembourser : {}",money(plan.amount))).size(24))
            .push(text(format!("Avance avant : {} · Après : {}",money(plan.available),money(plan.available-plan.amount))))
            .push(text(format!("Mode : {} · Référence : {}",b.payment_method,b.payment_reference)))
            .push(text(format!("Motif : {}",b.refund_reason))).push(transaction_review(a))
            .push(text("Confirmez uniquement si les fonds ont effectivement été remis au client. Les factures restent inchangées.").size(theme::BODY));
    }
    form=form.push(text(format!("Avance disponible : {}",money(b.credit_available))).size(theme::HEADING))
        .push(controls::labelled("Montant remboursé (DA)",controls::field("Montant",&b.payment_amount).on_input(Message::PaymentAmount)));
    if database::parse_price(&b.payment_amount).is_some_and(|v|v>b.credit_available){form=form.push(management_status("Le montant dépasse l’avance disponible.",theme::Tone::Danger));}
    form.push(controls::labelled("Mode",iced::widget::pick_list(vec!["Espèces","Virement"],Some(b.payment_method.as_str()),|v|Message::PaymentMethod(v.into())).width(Length::Fill).style(theme::dropdown)))
        .push(controls::labelled("Référence (facultative)",controls::field("Référence",&b.payment_reference).on_input(Message::PaymentReference)))
        .push(transaction_fields(a))
        .push(controls::labelled("Motif obligatoire",controls::field("Motif du remboursement",&b.refund_reason).on_input(Message::PaymentRefundReason)))
        .push(text("Enregistrement d’une sortie de fonds réelle, sans modification des factures.").size(theme::CAPTION))
}
/// Fixed action bar: always visible, even for long invoice allocations.
pub(crate) fn payment_bar(a:&App)->iced::Element<'_,Message>{
    use super::super::{theme,controls::{self,ActionKind}};
    let b=&a.billing;
    let cancel=Some(("Annuler",Some(Message::PaymentCancel)));
    let actions=if b.receipt_completed.is_some()||b.refund_completed.is_some()||b.cheque_registered.is_some(){
        controls::review_actions(a.dark,None,"Terminer",Some(Message::PaymentFinish))
    }else if b.cheque_registration.is_some(){
        controls::review_actions(a.dark,Some(Message::PaymentBack),"Enregistrer le chèque",Some(Message::RecordCustomerPayment))
    }else if b.refund_plan.is_some(){
        controls::form_actions(a.dark,cancel,Some(Message::PaymentBack),"Confirmer le remboursement","check",ActionKind::Primary,Some(Message::RecordCustomerPayment))
    }else if let Some(plan)=&b.receipt_plan{
        controls::form_actions(a.dark,cancel,Some(Message::PaymentBack),if b.use_credit{"Confirmer l’affectation"}else{"Confirmer le règlement"},"check",ActionKind::Primary,(plan.advance==0||b.receipt_advance).then_some(Message::RecordCustomerPayment))
    }else{
        controls::form_actions(a.dark,cancel,None,if b.refund_mode{"Vérifier le remboursement"}else{"Vérifier le règlement"},"forward",ActionKind::Primary,Some(Message::PreviewCustomerPayment))
    };
    container(actions).padding([8,theme::PAGE_PADDING]).width(Length::Fill).style(theme::chrome).into()
}

pub(crate) fn payments<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::{theme,controls::{self,ActionKind}};
    if let Some(q)=a.billing.cheques.iter().find(|q|Some(q.id)==a.billing.cheque_selected){return body.push(management_panel(cheque_detail(a,q)));}
    if let Some(b)=a.billing.customer_balances.iter().find(|b|Some(b.dentist_id)==a.billing.payment_customer){
        body=body.push(row![controls::icon_action("Retour aux règlements","back",a.dark,Some(Message::CloseBillingDetail)),text(&b.name).size(theme::TITLE)].align_y(iced::Alignment::Center))
            .push(text(format!("Avance disponible : {}",database::money(b.advance,&a.money_mode))).size(theme::CAPTION))
            .push(controls::action_kind("Relevé de travaux","print",a.dark,ActionKind::Secondary).on_press_maybe((a.billing.payment_amount.trim().is_empty()&&a.billing.payment_reference.trim().is_empty()&&a.billing.receipt_plan.is_none()&&a.documents.pdf_io_job.is_none()).then_some(Message::ExportStatement(b.dentist_id))))
            .push(management_panel(payment_form(a,b.billed-b.paid)));
        if !a.billing.refunds.is_empty()&&!a.billing.refund_mode&&a.billing.receipt_plan.is_none(){
            body=body.push(text("Historique des remboursements").size(theme::HEADING));
            for r in &a.billing.refunds{body=body.push(management_panel(column![row![text(format!("Remboursement #{} · {}",r.id,r.date)).width(Length::Fill),text(database::money(r.amount,&a.money_mode))],text(format!("{} · {} · {}",r.method,r.reference,r.reason)).size(theme::CAPTION),text(&r.actor).size(theme::CAPTION)].spacing(4)));}
        }
        return body;
    }
    if let Some(i)=a.billing.invoices.iter().find(|i|Some(i.id)==a.billing.invoice_id){
        return body.push(row![controls::icon_action("Retour aux règlements","back",a.dark,Some(Message::CloseBillingDetail)),column![text(&i.number).size(theme::TITLE),text(&i.client).size(theme::BODY)]].align_y(iced::Alignment::Center))
            .push(management_panel(payment_form(a,i.total-i.paid)));
    }
    body=body.push(controls::labelled("Rechercher",controls::field("Dentiste ou numéro de facture",&a.search).on_input(Message::Search)));
    if a.cheques_only{
        if a.billing.cheques.is_empty(){return body.push(controls::empty_state("Aucun chèque","Les chèques enregistrés lors des règlements apparaîtront ici."));}
    for q in a.billing.cheques.iter().filter(|q|matches_query(&a.search,&[&q.client,&q.number,&q.institution])){
        body=body.push(registry_panel(registry_header(row![column![text(format!("CHQ-{:06} · {}",q.id,q.client)),text(format!("{} · {}",q.institution,q.label())).size(theme::CAPTION)].width(Length::Fill),text(database::money(q.amount,&a.money_mode))],false,a.dark,Some(Message::ChequeOpen(q.id)))));
    }
        return body;
    }
    body=body.push(text("Encaisser un règlement client").size(theme::HEADING));
    let mut count=0;
    for b in a.billing.customer_balances.iter().filter(|b|Some(b.dentist_id)==a.billing.payment_customer||matches_query(&a.search,&[&b.name])){
        count+=1;
        let remaining=b.billed-b.paid;
        let expanded=a.billing.payment_customer==Some(b.dentist_id);
        let mut card=registry_header(row![dentist_identity(b.name.as_str(),"Compte client",a.dark),text(database::money(remaining,&a.money_mode))],expanded,a.dark,Some(if expanded{Message::CloseBillingDetail}else{Message::SelectPaymentCustomer(b.dentist_id)}));
        if expanded{
            card=card.push(iced::widget::rule::horizontal(1)).push(text(format!("Facturé : {} · Réglé : {}",database::money(b.billed,&a.money_mode),database::money(b.paid,&a.money_mode))));
            card=card.push(text(format!("Avance client disponible : {}",database::money(b.advance,&a.money_mode)))).push(payment_form(a,remaining));
        }
        card=card.push(controls::action_kind("Relevé de travaux","print",a.dark,ActionKind::Secondary).on_press_maybe(a.documents.pdf_io_job.is_none().then_some(Message::ExportStatement(b.dentist_id))));
        body=body.push(registry_panel(card));
    }
    if count==0{body=body.push(controls::empty_state("Aucun compte client correspondant","Recherchez un cabinet dentaire."));}
    body=body.push(text("Ou régler une facture précise").size(theme::HEADING));
    let visible:Vec<_>=a.billing.invoices.iter().filter(|i|Some(i.id)==a.billing.invoice_id||matches_query(&a.search,&[&i.number,&i.client,&i.reference])).collect();
    if visible.is_empty(){return body.push(controls::empty_state("Aucune facture correspondante","Modifiez votre recherche."));}
    let (visible,total)=crate::ui::controls::record_window(visible,a.list_extra,|item|Some(item.id)==a.billing.invoice_id);
    let shown=visible.len();
    for i in visible{
        let expanded=a.billing.invoice_id==Some(i.id);
        let mut card=invoice_registry(a,i,expanded);
        if expanded{
            card=card.push(iced::widget::rule::horizontal(1));
            let remaining=i.total-i.paid;
            if remaining>0||!a.billing.receipt_success.is_empty(){card=card.push(payment_form(a,remaining));}else{card=card.push(text("Cette facture est réglée."));}
            card=card.push(text("Historique des règlements").size(theme::HEADING));
            for p in &a.billing.payments{card=card.push(management_row(row![text(&p.date).width(Length::Fill),text(&p.method),text(&p.reference),text(database::money(p.amount,&a.money_mode))]));}
        }
        body=body.push(registry_panel(card));
    }
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

pub(crate) fn catalogue<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,pick_list};
    use super::super::theme::{self,Tone};
    if a.catalog.catalogue_tab==0{return history_panel(a,standard_prices(a,body));}
    let mut workflow=column![text("Circuits de production").size(18),
        text("Un circuit par type de restauration. Les nouvelles prescriptions utilisent une copie du circuit ; les anciennes restent inchangées.").size(theme::CAPTION),
        pick_list(database::merge_reference(&a.catalog.dental_references,"Type de restauration",&[]),(!a.catalog.workflow_kind.is_empty()).then(||a.catalog.workflow_kind.clone()),Message::WorkflowKind).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Type de restauration").width(Length::Fill)];
    if !a.catalog.workflow_kind.is_empty(){
        for (i,s) in a.catalog.workflow_steps.iter().enumerate(){
            let movable=i>=2&&i<a.catalog.workflow_steps.len().saturating_sub(3);
            workflow=workflow.push(management_row(row![text(format!("{}. {}",i+1,database::stage_label(s))).width(Length::Fill),
                management_status(if movable{"Modulable"}else{"Fixe"},Tone::Neutral),
                crate::ui::controls::icon_action("Monter l’étape","up",a.dark,(movable&&i>2).then_some(Message::WorkflowMove(i,true))),
                crate::ui::controls::icon_action("Descendre l’étape","down",a.dark,(movable&&i+1<a.catalog.workflow_steps.len().saturating_sub(3)).then_some(Message::WorkflowMove(i,false)))]));
        }
        workflow=workflow.push(text("Ajouter / retirer une étape").size(16));
        for (code,label) in database::OPTIONAL{
            let selected=a.catalog.workflow_steps.iter().any(|x|x==code);
            workflow=workflow.push(button(text(format!("{} {}",if selected{"✓"}else{"+"},label))).style(if selected{crate::ui::theme::primary}else{crate::ui::theme::secondary}).padding(theme::CONTROL_PADDING).on_press(Message::WorkflowToggle(code.to_string())));
        }
        workflow=workflow.push(row![crate::ui::controls::action("Enregistrer le circuit","save",a.dark,true).on_press_maybe(database::valid_steps(&a.catalog.workflow_steps).then_some(Message::SaveWorkflow)),button("Circuit standard").style(crate::ui::theme::secondary).on_press(Message::WorkflowReset)].spacing(theme::SPACE));
    }else{workflow=workflow.push(text("Sélectionnez un type de restauration pour consulter son circuit.").size(theme::CAPTION));}
    if a.catalog.catalogue_tab==1{return body.push(management_panel(workflow));}
    body=body.push(management_panel(column![text("Contrôles qualité et retouches").size(18),text("Choisissez une catégorie pour ajouter, modifier ou archiver ses observations prédéfinies. Les contrôles déjà enregistrés restent inchangés.").size(theme::CAPTION),pick_list(database::INSPECTION_CATEGORIES.iter().map(|s|s.to_string()).collect::<Vec<_>>(),database::INSPECTION_CATEGORIES.contains(&a.catalog.ref_category.as_str()).then(||a.catalog.ref_category.clone()),Message::ReferenceCategory).placeholder("Famille de contrôle / retouche").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown).width(Length::Fill)]))
        .push(management_panel(column![text(if database::INSPECTION_CATEGORIES.contains(&a.catalog.ref_category.as_str()){"Modifier les observations prédéfinies"}else{"Référentiel du laboratoire"}).size(18),
            text("Suggestions de prescription, indépendantes des tarifs. Les dossiers existants gardent leurs valeurs.").size(theme::CAPTION),
            pick_list(database::CATEGORIES.iter().map(|s|s.to_string()).collect::<Vec<_>>(),(!a.catalog.ref_category.is_empty()).then(||a.catalog.ref_category.clone()),Message::ReferenceCategory).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Catégorie").width(Length::Fill),
            if a.catalog.ref_category==database::DEFAULT_ZIRCONIA_CATEGORY {
                let products=crate::product_templates::TEMPLATES.iter().filter(|t|t.identity().material=="Zircone").collect::<Vec<_>>();
                let names=products.iter().map(|t|format!("{} — {}",t.brand,t.name)).collect::<Vec<_>>();
                let selected=products.iter().position(|t|t.key==a.catalog.ref_label).map(|i|names[i].clone());
                let choices=products.iter().zip(names.iter()).map(|(t,n)|(n.clone(),t.key.to_owned())).collect::<Vec<_>>();
                let field:iced::Element<'_,Message>=column![
                    text("Choisissez un produit. Une seule préférence active est nécessaire ; archivez les anciennes préférences.").size(theme::CAPTION),
                    pick_list(names,selected,move |name|Message::ReferenceLabel(choices.iter().find(|(n,_)|n==&name).map(|(_,k)|k.clone()).unwrap_or_default())).placeholder("Produit de zircone").width(Length::Fill).style(theme::dropdown),
                    button("Amann Girrbach — Ceramill Zolid Bion").style(theme::secondary).on_press(Message::ReferenceLabel("seed-195".into()))
                ].spacing(theme::SPACE).into();field
            }else{
                let field:iced::Element<'_,Message>=crate::ui::controls::labelled("Libellé",crate::ui::controls::field("",&a.catalog.ref_label).on_input(Message::ReferenceLabel)).into();field
            },
            crate::ui::controls::save_actions(a.dark,Some(("Annuler",Some(Message::CancelReference))),if a.catalog.ref_edit.is_some(){"Enregistrer"}else{"Ajouter au référentiel"},(!a.catalog.ref_label.trim().is_empty()&&!a.catalog.ref_category.is_empty()).then_some(Message::SaveReference))]));
    let entries:Vec<_>=a.catalog.dental_references.iter().filter(|e|(a.catalog.ref_category.is_empty()||a.catalog.ref_category==e.category)&&(Some(e.id)==a.catalog.ref_edit||matches_query(&a.search,&[&e.category,&e.label]))).collect();
    body=body.push(crate::ui::controls::field("Rechercher dans le référentiel",&a.search).on_input(Message::Search))
        .push(management_heading("Références",entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucune référence","Modifiez la catégorie ou la recherche."));}
    for e in entries{
        list=list.push(management_row(row![column![text(if e.category==database::DEFAULT_ZIRCONIA_CATEGORY{crate::product_templates::get(&e.label).map(|t|format!("{} — {}",t.brand,t.name)).unwrap_or_else(||e.label.clone())}else{e.label.clone()}).size(theme::BODY),text(&e.category).size(theme::CAPTION)].width(Length::Fill),
            management_status(if e.active{"Actif"}else{"Archivé"},if e.active{Tone::Success}else{Tone::Neutral}),
            crate::ui::controls::icon_action("Modifier le référentiel","edit",a.dark,Some(Message::EditReference(e.id))),
            button(if e.active{"Archiver"}else{"Réactiver"}).style(crate::ui::theme::quiet).on_press(Message::ReferenceActive(e.id,!e.active))]));
    }
    body.push(management_panel(list))
}

fn graduated_rules<'a>(a:&'a App,item:&'a database::CatalogueItem)->iced::Element<'a,Message>{
    use super::super::{theme,controls};
    use iced::widget::column;
    let c=&a.catalog;
    let mut form=column![row![text(format!("Grille — {} / {}",item.kind,item.material)).size(theme::HEADING).width(Length::Fill),button("Fermer").style(theme::quiet).on_press(Message::CloseRules)].spacing(theme::SPACE),
        text("Prix total par prothèse. Les plages ne doivent pas se chevaucher pour une même configuration. Hors grille : prix convenu obligatoire.").size(theme::CAPTION)].spacing(theme::SPACE);
    for (i,r) in c.rule_draft.iter().enumerate(){
        form=form.push(row![text(r.label()).width(Length::Fill),text(database::money(r.price,&a.money_mode)),controls::icon_action("Retirer la règle","close",a.dark,Some(Message::RemoveRule(i)))].spacing(theme::SPACE));
    }
    form=form.push(row![controls::labelled("Minimum de dents",controls::field("1",&c.rule_min).on_input(Message::RuleMin)),controls::labelled("Maximum de dents",controls::field("32",&c.rule_max).on_input(Message::RuleMax))].spacing(theme::SPACE))
        .push(row![controls::labelled("Côtés",iced::widget::pick_list(vec!["Tous","Unilatéral","Bilatéral"],Some(match c.rule_sides.as_str(){"unilateral"=>"Unilatéral","bilateral"=>"Bilatéral",_=>"Tous"}),|v|Message::RuleSides(match v{"Unilatéral"=>"unilateral","Bilatéral"=>"bilateral",_=>"any"}.into())).width(Length::Fill)),controls::labelled("Groupes",iced::widget::pick_list(vec!["Tous","Contigu","Séparés"],Some(match c.rule_groups.as_str(){"contiguous"=>"Contigu","separate"=>"Séparés",_=>"Tous"}),|v|Message::RuleGroups(match v{"Contigu"=>"contiguous","Séparés"=>"separate",_=>"any"}.into())).width(Length::Fill))].spacing(theme::SPACE))
        .push(controls::labelled("Prix total (DA)",controls::field("",&c.rule_price).on_input(Message::RulePrice)))
        .push(button("Ajouter la règle").style(theme::secondary).on_press(Message::AddRule))
        .push(text("Grille vide : retour au tarif forfaitaire. Les prix déjà convenus restent inchangés. Les deux arcades doivent être chiffrées séparément ou manuellement.").size(theme::CAPTION))
        .push(controls::labelled("Motif obligatoire",controls::field("",&c.rule_reason).on_input(Message::RuleReason)))
        .push(button("Enregistrer la grille").style(theme::primary).on_press_maybe((!c.rule_reason.trim().is_empty()&&database::rules_valid(&c.rule_draft)).then_some(Message::SaveRules)));
    management_panel(form).into()
}

fn invoice_registry<'a>(a:&'a App,i:&'a database::Invoice,expanded:bool)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let (status,tone)=if i.paid>=i.total{("Réglée",Tone::Success)}else if i.paid==0{("Non réglée",Tone::Warning)}else{("Partiellement réglée",Tone::Warning)};
    registry_header(row![crate::profession_icons::dentist(a.dark,32),column![text(&i.number).size(theme::HEADING),text(format!("{} · {}",i.client,crate::order_tools::display_date(&i.date))).size(theme::CAPTION),management_status(status,tone)].spacing(3).width(Length::Fill),column![text(database::money(i.total,&a.money_mode)).size(theme::BODY),text(format!("Reste : {}",database::money(i.total-i.paid,&a.money_mode))).size(theme::CAPTION)].spacing(3)],expanded,a.dark,Some(if expanded{Message::CloseBillingDetail}else{Message::OpenInvoice(i.id)}))
}

fn preparation_panel<'a>(a:&'a App)->iced::Element<'a,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{controls,theme};
    use database::Preparation as Kind;
    let f=&a.preparation;
    let Some(kind)=f.kind else{return text("Choisissez une fiche.").into();};
    let close=button(if f.dirty{"Annuler les modifications"}else{"Retour"}).style(theme::secondary).on_press(Message::ClosePreparation);
    let mut panel=column![row![text(format!("{} · préparation",kind.label())).size(theme::HEADING).width(Length::Fill),close].spacing(8),
        text(if kind.personnel(){"Saisie interne uniquement. Aucun bulletin, calcul de cotisations ou paiement."}else{"Données à vérifier avec le comptable. Aucune règle activée ni facture émise."}).size(theme::CAPTION)].spacing(10);
    if !kind.personnel()&&!f.loaded{
        let mut tabs=row![].spacing(6);
        for k in [Kind::Issuer,Kind::Customer,Kind::Rule]{
            tabs=tabs.push(button(k.label()).style(if kind==k{theme::primary}else{theme::secondary}).on_press_maybe((kind!=k).then_some(Message::Prepare(k))));
        }
        panel=panel.push(tabs);
    }
    let choices:Vec<String>=if kind.personnel(){
        a.personnel.iter().map(|p|format!("{} · #{}",p.name,p.id)).collect()
    }else if kind==Kind::Customer{
        a.dentists.iter().map(|p|format!("{} · #{}",p.name,p.id)).collect()
    }else{Vec::new()};
    let selected=choices.iter().find(|s|s.ends_with(&format!(" · #{}",f.subject))).cloned();
    if !f.loaded{
        if kind.personnel()||kind==Kind::Customer{
            panel=panel.push(pick_list(choices,selected,|s:String|Message::PreparationSubject(s.rsplit_once('#').and_then(|(_,id)|id.parse().ok()).unwrap_or(0)))
                .placeholder(if kind.personnel(){"Choisir un salarié"}else{"Choisir un client"}).style(theme::dropdown));
        }
        if kind==Kind::Rule{panel=panel.push(controls::labelled("Code de la règle",controls::field("",&f.rule_key).on_input(|s|Message::PreparationValue("rule_key",s))));}
        let label=if kind==Kind::Month{"Mois (AAAA-MM)"}else{"Date d’effet (AAAA-MM-JJ)"};
        return management_panel(panel.push(controls::labelled(label,controls::field(label,&f.period).on_input(Message::PreparationPeriod)))
            .push(controls::action("Ouvrir ou créer la fiche","open",a.dark,true).on_press(Message::ReadPreparation)));
    }
    panel=panel.push(text(format!("{} · {} · {}",selected.unwrap_or_else(||kind.label().into()),f.period,
        f.revision.map(|id|format!("Version #{id}")).unwrap_or_else(||"Nouvelle fiche non enregistrée".into()))));
    for pair in kind.fields().chunks(2){
        let mut line=row![].spacing(8);
        for &(key,label) in pair{
            let value=f.values.get(key).map(String::as_str).unwrap_or("");
            line=line.push(container(controls::labelled(label,controls::field("",value).on_input(move|s|Message::PreparationValue(key,s)))).width(Length::Fill));
        }
        panel=panel.push(line);
    }
    panel=panel.push(controls::action("Enregistrer une version pour examen","save",a.dark,true).on_press_maybe(f.dirty.then_some(Message::SavePreparation)));
    if !f.history.is_empty(){panel=panel.push(text("Dernières versions").size(theme::HEADING));}
    for entry in &f.history{panel=panel.push(text(entry).size(theme::CAPTION));}
    management_panel(panel)
}
