use crate::{App,Message,dental_catalogue as dc};
use iced::{Element,Length,Color,widget::{button,column,row,text,text_input,pick_list,container}};
fn options(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
pub(crate) fn screen(a:&App)->Element<'_,Message>{
    use iced::widget::scrollable;
    let header=row![button("‹ Retour").style(button::text).on_press(Message::ClosePrescription),text(if a.rx_edit.is_some(){"Modifier la prescription"}else{"Nouvelle prescription"}).size(27).width(Length::Fill)].spacing(10);
    if a.rx_review{let summary=column![header,text("Vérification avant enregistrement").size(22),text(&a.message),text(format!("Type : {}",a.kind)),text(format!("Matériau : {}",a.material)),text(format!("Dents FDI : {}",a.teeth)),text(format!("Teinte : {} {}",a.prescription.shade_system,a.shade)),text(format!("Marque / fabricant : {} {}",a.prescription.brand,a.prescription.manufacturer)),text(format!("Fabrication : {} / {}",a.prescription.method,a.prescription.translucency)),text(format!("Instructions : {}",a.prescription.instructions)),text(unit_summary(a)),row![button("Modifier").on_press(Message::BackPrescription),button("Confirmer et enregistrer").on_press(Message::SavePrescription)].spacing(10)].spacing(14).padding(24);return scrollable(summary).into();}
    let kinds=crate::database::merge_reference(&a.dental_references,"Type de restauration",&[]);
    let mut materials=crate::database::merge_reference(&a.dental_references,"Matériau",&[]);
    materials.sort_by_key(|m|!dc::suggestions(&a.kind).contains(&m.as_str()));
    let brands=crate::database::merge_reference(&a.dental_references,"Marque",&[]);
    let makers=crate::database::merge_reference(&a.dental_references,"Fabricant",&[]);
    let mut body=column![header,text(&a.message),
        text("Type de restauration").size(14),
        pick_list(kinds,(!a.kind.is_empty()).then(||a.kind.clone()),Message::Kind).placeholder("Choisir un type").width(Length::Fill),
        button("Autre type…").style(button::text).on_press(Message::CustomKind),
        if a.rx_custom_kind{iced::Element::from(text_input("Type personnalisé",&a.kind).on_input(Message::Kind))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        text("Matériau — suggestions, à confirmer selon le cas").size(14),
        pick_list(materials,(!a.material.is_empty()).then(||a.material.clone()),Message::Material).placeholder("Choisir un matériau").width(Length::Fill),
        button("Autre matériau…").style(button::text).on_press(Message::CustomMaterial),
        if a.rx_custom_material{iced::Element::from(text_input("Matériau personnalisé",&a.material).on_input(Message::Material))}else{iced::Element::from(iced::widget::Space::with_height(0))},
        super::components::odontogram(a),
        text_input("Dents FDI séparées par des espaces",&a.teeth).on_input(Message::Teeth),
        text("Système de teinte").size(16)].spacing(9);
    let mut systems=row![].spacing(6);
    for system in ["VITA Classical","VITA 3D-Master","Autre"]{systems=systems.push(button(system).style(if a.prescription.shade_system==system{button::primary}else{button::secondary}).width(Length::Fill).on_press(Message::ShadeSystem(system.into())));}
    body=body.push(systems);
    if a.prescription.shade_system=="VITA Classical"{
        for chunk in dc::CLASSICAL.chunks(4){
            let mut line=row![].spacing(6);
            for &code in chunk{
                let [r,g,b]=dc::color(code);
                let swatch=container(text(" ").size(24)).width(30).height(32).style(move |_|container::Style{background:Some(Color::from_rgb8(r,g,b).into()),border:iced::Border{radius:6.0.into(),..Default::default()},..Default::default()});
                line=line.push(button(column![swatch,text(code)].align_x(iced::Alignment::Center).spacing(4)).style(if a.shade==code{button::primary}else{button::secondary}).width(Length::Fill).on_press(Message::Shade(code.into())));
            }
            body=body.push(line);
        }
    }else if a.prescription.shade_system=="VITA 3D-Master"{
        body=body.push(pick_list(options(dc::MASTER),(!a.shade.is_empty()).then(||a.shade.clone()),Message::Shade).placeholder("Choisir la teinte").width(Length::Fill));
    }else{body=body.push(text_input("Teinte / référence personnalisée",&a.shade).on_input(Message::Shade));}
    body=body.push(text("Les couleurs à l’écran sont indicatives. Utiliser un teintier physique.").size(12)).push(unit_panel(a))
        .push(button(if a.rx_advanced{"− Détails techniques"}else{"+ Détails techniques (facultatif)"}).style(button::text).on_press(Message::ToggleRxAdvanced));
    if a.rx_advanced{body=body
        .push(row![pick_list(brands,(!a.prescription.brand.is_empty()).then(||a.prescription.brand.clone()),Message::MaterialBrand).placeholder("Choisir une marque").width(Length::Fill),pick_list(makers,(!a.prescription.manufacturer.is_empty()).then(||a.prescription.manufacturer.clone()),Message::Manufacturer).placeholder("Choisir un fabricant").width(Length::Fill)].spacing(8))
        .push(row![text_input("Marque commerciale",&a.prescription.brand).on_input(Message::MaterialBrand),text_input("Fabricant",&a.prescription.manufacturer).on_input(Message::Manufacturer)].spacing(8))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Translucidité",&[]),(!a.prescription.translucency.is_empty()).then(||a.prescription.translucency.clone()),Message::Translucency).placeholder("Translucidité").width(Length::Fill))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Méthode",&[]),(!a.prescription.method.is_empty()).then(||a.prescription.method.clone()),Message::ManufacturingMethod).placeholder("Méthode de fabrication").width(Length::Fill))
        .push(text_input("Instructions du dentiste",&a.prescription.instructions).on_input(Message::PrescriptionInstructions))
        .push(text_input("Technicien",&a.technician).on_input(Message::Technician));}
    body=body
        .push(text(format!("{} · {} · {} · {} {}",a.kind,a.material,a.teeth,a.prescription.shade_system,a.shade)).size(14))
        .push(button("Vérifier la prescription").on_press_maybe((!a.kind.trim().is_empty()&&!a.material.trim().is_empty()&&dc::shade_valid(&a.prescription.shade_system,&a.shade)).then_some(Message::ReviewPrescription)));
    scrollable(container(body).padding(24).width(Length::Fill)).height(Length::Fill).into()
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
            text_input("Teinte individuelle",shade).on_input(move|s|Message::ToothShade(n,s)).into()
        }else{
            let mut values=vec!["Teinte commune".to_string()];values.extend(options(dc::shades(&a.prescription.shade_system)));
            pick_list(values,Some(if shade.is_empty(){"Teinte commune".to_owned()}else{shade.to_owned()}),move|s:String|Message::ToothShade(n,if s=="Teinte commune"{String::new()}else{s})).width(Length::Fill).into()
        };
        body=body.push(row![text(n.to_string()).size(18).width(38),pick_list(options(dc::UNIT_ROLES),Some(role),move|s|Message::ToothRole(n,s)).width(Length::Fill),shade_field].spacing(8).align_y(iced::Alignment::Center))
            .push(text_input("Observation spécifique (facultative)",notes).on_input(move|s|Message::ToothNotes(n,s)));
    }
    container(body).style(super::theme::panel).padding(10).width(Length::Fill).into()
}
