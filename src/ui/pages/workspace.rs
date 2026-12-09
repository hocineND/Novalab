use crate::app::ProductionEditor;
use crate::{App,Message,database,OrderFilter};
use iced::{Length,widget::{Column,button,row,text,text_input}};
use super::super::components::*;

pub(crate) fn home<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
            if a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin)&&(a.issuer.name.is_empty()||!a.personnel.iter().any(|p|p.active)||a.dentists.is_empty()||a.catalog.catalogue.is_empty()){
                let mut setup=iced::widget::column![text("Bienvenue dans Novalab").size(22),text("Préparez votre laboratoire en quelques étapes.").size(14)].spacing(8);
                if a.issuer.name.is_empty(){setup=setup.push(button("Configurer les coordonnées du laboratoire").style(crate::ui::theme::secondary).on_press(Message::Navigate(crate::Page::Settings)));}
                if !a.personnel.iter().any(|p|p.active){setup=setup.push(button("Ajouter le premier technicien").style(crate::ui::theme::secondary).on_press(Message::Navigate(crate::Page::Personnel)));}
                if a.dentists.is_empty(){setup=setup.push(button("Ajouter un dentiste").style(crate::ui::theme::secondary).on_press(Message::Navigate(crate::Page::Dentists)));}
                if a.catalog.catalogue.is_empty(){setup=setup.push(button("Configurer le catalogue et les tarifs").style(crate::ui::theme::secondary).on_press(Message::Navigate(crate::Page::Catalogue)));}
                body=body.push(management_panel(setup));
            }
            body=body.push(scan_field(a));
            body=body.push(text("Vue d’ensemble du laboratoire").size(17))
                .push(row![metric("En cours",a.orders.iter().filter(|o|o.status=="active" || o.status=="empty").count()),metric("Prêtes",a.orders.iter().filter(|o|o.status=="ready").count()),metric("En retard",a.orders.iter().filter(|o|o.overdue).count())].spacing(12))
                .push(row![metric("Échéances du jour",a.orders.iter().filter(|o|o.today).count()),metric("Livrées",a.orders.iter().filter(|o|o.status=="delivered").count()),metric("Dentistes",a.dentists.len())].spacing(12))
                .push(crate::ui::controls::action("Actualiser","refresh",a.dark,false).on_press(Message::Refresh))
                .push(text("Commandes prioritaires").size(20));
            if !a.orders.iter().any(|o|o.overdue||o.today){body=body.push(text("Aucune commande prioritaire.").size(14));}
            if a.orders.iter().any(|o|o.overdue||o.today){body=body.push(order_header());}
            for o in a.orders.iter().filter(|o|o.overdue || o.today){body=body.push(order_line(o));}
    body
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
        .push(text_input("Rechercher un événement ou une date",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search))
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
        row![text_input("Nom",&a.name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Name),text_input("Prénom",&a.first_name).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::FirstName)].spacing(theme::SPACE),
        text_input("Nom du cabinet",&a.practice).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Practice),
        row![text_input("Adresse e-mail",&a.email).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::DentistEmail),text_input("Téléphone",&a.phone).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::DentistPhone)].spacing(theme::SPACE),
        row![crate::ui::controls::action("Enregistrer","save",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::AddDentist),crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelDentistEdit)].spacing(theme::SPACE)]));
    let mut toolbar=row![text_input("Rechercher un dentiste ou cabinet",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search)].spacing(theme::SPACE);
    if admin{toolbar=toolbar.push(iced::widget::toggler(a.show_archived_dentists).label("Archivés").size(20).text_size(14).spacing(8).on_toggle(|_|Message::ShowArchivedDentists));}
    body=body.push(toolbar).push(management_heading(if a.show_archived_dentists{"Dentistes archivés"}else{"Dentistes actifs"},entries.len()));
    let mut list=column![];
    if entries.is_empty(){list=list.push(text("Aucun dentiste correspondant.").size(theme::BODY));}
    for d in entries{
        let mut actions=row![crate::ui::controls::icon_action("Modifier le dentiste","edit",a.dark,Some(Message::EditDentist(d.id)))].spacing(theme::SPACE);
        if let Some(b)=a.billing.customer_balances.iter().find(|b|b.dentist_id==d.id){
            actions=actions.push(button(text(format!("Compte · {}",database::money(b.billed-b.paid,&a.money_mode)))).style(theme::secondary).on_press(Message::OpenCustomerAccount(d.id)));
        }
        if admin&&d.active{actions=actions.push(button("Tarifs personnalisés").style(theme::secondary).on_press(Message::OpenClientTariffs(d.id)));}
        if admin{actions=actions.push(button(if d.active{"Archiver"}else{"Réactiver"}).style(crate::ui::theme::quiet).on_press(Message::RequestRecordAction(if d.active{database::RecordAction::ArchiveDentist(d.id)}else{database::RecordAction::RestoreDentist(d.id)}))).push(button("Supprimer").style(crate::ui::theme::quiet).on_press(Message::RequestRecordAction(database::RecordAction::DeleteDentist(d.id))));}
        list=list.push(column![management_row(row![column![text(&d.name).size(theme::BODY),text(&d.practice).size(theme::CAPTION),text(format!("{} · {}",d.email,d.phone)).size(theme::CAPTION)].width(Length::Fill),management_status(if d.active{"Actif"}else{"Archivé"},if d.active{Tone::Success}else{Tone::Neutral})]),actions].spacing(4));
    }
    body.push(management_panel(list))
}

