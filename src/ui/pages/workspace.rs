use crate::app::ProductionEditor;
use crate::{App,Message,database,OrderFilter};
use iced::{Length,widget::{Column,Row,button,row,text,text_input}};
use super::super::components::*;

fn case_tabs<'a>(a:&'a App,tabs:&[(&'static str,&'static str,crate::app::state::CaseTab)])->Row<'a,Message>{
    use super::super::{controls,theme};
    let mut row=row![].spacing(theme::SPACE);
    for (label,icon,tab) in tabs{
        row=row.push(controls::action_kind(*label,*icon,a.dark,if a.case.tab==*tab{controls::ActionKind::Primary}else{controls::ActionKind::Secondary}).on_press(Message::DossierTab(*tab)));
    }
    let followups=vec![CaseFollowupChoice(crate::app::state::CaseTab::Traceability),CaseFollowupChoice(crate::app::state::CaseTab::History)];
    let selected=followups.iter().find(|choice|choice.0==a.case.tab).copied();
    row.push(iced::widget::pick_list(followups,selected,|choice|Message::DossierTab(choice.0)).placeholder("Suivi…").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))
}

pub(crate) fn home<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::{theme::{self,Tone},controls::{self,ActionKind}};
    use crate::auth::Role;
    let Some(user)=a.account.as_ref()else{return body;};
    let admin=user.role==Role::Admin;
    let production=admin||user.role==Role::Technician;
    let office=admin||user.role==Role::Secretary;
    let mut shortcuts=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    if office{shortcuts=shortcuts.push(controls::action_kind("Nouvelle commande","add",a.dark,ActionKind::Primary).on_press(Message::HomeNewOrder));}
    if production{shortcuts=shortcuts.push(controls::action_kind("Production","tooth",a.dark,if office{ActionKind::Secondary}else{ActionKind::Primary}).on_press(Message::Navigate(crate::Page::Production)));}
    if office{shortcuts=shortcuts.push(controls::action_kind("Livraisons","truck",a.dark,ActionKind::Secondary).on_press(Message::Navigate(crate::Page::Deliveries)));}
    body=body.push(text("Aujourd’hui au laboratoire").size(theme::TITLE)).push(text(crate::order_tools::display_date(&a.home_date)).size(theme::CAPTION))
        .push(crate::ui::controls::horizontal(shortcuts))
        .push(scan_field(a));
    let active:Vec<_>=a.orders.iter().filter(|o|!matches!(o.status.as_str(),"cancelled"|"delivered")).collect();
    let mut jobs=Vec::new();let mut ready=Vec::new();let mut reception=Vec::new();
    for o in &active{
        let items=a.registry_prostheses.get(&o.id).map(Vec::as_slice).unwrap_or(&[]);
        if office&&items.is_empty(){reception.push(*o);}
        for p in items{
            if p.stage=="livree"{continue;}
            if p.stage=="prete"{ready.push((*o,p));}
            else if production||office{jobs.push((*o,p));}
        }
    }
    jobs.sort_by_key(|(o,p)|(o.due.is_empty(),o.due.clone(),!(user.personnel_id.is_some()&&user.personnel_id==p.personnel_id),o.id,p.id));
    let urgent:Vec<_>=jobs.iter().copied().filter(|(o,_)|o.overdue||o.today).collect();
    let work_destination=if production{crate::Page::Production}else{crate::Page::Orders};
    let mut priority=column![].spacing(theme::SPACE);
    if urgent.is_empty(){priority=priority.push(text("Aucune prothèse en retard ou à échéance aujourd’hui.").size(theme::BODY));}
    for (o,p) in urgent.iter().take(6){priority=priority.push(home_job(a,o,p,work_destination));}
    body=body.push(home_section(a,"Priorités de production",urgent.len(),work_destination,priority));
    if office&&!reception.is_empty(){
        let mut queue=column![].spacing(theme::SPACE);
        for o in reception.iter().take(4){
            queue=queue.push(home_link(a,row![crate::nav_icons::icon("tooth",a.dark,false),column![text(&o.reference).size(theme::BODY),text(&o.dentist).size(theme::CAPTION)].width(Length::Fill),management_status("Sans prescription",Tone::Warning)],Message::HomeOpenOrder(o.id,None,crate::Page::Orders)));
        }
        body=body.push(home_section(a,"Réception à compléter",reception.len(),crate::Page::Orders,queue));
    }
    let mut queue=column![].spacing(theme::SPACE);
    let destination=if office{crate::Page::Deliveries}else{crate::Page::Production};
    if ready.is_empty(){queue=queue.push(text("Aucune prothèse prête à remettre.").size(theme::BODY));}
    for (o,p) in ready.iter().take(5){queue=queue.push(home_job(a,o,p,destination));}
    body=body.push(home_section(a,"Prêtes à livrer",ready.len(),destination,queue));
    let upcoming:Vec<_>=jobs.iter().copied().filter(|(o,_)|!o.overdue&&!o.today).collect();
    let mut next=column![].spacing(theme::SPACE);
    if upcoming.is_empty(){next=next.push(text("Aucune autre prothèse en cours.").size(theme::BODY));}
    for (o,p) in upcoming.iter().take(6){next=next.push(home_job(a,o,p,work_destination));}
    body=body.push(home_section(a,"Prochains travaux",upcoming.len(),work_destination,next));
    if production{
        let mut alerts:Vec<_>=a.inventory.stock.iter().filter(|i|i.balance<=i.threshold||i.expired_lots>0||i.expiring_lots>0).collect();
        alerts.sort_by_key(|i|(i.balance!=0,i.expired_lots==0,i.balance>i.threshold,i.expiring_lots==0,i.id));
        if !alerts.is_empty(){
            let mut queue=column![].spacing(theme::SPACE);
            for i in alerts.iter().take(4){
                let status=if i.balance==0{"Rupture"}else if i.expired_lots>0{"Lot expiré"}else if i.balance<=i.threshold{"Stock bas"}else{"Péremption proche"};
                queue=queue.push(home_link(a,row![crate::material_icons::icon(&i.name,a.dark,32),column![text(&i.name),text(format!("{} {} disponibles",crate::validation::quantity_label(i.balance),i.unit)).size(theme::CAPTION)].width(Length::Fill),management_status(status,if i.balance==0||i.expired_lots>0{Tone::Danger}else{Tone::Warning})],Message::HomeStock(i.id)));
            }
            body=body.push(home_section(a,"Alertes matières",alerts.len(),crate::Page::Stock,queue));
        }
    }
    if office{
        let mut queue=column![].spacing(theme::SPACE);
        let candidates=&a.billing.invoice_candidates;
        for c in candidates.iter().take(4){
            queue=queue.push(home_link(a,row![crate::nav_icons::icon("wallet",a.dark,false),column![text(&c.reference),text(&c.client).size(theme::CAPTION),text(c.blocker.as_deref().unwrap_or("Prête à facturer")).size(theme::CAPTION)].width(Length::Fill),text(c.total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(theme::BODY)],Message::HomeInvoice(c.order)));
        }
        if !candidates.is_empty(){body=body.push(home_section(a,"Facturation à traiter",candidates.len(),crate::Page::Invoices,queue));}
        let pending:Vec<_>=a.billing.cheques.iter().filter(|q|matches!(q.state.as_str(),"received"|"deposited")).collect();
        if !pending.is_empty(){
            let mut queue=column![].spacing(theme::SPACE);
            for q in pending.iter().take(5){queue=queue.push(home_link(a,row![crate::nav_icons::icon("wallet",a.dark,false),column![text(&q.client),text(format!("{} · {}",q.institution,q.label())).size(theme::CAPTION)].width(Length::Fill),text(database::money(q.amount,&a.money_mode))],Message::ChequeOpen(q.id)));}
            body=body.push(home_section(a,"Chèques à encaisser",pending.len(),crate::Page::Payments,queue));
        }
        let events:Vec<_>=a.agenda.iter().filter(|e|!e.done).collect();
        if !events.is_empty(){
            let mut agenda=column![].spacing(theme::SPACE);
            for e in events.iter().take(4){agenda=agenda.push(row![text(&e.title).width(Length::Fill),text(format!("{} {}",crate::order_tools::display_date(&e.date),e.time)).size(theme::CAPTION)].spacing(theme::SPACE));}
            body=body.push(home_section(a,"Agenda",events.len(),crate::Page::Agenda,agenda));
        }
    }
    if admin&&(a.issuer.name.is_empty()||!a.personnel.iter().any(|p|p.active)||!a.dentists.iter().any(|d|d.active)||a.catalog.catalogue.is_empty()){
        let mut setup=column![text("Configuration du laboratoire").size(theme::HEADING)].spacing(theme::SPACE);
        if a.issuer.name.is_empty(){setup=setup.push(button("Configurer les coordonnées").style(theme::secondary).on_press(Message::Navigate(crate::Page::Settings)));}
        if !a.personnel.iter().any(|p|p.active){setup=setup.push(button("Ajouter un technicien").style(theme::secondary).on_press(Message::Navigate(crate::Page::Personnel)));}
        if !a.dentists.iter().any(|d|d.active){setup=setup.push(button("Ajouter un dentiste").style(theme::secondary).on_press(Message::Navigate(crate::Page::Dentists)));}
        if a.catalog.catalogue.is_empty(){setup=setup.push(button("Configurer les tarifs").style(theme::secondary).on_press(Message::Navigate(crate::Page::Catalogue)));}
        body=body.push(management_panel(setup));
    }
    body
}

fn home_section<'a>(a:&App,label:&'static str,count:usize,destination:crate::Page,content:Column<'a,Message>)->iced::Element<'a,Message>{
    use iced::widget::column;
    use super::super::theme;
    management_panel(column![row![text(format!("{label} · {count}")).size(theme::HEADING).width(Length::Fill),button("Tout voir").style(theme::quiet).on_press(Message::Navigate(destination))].align_y(iced::Alignment::Center),content])
}
fn home_link<'a>(a:&App,line:iced::widget::Row<'a,Message>,message:Message)->iced::Element<'a,Message>{
    use super::super::theme;
    button(line.push(crate::nav_icons::icon("chevron_right",a.dark,false)).spacing(theme::SPACE).align_y(iced::Alignment::Center)).style(theme::quiet).padding(theme::CONTROL_PADDING).width(Length::Fill).on_press(message).into()
}
fn home_job<'a>(a:&App,o:&'a database::Order,p:&'a database::RegistryProsthesis,destination:crate::Page)->iced::Element<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let due=if o.overdue{format!("En retard · {}",crate::order_tools::display_date(&o.due))}else if o.today{"Aujourd’hui".into()}else if o.due.is_empty(){"Sans échéance".into()}else{crate::order_tools::display_date(&o.due)};
    let assigned=a.account.as_ref().and_then(|u|u.personnel_id).is_some_and(|id|Some(id)==p.personnel_id);
    let next=p.workflow.iter().position(|s|s==&p.stage).and_then(|i|p.workflow.get(i+1));
    let stage=if p.stage=="prete"{"Prête à livrer".into()}else if let Some(next)=next{format!("{} → {}",database::stage_label(&p.stage),database::stage_label(next))}else{database::stage_label(&p.stage).to_owned()};
    let mut labels=column![text(format!("{} · {}",p.kind,p.material)).size(theme::BODY),text(format!("{} · {}",o.reference,o.dentist)).size(theme::CAPTION),text(stage).size(theme::CAPTION)].spacing(3).width(Length::Fill);
    if assigned{labels=labels.push(text("Mon affectation").size(theme::CAPTION));}
    row![home_link(a,row![crate::restoration_icons::icon(&p.kind,a.dark,36),labels,management_status(due,if o.overdue{Tone::Danger}else if o.today{Tone::Warning}else if p.stage=="prete"{Tone::Success}else{Tone::Neutral})],Message::HomeOpenOrder(o.id,Some(p.id),destination)),crate::ui::controls::icon_action("Imprimer la fiche navette","thermal_ticket",a.dark,a.documents.pdf_io_job.is_none().then_some(Message::PrintThermal(o.id,Some(p.id))))].spacing(theme::SPACE).align_y(iced::Alignment::Center).into()
}

pub(crate) fn agenda<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let events:Vec<_>=a.agenda.iter().filter(|e|matches_query(&a.search,&[&e.title,&e.date,&e.time])).collect();
    body=body.push(management_panel(column![text("Nouvel événement").size(18),
        text_input("Intitulé (sans données patient)",&a.agenda_title).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::AgendaTitle),
        super::super::date_field::field(a,crate::calendar::Target::Agenda),
        text_input("Heure HH:MM (facultative)",&a.agenda_time).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::AgendaTime),
        crate::ui::controls::action("Ajouter","add",a.dark,false).padding(theme::CONTROL_PADDING).on_press(Message::AddAgenda)]))
        .push(row![metric("À faire",a.agenda.iter().filter(|e|!e.done).count()),metric("Terminés",a.agenda.iter().filter(|e|e.done).count())].spacing(theme::SPACE))
        .push(crate::ui::controls::field("Rechercher un événement ou une date",&a.search).on_input(Message::Search))
        .push(management_heading("Événements",events.len()));
    let mut list=column![];
    if events.is_empty(){list=list.push(text("Aucun événement correspondant.").size(theme::BODY));}
    for e in events{
        let mut line=row![column![text(&e.title).size(theme::BODY),text(format!("{} {}",crate::order_tools::display_date(&e.date),e.time)).size(theme::CAPTION)].width(Length::Fill),
            management_status(if e.done{"Terminé"}else{"À faire"},if e.done{Tone::Success}else{Tone::Neutral}),
            button(if e.done{"Rouvrir"}else{"Terminer"}).style(crate::ui::theme::secondary).padding(theme::CONTROL_PADDING).on_press(Message::CompleteAgenda(e.id,!e.done))];
        if admin{line=line.push(button("Supprimer").style(crate::ui::theme::quiet).on_press(Message::RequestRecordAction(database::RecordAction::DeleteAgenda(e.id))));}
        list=list.push(management_row(line));
    }
    body.push(management_panel(list))
}

