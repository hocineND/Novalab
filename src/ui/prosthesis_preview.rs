//! Read-only schematic of a saved prescription. Not patient anatomy.
use crate::{Message,database::Prosthesis,dental_catalogue as dc};
use iced::{Element,Length,widget::{column,row,container,text,image}};
use super::theme;
const ARCHES:[[u8;16];2]=[[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28],[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38]];
fn bridge_role(role:&str)->bool{matches!(role,"Pilier de bridge"|"Intermédiaire (pontic)"|"Pilier implantaire")}
fn connects(kind:&str,a:Option<&dc::ToothUnit>,b:Option<&dc::ToothUnit>)->bool{
    matches!(kind,"Bridge"|"Bridge sur implants")&&a.is_some_and(|u|bridge_role(&u.role))&&b.is_some_and(|u|bridge_role(&u.role))
}
fn drawing(p:&Prosthesis,arch:usize)->String{
    use std::fmt::Write as _;
    let selected=dc::selected_teeth(&p.teeth);
    let mut svg=String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 640 40'>");
    for teeth in [&ARCHES[arch]]{
        let y=3;
        for (i,n) in teeth.iter().enumerate(){
            let x=i*40+4;
            if i<15&&selected.contains(n)&&selected.contains(&teeth[i+1])&&connects(&p.kind,p.details.units.get(n),p.details.units.get(&teeth[i+1])){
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
pub(crate) fn preview(p:&Prosthesis)->Element<'_,Message>{
    let selected=dc::selected_teeth(&p.teeth);
    if selected.is_empty(){return text("Aucune dent FDI renseignée — aperçu non disponible.").size(theme::CAPTION).into();}
    let mut chart=column![row![text("Droite du patient").size(theme::CAPTION).width(Length::Fill),text("Gauche du patient").size(theme::CAPTION)]].spacing(4);
    // FDI labels are native text; the diagram contains no user-generated SVG text.
    for (arch,teeth) in ARCHES.iter().enumerate(){
        let mut labels=row![].spacing(0);
        for n in teeth{labels=labels.push(container(text(n.to_string()).size(11)).center_x(Length::Fill));}
        chart=chart.push(labels).push(image(crate::raster_icons::handle(&drawing(p,arch),1280,80)).width(Length::Fill).height(44));
    }
    chart=chart.push(text("Vert : pilier · Ocre : pontique / liaison · Bleu : pilier implantaire").size(theme::CAPTION));
    for n in selected{
        let u=p.details.units.get(&n);
        let role=u.map(|v|v.role.as_str()).unwrap_or("Non précisé");
        let shade=u.filter(|v|!v.shade.is_empty()).map(|v|v.shade.as_str()).unwrap_or(&p.shade);
        chart=chart.push(text(format!("{n} — {role} · {}",if shade.is_empty(){"Teinte non précisée"}else{shade})).size(theme::CAPTION));
        if let Some(u)=u{if !u.notes.is_empty(){chart=chart.push(text(&u.notes).size(theme::CAPTION));}}
    }
    container(chart.push(text("Schéma de prescription, non anatomique. Couleurs indicatives.").size(11))).style(theme::panel).padding(theme::SPACE).width(Length::Fill).into()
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