pub(crate) fn orders<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    if let Some(id)=a.order_metadata_edit{
        return body.push(container(column![text(format!("Modifier la commande #{}",id)).size(20),
            text_input("Référence patient",&a.rx.patient_ref).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::PatientRef),
            super::super::date_field::field(a,crate::calendar::Target::Reception),
            super::super::date_field::field(a,crate::calendar::Target::Order),
            text_input("Observations administratives",&a.rx.notes).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Notes),
            row![crate::ui::controls::action("Enregistrer","save",a.dark,true).on_press(Message::SaveOrderMetadata),crate::ui::controls::action("Annuler","close",a.dark,false).on_press(Message::CancelOrderMetadata)].spacing(theme::SPACE)
        ].spacing(theme::SECTION)).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill));
    }
    if a.rx.editor.is_open()&&a.rx.editor.is_new_order(){return body.push(super::super::prescription::panel(a));}
    if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.inspected_order){
        let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
        let editable=o.status!="cancelled"&&o.delivered==0&&!a.billing.invoiced_order_ids.contains(&o.id);
        body=body.push(row![button("‹ Commandes").style(crate::ui::theme::quiet).on_press(Message::CloseOrderInspection),text(&o.reference).size(22).width(Length::Fill),crate::ui::controls::action("Modifier","edit",a.dark,false).on_press_maybe(editable.then_some(Message::EditOrderMetadata(o.id)))].spacing(theme::SPACE).align_y(iced::Alignment::Center));
        let info=column![text(&o.dentist).size(18),text(format!("Patient : {}",if o.patient_ref.is_empty(){"—"}else{&o.patient_ref})),text(format!("Réception : {}   ·   Livraison : {}",crate::order_tools::display_date(&o.received),crate::order_tools::display_date(&o.due))),text(format!("État : {}",database::order_label(&o.status))),text("Observations").size(theme::CAPTION),text(if o.notes.is_empty(){"—"}else{&o.notes})].spacing(theme::SPACE);
        let total=if a.inspected_prostheses.is_empty(){None}else{a.inspected_prostheses.iter().try_fold(0i64,|sum,p|sum.checked_add(p.agreed_price?))};
        let finance=column![text("Total convenu").size(theme::CAPTION),text(total.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(24),text(format!("{} / {} livrées",o.delivered,o.total)).size(theme::BODY)].spacing(theme::SPACE);
        body=body.push(row![container(info).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::FillPortion(3)),container(finance).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::FillPortion(2))].spacing(theme::SECTION));
        body=body.push(text("Prescriptions techniques").size(18));
        for p in &a.inspected_prostheses{
            body=body.push(container(column![row![text(format!("{} · {}",p.kind,p.material)).size(16).width(Length::Fill),text(database::stage_label(&p.stage)).size(theme::CAPTION)].spacing(theme::SPACE),text(format!("FDI : {}   ·   Teinte : {} {}",p.teeth,p.details.shade_system,p.shade)),super::super::prosthesis_preview::preview(p),text(format!("Prix : {}",p.agreed_price.map(|v|database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))),text(if p.details.instructions.is_empty(){"—"}else{&p.details.instructions})].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
        }
        if a.inspected_prostheses.is_empty(){body=body.push(text("Aucune prescription enregistrée."));}
        body=body.push(text("Documents et actions").size(18)).push(row![
            {
                let id=o.id;
                iced::widget::pick_list(["Bon de travail PDF","Étiquette PDF"],None::<&str>,move|choice|match choice{
                    "Bon de travail PDF"=>Message::ExportWorkOrder(id),
                    _=>Message::ExportLabel(id),
                }).placeholder("Documents PDF").padding([7,10]).text_size(14).style(theme::dropdown)
            },
            crate::ui::controls::action("Dossier numérique","open",a.dark,false).on_press(Message::BrowseCase(o.id,crate::case_files::Folder::Scans))
        ].spacing(theme::SPACE)).push(row![
            crate::ui::controls::action("Dupliquer","copy",a.dark,false).on_press(Message::DuplicateOrder(o.id)),
            if admin&&o.status!="cancelled"{iced::Element::from(button("Production").style(crate::ui::theme::secondary).on_press(Message::Order(o.id)))}else{iced::Element::from(iced::widget::Space::with_width(0))},
            if admin{iced::Element::from(button(if o.status=="cancelled"{"Réactiver la commande"}else{"Annuler la commande"}).style(crate::ui::theme::quiet).on_press_maybe((o.status=="cancelled"||editable).then_some(Message::RequestRecordAction(if o.status=="cancelled"{database::RecordAction::RecoverOrder(o.id)}else{database::RecordAction::CancelOrder(o.id)}))))}else{iced::Element::from(iced::widget::Space::with_width(0))}
        ].spacing(theme::SPACE));
        if a.documents.case_order==Some(o.id){body=body.push(super::super::case_panel::panel(a,o.id));}
        return body;
    }
    body=body.push(row![text("Registre des commandes").size(18).width(Length::Fill),crate::ui::controls::action(if a.rx.saved_order_draft.is_some(){"Reprendre le brouillon"}else{"Nouvelle commande"},"add",a.dark,true).padding(theme::CONTROL_PADDING).on_press(Message::OpenPrescription(true))].spacing(theme::SPACE).align_y(iced::Alignment::Center));
    body=body.push(scan_field(a)).push(row![text_input("Référence, patient ou dentiste",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search).width(Length::Fill),iced::widget::toggler(a.show_cancelled_orders).label("Annulées").size(20).text_size(14).spacing(8).on_toggle(|_|Message::ShowCancelledOrders)].spacing(theme::SPACE));
    body=body.push(order_header());
    let mut count=0;
    for o in &a.orders{
        if (o.status=="cancelled")!=a.show_cancelled_orders||!format!("{} {} {}",o.reference,o.dentist,o.patient_ref).to_lowercase().contains(&a.search.to_lowercase()){continue;}
        count+=1;body=body.push(order_line_action(o,Message::InspectOrder(o.id)));
    }
    body.push(text(format!("{count} commande(s) affichée(s)")).size(theme::CAPTION))
}

