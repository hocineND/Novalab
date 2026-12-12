use crate::app::prescription::{changed_commercial_prescription,current_prescription_valid,current_prescription_started,reception_dates_valid};
use crate::{App,Message,dental_catalogue as dc};
use super::{theme,controls::{self,ActionKind}};
use iced::{Element,Length,Color,widget::{button,column,row,text,pick_list,container}};
fn options(values:&[&str])->Vec<String>{values.iter().map(|s|s.to_string()).collect()}
// A custom value is separate from the dropdown's sentinel. Selecting a
// predefined option closes the input; typing never changes the dropdown.
fn custom_choice<'a>(mut values:Vec<String>,value:&'a str,custom:bool,placeholder:&'static str,custom_placeholder:&'static str,id:&'static str,choose:impl Fn(String)->Message + 'a,write:fn(String)->Message,other:Message)->Element<'a,Message>{
    values.retain(|v|v!="Autre");values.push("Autre".into());
    let selected=if custom{Some("Autre".to_owned())}else if value.is_empty(){None}else{Some(value.to_owned())};
    let mut field=column![pick_list(values,selected,move|v|if v=="Autre"{other.clone()}else{choose(v)}).padding(theme::FIELD_PADDING).text_size(theme::BODY).style(theme::dropdown).placeholder(placeholder).width(Length::Fill)].spacing(theme::SPACE);
    if custom{field=field.push(controls::field(custom_placeholder,value).id(iced::widget::Id::new(id)).on_input(write));}
    field.into()
}
pub(crate) fn panel(a:&App)->Element<'_,Message>{
    panel_at_width(a,a.window_width-if a.compact_nav{80.0}else{240.0})
}
fn panel_at_width(a:&App,width:f32)->Element<'_,Message>{
    let header=row![text(if a.rx.editor.is_new_order(){"Nouvelle commande"}else if a.rx.editor.edit_id().is_some(){"Modifier la prescription"}else{"Nouvelle prescription"}).size(theme::HEADING).width(Length::Fill),controls::action_kind("Annuler","close",a.dark,ActionKind::Quiet).on_press(Message::ClosePrescription)].spacing(10);
    if a.rx.cancel_confirm{
        return container(column![header,text("Annuler la saisie ?").size(theme::TITLE),text("La saisie en cours sera annulée. Les commandes déjà enregistrées restent inchangées."),row![controls::action_kind("Conserver","back",a.dark,ActionKind::Secondary).on_press(Message::KeepEditingPrescription),controls::action_kind("Annuler la saisie","trash",a.dark,ActionKind::Secondary).on_press(Message::ConfirmCancelPrescription)].spacing(theme::SPACE)].spacing(theme::SECTION)).style(theme::panel).padding(theme::PAGE_PADDING).into();
    }
    let kinds=crate::database::merge_reference(&a.catalog.dental_references,"Type de restauration",&[]);
    let mut materials=crate::database::merge_reference(&a.catalog.dental_references,"Matériau",&[]);
    materials.sort_by_key(|m|!dc::suggestions(&a.rx.kind).contains(&m.as_str()));
    let mut body=column![text(if a.rx.editor.is_new_order(){"Prothèse en cours de saisie"}else{"Prescription technique"}).size(theme::HEADING),
        text("Type de restauration").size(14),
        row![crate::restoration_icons::icon(&a.rx.kind,a.dark,48),custom_choice(kinds,&a.rx.kind,a.rx.rx_custom_kind,"Choisir un type","Précisez le type de restauration…","rx-custom-kind",Message::Kind,Message::CustomKindText,Message::CustomKind)].spacing(5),
        text("Matériau — suggestions, à confirmer selon le cas").size(14),
        custom_choice(materials,&a.rx.material,a.rx.rx_custom_material,"Choisir un matériau","Précisez le matériau…","rx-custom-material",Message::Material,Message::CustomMaterialText,Message::CustomMaterial)].spacing(9);
    if a.rx.editor.is_new_order()&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin){
        let mut source=column![row![text("Référence DentalDB").size(theme::HEADING).width(Length::Fill),controls::action_kind(if a.dentaldb_review_job.is_some(){"Lecture…"}else{"Examiner une base"},"folder",a.dark,ActionKind::Secondary).on_press_maybe(a.dentaldb_review_job.is_none().then_some(Message::ReviewDentalDb))].align_y(iced::Alignment::Center),
            text("La base exocad est ouverte en lecture seule. Les identités et prescriptions ne sont jamais copiées automatiquement.").size(theme::CAPTION)].spacing(6);
        if let Some(summary)=&a.dentaldb_review{
            source=source.push(text(format!("{} dossiers examinés · {} lignes techniques",summary.projects,summary.tooth_work_rows)).size(theme::CAPTION));
        }
        if !a.dentaldb_cases.is_empty(){
            source=source.push(pick_list(a.dentaldb_cases.clone(),a.dentaldb_case.as_ref().map(|case|case.case_id),Message::DentalDbCase).placeholder("Choisir un dossier exocad à vérifier").style(theme::dropdown));
            if a.dentaldb_more{source=source.push(text("Liste limitée aux 50 premiers dossiers.").size(theme::CAPTION));}
        }
        if let Some(case)=&a.dentaldb_case{
            source=source.push(text(format!("Dossier #{} · {} lignes à vérifier",case.case_id,case.rows.iter().filter(|line|!line.reference).count())).size(theme::BODY));
            for line in case.rows.iter().filter(|line|!line.reference).take(6){
                source=source.push(text(format!("{} · {} · {}{}",line.position,line.work,line.material,if line.shades.is_empty(){String::new()}else{format!(" · {}",line.shades)})).size(theme::CAPTION));
            }
            if case.truncated{source=source.push(text("Lecture incomplète : cette référence ne peut pas être jointe.").size(theme::CAPTION));}
            else{source=source.push(controls::action_kind("Joindre cette référence à la saisie…","check",a.dark,ActionKind::Secondary).on_press_maybe((case.rows.iter().any(|line|!line.reference)).then_some(Message::DentalDbUseReference)));}
        }
        if !a.dentaldb_review_error.is_empty(){source=source.push(text(&a.dentaldb_review_error).size(theme::CAPTION));}
        body=body.push(container(source).style(theme::panel).padding(theme::FIELD_PADDING).width(Length::Fill));
    }
    let details=&a.rx.prescription;
    if a.rx.material=="Zircone"{
        let product=[details.manufacturer.as_str(),details.line.as_str(),details.series.as_str()].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" · ");
        if !product.is_empty(){body=body.push(text(format!("Produit : {product}")).size(theme::CAPTION));}
        else if a.rx.editor.edit_id().is_none(){
            let preferred=crate::database::preferred_zirconia(&a.catalog.dental_references);
            let name=preferred.map(|t|t.name).unwrap_or("Ceramill Zolid Bion");
            body=body.push(controls::action_kind(format!("Utiliser {name}"),"check",a.dark,ActionKind::Secondary).on_press(Message::ApplyZirconiaPreference(false)));
            if preferred.is_none(){body=body.push(text("Aucune préférence de zircone unique active.").size(theme::CAPTION));}
        }
        if a.rx.editor.edit_id().is_none()&&a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin)&&crate::database::preferred_zirconia(&a.catalog.dental_references).is_none(){
            body=body.push(controls::action_kind("Définir Bion par défaut pour le laboratoire","save",a.dark,ActionKind::Secondary).on_press(Message::ApplyZirconiaPreference(true)));
        }
    }
    body=body.push(text("Fabrication").size(theme::HEADING));
    for (label,values,value,write) in [
        ("Structure",options(&["Monocouche","Multicouche"]),details.structure.as_str(),Message::MaterialStructure as fn(String)->Message),
        ("Translucidité",crate::database::merge_reference(&a.catalog.dental_references,"Translucidité",&[]),details.translucency.as_str(),Message::Translucency),
        ("Méthode",crate::database::merge_reference(&a.catalog.dental_references,"Méthode",&[]),details.method.as_str(),Message::ManufacturingMethod),
    ]{
        let custom=a.rx.custom_commercial.contains(label)||(!value.is_empty()&&!values.iter().any(|v|v==value));
        body=body.push(controls::labelled(label,custom_choice(values,value,custom,"Choisir…","Précisez…",label,move |v|Message::CommercialChoice(label,Some(v)),write,Message::CommercialChoice(label,None))));
    }
    body=body.push(super::components::odontogram(a));
    if let Some(source)=&a.rx.external_reference{
        let mut reference=column![row![text(format!("Référence DentalDB — dossier #{}",source.case_id)).size(theme::HEADING).width(Length::Fill),controls::icon_action("Masquer la référence","close",a.dark,Some(Message::DentalDbHideReference))].align_y(iced::Alignment::Center),
            text("Saisie manuelle : vérifiez le patient, le dentiste, la numérotation et les codes auprès du dossier source. Les lignes ci-dessous ne sont pas importées automatiquement.").size(theme::CAPTION)].spacing(theme::SPACE);
        for (index,r) in source.rows.iter().enumerate().filter(|(_,r)|!r.reference){
            reference=reference.push(column![text(format!("Position {} · {} · {} · {}",r.position,r.work,r.material,if r.shades.is_empty(){"Teinte non précisée"}else{r.shades.as_str()})).size(theme::CAPTION),
                controls::action_kind("Compléter les champs vides avec cette ligne","check",a.dark,ActionKind::Secondary).on_press(Message::DentalDbPrefill(index))].spacing(4));
        }
        reference=reference.push(text("La copie est un brouillon à vérifier. Seuls type, matériau et position FDI valide sont proposés dans les champs vides ; teinte, dentiste et identité du patient ne sont pas importés. Une paire trouvée dans le catalogue CAO fournit un libellé indicatif, pas une validation clinique.").size(theme::CAPTION));
        if let Some(review)=&a.cad_mapping.review{
            reference=reference.push(text(format!("Catalogue CAO relu : {} · révision {}…",review.name,&review.digest[..12])).size(theme::CAPTION));
        }
        body=column![container(reference).style(theme::panel).padding(theme::PAGE_PADDING).width(Length::Fill),body].spacing(theme::SECTION);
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
    if !a.rx.material.is_empty() {
        use crate::product_templates as catalogue;
        let details=&a.rx.prescription;
        let refs=&a.catalog.dental_references;
        let manufacturers=catalogue::manufacturers(&a.rx.material);
        let fields: [(&str,Vec<String>,&str,fn(String)->Message);3]=[
            ("Fabricant",crate::database::merge_reference(refs,"Fabricant",&manufacturers.iter().map(String::as_str).collect::<Vec<_>>()),&details.manufacturer,Message::Manufacturer),
            ("Gamme",catalogue::lines(&a.rx.material,&details.manufacturer),&details.line,Message::ProductRange),
            ("Série / variante",catalogue::series(&a.rx.material,&details.manufacturer,&details.line),&details.series,Message::ProductSeries),
        ];
        body=body.push(text("Produit commercial (facultatif)").size(theme::HEADING))
            .push(text("Suggestions du catalogue à vérifier sur l’étiquette ou la fiche fabricant. Le choix ne déduit aucun stock.").size(theme::CAPTION));
        for (label,values,value,write) in fields {
            let custom=a.rx.custom_commercial.contains(label)||(!value.is_empty()&&!values.iter().any(|v|v==value));
            let field=custom_choice(values,value,custom,"Choisir…","Précisez…",label,
                move |v|Message::CommercialChoice(label,Some(v)),write,Message::CommercialChoice(label,None));
            body=body.push(controls::labelled(label,field));
        }
    }
    let commercial_change=changed_commercial_prescription(a);
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let can_price=a.account.as_ref().is_some_and(|u|matches!(u.role,crate::auth::Role::Admin|crate::auth::Role::Secretary));
    let current_valid=current_prescription_valid(a);
    let left=administrative(a);
    let mut context=column![text("Composition de la commande").size(theme::HEADING),
        text(if a.rx.editor.is_new_order(){"Première prothèse · non enregistrée"}else{"Prothèse en cours · non enregistrée"}).size(theme::BODY),
        text("La prothèse est enregistrée avec le bouton de validation.").size(theme::CAPTION)].spacing(theme::SPACE);
    if can_price{
        let dentist=if a.rx.editor.is_new_order(){a.rx.dentist}else{a.orders.iter().find(|o|Some(o.id)==(if matches!(a.page,crate::Page::Orders|crate::Page::Dossiers){a.inspected_order}else{a.production.order})).map(|o|o.dentist_id)};
        let money=|v|crate::database::money(v,&a.money_mode);
        let estimate=crate::database::estimate(&a.catalog.catalogue,&a.catalog.prices,dentist,&a.rx.kind,&a.rx.material,&a.rx.teeth,None);
        let explicit=crate::database::parse_price(&a.rx.agreed_price);
        let saved=a.rx.editor.edit_id().and_then(|id|{
            let items=if a.page==crate::Page::Dossiers{&a.inspected_prostheses}else{&a.production.prostheses};
            items.iter().find(|p|p.id==id)
        });
        let effective=if a.rx.agreed_price.trim().is_empty(){
            if a.rx.editor.edit_id().is_some(){if commercial_change.is_some(){None}else{saved.and_then(|p|p.agreed_price)}}else{estimate.sale}
        }else{explicit};
        context=context.push(iced::widget::rule::horizontal(1)).push(text("Tarification").size(theme::HEADING));
        let source=a.catalog.catalogue.iter().find(|c|c.kind==a.rx.kind&&c.material==a.rx.material).map(|item|{
            if !item.rules.is_empty(){"Grille tarifaire"}
            else if a.catalog.prices.iter().any(|p|Some(p.dentist_id)==dentist&&p.catalogue_id==item.id){"Tarif personnalisé du dentiste"}
            else{"Tarif catalogue"}
        }).unwrap_or("Tarif non renseigné");
        context=context.push(text("Tarif prévisionnel").size(theme::CAPTION))
            .push(text(estimate.sale.map(|v|money(v)).unwrap_or_else(||"Non renseigné".into())).size(24))
            .push(text(source).size(theme::CAPTION));
        if a.rx.editor.edit_id().is_none(){
            context=context.push(controls::labelled("Prix convenu total (DA) — facultatif",controls::field("Tarif automatique si vide",&a.rx.agreed_price).on_input(Message::AgreedPrice)));
        }else if let Some(original)=commercial_change{
            if admin{
                context=context.push(text(format!("Prix précédent : {}",original.agreed_price.map(|v|money(v)).unwrap_or_else(||"Non renseigné".into()))).size(theme::CAPTION))
                    .push(text("Confirmez le nouveau prix total, même s’il reste identique.").size(theme::CAPTION))
                    .push(controls::labelled("Nouveau prix total convenu (DA)",controls::field("Prix confirmé",&a.rx.agreed_price).on_input(Message::AgreedPrice)));
            }else{context=context.push(text("Modification commerciale : validation administrateur requise.").size(theme::CAPTION));}
        }
        let total_label=if a.rx.editor.edit_id().is_some()&&commercial_change.is_none(){"Prix convenu enregistré"}else{"Prix retenu"};
        context=context.push(text(total_label).size(theme::CAPTION))
            .push(text(effective.map(|v|money(v)).unwrap_or_else(||"À confirmer".into())).size(22));
        if admin&&current_valid{
            let cost=if a.rx.editor.edit_id().is_some()&&commercial_change.is_none(){saved.and_then(|p|p.estimated_cost)}else{estimate.cost};
            if let Some(cost)=cost{context=context.push(text(format!("Coût estimé : {}",money(cost))).size(14));}
            if let Some(margin)=effective.zip(cost).and_then(|(s,c)|s.checked_sub(c)){context=context.push(text(format!("Marge brute estimée : {}",money(margin))).size(14));}
        }
        context=context.push(text("Montants par prothèse · ne constitue pas une facture.").size(theme::CAPTION));
    }
    if current_valid&&admin{
        if let Some(b)=crate::database::cost_benchmark(&a.production.cost_history,&a.rx.kind,&a.rx.material,&a.rx.teeth,None){
            let money=|v|crate::database::money(v,&a.money_mode);
            context=context.push(iced::widget::rule::horizontal(1)).push(text("Référence de coût historique").size(theme::HEADING))
                .push(text(money(b.median)).size(20))
                .push(text(format!("{} cas vérifiés · {} à {}",b.samples,money(b.low),money(b.high))).size(theme::CAPTION))
                .push(text("Aide à l’estimation de la prothèse en cours, sans modification du tarif.").size(theme::CAPTION));
        }
    }
    // The shell renders the save bar outside its scrolling body.
    let admin=container(left).style(theme::panel).padding(theme::SECTION);
    let technical=container(body).style(theme::panel).padding(theme::SECTION);
    let summary=container(context).style(theme::panel).padding(theme::SECTION);
    let panes:Element<'_,Message>=if width>=1120.0{
        row![admin.width(Length::FillPortion(2)),technical.width(Length::FillPortion(4)),summary.width(Length::FillPortion(2))].spacing(theme::SECTION).align_y(iced::Alignment::Start).into()
    }else if width>=760.0{
        row![admin.width(Length::FillPortion(2)),column![technical.width(Length::Fill),summary.width(Length::Fill)].spacing(theme::SECTION).width(Length::FillPortion(5))].spacing(theme::SECTION).align_y(iced::Alignment::Start).into()
    }else{
        column![admin.width(Length::Fill),technical.width(Length::Fill),summary.width(Length::Fill)].spacing(theme::SECTION).into()
    };
    column![header,panes].spacing(theme::SECTION).width(Length::Fill).into()
}