pub(crate) fn dentists<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::column;
    use super::super::theme::{self,Tone};
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let entries:Vec<_>=a.dentists.iter().filter(|d|d.active!=a.show_archived_dentists&&(admin||d.active)&&matches_query(&a.search,&[&d.name,&d.practice,&d.email,&d.phone])).collect();
    body=body.push(management_panel(column![text(if a.edit_dentist.is_some(){"Modifier le dentiste"}else{"Nouveau dentiste"}).size(18),
        crate::ui::controls::labelled("Civilité / titre",iced::widget::pick_list(vec!["Dr","Pr","M.","Mme","Sans titre"],Some(match a.dentist_title.as_deref().unwrap_or("Dr"){"Dr"=>"Dr","Pr"=>"Pr","M."=>"M.","Mme"=>"Mme",_=>"Sans titre"}),|s|Message::DentistTitle(if s=="Sans titre"{String::new()}else{s.to_string()})).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)),
        row![crate::ui::controls::labelled("Nom",crate::ui::controls::field("",&a.name).on_input(Message::Name)),crate::ui::controls::labelled("Prénom",crate::ui::controls::field("",&a.first_name).on_input(Message::FirstName))].spacing(theme::SPACE),
        crate::ui::controls::labelled("Nom du cabinet",crate::ui::controls::field("",&a.practice).on_input(Message::Practice)),
        row![crate::ui::controls::labelled("Adresse e-mail",crate::ui::controls::field("",&a.email).on_input(Message::DentistEmail)),crate::ui::controls::labelled("Téléphone",crate::ui::controls::field("",&a.phone).on_input(Message::DentistPhone))].spacing(theme::SPACE),
        crate::ui::controls::save_actions(a.dark,Some(("Annuler",Some(Message::CancelDentistEdit))),"Enregistrer",(!a.name.trim().is_empty()).then_some(Message::AddDentist))]));
    let mut toolbar=row![crate::ui::controls::field("Rechercher un dentiste ou cabinet",&a.search).on_input(Message::Search)].spacing(theme::SPACE);
    if admin{toolbar=toolbar.push(iced::widget::toggler(a.show_archived_dentists).label("Archivés").size(20).text_size(14).spacing(8).on_toggle(|_|Message::ShowArchivedDentists));}
    body=body.push(toolbar).push(management_heading(if a.show_archived_dentists{"Dentistes archivés"}else{"Dentistes actifs"},entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(crate::ui::controls::empty_state("Aucun dentiste","Ajoutez un dentiste ou modifiez la recherche."));}
    for d in entries{
        let mut actions=row![crate::ui::controls::icon_action("Modifier le dentiste","edit",a.dark,Some(Message::EditDentist(d.id)))].spacing(theme::SPACE);
        if let Some(b)=a.billing.customer_balances.iter().find(|b|b.dentist_id==d.id){
            actions=actions.push(button(text(format!("Compte · {}",database::money(b.billed-b.paid,&a.money_mode)))).style(theme::secondary).on_press(Message::OpenCustomerAccount(d.id)));
        }
        if admin&&d.active{actions=actions.push(button("Tarifs personnalisés").style(theme::secondary).on_press(Message::OpenClientTariffs(d.id)));}
        if admin{actions=actions.push(button(if d.active{"Archiver"}else{"Réactiver"}).style(crate::ui::theme::quiet).on_press(Message::RequestRecordAction(if d.active{database::RecordAction::ArchiveDentist(d.id)}else{database::RecordAction::RestoreDentist(d.id)}))).push(button("Supprimer").style(crate::ui::theme::quiet).on_press(Message::RequestRecordAction(database::RecordAction::DeleteDentist(d.id))));}
        let expanded=a.expanded_registry==Some(d.id);
        let mut card=registry_header(row![crate::profession_icons::dentist(a.dark,40),column![text(&d.name).size(theme::BODY),text(&d.practice).size(theme::CAPTION)].width(Length::Fill),management_status(if d.active{"Actif"}else{"Archivé"},if d.active{Tone::Success}else{Tone::Neutral})],expanded,a.dark,Some(Message::ToggleRegistry(d.id)));
        if expanded{card=card.push(iced::widget::rule::horizontal(1)).push(text(format!("E-mail : {}",if d.email.is_empty(){"—"}else{&d.email}))).push(text(format!("Téléphone : {}",if d.phone.is_empty(){"—"}else{&d.phone}))).push(actions);}
        list=list.push(registry_panel(card));
    }
    body.push(management_panel(list))
}

pub(crate) fn orders<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::{theme,controls::{self,ActionKind}};
    if let Some(id)=a.order_metadata_edit{
        return body.push(container(column![text(a.orders.iter().find(|o|o.id==id).map(|o|format!("Modifier {}",o.reference)).unwrap_or_else(||"Modifier la commande".into())).size(theme::HEADING),
            controls::labelled("Référence patient",controls::field("Code du cabinet",&a.rx.patient_ref).on_input(Message::PatientRef)),
            super::super::date_field::field(a,crate::calendar::Target::Reception),
            super::super::date_field::field(a,crate::calendar::Target::Order),
            controls::labelled("Observations administratives",controls::field("Facultatif",&a.rx.notes).on_input(Message::Notes)),
            controls::save_actions(a.dark,Some(("Annuler",Some(Message::CancelOrderMetadata))),"Enregistrer",Some(Message::SaveOrderMetadata))
        ].spacing(theme::SECTION)).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill));
    }
    if a.rx.editor.is_open(){return body.push(super::super::prescription::panel(a));}
    let mut detail=column![].spacing(theme::SECTION);
    if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.inspected_order){
        let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
        let editable=o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&o.id);
        detail=detail.push(row![controls::action_kind("Réduire","back",a.dark,ActionKind::Quiet).on_press_maybe(a.documents.case_job.is_none().then_some(Message::CloseOrderInspection)),text(&o.reference).size(theme::TITLE).width(Length::Fill),order_status(o)].spacing(theme::SPACE).align_y(iced::Alignment::Center));
        let busy=a.documents.case_job.is_some();
        let mut actions=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if admin&&o.status!="cancelled"{
            actions=actions.push(controls::action_kind("Production","tooth",a.dark,ActionKind::Primary).on_press_maybe((!busy).then_some(Message::Order(o.id))));
        }
        actions=actions.push(iced::widget::Space::new().width(Length::Fill))
            .push(controls::icon_action("Modifier la commande","edit",a.dark,(editable&&!busy).then_some(Message::EditOrderMetadata(o.id))))
            .push(controls::icon_action("Impression","print",a.dark,(!busy&&o.status!="cancelled"&&a.documents.pdf_io_job.is_none()).then_some(Message::OpenPrintChooser(o.id,None))));
        let mut more=Vec::<ProductionAction>::new();
        if !busy && a.inspected_prostheses.len()==1 {
            more.push(ProductionAction{label:"Reprendre la prescription…",message:Message::RepeatOrder(o.id,a.inspected_prostheses[0].id)});
        }
        if admin&&(o.status=="cancelled"||editable)&&!busy{
            more.push(ProductionAction{label:if o.status=="cancelled"{"Réactiver la commande…"}else{"Annuler la commande…"},message:Message::RequestRecordAction(if o.status=="cancelled"{database::RecordAction::RecoverOrder(o.id)}else{database::RecordAction::CancelOrder(o.id)})});
        }
        if !busy&&!more.is_empty(){actions=actions.push(iced::widget::pick_list(more,None::<ProductionAction>,|item:ProductionAction|item.message).placeholder("Plus d’actions").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown));}
        detail=detail.push(actions.width(Length::Fill));
        if !editable{detail=detail.push(text("Modification administrative indisponible : commande annulée, livrée ou facturée.").size(theme::CAPTION));}
        let info=column![text(&o.dentist).size(18),text(format!("Patient : {}",if o.patient_ref.is_empty(){"—"}else{&o.patient_ref})),text(format!("Réception : {}   ·   Livraison : {}",crate::order_tools::display_date(&o.received),crate::order_tools::display_date(&o.due))),text(if o.notes.is_empty(){"Aucune observation"}else{&o.notes}).size(theme::BODY)].spacing(theme::SPACE);
        let total=if a.inspected_prostheses.is_empty(){None}else{a.inspected_prostheses.iter().try_fold(0i64,|sum,p|sum.checked_add(p.agreed_price?))};
        let finance=column![text("Total convenu").size(theme::CAPTION),text(total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(24),text(format!("{} / {} livrées",o.delivered,o.total)).size(theme::BODY)].spacing(theme::SPACE);
        detail=detail.push(row![container(info).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::FillPortion(3)),container(finance).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::FillPortion(2))].spacing(theme::SECTION));
        use crate::app::state::CaseTab;
        detail=detail.push(case_tabs(a,&[("Résumé","info",CaseTab::Summary),("Prescription","tooth",CaseTab::Prescription),("Fichiers","folder",CaseTab::Files)]));
        let mut job_header=row![text(format!("Prothèses ({})",a.inspected_prostheses.len())).size(theme::HEADING).width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if a.case.tab==CaseTab::Prescription{job_header=job_header.push(controls::action_kind("Ajouter une prothèse","add",a.dark,ActionKind::Secondary).on_press_maybe((editable&&!busy&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&o.id)).then_some(Message::OpenPrescription(false))));}
        if a.case.tab!=CaseTab::Files{detail=detail.push(job_header);}
        if a.case.tab==CaseTab::Files{detail=detail.push(linked_panel(a,o.id,&a.inspected_prostheses));}
        if a.case.tab==CaseTab::Traceability{detail=detail.push(case_traceability(a,o.id,&a.inspected_prostheses));}
        if a.case.tab==CaseTab::History{detail=detail.push(case_history(a,o.id));}
        for p in a.inspected_prostheses.iter().filter(|_|a.case.tab==CaseTab::Prescription){
            if let Some((id,step))=&a.inspected_step{if *id==p.id{
                let current=p.workflow.iter().position(|s|s==&p.stage);let selected=p.workflow.iter().position(|s|s==step);
                let status=match (selected,current){(Some(i),Some(j)) if i<j=>"Terminée dans le circuit actuel",(Some(i),Some(j)) if i==j=>"Étape actuelle",(Some(_),Some(_))=>"À venir",_=>"État inconnu"};
                let mut history=column![text(format!("{} — {}",database::stage_label(step),status)).size(theme::HEADING),text("Historique des passages à cette étape").size(theme::CAPTION)].spacing(theme::SPACE);
                let mut count=0;for entry in &a.inspected_history{if entry.next==*step{count+=1;history=history.push(text(format!("{} · {}",entry.changed_at,if entry.reason.is_empty(){"Passage enregistré"}else{&entry.reason})).size(theme::BODY));}}
                if count==0{history=history.push(text("Aucun passage enregistré.").size(theme::CAPTION));}
                detail=detail.push(container(history).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
            }}
            let mut prescription=column![
                row![crate::restoration_icons::icon(&p.kind,a.dark,40),text(format!("{} · {}",p.kind,p.material)).size(16).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center),
                text(format!("FDI : {}   ·   Teinte : {} {}",crate::dental_catalogue::format_fdi(&p.teeth),p.details.shade_system,p.shade)).size(theme::BODY),
                super::super::prosthesis_preview::position(p),
                text(format!("Prix : {}",p.agreed_price.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))).size(theme::BODY)
            ].spacing(6);
            if !busy && a.inspected_prostheses.len()>1 {
                prescription=prescription.push(controls::action_kind("Reprendre cette prescription…","add",a.dark,ActionKind::Secondary)
                    .on_press(Message::RepeatOrder(o.id,p.id)));
            }
            if !p.details.instructions.trim().is_empty(){prescription=prescription.push(text(&p.details.instructions).size(theme::BODY));}
            detail=detail.push(container(prescription).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
        }
        if a.case.tab==CaseTab::Summary{for p in &a.inspected_prostheses{detail=detail.push(container(column![row![crate::restoration_icons::icon(&p.kind,a.dark,32),column![text(&p.kind).size(theme::BODY),text(format!("{} · FDI {}",p.material,crate::dental_catalogue::format_fdi(&p.teeth))).size(theme::CAPTION)].spacing(3).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].align_y(iced::Alignment::Center).spacing(theme::SPACE),workflow_progress(a,&p.workflow,&p.stage,|step|Some(Message::InspectOrderStep(o.id,p.id,step.to_owned())))].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));}}
        if a.inspected_prostheses.is_empty()&&!matches!(a.case.tab,CaseTab::Files|CaseTab::Traceability|CaseTab::History){detail=detail.push(controls::empty_state("Aucune prescription","Les prescriptions enregistrées pour cette commande apparaîtront ici."));}
    }
    let mut visible:Vec<_>=a.orders.iter().filter(|o|order_matches_registry(o,a.show_cancelled_orders,"",a.filter)&&(matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref])||a.registry_prostheses.get(&o.id).is_some_and(|ps|ps.iter().any(|p|matches_query(&a.search,&[&p.kind,&p.material,&p.teeth]))))).collect();
    visible.sort_by_key(|o|(!o.overdue,!o.today,o.status=="delivered"));
    if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.inspected_order){if !visible.iter().any(|v|v.id==o.id){visible.insert(0,o);}}
    body=body.push(row![text(format!("{} commande(s)",visible.len())).size(theme::BODY).width(Length::Fill),controls::action_kind("Nouvelle commande","add",a.dark,ActionKind::Primary).on_press(Message::OpenPrescription(true))].spacing(theme::SPACE).align_y(iced::Alignment::Center));
    body=body.push(scan_field(a));
    body=body.push(registry_filter(a,false));
    if visible.is_empty(){
        return body.push(controls::empty_state("Aucune commande correspondante","Modifiez la recherche ou les filtres, ou créez une commande."));
    }
    let mut detail=Some(detail);
    let (visible,total)=crate::ui::controls::record_window(visible,a.list_extra,|item|Some(item.id)==a.inspected_order);
    let shown=visible.len();
    let columns=order_columns(a);
    let mut cards=row![].spacing(theme::SPACE).width(Length::Fill);
    let mut count=0;
    for o in visible{
        let expanded=a.inspected_order==Some(o.id);
        if expanded&&count>0{body=body.push(cards);cards=row![].spacing(theme::SPACE).width(Length::Fill);count=0;}
        let mut card=registry_card(a,o,true);
        if expanded{if let Some(content)=detail.take(){card=card.push(content);}}
        let panel=container(card).style(theme::panel).padding(theme::SECTION).width(Length::Fill);
        if expanded{body=body.push(panel);continue;}
        cards=cards.push(panel);count+=1;
        if count==columns{body=body.push(cards);cards=row![].spacing(theme::SPACE).width(Length::Fill);count=0;}
    }
    if count>0{body=body.push(cards);}
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

fn order_columns(a:&App)->usize{
    let available=a.window_width-if a.compact_nav{80.0}else{200.0};
    if available>=1460.0{3}else if available>=900.0{2}else{1}
}

