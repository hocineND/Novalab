use crate::{App,Message,dental_catalogue as dc};
use iced::{Element,Length,Color,widget::{button,column,row,text,text_input,pick_list,container}};
fn options(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
pub(crate) fn panel(a:&App)->Element<'_,Message>{
    let header=row![text(if a.rx_new_order{"Nouvelle commande"}else if a.rx_edit.is_some(){"Modifier la prescription"}else{"Nouvelle prescription"}).size(20).width(Length::Fill),button("Annuler").style(crate::ui::theme::quiet).on_press(Message::ClosePrescription)].spacing(10);
    if a.rx_review{let summary=column![header,text("Vérification avant enregistrement").size(22),text(&a.message),text(format!("Technicien : {}",if a.technician.is_empty(){"Non affecté"}else{&a.technician})),text(format!("Type : {}",a.kind)),text(format!("Matériau : {}",a.material)),text(format!("Dents FDI : {}",a.teeth)),text(format!("Teinte : {} {}",a.prescription.shade_system,a.shade)),text(format!("Marque / fabricant : {} {}",a.prescription.brand,a.prescription.manufacturer)),text(format!("Fabrication : {} / {}",a.prescription.method,a.prescription.translucency)),text(format!("Instructions : {}",a.prescription.instructions)),text(unit_summary(a)),row![crate::ui::controls::action("Modifier","edit",a.dark,false).on_press(Message::BackPrescription),crate::ui::controls::action("Confirmer et enregistrer","save",a.dark,true).on_press(Message::SavePrescription)].spacing(10)].spacing(14).padding(24);return container(summary).style(super::theme::panel).width(Length::Fill).into();}
    let kinds=crate::database::merge_reference(&a.dental_references,"Type de restauration",&[]);
    let mut materials=crate::database::merge_reference(&a.dental_references,"Matériau",&[]);
    materials.sort_by_key(|m|!dc::suggestions(&a.kind).contains(&m.as_str()));
    let brands=crate::database::merge_reference(&a.dental_references,"Marque",&[]);
    let makers=crate::database::merge_reference(&a.dental_references,"Fabricant",&[]);
    let mut body=column![text("Prescription technique").size(20),
        text("Technicien responsable").size(14),
        responsible_field(a),
        text("Type de restauration").size(14),
        row![pick_list(kinds,(!a.kind.is_empty()).then(||a.kind.clone()),Message::Kind).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Choisir un type").width(Length::Fill),button("Autre…").style(crate::ui::theme::quiet).on_press(Message::CustomKind)].spacing(5),
        if a.rx_custom_kind{iced::Element::from(text_input("Type personnalisé",&a.kind).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Kind))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        text("Matériau — suggestions, à confirmer selon le cas").size(14),
        row![pick_list(materials,(!a.material.is_empty()).then(||a.material.clone()),Message::Material).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Choisir un matériau").width(Length::Fill),button("Autre…").style(crate::ui::theme::quiet).on_press(Message::CustomMaterial)].spacing(5),
        if a.rx_custom_material{iced::Element::from(text_input("Matériau personnalisé",&a.material).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Material))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        super::components::odontogram(a),
        text("Système de teinte").size(16)].spacing(9);
    let mut systems=row![].spacing(6);
    for system in ["VITA Classical","VITA 3D-Master","Autre"]{systems=systems.push(button(system).style(if a.prescription.shade_system==system{crate::ui::theme::primary}else{crate::ui::theme::secondary}).width(Length::Fill).on_press(Message::ShadeSystem(system.into())));}
    body=body.push(systems);
    if a.prescription.shade_system=="VITA Classical"{
        for chunk in dc::CLASSICAL.chunks(8){
            let mut line=row![].spacing(6);
            for &code in chunk{
                let [r,g,b]=dc::color(code);
                let swatch=container(text(" ").size(12)).width(20).height(18).style(move |_|container::Style{background:Some(Color::from_rgb8(r,g,b).into()),border:iced::Border{radius:6.0.into(),..Default::default()},..Default::default()});
                line=line.push(button(column![swatch,text(code).size(12)].align_x(iced::Alignment::Center).spacing(2)).style(if a.shade==code{crate::ui::theme::primary}else{crate::ui::theme::secondary}).width(Length::Fill).on_press(Message::Shade(code.into())));
            }
            body=body.push(line);
        }
    }else if a.prescription.shade_system=="VITA 3D-Master"{
        body=body.push(pick_list(options(dc::MASTER),(!a.shade.is_empty()).then(||a.shade.clone()),Message::Shade).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Choisir la teinte").width(Length::Fill));
    }else{body=body.push(text_input("Teinte / référence personnalisée",&a.shade).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Shade));}
    body=body.push(text("Les couleurs à l’écran sont indicatives. Utiliser un teintier physique.").size(12)).push(button(if a.rx_units_open{"− Détails par dent"}else{"+ Détails par dent (facultatif)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleRxUnits));
    if a.rx_units_open{body=body.push(unit_panel(a));}
    body=body.push(button(if a.rx_advanced{"− Détails techniques"}else{"+ Détails techniques (facultatif)"}).style(crate::ui::theme::quiet).on_press(Message::ToggleRxAdvanced));
    if a.rx_advanced{body=body
        .push(row![pick_list(brands,(!a.prescription.brand.is_empty()).then(||a.prescription.brand.clone()),Message::MaterialBrand).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Choisir une marque").width(Length::Fill),pick_list(makers,(!a.prescription.manufacturer.is_empty()).then(||a.prescription.manufacturer.clone()),Message::Manufacturer).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Choisir un fabricant").width(Length::Fill)].spacing(8))
        .push(row![text_input("Marque commerciale",&a.prescription.brand).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::MaterialBrand),text_input("Fabricant",&a.prescription.manufacturer).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Manufacturer)].spacing(8))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Translucidité",&[]),(!a.prescription.translucency.is_empty()).then(||a.prescription.translucency.clone()),Message::Translucency).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Translucidité").width(Length::Fill))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Méthode",&[]),(!a.prescription.method.is_empty()).then(||a.prescription.method.clone()),Message::ManufacturingMethod).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).placeholder("Méthode de fabrication").width(Length::Fill))
        .push(text_input("Instructions du dentiste",&a.prescription.instructions).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::PrescriptionInstructions));}
    let commercial_change=a.rx_edit.and_then(|id|a.prostheses.iter().find(|p|p.id==id)).filter(|p|p.kind!=a.kind.trim()||p.material!=a.material.trim()||dc::selected_teeth(&p.teeth)!=dc::selected_teeth(&a.teeth));
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    if let Some(original)=commercial_change{
        if admin{
            body=body.push(text(format!("Prix précédent : {}",original.agreed_price.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Non renseigné".into()))).size(14))
                .push(text("La prestation a changé. Confirmez le nouveau prix total convenu, même s’il reste identique.").size(14))
                .push(text_input("Nouveau prix total convenu (DA)",&a.agreed_price).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::AgreedPrice));
        }else{body=body.push(text("Modification commerciale : demander la validation d’un administrateur.").size(14));}
    }
    let current_valid=(a.agreed_price.trim().is_empty()||crate::database::parse_price(&a.agreed_price).is_some())&&!a.kind.trim().is_empty()&&!a.material.trim().is_empty()&&crate::database::fdi_valid(&a.teeth)&&a.prescription.valid(&a.shade)&&a.prescription.units_valid(&a.teeth);
    let started=!a.agreed_price.is_empty()||!a.kind.is_empty()||!a.material.is_empty()||!a.teeth.is_empty()||!a.shade.is_empty()||!a.technician.is_empty()||!a.prescription.brand.is_empty()||!a.prescription.manufacturer.is_empty()||!a.prescription.translucency.is_empty()||!a.prescription.method.is_empty()||!a.prescription.instructions.is_empty()||!a.prescription.units.is_empty()||(!a.prescription.shade_system.is_empty()&&a.prescription.shade_system!="VITA Classical");
    let dates_valid=crate::order_tools::iso_date(&a.received).is_some_and(|r|!r.is_empty()&&crate::order_tools::iso_date(&a.due).is_some_and(|d|d.is_empty()||d>=r));
    let price_confirmed=commercial_change.is_none()||(admin&&crate::database::parse_price(&a.agreed_price).is_some());
    let ready=price_confirmed&&if a.rx_new_order{(current_valid||(!started&&!a.rx_queue.is_empty()))&&a.dentist.is_some()&&!a.reference.trim().is_empty()&&dates_valid}else{current_valid};
    let mut left=administrative(a);
    if a.rx_new_order{
        left=left.push(iced::widget::horizontal_rule(1)).push(text(format!("Prothèses ajoutées ({})",a.rx_queue.len())).size(18));
        for (i,p) in a.rx_queue.iter().enumerate(){
            left=left.push(text(format!("{}. {} · {}",i+1,p.kind,p.material)).size(15))
                .push(text(format!("Technicien : {}",if p.technician.is_empty(){"Non affecté"}else{&p.technician})).size(12))
                .push(text(format!("FDI : {} | Teinte : {} | Prix : {}",p.teeth,p.shade,p.agreed_price.map(|n|crate::database::money(n,&a.money_mode)).unwrap_or_else(||"Tarif à l’enregistrement".into()))).size(12))
                .push(row![crate::ui::controls::action("Modifier","edit",a.dark,false).on_press_maybe((!started).then_some(Message::EditQueuedPrescription(i))),button("Retirer").style(crate::ui::theme::quiet).on_press(Message::RemoveQueuedPrescription(i))].spacing(5));
        }
        let estimate=|kind:&str,material:&str,teeth:&str,explicit:Option<i64>|crate::database::estimate(&a.catalogue,&a.prices,a.dentist,kind,material,teeth,explicit);
        let mut total=Some(0i64);let mut cost=Some(0i64);let mut count=0;
        for item in &a.rx_queue{count+=1;let e=estimate(&item.kind,&item.material,&item.teeth,item.agreed_price);total=total.zip(e.sale).and_then(|(a,b)|a.checked_add(b));cost=cost.zip(e.cost).and_then(|(a,b)|a.checked_add(b));}
        if started{count+=1;let e=if current_valid{estimate(&a.kind,&a.material,&a.teeth,crate::database::parse_price(&a.agreed_price))}else{Default::default()};total=total.zip(e.sale).and_then(|(a,b)|a.checked_add(b));cost=cost.zip(e.cost).and_then(|(a,b)|a.checked_add(b));}
        if count>0&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){left=left.push(text(format!("Coût estimé : {}",cost.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Incomplet".into()))).size(14)).push(text(format!("Marge brute estimée : {}",total.zip(cost).and_then(|(s,c)|s.checked_sub(c)).map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"—".into()))).size(14));}
        if count>0{left=left.push(iced::widget::horizontal_rule(1)).push(text("Total prévisionnel").size(17)).push(text(total.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(23));}
        if a.rx_queue.is_empty(){left=left.push(text("Ajoutez plusieurs prescriptions avant d’enregistrer la commande.").size(12));}
        body=body.push(text_input("Prix convenu (DA) — facultatif",&a.agreed_price).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::AgreedPrice));
        body=body.push(crate::ui::controls::action("+ Ajouter cette prothèse au brouillon","add",a.dark,true).on_press_maybe((current_valid&&a.rx_queue.len()<99).then_some(Message::QueuePrescription)));
    }
    let footer=row![text(format!("{} · {} · {} · {} {}",a.kind,a.material,a.teeth,a.prescription.shade_system,a.shade)).size(13).width(Length::Fill),button(if a.rx_new_order{"Enregistrer la commande"}else{"Enregistrer"}).padding(12).on_press_maybe(ready.then_some(Message::SavePrescription))].spacing(10).align_y(iced::Alignment::Center);
    let panes=row![container(left).style(super::theme::panel).padding(12).width(Length::FillPortion(2)),container(body).style(super::theme::panel).padding(12).width(Length::FillPortion(5))].spacing(12).align_y(iced::Alignment::Start);
    container(column![header,panes,footer].spacing(10)).style(super::theme::panel).padding(12).width(Length::Fill).into()
}

fn unit_summary(a:&App)->String{
    let mut lines=vec![];
    for n in dc::selected_teeth(&a.teeth){if let Some(unit)=a.prescription.units.get(&n){lines.push(format!("{} : {} | {} | {}",n,unit.role,if unit.shade.is_empty(){a.shade.as_str()}else{unit.shade.as_str()},unit.notes));}}
    if lines.is_empty(){"Détails par dent : non précisés".into()}else{lines.join("\n")}
}
fn unit_panel(a:&App)->Element<'_,Message>{
    let selected=dc::selected_teeth(&a.teeth);
    let mut body=column![text("Détails par dent").size(18),text("Un bridge correspond à une prothèse ; les dents de ce groupe peuvent avoir des rôles et teintes distincts.").size(12)].spacing(8);
    for n in selected{
        let unit=a.prescription.units.get(&n);
        let role=unit.map(|u|u.role.clone()).unwrap_or_else(||"Non précisé".into());
        let shade=unit.map(|u|u.shade.as_str()).unwrap_or("");
        let notes=unit.map(|u|u.notes.as_str()).unwrap_or("");
        let shade_field:Element<'_,Message>=if dc::shades(&a.prescription.shade_system).is_empty(){
            text_input("Teinte individuelle",shade).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(move|s|Message::ToothShade(n,s)).into()
        }else{
            let mut values=vec!["Teinte commune".to_string()];values.extend(options(dc::shades(&a.prescription.shade_system)));
            pick_list(values,Some(if shade.is_empty(){"Teinte commune".to_owned()}else{shade.to_owned()}),move|s:String|Message::ToothShade(n,if s=="Teinte commune"{String::new()}else{s})).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).width(Length::Fill).into()
        };
        body=body.push(row![text(n.to_string()).size(18).width(38),pick_list(options(dc::UNIT_ROLES),Some(role),move|s|Message::ToothRole(n,s)).padding([7,10]).text_size(14).style(crate::ui::theme::dropdown).width(Length::Fill),shade_field].spacing(8).align_y(iced::Alignment::Center))
            .push(text_input("Observation spécifique (facultative)",notes).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(move|s|Message::ToothNotes(n,s)));
    }
    container(body).style(super::theme::panel).padding(10).width(Length::Fill).into()
}

fn administrative(a:&App)->iced::widget::Column<'_,Message>{
    let mut left=column![text("Commande").size(20)].spacing(9);
    if a.rx_new_order{
        left=left.push(text("Référence").size(13)).push(row![text_input("Référence",&a.reference).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Reference),button("↻").on_press(Message::GenerateReference)].spacing(5))
            .push(text("Dentiste").size(14)).push(text_input("Rechercher un dentiste",&a.client_query).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::ClientQuery))
            .push(super::components::selector(a.dentists.iter().filter(|d|d.active).map(|d|(d.id,d.name.clone())).collect(),&a.client_query,a.dentist,Message::Dentist))
            .push(text_input("Référence patient (code du cabinet)",&a.patient_ref).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::PatientRef))
            .push(super::date_field::field(a,crate::calendar::Target::Reception))
            .push(super::date_field::field(a,crate::calendar::Target::Order))
            .push(text_input("Observations administratives",&a.notes).padding([7,10]).size(14).style(crate::ui::theme::input).on_input(Message::Notes));
    }else if let Some(o)=a.orders.iter().find(|o|Some(o.id)==a.order){
        left=left.push(text(&o.reference)).push(text(&o.dentist)).push(text(format!("Référence patient : {}",o.patient_ref))).push(text(format!("Réception : {}",crate::order_tools::display_date(&o.received)))).push(text(format!("Livraison : {}",crate::order_tools::display_date(&o.due)))).push(text("Observations administratives").size(14)).push(text(if o.notes.is_empty(){"—"}else{&o.notes}));
    }
    if a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Secretary)){
        left=left.push(iced::widget::horizontal_rule(1)).push(text("Tarification prévisionnelle").size(18));
        let dentist=if a.rx_new_order{a.dentist}else{a.orders.iter().find(|o|Some(o.id)==a.order).map(|o|o.dentist_id)};
        if let Some(item)=a.catalogue.iter().find(|c|c.kind==a.kind&&c.material==a.material){
            let custom=a.prices.iter().find(|p|Some(p.dentist_id)==dentist&&p.catalogue_id==item.id);
            let amount=crate::database::estimate(&a.catalogue,&a.prices,dentist,&a.kind,&a.material,&a.teeth,crate::database::parse_price(&a.agreed_price)).sale;
            left=left.push(text(amount.map(|v|crate::database::money(v,&a.money_mode)).unwrap_or_else(||"Prix incomplet".into())).size(24)).push(text(if custom.is_some(){"Tarif personnalisé du dentiste"}else{"Tarif catalogue"}).size(12));
        }else{left=left.push(text("Tarif non renseigné pour cette prestation.").size(13));}
        left=left.push(text("Montant indicatif par prothèse ; ne constitue pas une facture.").size(12));
    }
    if a.rx_new_order&&a.rx_queue.is_empty(){left=left.push(button("Enregistrer sans prescription").style(crate::ui::theme::secondary).on_press_maybe((a.dentist.is_some()&&!a.reference.trim().is_empty()&&a.kind.is_empty()&&a.material.is_empty()&&a.teeth.is_empty()&&a.shade.is_empty()&&a.agreed_price.is_empty()&&a.rx_personnel_id.is_none()&&a.technician.is_empty()&&crate::order_tools::iso_date(&a.received).is_some_and(|r|!r.is_empty()&&crate::order_tools::iso_date(&a.due).is_some_and(|d|d.is_empty()||d>=r))).then_some(Message::AddOrder)));}
    left
}