pub(crate) fn save_bar(a:&App)->Element<'_,Message>{
    let new_order=a.rx.editor.is_new_order();
    let started=current_prescription_started(a);
    let admin=a.account.as_ref().is_some_and(|u|u.role==crate::auth::Role::Admin);
    let price_confirmed=changed_commercial_prescription(a).is_none()||(admin&&crate::database::parse_price(&a.rx.agreed_price).is_some());
    let ready=crate::app::prescription::prescription_save_ready(a);
    let reason=if !price_confirmed{"Confirmez le prix avec un administrateur."}
        else if new_order&&a.rx.dentist.is_none(){"Sélectionnez le dentiste."}
        else if new_order&&a.rx.reference.trim().is_empty(){"Renseignez la référence."}
        else if new_order&&!crate::barcode::label_reference_valid(&a.rx.reference){"Référence incompatible avec l’étiquette. Utilisez le bouton Générer une référence."}
        else if new_order&&!reception_dates_valid(a){"Vérifiez les dates de réception et de livraison."}
        else if !ready&&!started{"Renseignez la première prothèse."}
        else if !ready{"Complétez le type, le matériau, les dents, la teinte et le prix si renseigné."}
        else{"Prêt à enregistrer."};
    let label=if new_order{"Créer la commande"}else if a.rx.editor.edit_id().is_some(){"Enregistrer"}else{"Ajouter la prothèse"};
    let save=controls::action_kind(label,"check",a.dark,ActionKind::Primary).on_press_maybe(ready.then_some(Message::SavePrescription));
    // This row is bounded by the workspace, never by a horizontal scrollable.
    // The text may wrap; the primary button always keeps its intrinsic width.
    let notice=if !a.message.is_empty()&&!matches!(a.message.as_str(),"Connecté."|"Base locale prête."){format!("{} · {}",a.message,reason)}else{reason.to_owned()};
    let actions=row![text(notice).size(theme::CAPTION).width(Length::Fill),save.width(Length::Shrink)].spacing(theme::SPACE).align_y(iced::Alignment::Center).width(Length::Fill);
    container(actions).padding([8,theme::PAGE_PADDING]).style(theme::chrome).width(Length::Fill).into()
}