fn registry_card<'a>(a:&'a App,o:&'a database::Order,interactive:bool)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    let items=a.registry_prostheses.get(&o.id).map(Vec::as_slice).unwrap_or(&[]);
    let mut kinds=std::collections::BTreeMap::<&str,usize>::new();
    for p in items{*kinds.entry(&p.kind).or_default()+=1;}
    let summary=if kinds.is_empty(){"Sans prescription".into()}else{kinds.iter().map(|(k,n)|if *n==1{k.to_string()}else{format!("{n} × {k}")}).collect::<Vec<_>>().join(" · ")};
    let expanded=if interactive{a.inspected_order==Some(o.id)}else{a.production.order==Some(o.id)};
    let mut identity=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    if kinds.len()==1{identity=identity.push(crate::restoration_icons::icon(items[0].kind.as_str(),a.dark,48));}else{identity=identity.push(crate::restoration_icons::icon("",a.dark,48));}
    let mut labels=column![text(summary).size(theme::HEADING),text(&o.dentist).size(theme::BODY),text(format!("{} · Patient : {}",o.reference,if o.patient_ref.is_empty(){"—"}else{&o.patient_ref})).size(theme::CAPTION)].spacing(3).width(Length::Fill);
    if items.len()==1{labels=labels.push(text(format!("{} · FDI {}",items[0].material,crate::dental_catalogue::format_fdi(&items[0].teeth))).size(theme::CAPTION));}
    identity=identity.push(labels).push(column![text("Livraison").size(theme::CAPTION),text(crate::order_tools::display_date(&o.due)).size(theme::BODY),order_status(o)].spacing(3));
    let msg=if interactive{if expanded{Message::CloseOrderInspection}else{Message::InspectOrder(o.id)}}else if expanded{Message::CloseProductionOrder}else{Message::Order(o.id)};
    let mut card=registry_header(identity,expanded,a.dark,a.documents.case_job.is_none().then_some(msg));
    if items.len()>1&&!expanded{card=card.push(text(format!("{} prothèses · {} livrée(s) · ouvrir pour les circuits individuels",items.len(),o.delivered)).size(theme::CAPTION));}
    if (interactive&&(items.len()==1||expanded))||(!interactive&&!expanded&&items.len()==1){for p in items{
        if items.len()>1{card=card.push(row![crate::restoration_icons::icon(&p.kind,a.dark,32),text(format!("{} · {} · FDI {}",p.kind,p.material,crate::dental_catalogue::format_fdi(&p.teeth))).size(theme::BODY)].align_y(iced::Alignment::Center).spacing(theme::SPACE));}
        let target=|step:&str|if a.documents.case_job.is_some(){None}else if interactive{Some(Message::InspectOrderStep(o.id,p.id,step.to_owned()))}else{Some(Message::OpenProductionStep(o.id,p.id,step.to_owned()))};
        if expanded{card=card.push(workflow_stepper(a,&p.workflow,&p.stage,a.inspected_step.as_ref().filter(|(id,_)|*id==p.id).map(|(_,s)|s.as_str()),target));}
        else{card=card.push(workflow_progress(a,&p.workflow,&p.stage,target));}
    }}
    card
}

// Compact proportional segments fit the available width, independent of stage count.
// Selection is inspection only. No status change is attached to these controls.
fn workflow_progress<'a>(a:&App,steps:&[String],stage:&str,mut inspect:impl FnMut(&str)->Option<Message>)->iced::Element<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    let current=steps.iter().position(|s|s==stage);
    let mut line=row![].spacing(3).width(Length::Fill);
    for (i,step) in steps.iter().enumerate(){
        let state=crate::ui::controls::step_state(i,current,stage=="livree");
        let palette=theme::palette(a.dark,&a.accent);
        let color=match state{
            crate::ui::controls::StepState::Complete=>palette.palette().success,
            crate::ui::controls::StepState::Current=>palette.palette().primary,
            _=>theme::muted(&palette),
        };
        let segment=container(iced::widget::Space::new().height(5)).width(Length::Fill).style(move |_|iced::widget::container::Style{background:Some(color.into()),border:iced::Border{radius:2.0.into(),..Default::default()},..Default::default()});
        let target=inspect(step);
        line=line.push(iced::widget::tooltip(button(container(segment).center_y(24)).width(Length::Fill).padding(0).style(theme::quiet).on_press_maybe(target),text(database::stage_label(step).to_owned()).size(theme::CAPTION),iced::widget::tooltip::Position::Top).style(theme::panel));
    }
    let label=current.map(|n|format!("{} · {}/{}",database::stage_label(stage),n+1,steps.len())).unwrap_or_else(||"Circuit indisponible".into());
    column![text(label).size(theme::CAPTION),line].spacing(2).width(Length::Fill).into()
}

// Expanded stages are vertically arranged, using small uncircled SVGs.
// Preserve real snapshot order and never add stages merely for illustration.
fn workflow_stepper<'a>(a:&App,steps:&[String],stage:&str,selected:Option<&str>,mut inspect:impl FnMut(&str)->Option<Message>)->iced::Element<'a,Message>{
    use iced::widget::column;
    use super::super::theme;
    let current=steps.iter().position(|s|s==stage);
    let mut list=column![].spacing(3).width(Length::Fill);
    for (i,step) in steps.iter().enumerate(){
        let state=crate::ui::controls::step_state(i,current,stage=="livree");
        let (status,tone)=(state.label(),state.tone());
        let active=state.active();
        let line=row![crate::workflow_icons::icon(step,a.dark,active,28),text(database::stage_label(step).to_owned()).size(theme::BODY).width(Length::Fill),management_status(status,tone)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        list=list.push(button(line).width(Length::Fill).padding(theme::CONTROL_PADDING).style(if selected==Some(step.as_str()){theme::secondary}else{theme::quiet}).on_press_maybe(inspect(step)));
    }
    list.into()
}

fn order_matches_registry(o:&database::Order,cancelled:bool,query:&str,filter:OrderFilter)->bool{
    if (o.status=="cancelled")!=cancelled||!matches_query(query,&[&o.reference,&o.dentist,&o.patient_ref]){return false;}
    cancelled||match filter{
        OrderFilter::All=>true,OrderFilter::Overdue=>o.overdue,OrderFilter::Today=>o.today,
        OrderFilter::Ready=>o.status=="ready",OrderFilter::Delivered=>o.status=="delivered",
    }
}

pub(crate) fn production<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::{theme,controls};
    // Keep actual prescription editing as a dedicated form; opening a card is not navigation.
    if a.rx.editor.is_open()&&!a.rx.editor.is_new_order(){return body.push(super::super::prescription::panel(a));}
    let mut visible:Vec<_>=a.orders.iter().filter(|o|matches!(o.status.as_str(),"active"|"empty")&&(matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref])||a.registry_prostheses.get(&o.id).is_some_and(|ps|ps.iter().any(|p|matches_query(&a.search,&[&p.kind,&p.material,&p.teeth]))))).collect();
    visible.sort_by_key(|o|(!o.overdue,!o.today));
    let outstanding=visible.len();
    // An explicitly opened order remains visible even after its final quality check.
    if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.production.order&&o.status!="cancelled"){if !visible.iter().any(|v|v.id==o.id){visible.insert(0,o);}}
    body=body.push(text(format!("{outstanding} commande(s) à traiter")).size(theme::HEADING))
        .push(text("Atelier : prescriptions, affectations, fabrication et contrôle qualité.").size(theme::CAPTION))
        .push(scan_field(a));
    if visible.is_empty(){return body.push(controls::empty_state("Aucun travail en cours","Les commandes prêtes et livrées sont disponibles dans Livraisons."));}
    let (visible,total)=crate::ui::controls::record_window(visible,a.list_extra,|item|Some(item.id)==a.production.order);
    let shown=visible.len();
    let columns=order_columns(a);
    let mut cards=row![].spacing(theme::SPACE).width(Length::Fill);
    let mut count=0;
    for o in visible{
        let expanded=a.production.order==Some(o.id);
        if expanded&&count>0{body=body.push(cards);cards=row![].spacing(theme::SPACE).width(Length::Fill);count=0;}
        let mut card=registry_card(a,o,false);
        if expanded{card=card.push(production_detail(a,o,column![].spacing(theme::SECTION)));}
        let panel=container(card).style(theme::panel).padding(theme::SECTION).width(Length::Fill);
        if expanded{body=body.push(panel);continue;}
        cards=cards.push(panel);count+=1;
        if count==columns{body=body.push(cards);cards=row![].spacing(theme::SPACE).width(Length::Fill);count=0;}
    }
    if count>0{body=body.push(cards);}
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

