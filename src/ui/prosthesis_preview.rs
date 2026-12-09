//! Read-only schematic of a saved prescription. Not patient anatomy.
use crate::{Message,database::Prosthesis,dental_catalogue as dc};
use iced::{Element,Length,widget::{column,row,container,text,image}};
use super::theme;
const ARCHES:[[u8;16];2]=[[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28],[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38]];
fn bridge_role(role:&str)->bool{matches!(role,"Pilier de bridge"|"Intermédiaire (pontic)"|"Pilier implantaire")}
fn connects(kind:&str,a:Option<&dc::ToothUnit>,b:Option<&dc::ToothUnit>)->bool{
    matches!(kind,"Bridge"|"Bridge sur implants")&&a.is_some_and(|u|bridge_role(&u.role))&&b.is_some_and(|u|bridge_role(&u.role))
}
fn drawing(p:&Prosthesis,teeth:&[u8],selected:&std::collections::BTreeSet<u8>)->String{
    use std::fmt::Write as _;
    let mut svg=format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} 40'>",teeth.len()*40);
    {
        let y=3;
        for (i,n) in teeth.iter().enumerate(){
            let x=i*40+4;
            if i+1<teeth.len()&&selected.contains(n)&&selected.contains(&teeth[i+1])&&connects(&p.kind,p.details.units.get(n),p.details.units.get(&teeth[i+1])){
                let _=write!(svg,"<rect x='{}' y='{}' width='16' height='8' rx='2' fill='#b08b45'/>",x+27,y+17);
            }
        }
        for (i,n) in teeth.iter().enumerate(){
            let x=i*40+4;let active=selected.contains(n);
            let unit=p.details.units.get(n);
            let role=unit.map(|u|u.role.as_str()).unwrap_or("");
            let shade=unit.filter(|u|!u.shade.is_empty()).map(|u|u.shade.as_str()).unwrap_or(&p.shade);
            let [r,g,b]=dc::color(shade);
            let fill=if active{if dc::CLASSICAL.contains(&shade){format!("#{r:02x}{g:02x}{b:02x}")}else{"#e6d9bb".into()}}else{"#a3abb4".into()};
            let stroke=if !active{"#77818c"}else{match role{"Pilier de bridge"=>"#16796c","Intermédiaire (pontic)"=>"#b08b45","Pilier implantaire"=>"#546ac0",_=>"#596875"}};
            // Crown shape varies by FDI tooth group. No roots are inferred.
            let shape=match n%10{1|2=>"M5 6 Q16 1 27 6 L28 26 Q16 33 4 26 Z",3=>"M4 13 L16 2 L28 13 L26 27 Q16 31 6 27 Z",_=>"M3 8 Q8 2 16 6 Q24 2 29 8 L29 25 Q22 32 16 29 Q8 32 3 25 Z"};
            let _=write!(svg,"<g transform='translate({x} {y})' opacity='{}'><path d='{shape}' fill='{fill}' stroke='{stroke}' stroke-width='{}'/></g>",if active{1.0}else{0.35},if active{2.5}else{1.0});
        }
    }
    svg.push_str("</svg>");svg
}
fn selected_span<'a>(arch:&'a [u8],selected:&std::collections::BTreeSet<u8>)->Option<&'a [u8]>{
    let first=arch.iter().position(|n|selected.contains(n))?;
    let last=arch.iter().rposition(|n|selected.contains(n))?;
    Some(&arch[first..=last])
}
pub(crate) fn position(p:&Prosthesis)->Element<'_,Message>{
    let selected=dc::selected_teeth(&p.teeth);
    if selected.is_empty(){return text("Aucune dent FDI renseignée — aperçu non disponible.").size(theme::CAPTION).into();}
    let mut chart=column![text("Position FDI").size(theme::BODY),row![text("Droite").size(11).width(Length::Fill),text("Gauche").size(11)].width(415)].spacing(4).width(415);
    // Each number and its icon share a single fixed-width cell.
    for (arch,teeth) in ARCHES.iter().enumerate(){
        let mut cells=row![].spacing(1);
        for n in teeth{
            let active=selected.contains(n);
            let tile=column![text(n.to_string()).size(10),image(crate::raster_icons::tooth(*n,active,arch==1)).width(19).height(23)].spacing(1).align_x(iced::Alignment::Center);
            cells=cells.push(container(tile).center_x(25).padding([2,0]).style(move|t|if active{theme::status_surface(t,theme::Tone::Success)}else{iced::widget::container::Style::default()}));
        }
        chart=chart.push(cells);
    }
    container(chart).style(theme::panel).padding(theme::SPACE).width(Length::Shrink).into()
}
pub(crate) fn preview(p:&Prosthesis)->Element<'_,Message>{
    let selected=dc::selected_teeth(&p.teeth);
    if selected.is_empty(){return text("Aucune dent FDI renseignée — aperçu non disponible.").size(theme::CAPTION).into();}
    let mut chart=column![text("1 · Position FDI").size(theme::BODY),row![text("Droite").size(11).width(Length::Fill),text("Gauche").size(11)].width(415)].spacing(4).width(Length::Shrink);
    // Each number and its icon share a single fixed-width cell.
    for (arch,teeth) in ARCHES.iter().enumerate(){
        let mut cells=row![].spacing(1);
        for n in teeth{
            let active=selected.contains(n);
            let tile=column![text(n.to_string()).size(10),image(crate::raster_icons::tooth(*n,active,arch==1)).width(19).height(23)].spacing(1).align_x(iced::Alignment::Center);
            cells=cells.push(container(tile).center_x(25).padding([2,0]).style(move|t|if active{theme::status_surface(t,theme::Tone::Success)}else{iced::widget::container::Style::default()}));
        }
        chart=chart.push(cells);
    }
    chart=chart.push(iced::widget::horizontal_rule(1)).push(text("2 · Aperçu de la restauration").size(theme::BODY));
    // Draw only the affected span, preserving holes in the prescription.
    // Label cells and image use the same fixed width and aspect ratio.
    for (arch,teeth) in ARCHES.iter().enumerate(){
        if let Some(span)=selected_span(teeth,&selected){
            chart=chart.push(text(if arch==0{"Maxillaire"}else{"Mandibule"}).size(11));
            // Split unusually long spans for a compact panel; never imply a connection across rows.
            for part in span.chunks(16){
                let width=part.len() as u32*25;
                let mut labels=row![].spacing(0);
                for n in part{labels=labels.push(container(text(n.to_string()).size(10)).center_x(25));}
                chart=chart.push(labels).push(image(crate::raster_icons::handle(&drawing(p,part,&selected),part.len() as u32*80,80)).width(width as f32).height(25));
            }
        }
    }
    let has_roles=selected.iter().any(|n|p.details.units.get(n).is_some_and(|u|bridge_role(&u.role)));
    if has_roles{chart=chart.push(text("Vert : pilier · Ocre : pontique · Bleu : pilier implantaire").size(11));}
    if matches!(p.kind.as_str(),"Bridge"|"Bridge sur implants")&&!has_roles{
        chart=chart.push(text("Rôles non renseignés : liaisons non représentées.").size(11));
    }
    for n in &selected{
        if let Some(u)=p.details.units.get(n){
            if u.role!="Non précisé"||!u.shade.is_empty()||!u.notes.is_empty(){
                chart=chart.push(text(format!("{n} — {}{}{}",u.role,if u.shade.is_empty(){String::new()}else{format!(" · {}",u.shade)},if u.notes.is_empty(){String::new()}else{format!(" · {}",u.notes)})).size(theme::CAPTION));
            }
        }
    }
    container(chart.push(text("Schéma indicatif, non anatomique.").size(11))).style(theme::panel).padding(theme::SPACE).width(Length::Shrink).into()
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn explicit_connections_only(){
        let a=dc::ToothUnit{role:"Pilier de bridge".into(),..Default::default()};
        let b=dc::ToothUnit{role:"Intermédiaire (pontic)".into(),..Default::default()};
        assert!(connects("Bridge",Some(&a),Some(&b)));
        assert!(!connects("Couronne",Some(&a),Some(&b)));
        assert!(!connects("Bridge",Some(&a),None));
    }
}
