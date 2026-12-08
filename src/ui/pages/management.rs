use crate::{App,Message,database};
use crate::validation::quantity_label;
use iced::{Length,widget::{Column,button,row,text,text_input}};
use super::super::components::*;

pub(crate) fn personnel<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let unassigned=a.staff_workload.iter().find(|w|w.personnel_id.is_none()).map(|w|w.pending).unwrap_or(0);
    body=body.push(row![metric("À affecter",unassigned as usize),metric("Techniciens actifs",a.personnel.iter().filter(|p|p.active).count())].spacing(theme::SPACE));
    let entries:Vec<_>=a.personnel.iter().filter(|p|matches_query(&a.search,&[&p.name,&p.specialty])).collect();
    body=body.push(management_panel(column![text("Nouveau collaborateur").size(18),
        text_input("Nom complet",&a.staff_name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StaffName),
        text_input("Spécialité / fonction",&a.staff_specialty).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StaffSpecialty),
        crate::ui::controls::action("Ajouter","add",a.dark,false).padding(theme::CONTROL_PADDING).on_press(Message::AddStaff)]))
        .push(text_input("Rechercher un collaborateur",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
        .push(management_heading("Annuaire du laboratoire",entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(text("Aucun collaborateur correspondant."));}
    for p in entries{
        list=list.push(management_row(row![column![text(&p.name).size(theme::BODY),text(format!("#{} · {}",p.id,p.specialty)).size(theme::CAPTION),text(format!("{} en cours · {} en réception",a.staff_workload.iter().find(|w|w.personnel_id==Some(p.id)).map(|w|w.pending).unwrap_or(0),a.staff_workload.iter().find(|w|w.personnel_id==Some(p.id)).map(|w|w.reception).unwrap_or(0))).size(theme::CAPTION)].width(Length::Fill),
            management_status(if p.active{"Actif"}else{"Inactif"},if p.active{Tone::Success}else{Tone::Neutral}),
            button(if p.active{"Désactiver"}else{"Réactiver"}).style(crate::ui::theme::secondary).padding(theme::CONTROL_PADDING).on_press(Message::StaffActive(p.id,!p.active))]));
    }
    body.push(management_panel(list))
}

pub(crate) fn stock<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let entries:Vec<_>=a.inventory.stock.iter().filter(|i|Some(i.id)==a.inventory.stock_item||matches_query(&a.search,&[&i.name,&i.unit])).collect();
    body=body.push(management_panel(column![text("Nouvel article").size(18),
        text_input("Nom du matériau",&a.inventory.stock_name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockName),
        text_input("Unité (g, ml, pièce…)",&a.inventory.stock_unit).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockUnit),
        text_input("Seuil d’alerte (ex. 2,500)",&a.inventory.stock_threshold).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockThreshold),
        crate::ui::controls::action("Créer l’article","add",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::AddStockItem)]))
        .push(row![metric("Articles",a.inventory.stock.len()),metric("Stock bas",a.inventory.stock.iter().filter(|i|i.balance<=i.threshold).count())].spacing(theme::SPACE))
        .push(text_input("Rechercher un matériau",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
        .push(management_heading("Inventaire — hors lots expirés",entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(text("Aucun article correspondant."));}
    for i in entries{
        list=list.push(management_row(row![column![text(&i.name).size(theme::BODY),text(format!("{} {}",quantity_label(i.balance),i.unit)).size(theme::CAPTION)].width(Length::Fill),
            management_status(if i.balance<=i.threshold{"Stock bas"}else{"Disponible"},if i.balance<=i.threshold{Tone::Warning}else{Tone::Success}),
            button(if a.inventory.stock_item==Some(i.id){"Sélectionné"}else{"Ouvrir"}).style(if a.inventory.stock_item==Some(i.id){crate::ui::theme::primary}else{crate::ui::theme::secondary}).padding(theme::CONTROL_PADDING).on_press(Message::SelectStockItem(i.id))]));
    }
    body=body.push(management_panel(list));
    if let Some(item)=a.inventory.stock.iter().find(|i|Some(i.id)==a.inventory.stock_item){
        let mut lots=column![text(format!("Lots — {}",item.name)).size(18),
            text_input("Numéro du lot",&a.inventory.lot_batch).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::LotBatch),
            text_input("Expiration AAAA-MM-JJ (facultative)",&a.inventory.lot_expiry).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::LotExpiry),
            crate::ui::controls::action("Créer le lot","add",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::AddStockLot)];
        for l in &a.inventory.lots{
            lots=lots.push(management_row(row![column![text(&l.batch),text(format!("{} · {}",quantity_label(l.balance),l.expiry)).size(theme::CAPTION)].width(Length::Fill),
                management_status(if l.expired{"Expiré"}else{"Non expiré"},if l.expired{Tone::Danger}else{Tone::Neutral}),
                button(if a.inventory.stock_lot==Some(l.id){"Sélectionné"}else{"Ouvrir"}).style(if a.inventory.stock_lot==Some(l.id){crate::ui::theme::primary}else{crate::ui::theme::secondary}).padding(theme::CONTROL_PADDING).on_press(Message::SelectStockLot(l.id))]));
        }
        body=body.push(management_panel(lots));
    }
    if let Some(l)=a.inventory.lots.iter().find(|l|Some(l.id)==a.inventory.stock_lot){
        if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){
            body=body.push(management_panel(column![text(format!("Coût actuel par unité : {}",l.unit_cost.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))),
                row![text_input("Coût d’achat par unité (DA)",&a.inventory.lot_cost).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::LotCost),crate::ui::controls::action("Enregistrer","save",a.dark,true).on_press(Message::SaveLotCost)].spacing(theme::SPACE),
                text("Le nouveau coût s’applique aux sorties futures uniquement.").size(theme::CAPTION)]));
        }
        body=body.push(management_panel(column![text(format!("Mouvement de stock — {}",l.batch)).size(18),
            text_input("Quantité (3 décimales maximum)",&a.inventory.stock_quantity).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockQuantity),
            text_input("Motif obligatoire",&a.inventory.stock_reason).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockReason),
            text_input("ID prothèse pour consommation (facultatif)",&a.inventory.stock_prosthesis).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::StockProsthesis),
            row![crate::ui::controls::action("Entrée","add",a.dark,true).on_press(Message::MoveStock(true)),crate::ui::controls::action("Sortie","upload",a.dark,false).on_press(Message::MoveStock(false))].spacing(theme::SPACE)]));
        let mut history=column![text("Historique des mouvements").size(18)];
        for m in &a.inventory.movements{history=history.push(management_row(row![column![text(&m.reason),text(format!("{} · {}",m.date,m.prosthesis.map(|p|format!("Prothèse #{p}")).unwrap_or_default())).size(theme::CAPTION)].width(Length::Fill),text(quantity_label(m.delta))]));}
        body=body.push(management_panel(history));
    }
    body
}