fn production_detail<'a>(a:&'a App,o:&'a database::Order,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::{theme,controls::{self,ActionKind}};
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    use crate::app::state::CaseTab;
    let order_id=o.id;
    let mut job_header=row![text("Travail technique").size(theme::HEADING).width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    job_header=job_header.push(controls::action_kind("Ajouter une prothèse","add",a.dark,ActionKind::Secondary).on_press_maybe((!a.production.editor.is_open()&&a.documents.case_job.is_none()&&o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&o.id)).then_some(Message::OpenPrescription(false))));
    if a.case.tab==CaseTab::Production{body=body.push(job_header);}
    body=body.push(container(column![row![text(&o.dentist).size(17).width(Length::Fill),text(database::order_label(&o.status)).size(theme::BODY)],text(format!("Livraison : {}  ·  {} / {} prothèses livrées",crate::order_tools::display_date(&o.due),o.delivered,o.total)).size(theme::BODY),text(&o.notes).size(theme::CAPTION)].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    body=body.push(case_tabs(a,&[("Atelier","tooth",CaseTab::Production),("Prescription","info",CaseTab::Prescription),("Fichiers","folder",CaseTab::Files)]));
    if a.case.tab==CaseTab::Files{return body.push(linked_panel(a,o.id,&a.production.prostheses));}
    if a.case.tab==CaseTab::Traceability{return body.push(case_traceability(a,o.id,&a.production.prostheses));}
    if a.case.tab==CaseTab::History{return body.push(case_history(a,o.id));}
    if a.case.tab==CaseTab::Prescription{
        for p in &a.production.prostheses{body=body.push(container(column![row![crate::restoration_icons::icon(&p.kind,a.dark,36),text(&p.kind).size(theme::HEADING).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].align_y(iced::Alignment::Center).spacing(theme::SPACE),text(format!("{} · FDI {}",p.material,crate::dental_catalogue::format_fdi(&p.teeth))).size(theme::BODY),text(format!("{} · {} · {}",p.details.manufacturer,p.details.line,p.details.series)).size(theme::CAPTION),text(format!("Teinte : {} {} · {}",p.details.shade_system,p.shade,p.details.manufacturing_method)).size(theme::BODY),text(&p.details.instructions).size(theme::CAPTION)].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));}
        if a.production.prostheses.is_empty(){body=body.push(controls::empty_state("Aucune prescription","Les prothèses de la commande apparaîtront ici."));}
        return body;
    }
    for p in &a.production.prostheses{
        let current=p.workflow.iter().position(|s|s==&p.stage);
        let active_editor=a.production.editor.target()==Some(p.id);
        let expanded=a.production.detail_id==Some(p.id);
        let editing=a.production.editor.is_open()||a.documents.case_job.is_some()||a.production.consumption.is_some();
        let progress=current.map(|n|format!("Étape {} / {}",n+1,p.workflow.len())).unwrap_or_else(||"Circuit indisponible".into());
        let next_label=current.and_then(|n|p.workflow.get(n+1)).map(|stage|database::stage_label(stage));
        let progress_text=if p.stage=="livree"{format!("{progress} · Terminée")}else if let Some(next)=next_label{format!("{progress} · Ensuite : {next}")}else{progress};
        let can_start=p.stage!="reception"||a.personnel.iter().any(|person|person.active&&Some(person.id)==p.personnel_id);
        let mut actions=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if p.stage!="livree"&&p.stage!="finition"&&(p.stage!="prete"||!admin){
            if let Some(next)=current.and_then(|i|p.workflow.get(i+1)){
                actions=actions.push(controls::action_kind(if p.stage=="prete"{"Confirmer la livraison".into()}else{format!("Passer à : {}",database::stage_label(next))},"check",a.dark,ActionKind::Primary).on_press_maybe((can_start&&!editing).then_some(Message::Advance(p.id,p.stage.clone()))));
            }
        }
        if p.stage=="prete"&&admin{actions=actions.push(controls::action_kind("Voir les livraisons","truck",a.dark,ActionKind::Secondary).on_press_maybe((!editing).then_some(Message::OpenDelivery(o.id))));}
        if p.stage=="finition"{actions=actions.push(crate::ui::controls::action("Contrôle qualité","check",a.dark,true).on_press_maybe((!editing).then_some(Message::OpenQuality(p.id))));}
        // Keep the primary next-stage action visible; secondary operations depend on the stage and role.
        if p.stage=="fabrication"{actions=actions.push(crate::ui::controls::action("Consommer une matière","barcode",a.dark,false).on_press_maybe((!editing).then_some(Message::OpenConsumption(p.id))));}
        if p.stage=="finition"&&current.is_some_and(|i|i>1){actions=actions.push(crate::ui::controls::action("Retouche","back",a.dark,false).on_press_maybe((!editing).then_some(Message::OpenRework(p.id))));}
        let mut menu=vec![ProductionAction{label:if a.production.history_id==Some(p.id)&&a.production.history_step.is_none(){"Masquer l’historique"}else{"Historique complet"},message:Message::History(p.id)}];
        if !matches!(p.stage.as_str(),"reception"|"prete"|"livree"|"fabrication"){menu.push(ProductionAction{label:"Consommer une matière",message:Message::OpenConsumption(p.id)});}
        if p.stage!="prete"&&p.stage!="livree"{menu.push(ProductionAction{label:"Traçabilité manuelle",message:Message::EditTrace(p.id)});}
        if p.stage!="livree"&&p.stage!="finition"&&current.is_some_and(|i|i>1){menu.push(ProductionAction{label:"Demander une retouche",message:Message::OpenRework(p.id)});}
        if p.stage=="reception"{menu.push(ProductionAction{label:"Modifier la prescription",message:Message::EditPrescription(p.id)});}
        if admin{menu.push(ProductionAction{label:if a.production.costing_id==Some(p.id){"Fermer les coûts"}else{"Coûts de production"},message:if a.production.costing_id==Some(p.id){Message::CloseCosting}else{Message::OpenCosting(p.id)}});}
        if admin&&p.stage=="reception"{menu.push(ProductionAction{label:"Supprimer la prescription…",message:Message::RequestRecordAction(database::RecordAction::DeletePrescription(p.id))});}
        actions=actions.push(iced::widget::Space::new().width(Length::Fill)).push(controls::icon_action("Impression","print",a.dark,(!editing&&a.documents.pdf_io_job.is_none()).then_some(Message::OpenPrintChooser(o.id,Some(p.id)))));
        let more=iced::widget::pick_list(menu,None::<ProductionAction>,|item:ProductionAction|item.message).placeholder("Plus d’actions").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown);
        if !editing{actions=actions.push(more);}
        actions=actions.push(controls::action_kind(if expanded{"Masquer les détails"}else{"Détails"},"eye",a.dark,ActionKind::Quiet).on_press(Message::ToggleProductionDetails(p.id)));
        let mut responsible=column![text("Technicien responsable").size(theme::CAPTION)].spacing(4).width(Length::Fill);
        if p.stage!="prete"&&p.stage!="livree"&&!editing{
            let people:Vec<(i64,String)>=a.personnel.iter().filter(|x|x.active).map(|x|(x.id,x.name.clone())).collect();
            // The index disambiguates identical names without relying on name lookup.
            let choices:Vec<String>=people.iter().map(|(id,name)|format!("{name} · #{id}")).collect();
            let selected=people.iter().find(|(id,_)|Some(*id)==p.personnel_id).map(|(id,name)|format!("{name} · #{id}"));
            let pid=p.id;
            if choices.len()==1&&!can_start{
                let (id,name)=&people[0];
                responsible=responsible.push(controls::action_kind(format!("Affecter : {name}"),"user",a.dark,ActionKind::Primary).on_press(Message::AssignStaff(pid,*id)));
            }else if !choices.is_empty(){
                responsible=responsible.push(iced::widget::pick_list(choices,selected,move|choice:String|{
                    let id=people.iter().find(|(id,name)|format!("{name} · #{id}")==choice).map(|(id,_)|*id).unwrap_or(0);
                    Message::AssignStaff(pid,id)
                }).placeholder("Affecter un technicien").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown));
            }else{responsible=responsible.push(text(if p.technician.is_empty(){"Non affecté"}else{&p.technician}).size(17)).push(text("Aucun technicien actif. Créez ou réactivez un technicien dans Gestion → Personnel.").size(theme::BODY));if admin{responsible=responsible.push(controls::action_kind("Gérer le personnel","users",a.dark,ActionKind::Primary).on_press(Message::Navigate(crate::Page::Personnel)));}}
            if p.personnel_id.is_none()&&!p.technician.is_empty(){responsible=responsible.push(text(format!("Ancienne affectation : {}",p.technician)).size(theme::CAPTION));}
            else if p.personnel_id.is_some()&&!a.personnel.iter().any(|person|person.active&&Some(person.id)==p.personnel_id){responsible=responsible.push(text(format!("Affectation inactive : {}",p.technician)).size(theme::CAPTION));}
        }else{responsible=responsible.push(text(if p.technician.is_empty(){"Non affecté"}else{&p.technician}).size(17));}
        let tone=if matches!(p.stage.as_str(),"prete"|"livree"){theme::Tone::Success}else if !can_start{theme::Tone::Warning}else{theme::Tone::Neutral};
        let mut panel=column![
            row![crate::restoration_icons::icon(&p.kind,a.dark,48),text(format!("{} · {}",p.kind,p.material)).size(theme::HEADING).width(Length::Fill),management_status(database::stage_label(&p.stage),tone)].spacing(theme::SPACE).align_y(iced::Alignment::Center),
            text(format!("FDI : {} · {} {}",crate::dental_catalogue::format_fdi(&p.teeth),p.details.shade_system,p.shade)).size(theme::BODY),
            text(progress_text).size(theme::CAPTION),
            workflow_stepper(a,&p.workflow,&p.stage,if a.production.history_id==Some(p.id){a.production.history_step.as_deref()}else{None},|step|(!editing).then(||Message::InspectProductionStep(p.id,step.to_owned()))),
            responsible,
            text(if !can_start{"Avant de poursuivre, affectez un technicien actif à cette prothèse."}else if editing{"Terminez ou fermez la modification en cours avant de poursuivre."}else{""}).size(theme::BODY),
            crate::ui::controls::horizontal(actions)
        ].spacing(theme::SECTION);
        if expanded{
            panel=panel.push(super::super::prosthesis_preview::position(p));
        }
        if a.production.consumption.as_ref().is_some_and(|d|d.prosthesis==p.id){
            panel=panel.push(consumption_panel(a));
        }
        if admin{
            if a.production.costing_id==Some(p.id){
                let c=&a.production.costing;
                let fmt=|v:Option<i64>|v.map(|n|database::money(n,&a.money_mode)).unwrap_or_else(||"Non renseigné".into());
                let mut costs=column![text("Coût de production — suivi interne").size(17),
                    text(format!("Estimé : {} · Prix convenu : {}",fmt(p.estimated_cost),fmt(p.agreed_price))),
                    text(format!("Matière : {} · Main-d’œuvre : {} · Machines : {} · Autres : {} · Charges indirectes : {}",fmt(Some(c.material)),fmt(Some(c.labour)),fmt(Some(c.machine)),fmt(Some(c.other)),fmt(c.overhead.as_ref().map(|o|o.amount)))),
                    text(format!("Total enregistré : {}",fmt(c.total()))).size(20),
                    text(format!("{} consommation(s) sans coût · {}",c.unknown_material,if c.reviewed{"Vérifié"}else{"Non vérifié"})).size(12),
                    text(format!("Marge au prix convenu (avant remise de facture) : {}",fmt(p.agreed_price.zip(c.complete()).and_then(|(s,c)|s.checked_sub(c))))),
                    text(format!("Écart complet réel / prévision (après vérification) : {}",fmt(c.full_variance()))),
                    text("Imputez le temps réellement utilisé pour cette prothèse.").size(theme::CAPTION)].spacing(8);
                costs=costs.push(resource_usage_panel(a));
                costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Charges indirectes imputées").size(theme::HEADING));
                if let Some(o)=&c.overhead{costs=costs.push(text(format!("{} min · {} · {}",o.minutes,fmt(Some(o.amount)),o.reason)).size(theme::CAPTION));}
                else{costs=costs.push(text("Non renseignées — ne signifie pas zéro.").size(theme::CAPTION));}
                if a.production.overhead_edit{
                    let minutes=a.production.overhead_minutes.trim().parse::<i64>().ok().filter(|n|(0..=10080).contains(n));
                    let amount=minutes.and_then(|m|if m==0{Some(0)}else{a.production.overhead_rate.as_ref().and_then(|r|database::proportional_cost(r.hourly,m,60))});
                    costs=costs.push(text("Saisissez la durée réellement imputable, sans addition automatique des temps machine et personnel. Zéro doit être justifié.").size(theme::CAPTION))
                    .push(controls::labelled("Minutes d’allocation",controls::field("0–10080",&a.production.overhead_minutes).on_input(Message::ActualOverheadMinutes)))
                    .push(controls::labelled("Justificatif",controls::field("Base d’allocation ou absence de charges",&a.production.overhead_reason).on_input(Message::ActualOverheadReason)))
                    .push(text(format!("Montant : {}",fmt(amount))))
                    .push(controls::action_kind("Enregistrer l’imputation","save",a.dark,ActionKind::Primary).on_press_maybe((amount.is_some()&&!a.production.overhead_reason.trim().is_empty()).then_some(Message::SaveActualOverhead)))
                    .push(controls::action("Annuler","close",a.dark,false).on_press(Message::CancelActualOverhead));
                }else{costs=costs.push(controls::action(if c.overhead.is_some(){"Remplacer l’imputation"}else{"Imputer les charges"},"edit",a.dark,false).on_press(Message::EditActualOverhead));}
                costs=costs.push(controls::action(if a.production.usage.manual_open{"Masquer la saisie manuelle"}else{"Autres frais ou coût manuel"},"add",a.dark,false).on_press(Message::ToggleManualCost));
                if a.production.usage.manual_open{
                    costs=costs.push(text("Ne comptabilisez pas deux fois une même durée. Minutes vides = frais forfaitaires.").size(theme::CAPTION))
                    .push(controls::field("Description", &a.production.cost_description).on_input(Message::CostDescription))
                    .push(row![text_input("Minutes (facultatif)",&a.production.cost_minutes).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CostMinutes),text_input("Taux horaire ou montant (DA)",&a.production.cost_amount).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CostAmount)].spacing(8))
                    .push(controls::form_actions(a.dark,Some(("Annuler la saisie",Some(Message::CancelManualCost))),None,"Ajouter le coût manuel","add",controls::ActionKind::Primary,Some(Message::AddRecordedCost)));
                }
                costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Coût de revient prévisionnel").size(theme::HEADING));
                if let Some(e)=&c.production_estimate{
                    for (label,amount) in [("Matières",e.material),("Main-d’œuvre",e.labour),("Machines",e.machine),("Charges indirectes",e.overhead)]{
                        costs=costs.push(text(format!("{label} : {}",fmt(amount))).size(theme::BODY));
                    }
                    costs=costs.push(text(format!("Coût complet prévu : {}",fmt(e.total()))).size(theme::HEADING))
                        .push(text(format!("Coût complet enregistré et vérifié : {}",fmt(c.full_actual()))).size(theme::BODY))
                        .push(text(format!("Écart complet réel / prévu : {}",fmt(c.full_variance()))).size(theme::BODY));
                    if c.full_actual().is_none(){costs=costs.push(text("Comparaison finale indisponible : vérifiez tous les coûts et les charges indirectes.").size(theme::CAPTION));}
                    if e.total().is_none(){costs=costs.push(text(format!("Sous-total connu : {} · estimation incomplète",fmt(e.known_subtotal()))).size(theme::CAPTION));}
                    costs=costs.push(text("Estimation historique, distincte du tarif convenu et des coûts réellement imputés.").size(theme::CAPTION));
                }else{costs=costs.push(text("Aucune estimation complète historique disponible.").size(theme::CAPTION));}
                costs=costs.push(iced::widget::rule::horizontal(1)).push(controls::action(if a.production.pricing_open{"Masquer la simulation de prix"}else{"Simuler un prix de vente"},"price",a.dark,false).on_press(Message::TogglePriceRecommendation));
                if a.production.pricing_open{
                    let planned=c.production_estimate.as_ref().and_then(|e|e.total());
                    let actual=c.full_actual();
                    let basis=if a.production.pricing_actual{actual}else{planned};
                    let target=database::parse_price(&a.production.pricing_margin).filter(|n|*n<10000);
                    let increment=database::parse_price(&a.production.pricing_increment).filter(|n|*n>0);
                    costs=costs.push(text("Simulation interne — aucun tarif, prix convenu ou document de facturation ne sera modifié. Utiliser une base de vente hors taxes cohérente avec les coûts.").size(theme::CAPTION))
                    .push(row![iced::widget::radio("Coût prévu",false,Some(a.production.pricing_actual),Message::RecommendationActual),iced::widget::radio("Coût vérifié",true,Some(a.production.pricing_actual),Message::RecommendationActual)].spacing(theme::SPACE))
                    .push(text(format!("Base de coût : {}",fmt(basis))))
                    .push(controls::labelled("Marge cible sur prix de vente (%)",controls::field("Ex. 35",&a.production.pricing_margin).on_input(Message::RecommendationMargin)))
                    .push(controls::labelled("Pas d’arrondi supérieur (DA)",controls::field("Ex. 100 ou 0,01",&a.production.pricing_increment).on_input(Message::RecommendationIncrement)));
                    if let Some(cost)=basis{
                        if let Some(price)=p.agreed_price{
                            costs=costs.push(text(format!("Prix convenu actuel : {} · Marge sur cette base : {}",fmt(Some(price)),database::sale_margin_bps(cost,price).map(|v|format!("{:.2} %",v as f64/100.0)).unwrap_or_else(||"Non définie".into()))).size(theme::CAPTION));
                            if price<cost{costs=costs.push(text("Attention : prix convenu inférieur au coût sélectionné.").size(theme::BODY));}
                        }
                        if let Some(rec)=target.zip(increment).and_then(|(t,i)|database::recommend_price(cost,t,i)){
                            costs=costs.push(text(format!("Prix conseillé : {}",fmt(Some(rec.price)))).size(theme::HEADING))
                                .push(text(format!("Marge prévisionnelle : {} · Taux obtenu : {}",fmt(Some(rec.profit)),database::sale_margin_bps(cost,rec.price).map(|v|format!("{:.2} %",v as f64/100.0)).unwrap_or_else(||"Non défini".into()))));
                            if let Some(price)=p.agreed_price{costs=costs.push(text(format!("Écart par rapport au prix convenu : {}",fmt(rec.price.checked_sub(price)))).size(theme::CAPTION));}
                        }
                    }else{costs=costs.push(text("Base de coût incomplète : aucun prix conseillé.").size(theme::CAPTION));}
                }
                costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Plan matière à la confirmation").size(theme::HEADING));
                if let Some(plan)=&c.material_plan{
                    costs=costs.push(text(format!("{} · {}",plan.created_at,plan.revision.map(|id|format!("Révision {id}")).unwrap_or_else(||"Sans modèle".into()))).size(theme::CAPTION));
                    match plan.status.as_str(){
                        "estimated"=>{costs=costs.push(text(format!("Coût matière prévu : {}",fmt(plan.subtotal))).size(theme::BODY));},
                        "incomplete"=>{costs=costs.push(text(format!("Sous-total connu : {} · {} matière(s) non chiffrée(s)",fmt(plan.subtotal),plan.missing)).size(theme::BODY));},
                        "no_recipe"=>{costs=costs.push(text("Aucun modèle correspondant à la confirmation.").size(theme::CAPTION));},
                        _=>{costs=costs.push(text("Estimation indisponible à la confirmation.").size(theme::CAPTION));},
                    }
                    for line in &plan.lines{
                        costs=costs.push(text(format!("{} · {} {} · {}",line.name,crate::validation::quantity_label(line.quantity),line.unit,fmt(line.amount))).size(theme::CAPTION));
                    }
                }else{costs=costs.push(text("Prescription antérieure à l’intégration des modèles. Aucun plan historique.").size(theme::CAPTION));}
                costs=costs.push(text("Le plan matière est distinct du coût total estimé du tarif. Aucun stock réservé.").size(theme::CAPTION));
                if let Some(v)=&c.material_variance{
                    costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Écarts de consommation").size(theme::HEADING))
                        .push(text(if v.reviewed{"Comparaison après vérification des coûts."}else{"Comparaison provisoire : les quantités non encore enregistrées ne constituent pas une économie."}).size(theme::CAPTION));
                    for line in &v.lines{
                        let quantity=crate::validation::quantity_label;
                        let status=if line.unit!=line.actual_unit{"Unités différentes — comparaison indisponible"}else if line.planned_quantity.is_none(){"Matière hors modèle"}else if line.actual_quantity==0{"Aucune consommation enregistrée"}else if line.actual_quantity>line.planned_quantity.unwrap_or(0){"Dépassement du modèle"}else if line.actual_quantity<line.planned_quantity.unwrap_or(0){"Sous la quantité prévue"}else{"Conforme à la quantité prévue"};
                        let planned=line.planned_quantity.map(|q|format!("{} {}",quantity(q),line.unit)).unwrap_or_else(||"Hors modèle".into());
                        costs=costs.push(text(&line.name).size(theme::BODY))
                            .push(text(format!("Prévu : {} · Enregistré : {} {} · {}",planned,quantity(line.actual_quantity),line.actual_unit,status)).size(theme::CAPTION))
                            .push(text(format!("Coût prévu : {} · Coût enregistré : {}",fmt(line.planned_amount),fmt(line.actual_amount))).size(theme::CAPTION));
                        if let Some(delta)=line.quantity_delta(){costs=costs.push(text(format!("Écart quantité : {}{} {}",if delta>0{"+"}else{""},quantity(delta),line.unit)).size(theme::CAPTION));}
                        if line.unknown_movements>0{costs=costs.push(text(format!("{} mouvement(s) sans coût",line.unknown_movements)).size(theme::CAPTION));}
                        if v.reviewed{if let Some(delta)=line.cost_delta(){costs=costs.push(text(format!("Écart coût : {}",fmt(Some(delta)))).size(theme::CAPTION));}}
                    }
                    costs=costs.push(text(format!("Écart matière final : {}",fmt(v.total_delta))).size(theme::HEADING));
                }
                if let Some(b)=database::cost_benchmark(&a.production.cost_history,&p.kind,&p.material,&p.teeth,Some(p.id)){
                    costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Référence historique — aide à l’estimation").size(theme::HEADING))
                        .push(text(format!("Médiane : {} · {} cas comparables",fmt(Some(b.median)),b.samples)))
                        .push(text(format!("Minimum : {} · Maximum : {}",fmt(Some(b.low)),fmt(Some(b.high)))).size(theme::CAPTION))
                        .push(text("Même type, matériau et nombre de dents ; coûts complets vérifiés, charges indirectes incluses. Ne remplace ni le prix convenu ni le coût estimé enregistré.").size(theme::CAPTION));
                }
                costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Consommations matière").size(theme::HEADING));
                if c.materials.is_empty(){costs=costs.push(text("Aucune consommation enregistrée.").size(theme::CAPTION));}
                for m in &c.materials{
                    costs=costs.push(text(format!("{} · lot {} · {} {}",m.name,m.batch,crate::validation::quantity_label(m.quantity),m.unit)).size(theme::BODY))
                        .push(text(format!("{} · {}",m.date,fmt(m.amount))).size(theme::CAPTION));
                    if m.amount.is_none(){
                        if a.production.cost_resolution==Some(m.id){
                            costs=costs.push(controls::labelled("Coût total historique de cette consommation (DA)",controls::field("Montant documenté",&a.production.cost_resolution_amount).on_input(Message::ResolveMaterialAmount)))
                                .push(controls::labelled("Justificatif obligatoire",controls::field("Facture fournisseur, référence…",&a.production.cost_resolution_reason).on_input(Message::ResolveMaterialReason)))
                                .push(controls::action_kind("Documenter le coût","save",a.dark,ActionKind::Primary).on_press_maybe((database::parse_price(&a.production.cost_resolution_amount).is_some()&&!a.production.cost_resolution_reason.trim().is_empty()).then_some(Message::SaveMaterialResolution)))
                                .push(controls::action("Annuler","close",a.dark,false).on_press(Message::CancelMaterialResolution));
                        }else{costs=costs.push(controls::action("Documenter le coût manquant","edit",a.dark,false).on_press(Message::ResolveMaterial(m.id)));}
                    }
                }
                costs=costs.push(iced::widget::rule::horizontal(1)).push(text("Main-d’œuvre et frais imputés").size(theme::HEADING));
                for e in &c.entries{costs=costs.push(row![text(format!("{} · {}{} · {}",if e.category=="labour"{"Main-d’œuvre"}else{"Autres frais"},e.description,e.minutes.map(|m|format!(" ({m} min)")).unwrap_or_default(),fmt(Some(e.amount)))).width(Length::Fill),button("Annuler l’entrée").style(crate::ui::theme::quiet).on_press(Message::VoidRecordedCost(e.id))].spacing(8));}
                costs=costs.push(text("Vérifiez que toutes les consommations et heures sont enregistrées avant de confirmer.").size(12))
                    .push(crate::ui::controls::action("Confirmer le coût complet","check",a.dark,false).on_press_maybe((p.stage=="livree"&&c.can_review()&&!c.reviewed&&!a.production.cost_draft_pending()).then_some(Message::ReviewRecordedCost)));
                panel=panel.push(container(costs).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
            }
        }
        if expanded {
            for (label, value) in p.details.technical_fields() {
                if !value.is_empty() {
                    panel=panel.push(text(format!("{label} : {value}")).size(theme::CAPTION));
                }
            }
        }
        if !p.details.instructions.is_empty(){panel=panel.push(text(format!("Instructions : {}",p.details.instructions)).size(theme::BODY));}
        if active_editor{
            let mut controls=column![].spacing(theme::SPACE);
            match a.production.editor{
                ProductionEditor::Trace(_) if p.stage!="prete"&&p.stage!="livree"=>{
                    controls=controls.push(text("Traçabilité matière").size(17))
                        .push(text("Lot de matière utilisé").size(theme::CAPTION))
                        .push(crate::ui::controls::field("Référence du lot",&a.production.edit_batch).on_input(Message::EditBatch));
                    if p.personnel_id.is_none(){controls=controls.push(text_input("Technicien (ancien champ)",&a.production.edit_tech).padding([7,10]).size(14).style(theme::input).on_input(Message::EditTech));}
                    controls=controls.push(crate::ui::controls::action("Enregistrer la traçabilité","save",a.dark,true).on_press(Message::SaveTrace(p.id,p.stage.clone())));
                },
                ProductionEditor::Quality(_) if p.stage=="finition"=>{
                    let options=database::inspection_options(&a.catalog.dental_references,&p.kind,true);
                    let ready=(!options.is_empty()&&options.iter().all(|e|a.production.inspection_checks.contains_key(&e.id))&&(!options.iter().any(|e|a.production.inspection_checks.get(&e.id)==Some(&false))||!a.production.reason.trim().is_empty()))||(options.is_empty()&&!a.production.reason.trim().is_empty());
                    controls=controls.push(row![crate::workflow_icons::icon("controle",a.dark,true,28),text("Contrôle qualité").size(17)].spacing(theme::SPACE).align_y(iced::Alignment::Center))
                        .push(text("Confirmez uniquement les contrôles effectivement réalisés au laboratoire. Justifiez les critères non applicables.").size(theme::CAPTION));
                    if !options.is_empty(){controls=controls.push(crate::ui::controls::action("Tout conforme — contrôles réalisés","check",a.dark,false).on_press(Message::QualityAll));}
                    for e in options{
                        let id=e.id;
                        let value=a.production.inspection_checks.get(&id).copied();
                        controls=controls.push(row![text(&e.label).width(Length::Fill),iced::widget::radio("Conforme",true,value,move|v|Message::QualityCheck(id,Some(v))).size(17).text_size(13),iced::widget::radio("N/A",false,value,move|v|Message::QualityCheck(id,Some(v))).size(17).text_size(13),crate::ui::controls::icon_action("Effacer le choix","close",a.dark,value.map(|_|Message::QualityCheck(id,None)))].spacing(8).align_y(iced::Alignment::Center));
                    }
                    controls=controls.push(crate::ui::controls::field("Observations complémentaires / justification N/A",&a.production.reason).on_input(Message::Reason))
                        .push(text("La validation rendra cette prothèse prête à livrer.").size(theme::CAPTION))
                        .push(crate::ui::controls::review_actions(a.dark,None,"Valider — prête à livrer",ready.then_some(Message::Approve(p.id))));
                },
                ProductionEditor::Rework(_) if p.stage!="livree"&&current.is_some_and(|i|i>1)=>{
                    let choices:Vec<ReworkChoice>=p.workflow.iter().take(current.unwrap_or(0)).skip(1).map(|s|ReworkChoice{code:s.clone(),label:database::stage_label(s).to_owned()}).collect();
                    let selected=choices.iter().find(|c|a.production.rework_target.as_ref()==Some(&c.code)).cloned();
                    controls=controls.push(text("Demander une retouche").size(17))
                        .push(text("Retour à une étape précédente").size(theme::CAPTION))
                        .push(iced::widget::pick_list(choices,selected,|c:ReworkChoice|Message::ReworkTarget(c.code)).placeholder("Choisir une étape").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))
                        .push(text("Motifs prédéfinis").size(theme::CAPTION));
                    for e in database::inspection_options(&a.catalog.dental_references,&p.kind,false){
                        let id=e.id;
                        controls=controls.push(iced::widget::checkbox(a.production.retouch_checks.contains(&id)).label(&e.label).size(18).on_toggle(move|v|Message::RetouchCheck(id,v)));
                    }
                    controls=controls.push(crate::ui::controls::field("Autre motif / précisions",&a.production.reason).on_input(Message::Reason))
                        .push(crate::ui::controls::action("Confirmer la retouche","back",a.dark,true).on_press_maybe(a.production.rework_target.as_ref().filter(|_|!a.production.reason.trim().is_empty()||!a.production.retouch_checks.is_empty()).map(|to|Message::Rework(p.id,p.stage.clone(),to.clone()))));
                },
                _=>{controls=controls.push(text("Cette opération n’est plus disponible."));}
            }
            controls=controls.push(crate::ui::controls::action("Fermer","close",a.dark,false).on_press(Message::CloseTraceEditor));
            panel=panel.push(container(controls).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
        }
        if a.production.history_id==Some(p.id){
            let mut history=column![row![text(a.production.history_step.as_ref().map(|s|format!("Historique — {}",database::stage_label(s))).unwrap_or_else(||"Historique complet".into())).size(17).width(Length::Fill),controls::action_kind("Fermer","close",a.dark,ActionKind::Quiet).on_press(Message::CloseProductionHistory)].align_y(iced::Alignment::Center)].spacing(theme::SPACE);
            if a.production.history_step.is_none(){for x in &a.production.assignments{history=history.push(text(format!("{} : affectation à {}",x.date,x.name)).size(theme::CAPTION));}}else if let Some(step)=&a.production.history_step{let selected=p.workflow.iter().position(|s|s==step);let status=match (selected,current){(Some(i),Some(j)) if i<j||p.stage=="livree"&&i==j=>"Terminée",(Some(i),Some(j)) if i==j=>"Étape actuelle",(Some(_),Some(_))=>"À venir",_=>"État inconnu"};history=history.push(text(status).size(theme::BODY));}
            if let Some(step)=&a.production.history_step{if !a.production.history.iter().any(|h|h.next==*step){history=history.push(text("Aucun passage enregistré.").size(theme::CAPTION));}}
            for h in a.production.history.iter().filter(|h|a.production.history_step.as_ref().is_none_or(|s|h.next==*s)){history=history.push(text(format!("{} : {} → {} | {}",h.changed_at,h.previous.as_deref().map(database::stage_label).unwrap_or("Création"),database::stage_label(&h.next),h.reason)).size(theme::CAPTION));}
            panel=panel.push(container(history).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
        }
        body=body.push(container(panel).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill));
    }
    if a.production.prostheses.is_empty(){body=body.push(controls::empty_state("Aucune prescription","Ajoutez une prescription pour commencer le suivi de production."));}

    if admin{body=body.push(container(column![text("Échéance").size(17),super::super::date_field::field(a,crate::calendar::Target::Revision),crate::ui::controls::action("Modifier l’échéance","calendar",a.dark,false).on_press(Message::SaveDue)].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));}
    body
}

