use crate::app::prescription::{changed_commercial_prescription,current_prescription_valid,current_prescription_started,reception_dates_valid,empty_order_ready};
use crate::{App,Message,dental_catalogue as dc};
use super::{theme,controls::{self,ActionKind}};
use iced::{Element,Length,Color,widget::{button,column,row,text,pick_list,container}};
fn options(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
pub(crate) fn panel(a:&App)->Element<'_,Message>{
    let header=row![text(if a.rx.editor.is_new_order(){"Nouvelle commande"}else if a.rx.editor.edit_id().is_some(){"Modifier la prescription"}else{"Nouvelle prescription"}).size(theme::HEADING).width(Length::Fill),controls::action_kind(if a.rx.editor.is_new_order(){"Enregistrer le brouillon"}else{"Fermer"},"save",a.dark,ActionKind::Quiet).on_press(Message::ClosePrescription)].spacing(10);
    if a.rx.discard_draft_confirm{
        return container(column![header,text("Abandonner cette commande ?").size(theme::TITLE),text("Les données non confirmées et le brouillon enregistré seront supprimés."),row![controls::action_kind("Conserver","back",a.dark,ActionKind::Secondary).on_press(Message::CancelDiscardOrderDraft),controls::action_kind("Abandonner le brouillon","trash",a.dark,ActionKind::Secondary).on_press(Message::ConfirmDiscardOrderDraft)].spacing(theme::SPACE)].spacing(theme::SECTION)).style(theme::panel).padding(theme::PAGE_PADDING).into();
    }
    if a.rx.editor.is_reviewing(){
        let mut summary=column![header,controls::task_stepper(&["Saisie","Vérification","Confirmation"],1,a.dark),text("Vérifiez avant enregistrement").size(theme::TITLE)].spacing(theme::SECTION);
        if a.rx.editor.is_new_order(){
            let dentist=a.dentists.iter().find(|d|Some(d.id)==a.rx.dentist).map(|d|d.name.as_str()).unwrap_or("Non renseigné");
            summary=summary.push(text(format!("{} · {}",a.rx.reference,dentist)).size(theme::HEADING))
                .push(text(format!("Patient : {} · Réception : {} · Livraison : {}",a.rx.patient_ref,a.rx.received,a.rx.due)))
                .push(text(format!("Observations : {}",a.rx.notes)));
        }
        for item in &a.rx.rx_queue{
            summary=summary.push(iced::widget::horizontal_rule(1))
                .push(row![crate::restoration_icons::icon(&item.kind,a.dark,40),text(format!("{} · {} · FDI {}",item.kind,item.material,crate::dental_catalogue::format_fdi(&item.teeth))).size(theme::HEADING)].spacing(theme::SPACE).align_y(iced::Alignment::Center))
                .push(text(format!("Teinte : {} {} · Technicien : {}",item.details.shade_system,item.shade,item.technician)))
                .push(text(format!("Prix : {}",item.agreed_price.map(|n|crate::database::money(n,&a.money_mode)).unwrap_or_else(||"Tarif à l’enregistrement".into()))))
                .push(text(format!("Marque / fabricant : {} {}",item.details.brand,item.details.manufacturer)))
                .push(text(format!("Fabrication : {} / {}",item.details.method,item.details.translucency)))
                .push(text(format!("Instructions : {}",item.details.instructions)));
            for n in dc::FDI_ARCHES.iter().flatten().filter(|n|dc::selected_teeth(&item.teeth).contains(n)){
                if let Some(unit)=item.details.units.get(n){summary=summary.push(text(format!("{} : {} | {} | {}",n,unit.role,if unit.shade.is_empty(){item.shade.as_str()}else{unit.shade.as_str()},unit.notes)).size(theme::CAPTION));}
            }
        }
        if !a.rx.editor.is_new_order()||current_prescription_started(a){
            summary=summary.push(iced::widget::horizontal_rule(1))
                .push(row![crate::restoration_icons::icon(&a.rx.kind,a.dark,48),text(format!("{} · {} · FDI {}",a.rx.kind,a.rx.material,crate::dental_catalogue::format_fdi(&a.rx.teeth))).size(theme::HEADING)].spacing(theme::SPACE).align_y(iced::Alignment::Center))
                .push(text(format!("Teinte : {} {} · Technicien : {}",a.rx.prescription.shade_system,a.rx.shade,a.rx.technician)))
                .push(text(format!("Marque / fabricant : {} {}",a.rx.prescription.brand,a.rx.prescription.manufacturer)))
                .push(text(format!("Fabrication : {} / {}",a.rx.prescription.method,a.rx.prescription.translucency)))
                .push(text(format!("Instructions : {}",a.rx.prescription.instructions)))
                .push(text(format!("Prix : {}",if a.rx.agreed_price.trim().is_empty(){"Selon le tarif / prix existant".to_owned()}else{a.rx.agreed_price.clone()+" DA"})))
                .push(text(unit_summary(a)));
        }
        summary=summary.push(text("Ces données ne seront enregistrées qu’après confirmation.").size(theme::CAPTION))
            .push(controls::review_actions(a.dark,Some(Message::BackPrescription),"Confirmer et enregistrer",crate::app::prescription::prescription_review_ready(a).then_some(Message::SavePrescription)));
        return container(summary).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill).into();
    }
    let kinds=crate::database::merge_reference(&a.catalog.dental_references,"Type de restauration",&[]);
    let mut materials=crate::database::merge_reference(&a.catalog.dental_references,"Matériau",&[]);
    materials.sort_by_key(|m|!dc::suggestions(&a.rx.kind).contains(&m.as_str()));
    let brands=crate::database::merge_reference(&a.catalog.dental_references,"Marque",&[]);
    let makers=crate::database::merge_reference(&a.catalog.dental_references,"Fabricant",&[]);
    let mut body=column![text(if a.rx.editor.is_new_order(){"Prothèse en cours de saisie"}else{"Prescription technique"}).size(theme::HEADING),
        text("Type de restauration").size(14),
        row![crate::restoration_icons::icon(&a.rx.kind,a.dark,48),pick_list(kinds,(!a.rx.kind.is_empty()).then(||a.rx.kind.clone()),Message::Kind).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Choisir un type").width(Length::Fill),button("Autre…").style(crate::ui::theme::quiet).on_press(Message::CustomKind)].spacing(5),
        if a.rx.rx_custom_kind{iced::Element::from(crate::ui::controls::field("Type personnalisé",&a.rx.kind).on_input(Message::Kind))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        text("Matériau — suggestions, à confirmer selon le cas").size(14),
        row![pick_list(materials,(!a.rx.material.is_empty()).then(||a.rx.material.clone()),Message::Material).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Choisir un matériau").width(Length::Fill),button("Autre…").style(crate::ui::theme::quiet).on_press(Message::CustomMaterial)].spacing(5),
        if a.rx.rx_custom_material{iced::Element::from(crate::ui::controls::field("Matériau personnalisé",&a.rx.material).on_input(Message::Material))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        controls::labelled("Technicien responsable",responsible_field(a)),
        super::components::odontogram(a)].spacing(9);
    // Configuration is informational; historical tariff semantics are not assumed.
    if let Some(config)=dc::tooth_configuration(&a.rx.teeth){
        body=body.push(text(config.summary()).size(theme::CAPTION));
    }
    body=body.push(text("Système de teinte").size(16));
    let mut systems=row![].spacing(6);
    for system in ["VITA Classical","VITA 3D-Master","Autre"]{systems=systems.push(button(system).style(if a.rx.prescription.shade_system==system{crate::ui::theme::primary}else{crate::ui::theme::secondary}).width(Length::Fill).on_press(Message::ShadeSystem(system.into())));}
    body=body.push(systems);
    if a.rx.prescription.shade_system=="VITA Classical"{
        for chunk in dc::CLASSICAL.chunks(8){
            let mut line=row![].spacing(6);
            for &code in chunk{
                let [r,g,b]=dc::color(code);
                let swatch=container(text(" ").size(12)).width(20).height(18).style(move |_|container::Style{background:Some(Color::from_rgb8(r,g,b).into()),border:iced::Border{radius:6.0.into(),..Default::default()},..Default::default()});
                line=line.push(button(column![swatch,text(code).size(12)].align_x(iced::Alignment::Center).spacing(2)).style(if a.rx.shade==code{crate::ui::theme::primary}else{crate::ui::theme::secondary}).width(Length::Fill).on_press(Message::Shade(code.into())));
            }
            body=body.push(line);
        }
    }else if a.rx.prescription.shade_system=="VITA 3D-Master"{
        body=body.push(pick_list(options(dc::MASTER),(!a.rx.shade.is_empty()).then(||a.rx.shade.clone()),Message::Shade).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Choisir la teinte").width(Length::Fill));
    }else{body=body.push(crate::ui::controls::field("Teinte / référence personnalisée",&a.rx.shade).on_input(Message::Shade));}
    body=body.push(text("Les couleurs à l’écran sont indicatives. Utiliser un teintier physique.").size(theme::CAPTION)).push(controls::labelled("Instructions du dentiste",controls::field("Facultatif",&a.rx.prescription.instructions).on_input(Message::PrescriptionInstructions))).push(button(if a.rx.rx_units_open{"− Détails par dent"}else{"+ Détails par dent (facultatif)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleRxUnits));
    if a.rx.rx_units_open{body=body.push(unit_panel(a));}
    body=body.push(button(if a.rx.rx_advanced{"− Détails techniques"}else{"+ Détails techniques (facultatif)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleRxAdvanced));
    if a.rx.rx_advanced{body=body
        .push(row![pick_list(brands,(!a.rx.prescription.brand.is_empty()).then(||a.rx.prescription.brand.clone()),Message::MaterialBrand).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Choisir une marque").width(Length::Fill),pick_list(makers,(!a.rx.prescription.manufacturer.is_empty()).then(||a.rx.prescription.manufacturer.clone()),Message::Manufacturer).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Choisir un fabricant").width(Length::Fill)].spacing(8))
        .push(row![crate::ui::controls::field("Marque commerciale",&a.rx.prescription.brand).on_input(Message::MaterialBrand),crate::ui::controls::field("Fabricant",&a.rx.prescription.manufacturer).on_input(Message::Manufacturer)].spacing(8))
        .push(pick_list(crate::database::merge_reference(&a.catalog.dental_references,"Translucidité",&[]),(!a.rx.prescription.translucency.is_empty()).then(||a.rx.prescription.translucency.clone()),Message::Translucency).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Translucidité").width(Length::Fill))
        .push(pick_list(crate::database::merge_reference(&a.catalog.dental_references,"Méthode",&[]),(!a.rx.prescription.method.is_empty()).then(||a.rx.prescription.method.clone()),Message::ManufacturingMethod).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).placeholder("Méthode de fabrication").width(Length::Fill))
        ;}
    let commercial_change=changed_commercial_prescription(a);
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    if let Some(original)=commercial_change{
        if admin{
            body=body.push(text(format!("Prix précédent : {}",original.agreed_price.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))).size(14))
                .push(text("La prestation a changé. Confirmez le nouveau prix total convenu, même s’il reste identique.").size(14))
                .push(controls::labelled("Nouveau prix total convenu (DA)",controls::field("Prix confirmé",&a.rx.agreed_price).on_input(Message::AgreedPrice)));
        }else{body=body.push(text("Modification commerciale : demander la validation d’un administrateur.").size(14));}
    }
    let current_valid=current_prescription_valid(a);
    let started=current_prescription_started(a);
    let mut left=administrative(a);
    if current_valid&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){
        if let Some(b)=crate::database::cost_benchmark(&a.production.cost_history,&a.rx.kind,&a.rx.material,&a.rx.teeth,None){
            let money=|v|crate::database::money(v,&a.money_mode);
            left=left.push(iced::widget::horizontal_rule(1)).push(text("Référence de coût historique").size(theme::HEADING))
                .push(text(money(b.median)).size(20))
                .push(text(format!("{} cas vérifiés · {} à {}",b.samples,money(b.low),money(b.high))).size(theme::CAPTION))
                .push(text("Aide à l’estimation de la prothèse en cours, sans modification du tarif.").size(theme::CAPTION));
        }
    }
    if a.rx.editor.is_new_order(){
        let mut queued=column![text(format!("Prothèses de la commande ({})",a.rx.rx_queue.len()+usize::from(started))).size(theme::HEADING)].spacing(theme::SPACE);
        for (i,p) in a.rx.rx_queue.iter().enumerate(){
            queued=queued.push(row![crate::restoration_icons::icon(&p.kind,a.dark,40),text(format!("{}. {} · {}",i+1,p.kind,p.material)).size(15)].align_y(iced::Alignment::Center).spacing(8))
                .push(text(format!("Technicien : {}",if p.technician.is_empty(){"Non affecté"}else{&p.technician})).size(12))
                .push(text(format!("FDI : {} | Teinte : {} | Prix : {}",crate::dental_catalogue::format_fdi(&p.teeth),p.shade,p.agreed_price.map(|n|crate::database::money(n,&a.money_mode)).unwrap_or_else(||"Tarif à l’enregistrement".into()))).size(12))
                .push(row![crate::ui::controls::action("Modifier","edit",a.dark,false).on_press_maybe((!started).then_some(Message::EditQueuedPrescription(i))),button("Retirer").style(crate::ui::theme::quiet).on_press(Message::RemoveQueuedPrescription(i))].spacing(5));
        }
        if a.rx.rx_queue.is_empty(){queued=queued.push(text("La prothèse en cours sera incluse à l’étape suivante.").size(theme::CAPTION));}
        let estimate=|kind:&str,material:&str,teeth:&str,explicit:Option<i64>|crate::database::estimate(&a.catalog.catalogue,&a.catalog.prices,a.rx.dentist,kind,material,teeth,explicit);
        let mut total=Some(0i64);let mut cost=Some(0i64);let mut count=0;
        for item in &a.rx.rx_queue{count+=1;let e=estimate(&item.kind,&item.material,&item.teeth,item.agreed_price);total=total.zip(e.sale).and_then(|(a,b)|a.checked_add(b));cost=cost.zip(e.cost).and_then(|(a,b)|a.checked_add(b));}
        if started{count+=1;let e=if current_valid{estimate(&a.rx.kind,&a.rx.material,&a.rx.teeth,crate::database::parse_price(&a.rx.agreed_price))}else{Default::default()};total=total.zip(e.sale).and_then(|(a,b)|a.checked_add(b));cost=cost.zip(e.cost).and_then(|(a,b)|a.checked_add(b));}
        if count>0&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){left=left.push(text(format!("Coût estimé : {}",cost.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Incomplet".into()))).size(14)).push(text(format!("Marge brute estimée : {}",total.zip(cost).and_then(|(s,c)|s.checked_sub(c)).map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"—".into()))).size(14));}
        if count>0{left=left.push(iced::widget::horizontal_rule(1)).push(text("Total prévisionnel").size(17)).push(text(total.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(23));}
        left=left.push(controls::action_kind("Abandonner le brouillon","trash",a.dark,ActionKind::Quiet).on_press(Message::DiscardOrderDraft));
        body=body.push(controls::labelled("Prix convenu (DA) — facultatif",controls::field("Tarif automatique si vide",&a.rx.agreed_price).on_input(Message::AgreedPrice)));
        body=column![container(queued).style(theme::panel).padding(theme::SECTION).width(Length::Fill),body].spacing(theme::SECTION);
    }
    // The shell renders the save bar outside its scrolling body.
    let panes=row![container(left).style(theme::panel).padding(theme::SECTION).width(Length::FillPortion(2)),container(body).style(theme::panel).padding(theme::SECTION).width(Length::FillPortion(5))].spacing(theme::SECTION).align_y(iced::Alignment::Start);
    column![header,controls::task_stepper(&["Saisie","Vérification","Confirmation"],0,a.dark),panes].spacing(theme::SECTION).width(Length::Fill).into()
}

pub(crate) fn save_bar(a:&App)->Element<'_,Message>{
    let new_order=a.rx.editor.is_new_order();
    let started=current_prescription_started(a);
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let price_confirmed=changed_commercial_prescription(a).is_none()||(admin&&crate::database::parse_price(&a.rx.agreed_price).is_some());
    let ready=crate::app::prescription::prescription_review_ready(a);
    let reason=if !price_confirmed{"Confirmez le prix avec un administrateur."}
        else if new_order&&a.rx.dentist.is_none(){"Sélectionnez le dentiste."}
        else if new_order&&a.rx.reference.trim().is_empty(){"Renseignez la référence."}
        else if new_order&&!reception_dates_valid(a){"Vérifiez les dates de réception et de livraison."}
        else if !ready&&!started&&a.rx.rx_queue.is_empty(){"Renseignez une prescription ou enregistrez sans prescription."}
        else if !ready{"Complétez le type, le matériau, les dents, la teinte et le prix si renseigné."}
        else{"Prêt à enregistrer."};
    let empty=empty_order_ready(a);
    let count=a.rx.rx_queue.len()+usize::from(started);
    let description=if new_order{format!("{count} prothèse(s) · {reason}")}else{reason.to_owned()};
    let save=controls::action_kind(if empty{"Enregistrer sans prescription"}else{"Suivant : vérifier"},"check",a.dark,ActionKind::Primary)
        .on_press_maybe(if empty{Some(Message::AddOrder)}else{ready.then_some(Message::ReviewPrescription)});
    let mut actions=row![text(description).size(theme::BODY).width(Length::Fill)].spacing(theme::SPACE).align_y(iced::Alignment::Center);
    if new_order&&!a.rx.discard_draft_confirm{actions=actions.push(controls::action_kind("Ajouter une autre prothèse","add",a.dark,ActionKind::Secondary).on_press_maybe((current_prescription_valid(a)&&a.rx.rx_queue.len()<99).then_some(Message::QueuePrescription)));}
    if !a.rx.discard_draft_confirm{actions=actions.push(save);}
    container(controls::horizontal(actions))
        .padding([theme::SECTION,theme::PAGE_PADDING]).style(theme::chrome).width(Length::Fill).into()
}

fn unit_summary(a:&App)->String{
    let mut lines=vec![];
    for n in dc::FDI_ARCHES.iter().flatten().filter(|n|dc::selected_teeth(&a.rx.teeth).contains(n)){if let Some(unit)=a.rx.prescription.units.get(n){lines.push(format!("{} : {} | {} | {}",n,unit.role,if unit.shade.is_empty(){a.rx.shade.as_str()}else{unit.shade.as_str()},unit.notes));}}
    if lines.is_empty(){"Détails par dent : non précisés".into()}else{lines.join("\n")}
}
fn unit_panel(a:&App)->Element<'_,Message>{
    let selected=dc::selected_teeth(&a.rx.teeth);
    let mut body=column![text("Détails par dent").size(18),text("Un bridge correspond à une prothèse ; les dents de ce groupe peuvent avoir des rôles et teintes distincts.").size(12)].spacing(8);
    for n in selected{
        let unit=a.rx.prescription.units.get(&n);
        let role=unit.map(|u|u.role.clone()).unwrap_or_else(||"Non précisé".into());
        let shade=unit.map(|u|u.shade.as_str()).unwrap_or("");
        let notes=unit.map(|u|u.notes.as_str()).unwrap_or("");
        let shade_field:Element<'_,Message>=if dc::shades(&a.rx.prescription.shade_system).is_empty(){
            crate::ui::controls::field("Teinte individuelle",shade).on_input(move|s|Message::ToothShade(n,s)).into()
        }else{
            let mut values=vec!["Teinte commune".to_string()];values.extend(options(dc::shades(&a.rx.prescription.shade_system)));
            pick_list(values,Some(if shade.is_empty(){"Teinte commune".to_owned()}else{shade.to_owned()}),move|s:String|Message::ToothShade(n,if s=="Teinte commune"{String::new()}else{s})).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).width(Length::Fill).into()
        };
        body=body.push(row![text(n.to_string()).size(18).width(38),pick_list(options(dc::UNIT_ROLES),Some(role),move|s|Message::ToothRole(n,s)).padding(crate::ui::theme::FIELD_PADDING).text_size(crate::ui::theme::BODY).style(crate::ui::theme::dropdown).width(Length::Fill),shade_field].spacing(8).align_y(iced::Alignment::Center))
            .push(controls::field("Observation spécifique (facultative)",notes).on_input(move|s|Message::ToothNotes(n,s)));
    }
    container(body).style(super::theme::panel).padding(10).width(Length::Fill).into()
}

fn administrative(a:&App)->iced::widget::Column<'_,Message>{
    let mut left=column![text("Informations de la commande").size(theme::HEADING)].spacing(theme::SPACE);
    if a.rx.editor.is_new_order(){
        left=left.push(controls::labelled("Dentiste",super::components::dentist_picker(a,a.rx.dentist,Message::Dentist)))
            .push(controls::labelled("Référence patient",controls::field("Code du cabinet",&a.rx.patient_ref).on_input(Message::PatientRef)))
            .push(super::date_field::field(a,crate::calendar::Target::Reception))
            .push(super::date_field::field(a,crate::calendar::Target::Order))
            .push(controls::labelled("Observations administratives",controls::field("Facultatif",&a.rx.notes).on_input(Message::Notes)))
            .push(controls::labelled("Référence de commande",row![controls::field("Référence",&a.rx.reference).on_input(Message::Reference),controls::icon_action("Générer une référence","refresh",a.dark,Some(Message::GenerateReference))].spacing(theme::SPACE)));
    }else if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.production.order){
        left=left.push(text(&o.reference)).push(text(&o.dentist)).push(text(format!("Référence patient : {}",o.patient_ref))).push(text(format!("Réception : {}",crate::order_tools::display_date(&o.received)))).push(text(format!("Livraison : {}",crate::order_tools::display_date(&o.due)))).push(text("Observations administratives").size(14)).push(text(if o.notes.is_empty(){"—"}else{&o.notes}));
    }
    if a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Secretary)){
        left=left.push(iced::widget::horizontal_rule(1)).push(text("Tarification prévisionnelle").size(18));
        let dentist=if a.rx.editor.is_new_order(){a.rx.dentist}else{a.orders.iter().find(|o|Some(o.id)==a.production.order).map(|o|o.dentist_id)};
        if let Some(item)=a.catalog.catalogue.iter().find(|c|c.kind==a.rx.kind&&c.material==a.rx.material){
            let custom=a.catalog.prices.iter().find(|p|Some(p.dentist_id)==dentist&&p.catalogue_id==item.id);
            let amount=crate::database::estimate(&a.catalog.catalogue,&a.catalog.prices,dentist,&a.rx.kind,&a.rx.material,&a.rx.teeth,crate::database::parse_price(&a.rx.agreed_price)).sale;
            left=left.push(text(amount.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(24)).push(text(if !item.rules.is_empty(){if amount.is_none(){"Hors grille : saisir un prix convenu"}else{"Grille tarifaire / prix convenu"}}else if custom.is_some(){"Tarif personnalisé du dentiste"}else{"Tarif catalogue"}).size(12));
        }else{left=left.push(text("Tarif non renseigné pour cette prestation.").size(13));}
        left=left.push(text("Montant indicatif par prothèse ; ne constitue pas une facture.").size(12));
    }
    left
}

#[derive(Debug,Clone,PartialEq,Eq)]
struct StaffChoice{ id:Option<i64>, label:String }
impl std::fmt::Display for StaffChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}
}
fn responsible_field(a:&App)->Element<'_,Message>{
    if a.rx.editor.edit_id().is_some(){return text(if a.rx.technician.is_empty(){"Non affecté"}else{&a.rx.technician}).size(14).into();}
    let default=a.organization.default_person.filter(|_|a.organization.automatic).and_then(|id|a.personnel.iter().find(|p|p.id==id&&p.active));
    let mut choices=vec![StaffChoice{id:None,label:default.map(|p|format!("Automatique : {}",p.name)).unwrap_or_else(||"À affecter ultérieurement".into())}];
    choices.extend(a.personnel.iter().filter(|p|p.active).map(|p|StaffChoice{id:Some(p.id),label:format!("{} · #{}",p.name,p.id)}));
    let selected=choices.iter().find(|p|p.id==a.rx.rx_personnel_id).cloned();
    let mut field=column![pick_list(choices,selected,|p:StaffChoice|Message::RxPersonnel(p.id)).placeholder("Technicien indisponible — choisir de nouveau").padding(super::theme::FIELD_PADDING).text_size(super::theme::BODY).style(super::theme::dropdown).width(Length::Fill)].spacing(4);
    if a.rx.rx_personnel_id.is_none(){field=field.push(text(if default.is_some(){"Le technicien habituel sera affecté à l’enregistrement."}else{"Affectation possible à la réception ou avant la préparation."}).size(12));}
    field.into()
}