fn patient_selection(a:&App)->Element<'_,Message>{
    use crate::auth::Role;
    let authorized=a.account.as_ref().is_some_and(|u|matches!(u.role,Role::Admin|Role::Secretary));
    if !a.rx.editor.is_new_order()||!authorized{return text("Référence patient : —").size(theme::CAPTION).into();}
    let mut section=column![text("Patient (facultatif)").size(theme::BODY)].spacing(5);
    if let Some(id)=a.rx.patient_id{
        let name=a.patients.iter().find(|p|p.id==id).and_then(|p|p.name.as_deref()).unwrap_or("Nom non renseigné");
        section=section.push(row![text(name).width(Length::Fill),controls::action_kind("Changer","edit",a.dark,ActionKind::Secondary).on_press(Message::ClearOrderPatient)].align_y(iced::Alignment::Center));
    }else if !a.rx.new_patient_name.is_empty(){
        section=section.push(row![text(format!("{} · créé avec la commande",a.rx.new_patient_name)).width(Length::Fill),controls::action_kind("Modifier","edit",a.dark,ActionKind::Secondary).on_press(Message::ClearOrderPatient)].align_y(iced::Alignment::Center));
    }else{
        section=section.push(controls::field("Nom ou référence patient",&a.rx.patient_search).on_input(Message::PatientSearch));
        let query=a.rx.patient_search.trim().to_lowercase();
        if !query.is_empty(){
            let candidates=a.patients.iter().filter(|p|{
                p.name.as_deref().is_some_and(|name|name.to_lowercase().contains(&query))||
                a.patient_aliases.iter().any(|alias|alias.patient_id==p.id&&alias.reference.to_lowercase().contains(&query))
            }).take(5);
            let mut count=0usize;
            for patient in candidates{
                count+=1;
                let name=patient.name.as_deref().unwrap_or("Nom non renseigné");
                let aliases=a.patient_aliases.iter().filter(|v|v.patient_id==patient.id).count();
                section=section.push(button(row![text(name).width(Length::Fill),text(format!("{aliases} référence(s)")).size(theme::CAPTION)].spacing(theme::SPACE).align_y(iced::Alignment::Center)).width(Length::Fill).style(theme::secondary).on_press(Message::SelectOrderPatient(patient.id)));
            }
            if count==0{
                section=section.push(button(text(format!("Créer « {} » avec la commande",a.rx.patient_search.trim()))).width(Length::Fill).style(theme::secondary).on_press(Message::CreateOrderPatient));
            }
        }
    }
    section=section.push(text("Une nouvelle identité est enregistrée uniquement avec la commande. La référence ci-dessous reste propre au dentiste.").size(theme::CAPTION));
    section.into()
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
    left=left.push(controls::labelled("Technicien responsable",responsible_field(a)));
    if a.rx.editor.is_new_order(){
        left=left.push(controls::labelled("Dentiste",super::components::dentist_picker(a,a.rx.dentist,Message::Dentist)))
            .push(patient_selection(a))
            .push(controls::labelled("Référence chez ce dentiste",controls::field("Code du cabinet",&a.rx.patient_ref).on_input(Message::PatientRef)))
            .push(super::date_field::field(a,crate::calendar::Target::Reception))
            .push(super::date_field::field(a,crate::calendar::Target::Order))
            .push(controls::labelled("Observations administratives",controls::field("Facultatif",&a.rx.notes).on_input(Message::Notes)))
            .push(controls::labelled("Référence de commande",row![controls::field("Référence",&a.rx.reference).on_input(Message::Reference),controls::icon_action("Générer une référence","refresh",a.dark,Some(Message::GenerateReference))].spacing(theme::SPACE)));
        left=left.push(controls::action_kind("Joindre des fichiers…","folder",a.dark,ActionKind::Secondary)
            .on_press_maybe(a.rx.file_picker.is_none().then_some(Message::PickReceptionFiles)));
        if !a.rx.staged_files.is_empty(){
            left=left.push(text("Après l’enregistrement, vérifiez le classement puis confirmez l’import.").size(theme::CAPTION));
        }
        for (i,file) in a.rx.staged_files.iter().enumerate(){
            let name=file.path.file_name().unwrap_or(file.path.as_os_str()).to_string_lossy();
            left=left.push(row![text(name.into_owned()).width(Length::Fill),
                controls::icon_action("Retirer","close",a.dark,Some(Message::RemoveReceptionFile(i)))].spacing(theme::SPACE));
        }
    }else if let Some(o)=a.orders.iter().find(|o|Some(o.id)==(if matches!(a.page,crate::Page::Orders|crate::Page::Dossiers){a.inspected_order}else{a.production.order})){
        left=left.push(text(&o.reference)).push(text(&o.dentist)).push(text(format!("Référence patient : {}",o.patient_ref))).push(text(format!("Réception : {}",crate::order_tools::display_date(&o.received)))).push(text(format!("Livraison : {}",crate::order_tools::display_date(&o.due)))).push(text("Observations administratives").size(14)).push(text(if o.notes.is_empty(){"—"}else{&o.notes}));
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
