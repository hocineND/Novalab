//! Code 128-B order identifiers and vector PDF labels. No patient data.
use std::{path::{Path,PathBuf},io::Write};
use std::fmt::Write as _;
const PATTERNS:[&str;107]=[
"212222","222122","222221","121223","121322","131222","122213","122312","132212","221213","221312","231212","112232","122132","122231","113222","123122","123221","223211","221132","221231","213212","223112","312131","311222","321122","321221","312212","322112","322211","212123","212321","232121","111323","131123","131321","112313","132113","132311","211313","231113","231311","112133","112331","132131","113123","113321","133121","313121","211331","231131","213113","213311","213131","311123","311321","331121","312113","312311","332111","314111","221411","431111","111224","111422","121124","121421","141122","141221","112214","112412","122114","122411","142112","142211","241211","221114","413111","241112","134111","111242","121142","121241","114212","124112","124211","411212","421112","421211","212141","214121","412121","111143","111341","131141","114113","114311","411113","411311","113141","114131","311141","411131","211412","211214","211232","2331112"];
pub fn symbols(s:&str)->Result<Vec<usize>,String>{
    if s.is_empty()||s.len()>40||!s.bytes().all(|b|(32..=126).contains(&b)){return Err("Référence non compatible Code 128 (1 à 40 caractères ASCII).".into());}
    let mut result=vec![104];let mut sum=104;
    for (i,b) in s.bytes().enumerate(){let n=(b-32) as usize;result.push(n);sum+=(i+1)*n;}
    result.push(sum%103);result.push(106);Ok(result)
}
fn stream(reference:&str)->Result<String,String>{
    let symbols=symbols(reference)?;
    let modules:usize=symbols.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
    let width=226.77;let height=99.21;let module=((width-12.0)/(modules+20) as f64).min(1.42);
    if module<0.70866{return Err("Référence trop longue pour une étiquette 80 × 35 mm.".into());}
    let x0=36.0;let y0=700.0;let mut s=String::new();
    writeln!(s,"0 G 0.3 w {x0} {y0} {width} {height} re S").unwrap();
    let mut x=x0+(width-(modules+20) as f64*module)/2.0+10.0*module;
    s.push_str("0 g\n");
    for i in symbols{for (j,b) in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(s,"{x:.4} {:.4} {w:.4} 41 re f",y0+27.0).unwrap();}x+=w;}}
    let literal=reference.bytes().map(|b|format!("\\{b:03o}")).collect::<String>();
    writeln!(s,"BT /F1 11 Tf 1 0 0 1 {} {} Tm (NOVALAB) Tj ET",x0+8.0,y0+82.0).unwrap();
    writeln!(s,"BT /F1 8 Tf 1 0 0 1 {} {} Tm ({literal}) Tj ET",x0+8.0,y0+12.0).unwrap();Ok(s)
}
pub fn pdf(reference:&str)->Result<Vec<u8>,String>{
    let content=stream(reference)?;
    let objects=vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.28 841.89] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{}endstream",content.len(),content)
    ];
    let mut out=b"%PDF-1.4\n".to_vec();let mut offsets=vec![];
    for (i,obj) in objects.iter().enumerate(){offsets.push(out.len());writeln!(&mut out,"{} 0 obj\n{}\nendobj",i+1,obj).unwrap();}
    let start=out.len();write!(&mut out,"xref\n0 6\n0000000000 65535 f \n").unwrap();
    for offset in offsets{writeln!(&mut out,"{offset:010} 00000 n ").unwrap();}
    write!(&mut out,"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").unwrap();Ok(out)
}
pub fn export(db:&Path,id:i64,reference:&str)->Result<PathBuf,String>{
    let bytes=pdf(reference)?;
    let dir=crate::case_files::ensure(db,id,reference)?.join("07_Livraison");
    for n in 0..10000{let p=dir.join(format!("Etiquette-{id}-{n}.pdf"));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de copies d’étiquette.".into())
}
#[cfg(test)]mod tests{use super::*;#[test]fn known_code128(){assert_eq!(symbols("AB").unwrap(),vec![104,33,34,102,106]);assert!(symbols("é").is_err());for (i,p) in PATTERNS.iter().enumerate(){assert_eq!(p.bytes().map(|b|(b-b'0') as usize).sum::<usize>(),if i==106{13}else{11});}assert!(pdf("NOV-2026-000001").unwrap().starts_with(b"%PDF-1.4"));}}

const CARD_W:i32=269;
const CARD_H:i32=207;
fn field(out:&mut String,x:i32,y:&mut i32,label:&str,value:&str,limit:usize,lines:usize,bold:bool)->Result<(),String>{
    let value=value.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars:Vec<char>=format!("{label}{}",if value.is_empty(){"—"}else{&value}).chars().collect();
    let clipped=chars.len()>limit*lines;
    let mut visible:Vec<char>=chars.into_iter().take(limit*lines).collect();
    if clipped{
        let suffix:Vec<char>="... (voir bon)".chars().collect();
        visible.truncate(limit*lines-suffix.len());visible.extend(suffix);
    }
    for part in visible.chunks(limit){
        let s:String=part.iter().collect();
        crate::invoice_pdf::line(out,x,*y,9,bold,&s).map_err(|e|e.to_string())?;
        *y-=11;
    }
    Ok(())
}
fn compact_barcode(out:&mut String,reference:&str,x:i32,y:i32)->Result<(),String>{
    let symbols=match symbols(reference){Ok(s)=>s,Err(_)=>return crate::invoice_pdf::line(out,x+8,y+7,9,false,"Code-barres indisponible").map_err(|e|e.to_string())};
    let modules:usize=symbols.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
    let module=((CARD_W as f64-16.)/(modules+20) as f64).min(1.42);
    if module<0.70866{return crate::invoice_pdf::line(out,x+8,y+7,9,false,"Code-barres indisponible").map_err(|e|e.to_string());}
    let mut pos=x as f64+(CARD_W as f64-(modules+20) as f64*module)/2.+10.*module;
    for i in symbols{for (j,b) in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(out,"{pos:.4} {y} {w:.4} 21 re f").unwrap();}pos+=w;}}
    Ok(())
}
fn navette_card(out:&mut String,o:&crate::database::Order,p:Option<&crate::database::Prosthesis>,x:i32,y:i32)->Result<(),String>{
    use crate::invoice_pdf::line;
    let emit=|out:&mut String,x,y,size,bold,s:&str|line(out,x,y,size,bold,s).map_err(|e|e.to_string());
    writeln!(out,"0 G 0.6 w {x} {y} {CARD_W} {CARD_H} re S 0 g").unwrap();
    let top=y+CARD_H;
    emit(out,x+8,top-12,9,true,"NOVALAB / FICHE NAVETTE")?;
    if let Some(p)=p{emit(out,x+190,top-12,9,true,&format!("P{}",p.id))?;}
    // Reference is never silently shortened; size permits a second line.
    let reference:Vec<char>=o.reference.chars().collect();
    if reference.len()>56{return Err("Référence trop longue pour la fiche navette.".into());}
    for (i,part) in reference.chunks(28).enumerate(){emit(out,x+8,top-25-i as i32*11,10,true,&part.iter().collect::<String>())?;}
    let date=|s:&str|if s.is_empty(){"Non définie".into()}else{crate::order_tools::display_date(s)};
    emit(out,x+8,top-49,8,true,"RÉCEPTION")?;
    emit(out,x+139,top-49,8,true,"LIVRAISON PRÉVUE")?;
    emit(out,x+8,top-62,12,true,&date(&o.received))?;
    emit(out,x+139,top-62,12,true,&date(&o.due))?;
    writeln!(out,"0.35 w {} {} m {} {} l S",x+8,top-68,x+CARD_W-8,top-68).unwrap();
    let mut cursor=top-79;
    field(out,x+8,&mut cursor,"Dr : ",&o.dentist,28,1,false)?;
    field(out,x+8,&mut cursor,"Patient : ",&o.patient_ref,28,1,false)?;
    if let Some(p)=p{
        field(out,x+8,&mut cursor,"",&format!("{} / {}",p.kind,p.material),28,2,true)?;
        let config=crate::dental_catalogue::tooth_configuration(&p.teeth);
        let arch=config.map(|c|c.arch()).unwrap_or("Arcade non précisée");
        field(out,x+8,&mut cursor,"",&format!("{arch} | FDI {} | {}",p.teeth,p.shade),28,2,false)?;
        field(out,x+8,&mut cursor,"Rem. : ",&p.details.instructions,28,2,false)?;
    }else{
        field(out,x+8,&mut cursor,"","Prescription à compléter",28,1,true)?;
        field(out,x+8,&mut cursor,"Rem. : ",&o.notes,28,2,false)?;
    }
    if cursor<y+30{return Err("Fiche trop longue.".into());}
    // Reference barcode remains the existing order scanner format; P-ID is printed separately.
    compact_barcode(out,&o.reference,x,y+5)?;
    Ok(())
}
pub fn navette_pdf(o:&crate::database::Order,items:&[crate::database::Prosthesis])->Result<Vec<u8>,String>{
    let count=items.len().max(1);let mut pages=Vec::new();
    for index in 0..count{
        if index%6==0{pages.push(String::new());}
        let pos=index%6;
        navette_card(pages.last_mut().unwrap(),o,items.get(index),23+(pos%2) as i32*280,842-26-CARD_H-(pos/2) as i32*(CARD_H+10))?;
    }
    crate::invoice_pdf::encode_pages(pages).map_err(|e|e.to_string())
}
pub fn export_navette(db:&Path,o:&crate::database::Order,items:&[crate::database::Prosthesis])->Result<PathBuf,String>{
    let bytes=navette_pdf(o,items)?;
    let dir=crate::case_files::ensure(db,o.id,&o.reference)?.join("01_Prescription");
    for n in 0..10000{let p=dir.join(format!("Fiche-navette-{}-{n}.pdf",o.id));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de copies de fiche navette.".into())
}

#[derive(Debug,Clone)]
struct TicketLine{value:String,size:i32,bold:bool}
fn ticket_lines(o:&crate::database::Order,p:Option<&crate::database::Prosthesis>,width:u16)->Vec<TicketLine>{
    let mut lines=Vec::new();
    let mut add=|value:&str,size:i32,bold:bool|{
        // Conservative maximum glyph width, no clipping or omitted technical instructions.
        let usable=if width==58{130}else{192};
        let limit=(usable/size).max(1) as usize;
        let clean=value.split_whitespace().collect::<Vec<_>>().join(" ");
        let chars:Vec<char>=clean.chars().collect();
        if chars.is_empty(){return;}
        for chunk in chars.chunks(limit){lines.push(TicketLine{value:chunk.iter().collect(),size,bold});}
    };
    add("NOVALAB / FICHE NAVETTE",8,true);
    add(&o.reference,14,true);
    if let Some(p)=p{add(&format!("Prothèse P{}",p.id),10,true);}
    let date=|s:&str|if s.is_empty(){"Non définie".into()}else{crate::order_tools::display_date(s)};
    add("RÉCEPTION",8,true);add(&date(&o.received),12,true);
    add("LIVRAISON PRÉVUE",8,true);add(&date(&o.due),12,true);
    add(&format!("Dr : {}",o.dentist),9,false);
    if !o.patient_ref.is_empty(){add(&format!("Patient : {}",o.patient_ref),9,false);}
    if let Some(p)=p{
        add(&format!("{} / {}",p.kind,p.material),10,true);
        let arch=crate::dental_catalogue::tooth_configuration(&p.teeth).map(|c|c.arch()).unwrap_or("Arcade non précisée");
        add(arch,10,true);add(&format!("FDI : {}",p.teeth),9,false);
        add(&format!("Teinte : {} {}",p.details.shade_system,p.shade),9,true);
        if !p.details.instructions.is_empty(){add(&format!("Rem. : {}",p.details.instructions),9,false);}
        for (n,u) in &p.details.units{
            if !u.shade.is_empty()||!u.notes.is_empty()||(!u.role.is_empty()&&u.role!="Non précisé"){
                add(&format!("{n} : {} {} {}",u.role,u.shade,u.notes),9,false);
            }
        }
    }else{add("Prescription à compléter",10,true);}
    if !o.notes.is_empty(){add(&format!("Obs. commande : {}",o.notes),9,false);}
    lines
}
pub fn thermal_pdf(o:&crate::database::Order,items:&[crate::database::Prosthesis],width:u16)->Result<Vec<u8>,String>{
    if !matches!(width,58|80){return Err("Largeur thermique invalide.".into());}
    let page_w=(f64::from(width)*72./25.4).round() as i32;
    let margin=17;
    let mut pages=Vec::new();
    for i in 0..items.len().max(1){
        let lines=ticket_lines(o,items.get(i),width);
        let height=lines.iter().map(|l|l.size+3).sum::<i32>()+57;
        if height>2800{return Err("Ticket trop long pour le rouleau ; utilisez le bon de travail PDF.".into());}
        let mut out=String::from("0 g\n");let mut y=height-13;
        for l in lines{crate::invoice_pdf::line(&mut out,margin,y,l.size,l.bold,&l.value).map_err(|e|e.to_string())?;y-=l.size+3;}
        let barcode=symbols(&o.reference).ok().and_then(|s|{
            let modules:usize=s.iter().map(|&i|PATTERNS[i].bytes().map(|b|(b-b'0') as usize).sum::<usize>()).sum();
            let module=((page_w-2*margin) as f64/(modules+20) as f64).min(1.42);
            (module>=0.70866).then_some((s,modules,module))
        });
        if let Some((symbols,modules,module))=barcode{
            let mut x=(page_w as f64-(modules+20) as f64*module)/2.+10.*module;
            for i in symbols{for(j,b)in PATTERNS[i].bytes().enumerate(){let w=(b-b'0') as f64*module;if j%2==0{writeln!(out,"{x:.4} 14 {w:.4} 24 re f").unwrap();}x+=w;}}
        }else{crate::invoice_pdf::line(&mut out,margin,22,8,false,"Scanner indisponible").map_err(|e|e.to_string())?;}
        pages.push((page_w,height,out));
    }
    crate::invoice_pdf::encode_sized_pages(pages).map_err(|e|e.to_string())
}
pub fn export_thermal(db:&Path,o:&crate::database::Order,items:&[crate::database::Prosthesis],width:u16)->Result<PathBuf,String>{
    let bytes=thermal_pdf(o,items,width)?;
    let dir=crate::case_files::ensure(db,o.id,&o.reference)?.join("01_Prescription");
    for n in 0..10000{let p=dir.join(format!("Ticket-{}-{width}mm-{n}.pdf",o.id));match std::fs::OpenOptions::new().write(true).create_new(true).open(&p){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&p);return Err(e.to_string());}return Ok(p);},
        Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e.to_string())
    }}
    Err("Trop de tickets.".into())
}
#[cfg(test)]mod thermal_tests{
    use super::*;
    #[test]fn roll_geometry_and_dates(){
        let o=crate::database::Order{id:42,reference:"CMD-0042".into(),dentist:"Dr Exemple".into(),dentist_id:1,received:"2026-12-09".into(),due:"2026-12-16".into(),notes:"".into(),patient_ref:"PAT-012".into(),status:"empty".into(),overdue:false,today:false,total:0,delivered:0};
        for (width,points) in [(58,164),(80,227)]{
            let lines=ticket_lines(&o,None,width);
            assert!(lines.iter().any(|l|l.value=="09/12/2026"));
            assert!(lines.iter().any(|l|l.value=="16/12/2026"));
            let bytes=thermal_pdf(&o,&[],width).unwrap();
            assert!(String::from_utf8_lossy(&bytes).contains(&format!("/MediaBox [0 0 {points} ")));
        }
        assert!(thermal_pdf(&o,&[],60).is_err());
    }
}