fn resource_usage_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,pick_list};
    use super::super::{theme,controls::{self,ActionKind}};
    let d=&a.production.usage;
    #[derive(Debug,Clone,PartialEq,Eq)]
    struct Choice{id:i64,rate:i64,hourly:i64,label:String}
    impl std::fmt::Display for Choice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}
    let choices:Vec<_>=a.resources.iter().filter(|r|r.active).filter_map(|r|Some(Choice{id:r.id,rate:r.rate_id?,hourly:r.hourly?,label:format!("{} · {} · {} / h",if r.kind=="labour"{"Main-d’œuvre"}else{"Machine"},r.name,database::money(r.hourly?,&a.money_mode))})).collect();
    let selected=choices.iter().find(|c|Some((c.id,c.rate))==d.selection).cloned();
    let mut form=column![text("Temps de main-d’œuvre et de machine").size(theme::HEADING),
        text("Les deux durées sont indépendantes. Pour une utilisation partagée, saisissez uniquement la part imputable à cette prothèse.").size(theme::CAPTION)].spacing(theme::SPACE);
    if choices.is_empty(){form=form.push(text("Aucune ressource active avec un taux. Configurez les ressources dans Personnel.").size(theme::CAPTION));}
    else{
        form=form.push(controls::labelled("Ressource",pick_list(choices,selected.clone(),|c:Choice|Message::UsageSelect(c.id,c.rate)).placeholder("Choisir un technicien ou une machine").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)))
            .push(controls::labelled("Durée imputable (minutes)",controls::field("Ex. 45",&d.minutes).on_input(Message::UsageMinutes)))
            .push(controls::labelled("Opération",controls::field("Ex. Usinage, stratification",&d.description).on_input(Message::UsageDescription)));
        let minutes=d.minutes.trim().parse::<i64>().ok().filter(|n|(1..=10080).contains(n));
        let amount=selected.as_ref().zip(minutes).and_then(|(c,m)|database::proportional_cost(c.hourly,m,60));
        if let Some(amount)=amount{form=form.push(text(format!("Coût à imputer : {}",database::money(amount,&a.money_mode))).size(theme::HEADING));}
        if d.selection.is_some()&&selected.is_none(){form=form.push(text("Le taux ou la ressource a changé. Sélectionnez de nouveau.").size(theme::CAPTION));}
        form=form.push(controls::action_kind("Enregistrer le temps","check",a.dark,ActionKind::Primary).on_press_maybe((amount.is_some()&&!d.description.trim().is_empty()&&d.void_pending.is_none()).then_some(Message::RecordUsage)));
    }
    if d.dirty(){form=form.push(controls::action("Annuler la saisie","close",a.dark,false).on_press(Message::CancelUsage));}
    for r in &a.production.costing.resources{
        form=form.push(text(format!("{} · {} · {} min · {}",if r.kind=="labour"{"Main-d’œuvre"}else{"Machine"},r.name,r.minutes,r.description)).size(theme::BODY))
            .push(text(format!("{} / h · {} · {}",database::money(r.hourly,&a.money_mode),database::money(r.amount,&a.money_mode),r.date)).size(theme::CAPTION));
        if d.void_pending==Some(r.id){
            form=form.push(text("Annuler cette imputation ? Le coût sera retiré du total, sans effacer l’historique.").size(theme::CAPTION))
                .push(row![controls::action("Confirmer l’annulation","check",a.dark,false).on_press(Message::ConfirmVoidUsage),controls::action("Conserver","close",a.dark,false).on_press(Message::CancelVoidUsage)].spacing(theme::SPACE));
        }else{form=form.push(controls::action("Annuler l’imputation","trash",a.dark,false).on_press_maybe((!d.dirty()&&d.void_pending.is_none()).then_some(Message::RequestVoidUsage(r.id))));}
    }
    form.into()
}

