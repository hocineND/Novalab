use crate::{App,Message,dental_catalogue as dc};
use iced::{Element,Length,Color,widget::{button,column,row,text,text_input,pick_list,container}};
fn options(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
pub(crate) fn panel(a:&App)->Element<'_,Message>{
    let kinds=crate::database::merge_reference(&a.dental_references,"Type de restauration",&[]);
    let mut materials=crate::database::merge_reference(&a.dental_references,"Matériau",&[]);
    materials.sort_by_key(|m|!dc::suggestions(&a.kind).contains(&m.as_str()));
    let brands=crate::database::merge_reference(&a.dental_references,"Marque",&[]);
    let makers=crate::database::merge_reference(&a.dental_references,"Fabricant",&[]);
    let mut body=column![text("Prescription prothétique").size(21),
        text("Type de restauration").size(14),
        pick_list(kinds,(!a.kind.is_empty()).then(||a.kind.clone()),Message::Kind).placeholder("Choisir un type").width(Length::Fill),
        text_input("Type personnalisé",&a.kind).on_input(Message::Kind),
        text("Matériau — suggestions, à confirmer selon le cas").size(14),
        pick_list(materials,(!a.material.is_empty()).then(||a.material.clone()),Message::Material).placeholder("Choisir un matériau").width(Length::Fill),
        text_input("Matériau personnalisé",&a.material).on_input(Message::Material),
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
    body=body.push(text("Les couleurs à l’écran sont indicatives. Utiliser un teintier physique.").size(12))
        .push(text("Matériau et fabrication — facultatif").size(16))
        .push(row![pick_list(brands,(!a.prescription.brand.is_empty()).then(||a.prescription.brand.clone()),Message::MaterialBrand).placeholder("Choisir une marque").width(Length::Fill),pick_list(makers,(!a.prescription.manufacturer.is_empty()).then(||a.prescription.manufacturer.clone()),Message::Manufacturer).placeholder("Choisir un fabricant").width(Length::Fill)].spacing(8))
        .push(row![text_input("Marque commerciale",&a.prescription.brand).on_input(Message::MaterialBrand),text_input("Fabricant",&a.prescription.manufacturer).on_input(Message::Manufacturer)].spacing(8))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Translucidité",&[]),(!a.prescription.translucency.is_empty()).then(||a.prescription.translucency.clone()),Message::Translucency).placeholder("Translucidité").width(Length::Fill))
        .push(pick_list(crate::database::merge_reference(&a.dental_references,"Méthode",&[]),(!a.prescription.method.is_empty()).then(||a.prescription.method.clone()),Message::ManufacturingMethod).placeholder("Méthode de fabrication").width(Length::Fill))
        .push(text_input("Instructions du dentiste",&a.prescription.instructions).on_input(Message::PrescriptionInstructions))
        .push(text_input("Technicien",&a.technician).on_input(Message::Technician))
        .push(text(format!("{} · {} · {} · {} {}",a.kind,a.material,a.teeth,a.prescription.shade_system,a.shade)).size(14))
        .push(button("Ajouter la prothèse").on_press_maybe((!a.kind.trim().is_empty()&&dc::shade_valid(&a.prescription.shade_system,&a.shade)).then_some(Message::AddProsthesis)));
    container(body).style(super::theme::panel).padding(14).width(Length::Fill).into()
}