pub(crate) fn production<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
    use iced::widget::{column,container};
    use super::super::theme;
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.production.order&&o.status!="cancelled") else{
        body=body.push(text("Commandes en production").size(18)).push(scan_field(a))
            .push(text_input("Référence ou dentiste",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search)).push(order_header());
        let mut count=0;
        for o in &a.orders{
            if o.status=="cancelled"||!format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){continue;}
            count+=1;body=body.push(order_line(o));
        }
        return body.push(text(format!("{count} commande(s) affichée(s)")).size(theme::CAPTION));
    };
    let order_id=o.id;
    if a.rx.editor.is_open()&&!a.rx.editor.is_new_order(){return body.push(super::super::prescription::panel(a));}
    body=body.push(row![button("‹ Commandes").style(crate::ui::theme::quiet).on_press_maybe(a.documents.case_job.is_none().then_some(Message::CloseProductionOrder)),text(&o.reference).size(22).width(Length::Fill),crate::ui::controls::action("+ Prescription","add",a.dark,true).on_press(Message::OpenPrescription(false))].spacing(theme::SPACE).align_y(iced::Alignment::Center));
    body=body.push(container(column![row![text(&o.dentist).size(17).width(Length::Fill),text(database::order_label(&o.status)).size(theme::BODY)],text(format!("Livraison : {}  ·  {} / {} prothèses livrées",crate::order_tools::display_date(&o.due),o.delivered,o.total)).size(theme::BODY),text(&o.notes).size(theme::CAPTION)].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));
    for p in &a.production.prostheses{
        let current=p.workflow.iter().position(|s|s==&p.stage);
        let mut steps=row![].spacing(0).align_y(iced::Alignment::Start);
        for (i,stage) in p.workflow.iter().enumerate(){
            let past=current.is_some_and(|c|i<c);
            let active=current==Some(i);
            let marker=container(text(if past{"✓".to_owned()}else{(i+1).to_string()}).size(13))
                .center_x(26).center_y(26).style(move|t:&iced::Theme|{
                    let palette=t.palette();
                    let bg=if active{palette.primary}else if past{palette.success}else{palette.background};
                    iced::widget::container::Style{background:Some(bg.into()),text_color:Some(if active||past{iced::Color::WHITE}else{palette.text}),border:iced::Border{radius:13.0.into(),width:1.0,color:if active||past{bg}else{theme::muted(t)}},..Default::default()}
                });
            let connector=|visible:bool,done:bool|container(iced::widget::Space::with_height(2)).width(Length::Fill).style(move|t:&iced::Theme|iced::widget::container::Style{background:if visible{Some(if done{t.palette().success}else{theme::muted(t)}.into())}else{None},..Default::default()});
            steps=steps.push(column![row![connector(i>0,past||active),marker,connector(i+1<p.workflow.len(),past)].align_y(iced::Alignment::Center),container(text(database::stage_label(stage)).size(theme::CAPTION)).center_x(Length::Fill)].spacing(6).width(Length::Fill));
        }
        let timeline=column![text("Circuit de production").size(theme::CAPTION),iced::widget::scrollable(steps.width((p.workflow.len().max(1)*100) as f32)).direction(iced::widget::scrollable::Direction::Horizontal(iced::widget::scrollable::Scrollbar::default()))].spacing(8);
        let can_start=p.stage!="reception"||a.personnel.iter().any(|person|person.active&&Some(person.id)==p.personnel_id);
        let mut actions=row![].spacing(theme::SPACE).align_y(iced::Alignment::Center);
        if p.stage!="livree"&&p.stage!="finition"{
            if let Some(next)=current.and_then(|i|p.workflow.get(i+1)){
                actions=actions.push(button(text(if p.stage=="prete"{"Confirmer la livraison".into()}else{format!("Suivant : {}",database::stage_label(next))})).style(theme::primary).padding(theme::CONTROL_PADDING).on_press_maybe(can_start.then_some(Message::Advance(p.id,p.stage.clone()))));
            }
        }
        if p.stage=="finition"{actions=actions.push(crate::ui::controls::action("Contrôle qualité","check",a.dark,true).on_press(Message::OpenQuality(p.id)));}
        // Keep the primary next-stage action visible; secondary operations depend on the stage and role.
        if p.stage=="fabrication"{actions=actions.push(crate::ui::controls::action("Traçabilité","stock",a.dark,false).on_press(Message::EditTrace(p.id)));}
        if p.stage=="finition"&&current.is_some_and(|i|i>1){actions=actions.push(crate::ui::controls::action("Retouche","back",a.dark,false).on_press(Message::OpenRework(p.id)));}
        let mut menu=vec![ProductionAction{label:if a.production.history_id==Some(p.id){"Masquer l’historique"}else{"Historique"},message:Message::History(p.id)}];
        if p.stage!="prete"&&p.stage!="livree"&&p.stage!="fabrication"{menu.push(ProductionAction{label:"Traçabilité matière",message:Message::EditTrace(p.id)});}
        if p.stage!="livree"&&p.stage!="finition"&&current.is_some_and(|i|i>1){menu.push(ProductionAction{label:"Demander une retouche",message:Message::OpenRework(p.id)});}
        if p.stage=="reception"{menu.push(ProductionAction{label:"Modifier la prescription",message:Message::EditPrescription(p.id)});}
        if admin{menu.push(ProductionAction{label:if a.production.costing_id==Some(p.id){"Fermer les coûts"}else{"Coûts de production"},message:if a.production.costing_id==Some(p.id){Message::CloseCosting}else{Message::OpenCosting(p.id)}});}
        if admin&&p.stage=="reception"{menu.push(ProductionAction{label:"Supprimer la prescription…",message:Message::RequestRecordAction(database::RecordAction::DeletePrescription(p.id))});}
        let more=iced::widget::pick_list(menu,None::<ProductionAction>,|item:ProductionAction|item.message).placeholder("Plus d’actions").padding([7,10]).text_size(14).style(theme::dropdown);
        actions=actions.push(iced::widget::Space::with_width(Length::Fill)).push(more);
        let mut responsible=column![text("Technicien responsable").size(theme::CAPTION)].spacing(4).width(Length::Fill);
        if p.stage!="prete"&&p.stage!="livree"{
            let people:Vec<(i64,String)>=a.personnel.iter().filter(|x|x.active).map(|x|(x.id,x.name.clone())).collect();
            // The index disambiguates identical names without relying on name lookup.
            let choices:Vec<String>=people.iter().map(|(id,name)|format!("{name} · #{id}")).collect();
            let selected=people.iter().find(|(id,_)|Some(*id)==p.personnel_id).map(|(id,name)|format!("{name} · #{id}"));
            let pid=p.id;
            if !choices.is_empty(){
                responsible=responsible.push(iced::widget::pick_list(choices,selected,move|choice:String|{
                    let id=people.iter().find(|(id,name)|format!("{name} · #{id}")==choice).map(|(id,_)|*id).unwrap_or(0);
                    Message::AssignStaff(pid,id)
                }).placeholder("Affecter un technicien").padding([7,10]).text_size(14).style(theme::dropdown));
            }else{responsible=responsible.push(text(if p.technician.is_empty(){"Non affecté"}else{&p.technician}).size(17)).push(text("Aucun collaborateur actif.").size(theme::CAPTION));}
            if p.personnel_id.is_none()&&!p.technician.is_empty(){responsible=responsible.push(text(format!("Ancienne affectation : {}",p.technician)).size(theme::CAPTION));}
            else if p.personnel_id.is_some()&&!a.personnel.iter().any(|person|person.active&&Some(person.id)==p.personnel_id){responsible=responsible.push(text(format!("Affectation inactive : {}",p.technician)).size(theme::CAPTION));}
        }else{responsible=responsible.push(text(if p.technician.is_empty(){"Non affecté"}else{&p.technician}).size(17));}
        let mut panel=column![row![text(format!("{} · {}",p.kind,p.material)).size(18).width(Length::Fill),management_status(database::stage_label(&p.stage),if p.stage=="livree"{theme::Tone::Success}else{theme::Tone::Neutral})].spacing(theme::SPACE),text(format!("FDI : {}  ·  {} {}",p.teeth,p.details.shade_system,p.shade)).size(theme::BODY),
            row![responsible,column![text("Livraison prévue").size(theme::CAPTION),text(crate::order_tools::display_date(&o.due)).size(17)].spacing(4).width(Length::Fill)].spacing(theme::SECTION),
            timeline,actions,super::super::prosthesis_preview::position(p)].spacing(theme::SECTION);
        if !can_start{panel=panel.push(text("Affectez un technicien actif pour commencer la préparation.").size(theme::BODY));}
        if admin{
            if a.production.costing_id==Some(p.id){
                let c=&a.production.costing;
                let fmt=|v:Option<i64>|v.map(|n|database::money(n,&a.money_mode)).unwrap_or_else(||"Non renseigné".into());
                let mut costs=column![text("Coût de production — suivi interne").size(17),
                    text(format!("Estimé : {} · Prix convenu : {}",fmt(p.estimated_cost),fmt(p.agreed_price))),
                    text(format!("Matière : {} · Main-d’œuvre : {} · Autres : {}",fmt(Some(c.material)),fmt(Some(c.labour)),fmt(Some(c.other)))),
                    text(format!("Total enregistré : {}",fmt(c.total()))).size(20),
                    text(format!("{} consommation(s) sans coût · {}",c.unknown_material,if c.reviewed{"Vérifié"}else{"Non vérifié"})).size(12),
                    text(format!("Marge sur coût vérifié : {}",fmt(p.agreed_price.zip(c.complete()).and_then(|(s,c)|s.checked_sub(c))))),
                    text("Saisir les minutes et le taux horaire pour la main-d’œuvre ; laisser les minutes vides pour un autre coût forfaitaire.").size(12),
                    text_input("Technicien / travail / frais", &a.production.cost_description).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CostDescription),
                    row![text_input("Minutes (facultatif)",&a.production.cost_minutes).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CostMinutes),text_input("Taux horaire ou montant (DA)",&a.production.cost_amount).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::CostAmount)].spacing(8),
                    crate::ui::controls::action("Ajouter le coût","add",a.dark,false).on_press(Message::AddRecordedCost)].spacing(8);
                for e in &c.entries{costs=costs.push(row![text(format!("{} · {}{} · {}",if e.category=="labour"{"Main-d’œuvre"}else{"Autres frais"},e.description,e.minutes.map(|m|format!(" ({m} min)")).unwrap_or_default(),fmt(Some(e.amount)))).width(Length::Fill),button("Annuler l’entrée").style(crate::ui::theme::quiet).on_press(Message::VoidRecordedCost(e.id))].spacing(8));}
                costs=costs.push(text("Vérifiez que toutes les consommations et heures sont enregistrées avant de confirmer.").size(12))
                    .push(crate::ui::controls::action("Confirmer le coût complet","check",a.dark,false).on_press_maybe((p.stage=="livree"&&c.unknown_material==0&&c.total().is_some()&&!c.reviewed).then_some(Message::ReviewRecordedCost)));
                panel=panel.push(container(costs).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
            }
        }
        if !p.details.brand.is_empty()||!p.details.manufacturer.is_empty()||!p.details.translucency.is_empty()||!p.details.method.is_empty()||!p.details.instructions.is_empty(){
            panel=panel.push(text(format!("{} {} · {} · {}",p.details.brand,p.details.manufacturer,p.details.translucency,p.details.method)).size(theme::CAPTION)).push(text(&p.details.instructions).size(theme::BODY));
        }
        if a.production.editor.target()==Some(p.id){
            let mut controls=column![].spacing(theme::SPACE);
            match a.production.editor{
                ProductionEditor::Trace(_) if p.stage!="prete"&&p.stage!="livree"=>{
                    controls=controls.push(text("Traçabilité matière").size(17))
                        .push(text("Lot de matière utilisé").size(theme::CAPTION))
                        .push(text_input("Référence du lot",&a.production.edit_batch).padding([7,10]).size(14).style(theme::input).on_input(Message::EditBatch));
                    if p.personnel_id.is_none(){controls=controls.push(text_input("Technicien (ancien champ)",&a.production.edit_tech).padding([7,10]).size(14).style(theme::input).on_input(Message::EditTech));}
                    controls=controls.push(crate::ui::controls::action("Enregistrer la traçabilité","save",a.dark,true).on_press(Message::SaveTrace(p.id,p.stage.clone())));
                },
                ProductionEditor::Quality(_) if p.stage=="finition"=>{
                    let options=database::inspection_options(&a.catalog.dental_references,&p.kind,true);
                    let ready=(!options.is_empty()&&options.iter().all(|e|a.production.inspection_checks.contains_key(&e.id))&&(!options.iter().any(|e|a.production.inspection_checks.get(&e.id)==Some(&false))||!a.production.reason.trim().is_empty()))||(options.is_empty()&&!a.production.reason.trim().is_empty());
                    controls=controls.push(text("Contrôle qualité").size(17))
                        .push(text("Confirmez uniquement les contrôles effectivement réalisés au laboratoire. Justifiez les critères non applicables.").size(theme::CAPTION));
                    if !options.is_empty(){controls=controls.push(crate::ui::controls::action("Tout conforme — contrôles réalisés","check",a.dark,false).on_press(Message::QualityAll));}
                    for e in options{
                        let id=e.id;
                        let value=a.production.inspection_checks.get(&id).copied();
                        controls=controls.push(row![text(&e.label).width(Length::Fill),iced::widget::radio("Conforme",true,value,move|v|Message::QualityCheck(id,Some(v))).size(17).text_size(13),iced::widget::radio("N/A",false,value,move|v|Message::QualityCheck(id,Some(v))).size(17).text_size(13),crate::ui::controls::icon_action("Effacer le choix","close",a.dark,value.map(|_|Message::QualityCheck(id,None)))].spacing(8).align_y(iced::Alignment::Center));
                    }
                    controls=controls.push(text_input("Observations complémentaires / justification N/A",&a.production.reason).padding([7,10]).size(14).style(theme::input).on_input(Message::Reason))
                        .push(crate::ui::controls::action("Valider — prête à livrer","check",a.dark,true).on_press_maybe(ready.then_some(Message::Approve(p.id))));
                },
                ProductionEditor::Rework(_) if p.stage!="livree"&&current.is_some_and(|i|i>1)=>{
                    let choices:Vec<ReworkChoice>=p.workflow.iter().take(current.unwrap_or(0)).skip(1).map(|s|ReworkChoice{code:s.clone(),label:database::stage_label(s).to_owned()}).collect();
                    let selected=choices.iter().find(|c|a.production.rework_target.as_ref()==Some(&c.code)).cloned();
                    controls=controls.push(text("Demander une retouche").size(17))
                        .push(text("Retour à une étape précédente").size(theme::CAPTION))
                        .push(iced::widget::pick_list(choices,selected,|c:ReworkChoice|Message::ReworkTarget(c.code)).placeholder("Choisir une étape").padding([7,10]).text_size(14).style(theme::dropdown))
                        .push(text("Motifs prédéfinis").size(theme::CAPTION));
                    for e in database::inspection_options(&a.catalog.dental_references,&p.kind,false){
                        let id=e.id;
                        controls=controls.push(iced::widget::checkbox(&e.label,a.production.retouch_checks.contains(&id)).size(18).on_toggle(move|v|Message::RetouchCheck(id,v)));
                    }
                    controls=controls.push(text_input("Autre motif / précisions",&a.production.reason).padding([7,10]).size(14).style(theme::input).on_input(Message::Reason))
                        .push(crate::ui::controls::action("Confirmer la retouche","back",a.dark,true).on_press_maybe(a.production.rework_target.as_ref().filter(|_|!a.production.reason.trim().is_empty()||!a.production.retouch_checks.is_empty()).map(|to|Message::Rework(p.id,p.stage.clone(),to.clone()))));
                },
                _=>{controls=controls.push(text("Cette opération n’est plus disponible."));}
            }
            controls=controls.push(crate::ui::controls::action("Fermer","close",a.dark,false).on_press(Message::CloseTraceEditor));
            panel=panel.push(container(controls).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
        }
        if a.production.history_id==Some(p.id){
            let mut history=column![text("Historique").size(17)].spacing(theme::SPACE);
            for x in &a.production.assignments{history=history.push(text(format!("{} : affectation à {}",x.date,x.name)).size(theme::CAPTION));}
            for h in &a.production.history{history=history.push(text(format!("{} : {} → {} | {}",h.changed_at,h.previous.as_deref().map(database::stage_label).unwrap_or("Création"),database::stage_label(&h.next),h.reason)).size(theme::CAPTION));}
            panel=panel.push(container(history).style(theme::table_heading).padding(theme::SECTION).width(Length::Fill));
        }
        body=body.push(container(panel).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill));
    }
    if a.production.prostheses.is_empty(){body=body.push(text("Aucune prescription enregistrée."));}
    body=body.push(text("Dossier numérique").size(18)).push(row![button("Ouvrir le dossier complet").style(crate::ui::theme::secondary).on_press(Message::OpenCaseFolder(order_id,crate::case_files::Folder::Root)),button("Étiquette Code 128").style(crate::ui::theme::secondary).on_press(Message::ExportLabel(order_id))].spacing(theme::SPACE)).push(super::super::case_panel::panel(a,order_id));
    if admin{body=body.push(container(column![text("Échéance").size(17),super::super::date_field::field(a,crate::calendar::Target::Revision),crate::ui::controls::action("Modifier l’échéance","calendar",a.dark,false).on_press(Message::SaveDue)].spacing(theme::SPACE)).style(theme::panel).padding(theme::SECTION).width(Length::Fill));}
    body
}