fn standard_prices<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,pick_list};
    use super::super::theme::{self,Tone};
    let kinds=database::merge_reference(&a.catalog.dental_references,"Type de restauration",crate::dental_catalogue::TYPES);
    let materials=database::merge_reference(&a.catalog.dental_references,"Matériau",crate::dental_catalogue::MATERIALS);
    let identity:iced::Element<'_,Message>=if a.catalog.tariff_edit.is_some(){
        text(format!("{} / {}",a.catalog.cat_kind,a.catalog.cat_material)).size(17).into()
    }else{
        row![pick_list(kinds,(!a.catalog.cat_kind.is_empty()).then(||a.catalog.cat_kind.clone()),Message::CatKind).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Restauration").width(Length::Fill),
            pick_list(materials,(!a.catalog.cat_material.is_empty()).then(||a.catalog.cat_material.clone()),Message::CatMaterial).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Matériau").width(Length::Fill)].spacing(theme::SPACE).into()
    };
    let money=|v|database::money(v,&a.money_mode);
    let cost=|v:Option<i64>|v.map(money).unwrap_or_else(||"Non renseigné".into());
    body=body.push(row![text("Prestations et tarifs").size(20).width(Length::Fill),crate::ui::controls::action("Nouvelle prestation","add",a.dark,true).on_press(Message::NewTariff)]);
    if a.catalog.tariff_form{body=body.push(management_panel(column![text(if a.catalog.tariff_edit.is_some(){"Modifier le tarif standard"}else{"Nouveau tarif standard"}).size(18),identity,
        row![iced::widget::radio("Par restauration",false,Some(a.catalog.tariff_per_element),Message::TariffUnit).size(18).text_size(14),
            iced::widget::radio("Par élément FDI",true,Some(a.catalog.tariff_per_element),Message::TariffUnit).size(18).text_size(14)].spacing(theme::SPACE),
        text_input("Prix de vente par unité choisie (DA)",&a.catalog.cat_price).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CatPrice),
        text("Coût de production estimé — saisir 0 si aucun coût, laisser vide si inconnu").size(theme::CAPTION),
        text_input("Matière par unité (DA)",&a.catalog.tariff_material_cost).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::TariffMaterialCost),
        text_input("Main-d’œuvre par unité (DA)",&a.catalog.tariff_labour_cost).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::TariffLabourCost),
        text_input("Frais fixes par restauration (DA)",&a.catalog.tariff_fixed_cost).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::TariffFixedCost),
        text_input("Motif du changement (facultatif)",&a.catalog.tariff_reason).padding([7,10]).size(14).style(theme::input).on_input(Message::TariffReason),
        row![crate::ui::controls::action("Enregistrer le tarif","save",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::AddCatalogue),crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelTariff)].spacing(theme::SPACE)
    ]));}
    let standards:Vec<_>=a.catalog.catalogue.iter().filter(|c|Some(c.id)==a.catalog.tariff_edit||matches_query(&a.search,&[&c.kind,&c.material])).collect();
    body=body
        .push(text_input("Rechercher une prestation ou un matériau",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
        .push(management_heading("Tarifs standards du laboratoire",standards.len()));
    let mut list=column![];
    if standards.is_empty(){list=list.push(text("Aucun tarif standard correspondant."));}
    for c in standards{
        let complete=c.material_cost.is_some()&&c.labour_cost.is_some()&&c.fixed_cost.is_some();
        list=list.push(management_row(row![
            column![text(format!("{} / {}",c.kind,c.material)).size(theme::BODY),
                text(format!("Vente : {} / {}",money(c.price_minor),if c.per_element{"élément"}else{"restauration"})).size(theme::CAPTION),
                text(format!("Matière : {} · Main-d’œuvre : {}",cost(c.material_cost),cost(c.labour_cost))).size(theme::CAPTION),
                text(format!("Frais fixes : {}",cost(c.fixed_cost))).size(theme::CAPTION)].spacing(3).width(Length::Fill),
            management_status(if complete{"Coûts renseignés"}else{"Coûts incomplets"},if complete{Tone::Success}else{Tone::Warning}),
            crate::ui::controls::icon_action("Modifier le tarif","edit",a.dark,Some(Message::EditTariff(c.id))),button("Historique").style(theme::quiet).on_press(Message::ShowTariffHistory(c.id,None))]));
    }
    body.push(management_panel(list))
}
pub(crate) fn prices<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme;
    let money=|v|database::money(v,&a.money_mode);
    let negotiated:Vec<_>=a.catalog.prices.iter().filter(|p|a.catalog.price_dentist.is_none_or(|d|d==p.dentist_id)&&matches_query(&a.search,&[&p.dentist,&p.item])).collect();
    body=body.push(button("‹ Dentistes").style(theme::quiet).on_press(Message::Navigate(crate::Page::Dentists)));
    body=body.push(management_panel(column![text("Tarif spécifique par dentiste et prestation").size(18),
            text("Le tarif négocié utilise la même unité de facturation que le tarif standard.").size(theme::CAPTION),
            text_input("Rechercher un dentiste",&a.client_query).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ClientQuery),
            selector(a.dentists.iter().filter(|d|d.active).map(|d|(d.id,d.name.clone())).collect(),&a.client_query,a.catalog.price_dentist,Message::PriceDentist),
            text_input("Rechercher une prestation",&a.catalog.catalogue_query).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CatalogueQuery),
            selector(a.catalog.catalogue.iter().map(|c|(c.id,format!("{} / {}",c.kind,c.material))).collect(),&a.catalog.catalogue_query,a.catalog.price_item,Message::PriceItem),
            text_input("Tarif personnalisé (DA)",&a.catalog.custom_price).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CustomPrice),
            text_input("Motif (facultatif)",&a.catalog.tariff_reason).padding([7,10]).size(14).style(theme::input).on_input(Message::TariffReason),
            crate::ui::controls::action("Enregistrer le tarif","save",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::SavePrice)]))
        .push(management_heading("Tarifs négociés",negotiated.len()));
    let mut list=column![];
    if negotiated.is_empty(){list=list.push(text("Aucun tarif négocié correspondant."));}
    for p in negotiated{
        list=list.push(management_row(row![column![text(&p.dentist).size(theme::BODY),text(&p.item).size(theme::CAPTION)].width(Length::Fill),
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
    body=body.push(management_panel(column![text("Nouvelle dépense").size(18),
        text_input("Catégorie (matériaux, loyer, transport…)",&a.expense_category).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ExpenseCategory),
        text_input("Description",&a.expense_description).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ExpenseDescription),
        text_input("Montant (DA)",&a.expense_amount).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ExpenseAmount),
        text_input("Date AAAA-MM-JJ (vide = aujourd’hui)",&a.expense_date).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ExpenseDate),
        crate::ui::controls::action("Enregistrer","save",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::AddExpense)]))
        .push(text_input("Rechercher par catégorie, description ou date",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
        .push(management_heading("Dépenses enregistrées",entries.len()))
        .push(text(format!("Total des résultats : {}",total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Hors limites".into()))).size(18));
    let mut list=column![];
    if entries.is_empty(){list=list.push(text("Aucune dépense correspondante."));}
    for e in entries{
        list=list.push(management_row(row![column![text(&e.description).size(theme::BODY),text(format!("{} · {}",e.date,e.category)).size(theme::CAPTION)].width(Length::Fill),text(database::money(e.amount,&a.money_mode))]));
    }
    body.push(management_panel(list))
}

pub(crate) fn statistics<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    let f=&a.finance;
    let money=|v|database::money(v,&a.money_mode);
    let metric=|label:&'static str,value:String|container(column![text(label).size(13),text(value).size(23)].spacing(5)).style(theme::panel).padding(12).width(Length::Fill);
    let mut tabs=row![].spacing(6);
    for (tab,label) in [(0,"Vue d’ensemble"),(1,"Rentabilité"),(2,"Détail clients")]{
        tabs=tabs.push(button(label).style(if a.finance_tab==tab{theme::primary}else{theme::secondary}).on_press(Message::FinanceTab(tab)));
    }
    body=body.push(tabs).push(row![text_input("Mois AAAA-MM (vide = tout)",&a.finance_month).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::FinanceMonth),crate::ui::controls::action("Actualiser","refresh",a.dark,false).on_press(Message::Refresh)].spacing(8));
    if a.finance_tab==0{return body
        .push(text("Facturation et trésorerie — période sélectionnée").size(20))
        .push(row![metric("Facturé",money(f.billed)),metric("Encaissé",money(f.received))].spacing(8))
        .push(row![metric("Solde actuel des factures",money(f.outstanding)),metric("Dépenses enregistrées",money(f.expenses))].spacing(8))
        .push(metric("Flux net de trésorerie",f.received.checked_sub(f.expenses).map(money).unwrap_or_else(||"Hors limites".into())))
        .push(text("Flux net = encaissements − dépenses enregistrées. Ce n’est pas le bénéfice comptable.").size(12))
        .push(text("Commandes livrées — situation actuelle").size(20))
        .push(row![metric("Prêtes à facturer",money(f.pending_billing)),metric("Commandes à régulariser",f.blocked_orders.to_string())].spacing(8))
        .push(crate::ui::controls::action("Ouvrir la facturation","open",a.dark,false).on_press(Message::Navigate(crate::Page::Invoices)));}
    if a.finance_tab==1{body=body
        .push(text("Rentabilité estimée — lignes facturées avec coût connu").size(20))
        .push(row![metric("Ventes correspondantes",money(f.matched_sales)),metric("Coûts estimés",money(f.known_cost))].spacing(8))
        .push(metric("Marge brute estimée",if f.costed_lines==0{"Non disponible".into()}else{f.matched_sales.checked_sub(f.known_cost).map(money).unwrap_or_else(||"Hors limites".into())}))
        .push(text(format!("{} lignes avec coût estimé · {} lignes sans coût estimé (hors détails historiques importés).",f.costed_lines,f.uncosted_lines)).size(13))
        .push(text("Estimation partielle, distincte du résultat comptable.").size(12))
        .push(text("Rentabilité sur coûts enregistrés et vérifiés").size(20))
        .push(row![metric("Ventes correspondantes",money(f.reviewed_actual_sales)),metric("Coûts vérifiés",money(f.reviewed_actual_cost))].spacing(8))
        .push(metric("Marge sur coûts vérifiés",if f.reviewed_actual_lines==0{"Non disponible".into()}else{f.reviewed_actual_sales.checked_sub(f.reviewed_actual_cost).map(money).unwrap_or_else(||"Hors limites".into())}))
        .push(text(format!("{} lignes facturées avec coût complet confirmé. Ne constitue pas un bénéfice comptable.",f.reviewed_actual_lines)).size(12));}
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
        .push(text("Période de facturation sélectionnée. Les coûts partiels ne participent pas aux marges. Hors détails historiques sans lien prothétique.").size(12));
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
        let mut panel=column![row![text(dentist).size(18).width(Length::Fill),button(if expanded{"Réduire"}else{"Détails"}).style(theme::quiet).on_press(Message::ProfitDentist(dentist_id))],text(if valid{summary(&group)}else{"Total hors limites".into()}).size(13)].spacing(8);
        if expanded{for ((reference,order_id),lines) in orders {
            let mut subtotal=database::ProfitGroup::default();
            let valid=lines.iter().all(|l|subtotal.add(l).is_some());
            panel=panel.push(iced::widget::horizontal_rule(1))
                .push(row![text(reference).size(16).width(Length::Fill),button(if a.profit_order==Some(order_id){"Réduire"}else{"Prothèses"}).style(theme::quiet).on_press(Message::ProfitOrder(order_id))])
                .push(text(if valid{summary(&subtotal)}else{"Total hors limites".into()}).size(12));
            if a.profit_order==Some(order_id){for l in lines {
                let status=if l.actual.is_some(){"Vérifié".to_owned()}else if l.unknown_material>0{
                    format!("Incomplet · {} sortie(s) sans coût",l.unknown_material)
                }else{"À vérifier".into()};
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
    use super::super::theme;
    let unpaid=a.billing.invoices.iter().filter(|i|i.paid<i.total).count();
    let paid=a.billing.invoices.len()-unpaid;
    let mut tabs=row![].spacing(6);
    for (tab,label) in [(0,format!("À facturer ({})",a.billing.invoice_candidates.len())),(1,format!("Factures ({})",a.billing.invoices.len())),(2,format!("Impayés ({unpaid})")),(3,format!("Réglées ({paid})"))]{
        tabs=tabs.push(button(text(label)).style(if a.billing.invoice_tab==tab{theme::primary}else{theme::secondary}).on_press(Message::InvoiceTab(tab)));
    }
    body=body.push(tabs).push(text_input("Rechercher par client ou référence",&a.search).padding([7,10]).size(14).style(theme::input).on_input(Message::Search));
    if a.billing.invoice_tab==0{
    let ready=a.billing.invoice_candidates.iter().filter(|c|c.blocker.is_none()).count();
    let selected:Vec<_>=a.billing.invoice_selection.iter().filter_map(|id|a.billing.invoice_candidates.iter().find(|c|c.order==*id)).collect();
    let selected_dentist=selected.first().map(|c|c.dentist);
    body=body.push(text(format!("À facturer : {} · À régulariser : {}",ready,a.billing.invoice_candidates.len()-ready)).size(20))
        .push(text("Sélectionnez une ou plusieurs commandes livrées du même dentiste. Vérifiez les prix avant émission.").size(13));
    if a.billing.invoice_candidates.is_empty(){body=body.push(text("Aucune commande livrée en attente de facture.").size(14));}
    let mut groups=std::collections::BTreeMap::<(String,i64),Vec<&database::InvoiceCandidate>>::new();
    for c in &a.billing.invoice_candidates{if !matches_query(&a.search,&[&c.client,&c.reference]){continue;}groups.entry((c.client.clone(),c.dentist)).or_default().push(c);}
    for ((client,dentist),candidates) in groups{
        let eligible=candidates.iter().filter(|c|c.blocker.is_none()).count();
        let same=selected_dentist.is_none_or(|id|id==dentist);
        let mut group=column![row![text(format!("{client} · {} commande(s)",candidates.len())).size(17).width(Length::Fill),
            button("Tout sélectionner").style(crate::ui::theme::secondary).on_press_maybe((same&&eligible>0&&eligible<=100).then_some(Message::SelectInvoiceDentist(dentist)))].spacing(8)].spacing(6);
        for c in candidates{
            let status=c.blocker.as_deref().unwrap_or("Prête à facturer");
            let amount=c.total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into());
            let checked=a.billing.invoice_selection.contains(&c.order);
            group=group.push(row![iced::widget::checkbox("",checked).size(18).on_toggle_maybe((checked||(same&&c.blocker.is_none()&&a.billing.invoice_selection.len()<100)).then_some({let order=c.order;move |_|Message::ToggleInvoiceOrder(order)})),
                column![text(c.reference.clone()).size(15),text(status).size(12)].spacing(3).width(Length::Fill),text(amount),
                crate::ui::controls::icon_action("Détails de la commande","eye",a.dark,Some(Message::InvoiceOrder(c.order)))].spacing(8).align_y(iced::Alignment::Center));
        }
        body=body.push(container(group).style(theme::panel).padding(10).width(Length::Fill));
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
            text(format!("{} · {} commande(s)",selected[0].client,selected.len()))].spacing(8);
        for c in selected{
            detail=detail.push(iced::widget::horizontal_rule(1)).push(text(c.reference.clone()).size(16));
            for line in &c.lines{
                detail=detail.push(row![column![text(&line.description),text(if line.provisional{"Tarif actuel à confirmer"}else{"Prix convenu enregistré"}).size(12)].width(Length::Fill),text(line.amount.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Tarif manquant".into()))].spacing(8));
            }
        }
        detail=detail.push(iced::widget::horizontal_rule(1)).push(text(format!("Sous-total : {}",total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Incomplet".into()))))
            .push(text_input("Remise globale (DA), facultative",&a.billing.invoice_discount).padding([7,10]).size(14).style(theme::input).on_input(Message::InvoiceDiscount))
            .push(text(format!("Total net : {}",net.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Remise invalide".into()))).size(22))
            .push(text(format!("Numéro automatique proposé : {}",a.billing.suggested_invoice_number)).size(14))
            .push(text_input("Numéro manuel (facultatif)",&a.billing.invoice_number).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::InvoiceNumber))
            .push(text("Le numéro définitif est attribué lors de la confirmation.").size(12))
            .push(crate::ui::controls::action("Confirmer et créer la facture","check",a.dark,true).on_press_maybe(valid.then_some(Message::IssueInvoice)));
        body=body.push(container(detail).style(theme::panel).padding(12).width(Length::Fill));
    }
    return body;
    }
    body=body.push(invoice_header());
    for i in &a.billing.invoices{if (a.billing.invoice_tab==1||(a.billing.invoice_tab==2&&i.paid<i.total)||(a.billing.invoice_tab==3&&i.paid>=i.total))&&format!("{} {} {}",i.number,i.client,i.reference).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(invoice_row(i,&a.money_mode));}}
    if let Some(i)=a.billing.invoices.iter().find(|i|Some(i.id)==a.billing.invoice_id){
        let mut detail=column![text(format!("Facture {} — {}",i.number,i.date)).size(20)].spacing(8);
        for line in &a.billing.invoice_lines{detail=detail.push(row![text(&line.description).width(Length::Fill),text(database::money(line.amount,"dzd"))].spacing(8));}
        if a.billing.issued_discount>0{detail=detail.push(text(format!("Remise appliquée : {} (lignes nettes)",database::money(a.billing.issued_discount,"dzd"))));}
        detail=detail.push(text(format!("Total : {}",database::money(i.total,"dzd"))).size(20)).push(text(format!("Réglé : {} · Reste : {}",database::money(i.paid,"dzd"),database::money(i.total-i.paid,"dzd")))).push(crate::ui::controls::action("Ouvrir le PDF","download",a.dark,false).on_press(Message::ExportInvoice(i.id)));
        body=body.push(container(detail).style(theme::panel).padding(12).width(Length::Fill));
    }
    body
}

fn payment_form(a:&App,remaining:i64)->Column<'_,Message>{
    use iced::widget::column;
    use super::super::theme;
    let mut form=column![text_input("Montant du règlement (DA)",&a.billing.payment_amount).padding([7,10]).size(14).style(theme::input).on_input(Message::PaymentAmount)].spacing(theme::SPACE);
    for method in database::PAYMENT_METHODS{
        form=form.push(iced::widget::radio(method,method,Some(a.billing.payment_method.as_str()),|v|Message::PaymentMethod(v.into())).size(18).text_size(14));
    }
    form=form.push(text_input("Référence (facultative)",&a.billing.payment_reference).padding([7,10]).size(14).style(theme::input).on_input(Message::PaymentReference))
        .push(button("Vérifier le règlement").style(theme::secondary).on_press_maybe(database::parse_price(&a.billing.payment_amount).is_some_and(|v|v>0&&v<=remaining).then_some(Message::PreviewCustomerPayment)));
    for part in &a.billing.payment_preview{
        form=form.push(row![text(&part.number).width(Length::Fill),text(database::money(part.amount,&a.money_mode)),text(format!("Reste : {}",database::money(part.due-part.amount,&a.money_mode)))]);
    }
    if !a.billing.payment_preview.is_empty(){form=form.push(crate::ui::controls::action("Confirmer le versement","check",a.dark,true).on_press(Message::RecordCustomerPayment));}
    form
}

pub(crate) fn payments<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
            use iced::widget::column;
            use super::super::theme;
            body=body.push(text("Comptes clients").size(20));
            let mut accounts=column![];
            for b in a.billing.customer_balances.iter().filter(|b|b.billed>b.paid||a.billing.payment_customer==Some(b.dentist_id)){
                accounts=accounts.push(management_row(row![text(&b.name).width(Length::Fill),text(database::money(b.billed-b.paid,&a.money_mode)),button("Compte").style(theme::secondary).on_press(Message::SelectPaymentCustomer(b.dentist_id))]));
            }
            body=body.push(management_panel(accounts));
            if let Some(b)=a.billing.customer_balances.iter().find(|b|Some(b.dentist_id)==a.billing.payment_customer){
                let remaining=b.billed-b.paid;
                let mut form=column![text(&b.name).size(20),text(format!("Facturé : {} · Réglé : {}",database::money(b.billed,&a.money_mode),database::money(b.paid,&a.money_mode))),text(format!("Solde : {}",database::money(remaining,&a.money_mode))).size(22)];
                if remaining>0{
                    form=form.push(text("Le versement est réparti sur les factures impayées les plus anciennes.").size(13)).push(payment_form(a,remaining));
                }
                body=body.push(management_panel(form));
            }
            body=body.push(text("Règlement par facture").size(20));
            body=body.push(text_input("Rechercher facture ou client",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search)).push(invoice_header());
            for i in &a.billing.invoices {if format!("{} {} {}",i.number,i.client,i.reference).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(invoice_row(i,&a.money_mode));}}
            if let Some(i)=a.billing.invoices.iter().find(|i|Some(i.id)==a.billing.invoice_id){
                body=body.push(text(format!("Solde restant : {}",database::money(i.total-i.paid,&a.money_mode))).size(20));
                if i.paid<i.total{
                    body=body.push(management_panel(payment_form(a,i.total-i.paid)));
                }
                body=body.push(text("Historique des règlements").size(20));
                for p in &a.billing.payments{body=body.push(text(format!("{} | {} | {} | {}",p.date,p.method,p.reference,database::money(p.amount,&a.money_mode))));}
            }
    body
}

pub(crate) fn catalogue<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,pick_list};
    use super::super::theme::{self,Tone};
    let mut tabs=row![].spacing(6);
    for (tab,label) in [(0,"Prestations et tarifs"),(1,"Circuits"),(2,"Référentiels et qualité")]{
        tabs=tabs.push(button(label).style(if a.catalog.catalogue_tab==tab{theme::primary}else{theme::secondary}).on_press(Message::CatalogueTab(tab)));
    }
    body=body.push(tabs);
    if a.catalog.catalogue_tab==0{return history_panel(a,standard_prices(a,body));}
    let mut workflow=column![text("Circuits de production").size(18),
        text("Un circuit par type de restauration. Les nouvelles prescriptions utilisent une copie du circuit ; les anciennes restent inchangées.").size(theme::CAPTION),
        pick_list(database::merge_reference(&a.catalog.dental_references,"Type de restauration",&[]),(!a.catalog.workflow_kind.is_empty()).then(||a.catalog.workflow_kind.clone()),Message::WorkflowKind).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Type de restauration").width(Length::Fill)];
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
    body=body.push(management_panel(column![text("Contrôles qualité et retouches").size(18),text("Choisissez une catégorie pour ajouter, modifier ou archiver ses observations prédéfinies. Les contrôles déjà enregistrés restent inchangés.").size(theme::CAPTION),pick_list(database::INSPECTION_CATEGORIES.iter().map(|s|s.to_string()).collect::<Vec<_>>(),database::INSPECTION_CATEGORIES.contains(&a.catalog.ref_category.as_str()).then(||a.catalog.ref_category.clone()),Message::ReferenceCategory).placeholder("Famille de contrôle / retouche").padding([7,10]).text_size(14).style(theme::dropdown).width(Length::Fill)]))
        .push(management_panel(column![text(if database::INSPECTION_CATEGORIES.contains(&a.catalog.ref_category.as_str()){"Modifier les observations prédéfinies"}else{"Référentiel dentaire"}).size(18),
            text("Suggestions de prescription, indépendantes des tarifs. Les dossiers existants gardent leurs valeurs.").size(theme::CAPTION),
            pick_list(database::CATEGORIES.iter().map(|s|s.to_string()).collect::<Vec<_>>(),(!a.catalog.ref_category.is_empty()).then(||a.catalog.ref_category.clone()),Message::ReferenceCategory).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Catégorie").width(Length::Fill),
            text_input("Libellé",&a.catalog.ref_label).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ReferenceLabel),
            row![button(if a.catalog.ref_edit.is_some(){"Enregistrer"}else{"Ajouter au référentiel"}).padding(theme::CONTROL_PADDING).on_press(Message::SaveReference),crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelReference)].spacing(theme::SPACE)]));
    let entries:Vec<_>=a.catalog.dental_references.iter().filter(|e|(a.catalog.ref_category.is_empty()||a.catalog.ref_category==e.category)&&(Some(e.id)==a.catalog.ref_edit||matches_query(&a.search,&[&e.category,&e.label]))).collect();
    body=body.push(text_input("Rechercher dans le référentiel",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
        .push(management_heading("Références",entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(text("Aucune référence correspondante."));}
    for e in entries{
        list=list.push(management_row(row![column![text(&e.label).size(theme::BODY),text(&e.category).size(theme::CAPTION)].width(Length::Fill),
            management_status(if e.active{"Actif"}else{"Archivé"},if e.active{Tone::Success}else{Tone::Neutral}),
            crate::ui::controls::icon_action("Modifier le référentiel","edit",a.dark,Some(Message::EditReference(e.id))),
            button(if e.active{"Archiver"}else{"Réactiver"}).style(crate::ui::theme::quiet).on_press(Message::ReferenceActive(e.id,!e.active))]));
    }
    body.push(management_panel(list))
}