fn consumption_panel(a:&App)->iced::Element<'_,Message>{
    use iced::widget::{column,container,pick_list};
    use super::super::{theme,controls::{self,ActionKind}};
    let Some(d)=a.production.consumption.as_ref()else{return column![].into();};
    let selected=d.choices.iter().find(|x|Some(x.lot)==d.lot).cloned();
    let mut form=column![text("Consommation de matière").size(theme::HEADING),
        text("Scannez un produit ou choisissez le lot réellement utilisé. Le stock ne change qu’après confirmation.").size(theme::CAPTION),
        row![controls::field("Code-barres (facultatif)",&d.code).id(iced::widget::Id::new("production-material-scanner")).on_input(Message::ConsumptionCode).on_submit(Message::LookupConsumption).width(Length::Fill),
            controls::icon_action("Identifier ou afficher les lots","barcode",a.dark,Some(Message::LookupConsumption))].spacing(theme::SPACE),
        controls::labelled("Lot utilisé",pick_list(d.choices.clone(),selected.clone(),|c:database::ConsumptionChoice|Message::ConsumptionLot(c.lot)).placeholder("Choisir un lot").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))
    ].spacing(theme::SPACE);
    if d.choices.is_empty(){form=form.push(text("Aucun lot disponible. Identifiez un produit ou videz le code pour afficher tous les lots.").size(theme::CAPTION));}
    let mut valid=false;
    if let Some(c)=selected{
        form=form.push(text(format!("Disponible : {} {} · Expiration : {}",crate::validation::quantity_label(c.available),c.unit,if c.expiry.is_empty(){"Non renseignée".into()}else{crate::order_tools::display_date(&c.expiry)})).size(theme::BODY))
            .push(controls::labelled("Quantité réellement utilisée",controls::field("Quantité",&d.quantity).on_input(Message::ConsumptionQuantity)));
        valid=d.code==d.resolved_code&&crate::quantity(&d.quantity).is_some_and(|n|n>0&&n<=c.available);
    }
    form=form.push(controls::action_kind("Confirmer la consommation","check",a.dark,ActionKind::Primary).on_press_maybe(valid.then_some(Message::ConfirmConsumption)))
        .push(controls::action("Annuler","close",a.dark,false).on_press(Message::CloseConsumption));
    if !d.history.is_empty(){
        form=form.push(text("Matières déjà consommées").size(theme::HEADING));
        for h in &d.history{form=form.push(text(format!("{} · lot {} · {} {} · {}",h.name,h.batch,crate::validation::quantity_label(h.quantity),h.unit,h.date)).size(theme::CAPTION));}
    }
    container(form).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill).into()
}

// Delivery is a dispatch queue, not a second order registry.
fn delivery_matches(o:&database::Order,items:&[database::RegistryProsthesis],filter:OrderFilter)->bool{
    if o.status=="cancelled"||items.is_empty(){return false;}
    let ready=items.iter().any(|p|p.stage=="prete");
    match filter{
        OrderFilter::All=>ready||items.iter().any(|p|p.stage=="livree"),
        OrderFilter::Ready=>ready,
        OrderFilter::Today=>ready&&o.today,
        OrderFilter::Overdue=>ready&&o.overdue,
        OrderFilter::Delivered=>o.status=="delivered"||items.iter().any(|p|p.stage=="livree"),
    }
}

pub(crate) fn deliveries<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use super::super::{theme,controls::{self,ActionKind}};
    use iced::widget::{column,container};
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let mut visible:Vec<_>=a.orders.iter().filter(|o|{
        let items=a.registry_prostheses.get(&o.id).map(Vec::as_slice).unwrap_or(&[]);
        delivery_matches(o,items,a.filter)&&(Some(o.id)==a.inspected_order||matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref])||items.iter().any(|p|matches_query(&a.search,&[&p.kind,&p.material,&p.teeth])))
    }).collect();
    visible.sort_by_key(|o|(o.status=="delivered",!o.overdue,!o.today));
    let ready=a.orders.iter().filter(|o|o.status!="cancelled"&&a.registry_prostheses.get(&o.id).is_some_and(|ps|ps.iter().any(|p|p.stage=="prete"))).count();
    body=body.push(text(format!("{ready} commande(s) avec des prothèses à livrer")).size(theme::HEADING))
        .push(text("Expédition et remise au cabinet · uniquement les prothèses prêtes ou déjà livrées.").size(theme::CAPTION))
        .push(scan_field(a))
        .push(registry_filter(a,true));
    if visible.is_empty(){return body.push(controls::empty_state("Aucune livraison correspondante","Les prothèses apparaissent ici après le contrôle qualité. Consultez l’historique pour les livraisons terminées."));}
    let (visible,total)=crate::ui::controls::record_window(visible,a.list_extra,|item|Some(item.id)==a.inspected_order);
    let shown=visible.len();
    for o in visible{
        let items=a.registry_prostheses.get(&o.id).map(Vec::as_slice).unwrap_or(&[]);
        let count=items.iter().filter(|p|p.stage=="prete").count();
        let expanded=a.inspected_order==Some(o.id);
        let label=if count>0{format!("{count} prête(s) à livrer")}else{"Livrée(s)".into()};
        let header=row![crate::nav_icons::icon("truck",a.dark,false),
            column![text(&o.dentist).size(theme::HEADING),text(format!("{} · Patient : {}",o.reference,if o.patient_ref.is_empty(){"—"}else{&o.patient_ref})).size(theme::CAPTION)].spacing(4).width(Length::Fill),
            column![text(label).size(theme::BODY),text(format!("Échéance : {}",crate::order_tools::display_date(&o.due))).size(theme::CAPTION),text(format!("{} / {} livrées",o.delivered,o.total)).size(theme::CAPTION)].spacing(3)
        ].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        let mut card=registry_header(header,expanded,a.dark,Some(if expanded{Message::CloseOrderInspection}else{Message::InspectOrder(o.id)}));
        if expanded{
            use crate::app::state::CaseTab;
            card=card.push(case_tabs(a,&[("Livraison","truck",CaseTab::Summary),("Fichiers","folder",CaseTab::Files)]));
            card=card.push(controls::action_kind("Fiche navette et documents…","print",a.dark,ActionKind::Secondary).on_press_maybe((a.documents.pdf_io_job.is_none()&&a.documents.case_job.is_none()).then_some(Message::OpenPrintChooser(o.id,None))));
            if a.case.tab==CaseTab::Files{card=card.push(linked_panel(a,o.id,&a.inspected_prostheses));}
            else if a.case.tab==CaseTab::Traceability{card=card.push(case_traceability(a,o.id,&a.inspected_prostheses));}
            else if a.case.tab==CaseTab::History{card=card.push(case_history(a,o.id));}
            else{for p in items{
                    let mut line=row![crate::restoration_icons::icon(&p.kind,a.dark,32),
                        column![text(format!("{} · {}",p.kind,p.material)).size(theme::BODY),text(format!("FDI : {}",crate::dental_catalogue::format_fdi(&p.teeth))).size(theme::CAPTION)].spacing(3).width(Length::Fill),
                        crate::workflow_icons::icon(&p.stage,a.dark,matches!(p.stage.as_str(),"prete"|"livree"),26),
                        management_status(database::stage_label(&p.stage),if matches!(p.stage.as_str(),"prete"|"livree"){theme::Tone::Success}else{theme::Tone::Neutral})
                    ].spacing(theme::SPACE).align_y(iced::Alignment::Center);
                    if p.stage=="prete"&&admin{line=line.push(controls::action_kind("Confirmer la remise","check",a.dark,ActionKind::Primary).on_press(Message::ConfirmDelivery(o.id,p.id)));}
                    card=card.push(iced::widget::rule::horizontal(1)).push(line);
                }
                if !admin&&count>0{card=card.push(text("La confirmation de remise est réservée à l’administrateur.").size(theme::CAPTION));}
            }
        }
        body=body.push(container(card).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    body.push(crate::ui::controls::more_records(shown,total,a.dark))
}

#[derive(Debug,Clone,Copy,PartialEq)]
struct RegistryFilterChoice{filter:Option<OrderFilter>,label:&'static str}
impl std::fmt::Display for RegistryFilterChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label)}
}
fn registry_filter(a:&App,delivery:bool)->iced::Element<'_,Message>{
    use super::super::{theme,controls};
    let mut options:Vec<_>=if delivery{
        [(OrderFilter::Ready,"À livrer"),(OrderFilter::Today,"Aujourd’hui"),(OrderFilter::Overdue,"En retard"),(OrderFilter::Delivered,"Historique"),(OrderFilter::All,"Toutes les livraisons")]
    }else{
        [(OrderFilter::All,"Toutes les commandes"),(OrderFilter::Today,"Aujourd’hui"),(OrderFilter::Overdue,"En retard"),(OrderFilter::Delivered,"Livrées"),(OrderFilter::Ready,"Prêtes à livrer")]
    }.into_iter().map(|(filter,label)|RegistryFilterChoice{filter:Some(filter),label}).collect();
    if !delivery{options.push(RegistryFilterChoice{filter:None,label:"Annulées"});}
    let current=if !delivery&&a.show_cancelled_orders{None}else{Some(a.filter)};
    let selected=options.iter().find(|c|c.filter==current).copied();
    controls::labelled("État",iced::widget::pick_list(options,selected,|choice:RegistryFilterChoice|match choice.filter{
        Some(filter)=>Message::Filter(filter),
        None=>Message::ShowCancelledOrders,
    }).placeholder("Filtrer par état").width(Length::Fill).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown))
}

fn scan_field(a:&App)->iced::Element<'_,Message>{
    use crate::ui::{controls,theme};
    use iced::widget::{column,container};
    let mut field=if a.page==crate::Page::Home{
        column![controls::action("Scanner une commande","barcode",a.dark,false).on_press(Message::ToggleScan)].spacing(theme::SPACE)
    }else{
        column![row![crate::nav_icons::icon("search",a.dark,false),
            controls::field("Référence, patient ou dentiste…",&a.search).on_input(Message::Search).width(Length::Fill),
            controls::icon_action("Scanner une commande","barcode",a.dark,Some(Message::ToggleScan))
        ].spacing(theme::SPACE).align_y(iced::Alignment::Center)].spacing(theme::SPACE)
    };
    if a.scan_open{
        field=field.push(container(column![text("Scanner une commande").size(theme::HEADING),
            text("Scannez le code-barres avec votre lecteur. La validation est automatique si le lecteur envoie Entrée.").size(theme::CAPTION),
            controls::field("En attente du code-barres…",&a.barcode_input).id(iced::widget::Id::new("order-scanner")).on_input(Message::BarcodeInput).on_submit(Message::ScanOrder),
            controls::action("Annuler","close",a.dark,false).on_press(Message::ToggleScan)
        ].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    field.into()
}

#[derive(Debug,Clone,PartialEq,Eq)]
struct ReworkChoice{code:String,label:String}
impl std::fmt::Display for ReworkChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}

#[derive(Debug,Clone)]
struct ProductionAction{label:&'static str,message:Message}
impl PartialEq for ProductionAction{fn eq(&self,other:&Self)->bool{self.label==other.label}}
impl Eq for ProductionAction{}
impl std::fmt::Display for ProductionAction{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label)}}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
struct CaseFollowupChoice(crate::app::state::CaseTab);
impl std::fmt::Display for CaseFollowupChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(match self.0{crate::app::state::CaseTab::Traceability=>"Traçabilité",_=>"Historique"})}}

#[derive(Debug,Clone,PartialEq,Eq)]
struct FileCategoryChoice{category:Option<database::AssetCategory>,label:String}
impl std::fmt::Display for FileCategoryChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}