#[derive(Debug,Clone,PartialEq,Eq)]
struct StaffChoice{ id:Option<i64>, label:String }
impl std::fmt::Display for StaffChoice{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(&self.label)}
}
fn responsible_field(a:&App)->Element<'_,Message>{
    if a.rx_edit.is_some(){return text(if a.technician.is_empty(){"Non affecté"}else{&a.technician}).size(14).into();}
    let default=a.organization.default_person.filter(|_|a.organization.automatic).and_then(|id|a.personnel.iter().find(|p|p.id==id&&p.active));
    let mut choices=vec![StaffChoice{id:None,label:default.map(|p|format!("Automatique : {}",p.name)).unwrap_or_else(||"À affecter ultérieurement".into())}];
    choices.extend(a.personnel.iter().filter(|p|p.active).map(|p|StaffChoice{id:Some(p.id),label:format!("{} · #{}",p.name,p.id)}));
    let selected=choices.iter().find(|p|p.id==a.rx_personnel_id).cloned();
    let mut field=column![pick_list(choices,selected,|p:StaffChoice|Message::RxPersonnel(p.id)).placeholder("Technicien indisponible — choisir de nouveau").padding([7,10]).text_size(14).style(super::theme::dropdown).width(Length::Fill)].spacing(4);
    if a.rx_personnel_id.is_none(){field=field.push(text(if default.is_some(){"Le technicien habituel sera affecté à l’enregistrement."}else{"Affectation possible à la réception ou avant la préparation."}).size(12));}
    field.into()
}