pub(crate) fn deliveries<'a>(a:&'a App,mut body:Column<'a,Message>)->Column<'a,Message>{
            body=body.push(row![button("Toutes").on_press(Message::Filter(OrderFilter::All)),button("Retards").on_press(Message::Filter(OrderFilter::Overdue)),button("Aujourd’hui").on_press(Message::Filter(OrderFilter::Today)),button("Prêtes").on_press(Message::Filter(OrderFilter::Ready)),button("Livrées").on_press(Message::Filter(OrderFilter::Delivered))].spacing(6))
                .push(text_input("Référence ou dentiste",&a.search).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Search));
            for o in &a.orders {
                let show=match a.filter {OrderFilter::All=>o.status!="cancelled",OrderFilter::Overdue=>o.overdue,OrderFilter::Today=>o.today,OrderFilter::Ready=>o.status=="ready",OrderFilter::Delivered=>o.status=="delivered"};
                if show && format!("{} {}",o.reference,o.dentist).to_lowercase().contains(&a.search.to_lowercase()){body=body.push(order_line(o));}
            }
    body
}


fn scan_field(a:&App)->iced::Element<'_,Message>{
    row![text_input("Scanner le code-barres ou saisir la référence",&a.barcode_input).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::BarcodeInput).on_submit(Message::ScanOrder),crate::ui::controls::action("Retrouver","search",a.dark,false).on_press(Message::ScanOrder)].spacing(8).into()
}

#[derive(Debug,Clone,PartialEq,Eq)]
struct ReworkChoice{code:String,label:String}
impl std::fmt::Display for ReworkChoice{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}}

#[derive(Debug,Clone)]
struct ProductionAction{label:&'static str,message:Message}
impl PartialEq for ProductionAction{fn eq(&self,other:&Self)->bool{self.label==other.label}}
impl Eq for ProductionAction{}
impl std::fmt::Display for ProductionAction{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label)}}