fn case_traceability<'a>(a:&'a App,_order:i64,prostheses:&'a[database::Prosthesis])->iced::Element<'a,Message>{
    use iced::widget::{column,container,row};
    use super::super::{theme,controls};
    let mut body=column![text("Traçabilité de fabrication").size(theme::HEADING)].spacing(theme::SPACE);
    if prostheses.is_empty(){return controls::empty_state("Aucune prothèse","La traçabilité apparaîtra après l’enregistrement d’une prescription.");}
    for p in prostheses{
        let current=p.workflow.iter().position(|step|step==&p.stage);
        let mut steps=column![row![crate::restoration_icons::icon(&p.kind,a.dark,32),column![text(&p.kind).size(theme::BODY),text(format!("FDI {} · {}",crate::dental_catalogue::format_fdi(&p.teeth),database::stage_label(&p.stage))).size(theme::CAPTION)].spacing(3).width(Length::Fill),crate::workflow_icons::icon(&p.stage,a.dark,matches!(p.stage.as_str(),"prete"|"livree"),26)].spacing(theme::SPACE).align_y(iced::Alignment::Center)].spacing(6);
        for (index,step) in p.workflow.iter().enumerate(){
            let status=match (current,p.stage.as_str()){
                (Some(now),"livree") if index<=now=>"Terminé",
                (Some(now),_) if index<now=>"Terminé",
                (Some(now),_) if index==now=>"En cours",
                (Some(_),_)=>"À venir",
                _=>"État inconnu",
            };
            steps=steps.push(row![crate::workflow_icons::icon(step,a.dark,status=="Terminé",20),text(database::stage_label(step)).width(Length::Fill),text(status).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center));
        }
        if !p.technician.trim().is_empty(){steps=steps.push(text(format!("Technicien : {}",p.technician)).size(theme::CAPTION));}
        if !p.batch.trim().is_empty(){steps=steps.push(text(format!("Lot de travail : {}",p.batch)).size(theme::CAPTION));}
        body=body.push(container(steps).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    body.into()
}

fn case_history<'a>(a:&'a App,order:i64)->iced::Element<'a,Message>{
    use iced::widget::{column,container,row};
    use super::super::{theme,controls};
    if !a.case_history_error.is_empty(){return controls::empty_state("Historique indisponible",&a.case_history_error);}
    if a.case_history_order!=Some(order){return controls::empty_state("Chargement de l’historique","Sélectionnez Historique pour actualiser les événements de cette commande.");}
    if a.case_history.is_empty(){return controls::empty_state("Aucune prescription enregistrée","L’historique apparaîtra après la création d’une prothèse.");}
    let mut body=column![text("Historique de la commande").size(theme::HEADING)].spacing(theme::SPACE);
    for item in &a.case_history{
        let mut events=column![text(&item.label).size(theme::BODY)].spacing(5);
        for assignment in &item.assignments{events=events.push(text(format!("{} · Affecté à {}",assignment.date,assignment.name)).size(theme::CAPTION));}
        for event in &item.entries{events=events.push(text(format!("{} · {} → {}{}",event.changed_at,event.previous.as_deref().map(database::stage_label).unwrap_or("Création"),database::stage_label(&event.next),if event.reason.is_empty(){String::new()}else{format!(" · {}",event.reason)})).size(theme::CAPTION));}
        if !item.consumption.is_empty(){
            events=events.push(text("Matières réellement consommées").size(theme::CAPTION));
            for material in &item.consumption{events=events.push(text(format!("{} · lot {} · {} {} · {}",material.name,material.batch,crate::validation::quantity_label(material.quantity),material.unit,material.date)).size(theme::CAPTION));}
        }
        if item.assignments.is_empty()&&item.entries.is_empty()&&item.consumption.is_empty(){events=events.push(text("Aucun événement enregistré.").size(theme::CAPTION));}
        body=body.push(container(events).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    }
    body.into()
}

fn linked_panel<'a>(a:&'a App,order:i64,prostheses:&[database::Prosthesis])->iced::Element<'a,Message>{
    use iced::widget::{column,container};
    use super::super::{theme,controls::{self,ActionKind}};
    let embedded=matches!(a.page,crate::Page::Orders|crate::Page::Dossiers|crate::Page::Production|crate::Page::Deliveries)&&a.case.order==Some(order)&&a.case.tab==crate::app::state::CaseTab::Files;
    let open=a.digital_order==Some(order);
    let mut content=if embedded{column![].spacing(theme::SPACE)}else{column![row![text("Dossier numérique").size(theme::HEADING).width(Length::Fill),controls::action_kind(if open{"Masquer"}else{"Afficher"},"folder",a.dark,ActionKind::Secondary).on_press(if open{Message::CloseLinkedAssets}else{Message::ShowLinkedAssets(order)})].spacing(theme::SPACE).align_y(iced::Alignment::Center)].spacing(theme::SPACE)};
    if open{
        let can_prepare=a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Technician));
        let mut tools=Vec::new();
        if can_prepare&&!prostheses.is_empty(){tools.push(ProductionAction{label:"Exporter la référence technique (JSON)…",message:Message::ExportTechnicalReference(order)});}
        if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){tools.push(ProductionAction{label:"Vérifier les logiciels CAO installés…",message:Message::Navigate(crate::Page::Settings)});}
        let mut file_toolbar=row![controls::action_kind("Ajouter des fichiers…","upload",a.dark,ActionKind::Primary).on_press_maybe((a.documents.case_job.is_none()&&a.digital_job.is_none()).then_some(Message::PickCaseFiles))].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if !tools.is_empty(){file_toolbar=file_toolbar.push(iced::widget::pick_list(tools,None::<ProductionAction>,|item|item.message).placeholder("Préparer ou configurer…").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown));}
        content=content.push(file_toolbar);
        if can_prepare{
            content=content.push(text("La référence JSON aide à ressaisir le cas dans DentalDB. Elle ne s’importe pas directement dans exocad et ne modifie pas sa base de données.").size(theme::CAPTION));
            if a.digital_linked.iter().any(|f|crate::integrations::blender::format(&f.name).is_some()){
                content=content.push(text("Blender : choisissez Ouvrir une copie sur un fichier compatible, travaillez dans Blender, utilisez le panneau Novalab pour le retour, puis examinez et enregistrez la nouvelle révision ici. L’original reste intact.").size(theme::CAPTION));
            }
        }
        if a.digital_linked.is_empty()&&a.documents.case_entries.is_empty(){content=content.push(text("Aucun fichier associé à ce travail.").size(theme::CAPTION));}
        let mut scene_count=0usize;
        for f in &a.digital_linked{
            if crate::mesh_viewer::Format::from_name(&f.name).is_some(){scene_count+=1;}
        }
        if scene_count>=2{
            let mut scene=column![text("Scène 3D · choisir les modèles").size(theme::HEADING),
                text("Les fichiers doivent partager les mêmes coordonnées et unités. Aucun recalage automatique.").size(theme::CAPTION)].spacing(4);
            for f in a.digital_linked.iter().filter(|f|crate::mesh_viewer::Format::from_name(&f.name).is_some()){
                let id=f.id;
                let check=iced::widget::checkbox(a.mesh_scene_selection.contains(&id)).label(f.name.clone())
                    .on_toggle_maybe(a.digital_preview_job.is_none().then_some(move|selected|Message::MeshSceneSelect(order,id,selected)));
                scene=scene.push(check);
            }
            scene=scene.push(controls::action_kind(format!("Afficher ensemble ({})",a.mesh_scene_selection.len()),"open",a.dark,ActionKind::Secondary)
                .on_press_maybe((a.digital_preview_job.is_none()&&a.mesh_scene_selection.len()>=2).then_some(Message::MeshSceneOpen(order))));
            content=content.push(scene);
        }
        if let Some((Some(owner),id,preview))=&a.digital_preview{
            if *owner==order{
                let name=a.digital_linked.iter().find(|file|file.id==*id).map(|file|file.name.as_str()).unwrap_or("Fichier sélectionné");
                let mut selected=column![row![text(format!("Aperçu · {name}")).size(theme::HEADING).width(Length::Fill),controls::icon_action("Fermer l’aperçu","close",a.dark,Some(Message::CloseDigitalPreview))].align_y(iced::Alignment::Center),text(&preview.detail).size(theme::CAPTION)].spacing(theme::SPACE);
                if let Some(image)=preview.image.as_ref().filter(|_|preview.mesh.is_none()){selected=selected.push(iced::widget::image(image.clone()).width(Length::Fill).height(360).content_fit(iced::ContentFit::Contain));}
                if preview.mesh.is_some(){selected=selected.push(super::super::view::mesh_controls(a));}
                content=content.push(container(selected.padding(theme::PAGE_PADDING)).width(Length::Fill).style(theme::panel));
            }
        }
        let mut categories=vec![FileCategoryChoice{category:None,label:format!("Tous les fichiers · {}",a.digital_linked.len())}];
        for category in database::AssetCategory::ALL{
            let count=a.digital_linked.iter().filter(|file|file.category==category.key()).count();
            if count>0{categories.push(FileCategoryChoice{category:Some(category),label:format!("{category} · {count}")});}
        }
        let selected_category=categories.iter().find(|choice|choice.category==a.linked_category).cloned();
        content=content.push(row![text("Afficher").size(theme::CAPTION),iced::widget::pick_list(categories,selected_category,|choice|Message::LinkedCategory(choice.category)).placeholder("Catégorie").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown)].spacing(theme::SPACE).align_y(iced::Alignment::Center));
        let visible_files:Vec<_>=a.digital_linked.iter().filter(|file|a.linked_category.map_or(true,|category|file.category==category.key())).collect();
        let photos=visible_files.iter().filter(|f|f.category=="photo").count();
        if photos>0{content=content.push(text(format!("Photographies cliniques ({photos})")).size(theme::HEADING));}
        // Show clinical images first; retain the explicit file-to-prosthesis association.
        for f in visible_files.iter().filter(|f|f.category=="photo").chain(visible_files.iter().filter(|f|f.category!="photo")){
            let target=match f.prosthesis{None=>"Commande entière".into(),Some(id)=>prostheses.iter().find(|p|p.id==id).map(|p|format!("{} · {}",p.kind,crate::dental_catalogue::format_fdi(&p.teeth))).unwrap_or_else(||format!("Prothèse #{id}"))};
            let category=database::AssetCategory::from_key(&f.category).map(|c|c.to_string()).unwrap_or_else(||"À classer".into());
            let selected=a.digital_preview.as_ref().is_some_and(|(owner,id,_)|*owner==Some(order)&&*id==f.id);
            let size=if f.bytes>=1024*1024{format!("{:.1} Mio",f.bytes as f64/1048576.0)}else{format!("{:.1} Kio",f.bytes as f64/1024.0)};
            let entry=button(row![super::super::view::file_icon(super::super::view::name_glyph(&f.name),a.dark),column![text(format!("{} · {}",if crate::mesh_viewer::Format::from_name(&f.name).is_some(){"Aperçu 3D"}else{"Aperçu"},f.name)).size(theme::BODY),text(format!("{category} · {target} · {size}")).size(theme::CAPTION)].spacing(3).width(Length::Fill),crate::nav_icons::icon("open",a.dark,false)].spacing(theme::SPACE).align_y(iced::Alignment::Center))
                .width(Length::Fill).style(if selected{theme::primary}else{theme::quiet})
                .on_press_maybe(a.digital_preview_job.is_none().then_some(Message::PreviewLinkedAsset(order,f.id)));
            if !selected{content=content.push(entry);continue;}
            let mut file_actions=vec![ProductionAction{label:"Exporter une copie…",message:Message::ExportLinkedAsset(order,f.id)}];
            let can_blender=a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Technician))&&crate::integrations::blender::format(&f.name).is_some();
            let blender_session=a.blender_returns.iter().find(|s|s.order==order&&s.asset==f.id&&a.account.as_ref().is_some_and(|u|s.actor==u.id&&s.session_version==u.session_version));
            if can_blender&&blender_session.is_none(){file_actions.push(ProductionAction{label:"Ouvrir une copie dans Blender…",message:Message::OpenLinkedInBlender(order,f.id)});}
            if matches!(f.category.as_str(),"cad"|"scan"|"cam"|"prescription"|"unclassified"){
                file_actions.push(ProductionAction{label:"Comparer avec un fichier…",message:Message::CompareLinkedRevision(order,f.id,false)});
                file_actions.push(ProductionAction{label:"Comparer avec un dossier…",message:Message::CompareLinkedRevision(order,f.id,true)});
            }
            let more=iced::widget::pick_list(file_actions,None::<ProductionAction>,|item|item.message).placeholder("Actions du fichier…").padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown);
            let mut item=column![entry,more].spacing(theme::SPACE);
            if a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Technician))&&crate::integrations::blender::format(&f.name).is_some(){
                if let Some(session)=blender_session{
                    item=item.push(text("Examiner le retour Blender — choisissez le format envoyé").size(theme::CAPTION));
                    let mut choices=iced::widget::row![].spacing(theme::SPACE);
                    for kind in crate::integrations::blender::Format::ALL{
                        let label=kind.extension().to_ascii_uppercase();
                        choices=choices.push(controls::action_kind(label,"refresh",a.dark,if kind==session.kind{ActionKind::Primary}else{ActionKind::Secondary}).on_press_maybe((a.digital_job.is_none()&&a.digital_preview_job.is_none()).then_some(Message::ReviewBlenderReturn(order,f.id,kind))));
                    }
                    item=item.push(choices).push(controls::action_kind("Fermer le transfert","close",a.dark,ActionKind::Secondary).on_press_maybe(a.digital_job.is_none().then_some(Message::CloseBlenderReturn(order,f.id))));
                }
            }
            if let Some(parent)=f.parent_asset{
                let label=a.digital_linked.iter().find(|old|old.id==parent&&old.prosthesis==f.prosthesis).map(|old|old.name.as_str()).unwrap_or("Fichier associé");
                item=item.push(text(format!("Révision de : {label} (#{parent})")).size(theme::CAPTION));
            }
            if f.child_count>0{
                item=item.push(text(format!("Version antérieure · {} révision(s) directe(s) conservée(s)",f.child_count)).size(theme::CAPTION));
                if f.child_count>1{item=item.push(text("Révisions concurrentes : comparez les versions avant utilisation. Aucune version n’est choisie automatiquement.").size(theme::BODY));}
            }
            if let Some(parent)=f.parent_asset{if a.digital_linked.iter().any(|old|old.id==parent&&old.prosthesis==f.prosthesis&&old.child_count>1){item=item.push(text("Branche parallèle · choix métier requis").size(theme::CAPTION));}}
            if let Some((owner,id,status))=a.revision_comparison{
                if owner==order&&id==f.id{
                    use crate::digital_storage::RevisionComparison::*;
                    item=item.push(text(match status{
                        Identical=>"Contenu identique au fichier enregistré. Aucun nouvel import nécessaire.",
                        AlreadyLinked=>"Cette version est déjà associée à cette commande ou prothèse. Aucun nouvel import nécessaire.",
                        Changed=>"Révision différente. Seule la version comparée pourra être enregistrée ; aucun remplacement automatique.",
                        StoredConflict=>"Intégrité du stockage non confirmée. Ne remplacez pas le fichier ; vérifiez la sauvegarde.",
                        SourceUnstable=>"La source a changé pendant la lecture. Fermez le logiciel externe et réessayez.",
                        DifferentKind=>"Types différents : fichier et dossier non comparables.",
                    }).size(theme::CAPTION));
                    if status==Changed{
                        if let Some((o,i,source,_,children))=&a.revision_source{
                            if *o==order&&*i==f.id{
                                let parallel=!children.is_empty();
                                 let from=crate::integrations::blender::format(&f.name);
                                 let to=source.file_name().and_then(|n|n.to_str()).and_then(crate::integrations::blender::format);
                                 if let (Some(from),Some(to))=(from,to){if from!=to{item=item.push(text(format!("Format différent : {} → {}. Vérifiez la géométrie, les unités et les dépendances ; la comparaison ne prouve pas l’équivalence.",from.extension().to_ascii_uppercase(),to.extension().to_ascii_uppercase())).size(theme::BODY));}}
                                if parallel{item=item.push(text(format!("Cette version possède déjà {} révision(s). Comparez une version plus récente ou conservez explicitement cette branche parallèle ; aucune version ne sera remplacée.",children.len())).size(theme::BODY));}
                                item=item.push(controls::action_kind(if parallel{"Conserver comme révision parallèle"}else{"Enregistrer comme nouvelle révision"},"save",a.dark,ActionKind::Primary).on_press_maybe(a.digital_job.is_none().then_some(Message::RegisterLinkedRevision(order,f.id,parallel))));
                            }
                        }
                    }
                }
            }
            content=content.push(item);
        }
        if a.documents.case_order==Some(order)&&!a.documents.case_entries.is_empty(){content=content.push(super::super::case_panel::panel(a,order));}
    }
    iced::widget::container(content.padding(theme::PAGE_PADDING)).width(Length::Fill).style(theme::panel).into()
}

pub(crate) fn dossiers<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container,pick_list};
    use super::super::{theme,controls};
    if a.rx.editor.is_open(){return body.push(super::super::prescription::panel(a));}
    let registry_access=a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Secretary));
    let by_patient=registry_access&&a.dossier_perspective==crate::app::state::DossierPerspective::ByPatient;
    let mut patients=column![text("Dossiers").size(theme::HEADING)].spacing(theme::SPACE);
    if registry_access{
        patients=patients.push(row![
            button(text("Par dentiste")).width(Length::Fill).style(if !by_patient{theme::primary}else{theme::secondary}).on_press(Message::DossierPerspective(crate::app::state::DossierPerspective::ByDentist)),
            button(text("Par patient")).width(Length::Fill).style(if by_patient{theme::primary}else{theme::secondary}).on_press(Message::DossierPerspective(crate::app::state::DossierPerspective::ByPatient))
        ].spacing(4));
    }
    patients=patients.push(controls::field("Rechercher patient, référence ou commande",&a.search).on_input(Message::Search));
    #[derive(Debug,Clone,PartialEq,Eq)]
    struct Cabinet(i64,String);
    impl std::fmt::Display for Cabinet{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.1)}}
    let selected_dentist=if by_patient{None}else{a.dossier_dentist};
    let mut visible_orders:Vec<&database::Order>=Vec::new();
    if by_patient{
        patients=patients.push(text("Patients").size(theme::CAPTION));
        for patient in &a.patients{
            let name=patient.name.as_deref().unwrap_or("Nom non renseigné");
            let aliases:Vec<_>=a.patient_aliases.iter().filter(|v|v.patient_id==patient.id).collect();
            let identity_match=matches_query(&a.search,&[name])||aliases.iter().any(|v|matches_query(&a.search,&[&v.reference,&v.dentist]));
            let matched_orders:Vec<_>=a.orders.iter().filter(|o|o.patient_id==Some(patient.id)&&(identity_match||matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref]))).collect();
            let alias_match=identity_match;
            if matched_orders.is_empty()&&!alias_match&&!matches_query(&a.search,&[name]){continue;}
            let count=matched_orders.len();
            patients=patients.push(button(row![text(name).width(Length::Fill),text(format!("{count}")).size(theme::CAPTION)].align_y(iced::Alignment::Center).spacing(theme::SPACE)).width(Length::Fill).style(if a.dossier_patient==Some(patient.id){theme::primary}else{theme::secondary}).on_press(Message::DossierPatient(patient.id)));
        }
        let unlinked:Vec<_>=a.orders.iter().filter(|o|o.patient_id.is_none()&&matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref])).collect();
        if !unlinked.is_empty(){patients=patients.push(button(row![text("Identité à compléter").width(Length::Fill),text(format!("{}",unlinked.len())).size(theme::CAPTION)].spacing(theme::SPACE)).width(Length::Fill).style(if a.dossier_unlinked{theme::primary}else{theme::secondary}).on_press(Message::DossierUnlinked));}
        visible_orders=a.orders.iter().filter(|o|{
            let selected=if a.dossier_unlinked{o.patient_id.is_none()}else{a.dossier_patient.is_some_and(|id|o.patient_id==Some(id))};
            let identity_match=a.dossier_patient.and_then(|id|a.patients.iter().find(|p|p.id==id)).is_some_and(|p|{
                p.name.as_deref().is_some_and(|name|matches_query(&a.search,&[name]))||a.patient_aliases.iter().any(|v|v.patient_id==p.id&&matches_query(&a.search,&[&v.reference,&v.dentist]))
            });
            selected&&(identity_match||matches_query(&a.search,&[&o.reference,&o.dentist,&o.patient_ref]))
        }).collect();
    }else{
        let mut cabinets=std::collections::BTreeMap::new();
        for o in &a.orders{cabinets.entry(o.dentist_id).or_insert_with(||o.dentist.clone());}
        let choices:Vec<_>=cabinets.into_iter().map(|(id,name)|Cabinet(id,name)).collect();
        let selected=choices.iter().find(|c|Some(c.0)==selected_dentist).cloned();
        patients=patients.push(text("Cabinet dentaire").size(theme::CAPTION))
            .push(pick_list(choices,selected,|c|Message::DossierDentist(c.0)).placeholder("Choisir un cabinet").width(Length::Fill).style(theme::dropdown));
        let orders:Vec<_>=a.orders.iter().filter(|o|Some(o.dentist_id)==selected_dentist).collect();
        if registry_access{
            patients=patients.push(text("Patients du cabinet").size(theme::CAPTION));
            let mut ids=std::collections::BTreeSet::new();
            for o in &orders{if let Some(id)=o.patient_id{ids.insert(id);}}
            for id in ids{
                let patient=a.patients.iter().find(|p|p.id==id);
                let name=patient.and_then(|p|p.name.as_deref()).unwrap_or("Nom non renseigné");
                let alias_match=matches_query(&a.search,&[name])||a.patient_aliases.iter().any(|v|v.patient_id==id&&Some(v.dentist_id)==selected_dentist&&matches_query(&a.search,&[&v.reference,&v.dentist]));
                let matched=orders.iter().filter(|o|o.patient_id==Some(id)&&(alias_match||matches_query(&a.search,&[&o.reference,&o.patient_ref]))).count();
                if matched==0&&!alias_match&&!matches_query(&a.search,&[name]){continue;}
                patients=patients.push(button(row![text(name).width(Length::Fill),text(format!("{matched}")).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center)).width(Length::Fill).style(if a.dossier_patient==Some(id){theme::primary}else{theme::secondary}).on_press(Message::DossierPatient(id)));
            }
        }else{
            patients=patients.push(text("Références des commandes").size(theme::CAPTION));
            let mut refs=std::collections::BTreeSet::new();
            for o in &orders{if !o.patient_ref.trim().is_empty()&&matches_query(&a.search,&[&o.patient_ref,&o.reference]){refs.insert(o.patient_ref.clone());}}
            for reference in refs{
                let count=orders.iter().filter(|o|o.patient_ref==reference&&matches_query(&a.search,&[&o.patient_ref,&o.reference])).count();
                patients=patients.push(button(row![text(reference.clone()).width(Length::Fill),text(format!("{count}")).size(theme::CAPTION)].spacing(theme::SPACE)).width(Length::Fill).style(if a.dossier_patient_reference.as_ref()==Some(&reference){theme::primary}else{theme::secondary}).on_press(Message::DossierPatientReference(reference)));
            }
        }
        let unlinked:Vec<_>=orders.iter().filter(|o|o.patient_id.is_none()&&matches_query(&a.search,&[&o.reference,&o.patient_ref])).collect();
        if !unlinked.is_empty(){patients=patients.push(button(row![text("Identité à compléter").width(Length::Fill),text(format!("{}",unlinked.len())).size(theme::CAPTION)].spacing(theme::SPACE)).width(Length::Fill).style(if a.dossier_unlinked{theme::primary}else{theme::secondary}).on_press(Message::DossierUnlinked));}
        visible_orders=orders.into_iter().filter(|o|{
            let selected=if a.dossier_unlinked{o.patient_id.is_none()}
                else if let Some(id)=a.dossier_patient{o.patient_id==Some(id)}
                else if let Some(reference)=a.dossier_patient_reference.as_ref(){o.patient_ref==*reference}
                else{true};
            let identity_match=a.dossier_patient.and_then(|id|a.patients.iter().find(|p|p.id==id)).is_some_and(|p|{
                p.name.as_deref().is_some_and(|name|matches_query(&a.search,&[name]))||a.patient_aliases.iter().any(|v|v.patient_id==p.id&&Some(v.dentist_id)==selected_dentist&&matches_query(&a.search,&[&v.reference,&v.dentist]))
            });
            selected&&(identity_match||matches_query(&a.search,&[&o.reference,&o.patient_ref]))
        }).collect();
    }
    let visible_count=visible_orders.len();
    let mut jobs=column![text(format!("Travaux ({visible_count})")).size(theme::HEADING)].spacing(theme::SPACE);
    for o in visible_orders{
        let items=a.registry_prostheses.get(&o.id).map(Vec::as_slice).unwrap_or(&[]);
        let title=items.iter().map(|p|p.kind.as_str()).collect::<Vec<_>>().join(" / ");
        jobs=jobs.push(button(column![row![text(&o.reference).size(theme::BODY).width(Length::Fill),order_status(o)].align_y(iced::Alignment::Center),
            text(if title.is_empty(){"Sans prescription".into()}else{title}).size(theme::CAPTION),
            text(format!("Patient : {} · Reçu le {}",if o.patient_ref.is_empty(){"Non renseigné"}else{&o.patient_ref},crate::order_tools::display_date(&o.received))).size(theme::CAPTION)].spacing(4)).width(Length::Fill).style(if a.inspected_order==Some(o.id){theme::primary}else{theme::secondary}).on_press(Message::DossierOrder(o.id)));
    }
    if visible_count==0{jobs=jobs.push(controls::empty_state(if by_patient{if a.dossier_patient.is_some()||a.dossier_unlinked{"Aucun travail correspondant"}else{"Choisissez un patient"}}else if a.dossier_dentist.is_some(){"Aucun travail correspondant"}else{"Choisissez un cabinet"},if by_patient{if a.dossier_patient.is_some()||a.dossier_unlinked{"Modifiez la recherche ou choisissez un autre patient."}else{"Les patients et leurs commandes apparaîtront ici."}}else if a.dossier_dentist.is_some(){"Modifiez la recherche ou choisissez une référence patient."}else{"Les dossiers apparaîtront après la sélection d’un cabinet."}));}
    let mut details=column![text("Dossier du travail").size(theme::HEADING)].spacing(theme::SPACE);
    if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.inspected_order){
        use crate::app::state::CaseTab;
        let patient_label=if registry_access{o.patient_id.and_then(|id|a.patients.iter().find(|p|p.id==id).and_then(|p|p.name.as_deref())).unwrap_or(if o.patient_ref.is_empty(){"Nom non renseigné"}else{&o.patient_ref})}else if o.patient_ref.is_empty(){"—"}else{&o.patient_ref};
        details=details.push(row![text(&o.reference).size(theme::TITLE).width(Length::Fill),order_status(o)].align_y(iced::Alignment::Center))
            .push(text(format!("{} · Patient : {}",o.dentist,patient_label)).size(theme::BODY))
            .push(text(format!("Réception : {} · Échéance : {}",crate::order_tools::display_date(&o.received),crate::order_tools::display_date(&o.due))).size(theme::CAPTION))
            .push(case_tabs(a,&[("Résumé","info",CaseTab::Summary),("Prescription","tooth",CaseTab::Prescription),("Fichiers","folder",CaseTab::Files)]));
        match a.case.tab{
            CaseTab::Summary=>{
                let ready=a.inspected_prostheses.iter().filter(|p|p.stage=="prete").count();
                details=details.push(text(format!("{} prothèse(s) · {} prête(s) · {} livrée(s)",a.inspected_prostheses.len(),ready,o.delivered)).size(theme::BODY));
                if !o.notes.trim().is_empty(){details=details.push(text(format!("Observation : {}",o.notes)).size(theme::CAPTION));}
                for p in &a.inspected_prostheses{details=details.push(management_panel(row![crate::restoration_icons::icon(&p.kind,a.dark,32),column![text(&p.kind).size(theme::BODY),text(format!("{} · FDI {}",p.material,crate::dental_catalogue::format_fdi(&p.teeth))).size(theme::CAPTION)].spacing(4).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center)));}
            },
            CaseTab::Prescription=>{
                for p in &a.inspected_prostheses{
                    let mut card=column![row![crate::restoration_icons::icon(&p.kind,a.dark,36),text(&p.kind).size(theme::HEADING).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center),text(format!("{} · FDI {}",p.material,crate::dental_catalogue::format_fdi(&p.teeth))),text(format!("{} · {} · {}",p.details.manufacturer,p.details.line,p.details.series)).size(theme::CAPTION),text(format!("Teinte : {} {}",p.details.shade_system,p.shade)).size(theme::BODY)].spacing(theme::SPACE);
                    if p.stage=="reception"&&o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&o.id)&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){card=card.push(controls::action("Modifier la prescription","edit",a.dark,false).on_press(Message::EditPrescription(p.id)));}
                    details=details.push(management_panel(card));
                }
                if a.inspected_prostheses.is_empty(){details=details.push(controls::empty_state("Aucune prescription","Les prothèses de cette commande apparaîtront ici."));}
            },
            CaseTab::Files=>details=details.push(linked_panel(a,o.id,&a.inspected_prostheses)),
            CaseTab::Traceability=>details=details.push(case_traceability(a,o.id,&a.inspected_prostheses)),
            CaseTab::History=>details=details.push(case_history(a,o.id)),
            _=>details=details.push(text("Cette vue sera disponible dans le dossier partagé.").size(theme::CAPTION)),
        }
    }else{details=details.push(text("Sélectionnez un travail pour afficher sa prescription.").size(theme::CAPTION));}
    patients=patients.push(jobs);
    // When the PDF pane is present the usable workspace is narrower than the window.
    let available=(a.window_width-if a.compact_nav{64.0}else{208.0})*if a.documents.pdf.is_some(){0.55}else{1.0};
    if available>=800.0{
        let left=container(patients).padding(theme::PAGE_PADDING).style(theme::panel).width(Length::FillPortion(2));
        let right=container(details).padding(theme::PAGE_PADDING).style(theme::panel).width(Length::FillPortion(5));
        body=body.push(row![left,right].spacing(theme::SPACE));
    }else{
        let left=container(patients).padding(theme::PAGE_PADDING).style(theme::panel).width(Length::Fill);
        let right=container(details).padding(theme::PAGE_PADDING).style(theme::panel).width(Length::Fill);
        body=body.push(column![left,right].spacing(theme::SPACE));
    }
    body
}
