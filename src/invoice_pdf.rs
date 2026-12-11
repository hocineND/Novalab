//! Native A4 invoice renderer; standard PDF Type 1 fonts.
use crate::database::{money, Invoice, InvoiceDetail};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn literal(s: &str) -> io::Result<String> {
    let mut out=String::from("(");
    for c in s.chars() {
        let n=match c {
            '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => c as u32,
            '\u{0152}'=>140, '\u{0153}'=>156, '\u{0178}'=>159,
            '\u{2019}'=>146, '\u{2018}'=>145, '\u{2013}'=>150, '\u{2014}'=>151,
            '\u{2022}'=>149, '\u{202f}'=>32, '\n'|'\r'|'\t'=>32,
            _=>return Err(io::Error::new(io::ErrorKind::InvalidInput,format!("Caractère non pris en charge dans le PDF : U+{:04X}",c as u32))),
        };
        use std::fmt::Write as _;
        write!(&mut out,"\\{:03o}",n).unwrap();
    }
    out.push(')');
    Ok(out)
}
pub(crate) fn line(out:&mut String,x:i32,y:i32,size:i32,bold:bool,s:&str)->io::Result<()> {
    use std::fmt::Write as _;
    writeln!(out,"BT /F{} {} Tf 1 0 0 1 {} {} Tm {} Tj ET",if bold{2}else{1},size,x,y,literal(s)?).unwrap();
    Ok(())
}
fn wrap(s:&str,limit:usize)->Vec<String>{
    let chars:Vec<char>=s.chars().collect();
    if chars.is_empty(){return vec![String::new()];}
    chars.chunks(limit).map(|p|p.iter().collect()).collect()
}
fn header(invoice:&Invoice,doc:&crate::database::InvoiceDocument,page:usize)->io::Result<(String,i32)>{
    let mut s=String::from("0.12 0.19 0.29 rg 0 744 595 98 re f\n1 1 1 rg\n");
    line(&mut s,42,807,24,true,"NOVALAB")?;
    line(&mut s,42,785,10,false,"Laboratoire de prothèses dentaires")?;
    line(&mut s,420,807,20,true,"FACTURE")?;
    s.push_str("0.08 0.53 0.52 rg 0 738 595 6 re f\n0.12 0.19 0.29 rg\n");
    let mut y=717;
    for field in [&doc.issuer.name,&doc.issuer.address,&doc.issuer.contact,&doc.issuer.legal]{
        if !field.is_empty(){for part in wrap(field,76){line(&mut s,42,y,9,false,&part)?;y-=12;}}
    }
    if doc.issuer.name.is_empty()||doc.issuer.legal.is_empty(){
        line(&mut s,42,y,9,true,"Document provisoire - identité fiscale à compléter")?;y-=14;
    }
    for field in [format!("N° : {}   |   Date : {}",invoice.number,invoice.date),format!("Client : {}",invoice.client),format!("Cabinet : {}",doc.practice),format!("Contact : {}",doc.contact),format!("Commande : {}",invoice.reference)]{
        for part in wrap(&field,76){line(&mut s,42,y,10,false,&part)?;y-=13;}
    }
    if y<390{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Coordonnées trop longues pour la facture."));}
    line(&mut s,42,35,9,false,&format!("Novalab | Facture {} | Page {page}",invoice.number))?;
    Ok((s,y-22))
}
fn table_head(s:&mut String,y:i32,gross:bool)->io::Result<()>{
    use std::fmt::Write as _;
    writeln!(s,"0.08 0.42 0.43 rg 42 {} 511 24 re f\n1 1 1 rg",y-6).unwrap();
    line(s,48,y+2,10,true,"Désignation / FDI")?;
    line(s,305,y+2,9,true,"Qté")?;
    line(s,350,y+2,9,true,"Prix unitaire")?;
    line(s,465,y+2,9,true,if gross{"Montant brut"}else{"Montant net"})?;
    s.push_str("0.12 0.19 0.29 rg\n");Ok(())
}
pub fn render(invoice:&Invoice,items:&[InvoiceDetail])->io::Result<Vec<u8>>{
    let doc=crate::database::InvoiceDocument{lines:items.iter().map(|l|crate::database::DocumentLine{description:l.description.clone(),fdi:String::new(),quantity:None,unit_price:None,gross:Some(l.amount),net:l.amount}).collect(),..Default::default()};
    render_document(invoice,&doc)
}
pub fn render_document(invoice:&Invoice,doc:&crate::database::InvoiceDocument)->io::Result<Vec<u8>>{
    use std::fmt::Write as _;
    let gross=doc.lines.iter().all(|l|l.gross.is_some());
    let sum=doc.lines.iter().try_fold(0i64,|acc,l|acc.checked_add(l.net));
    if sum!=Some(invoice.total)||doc.discount<0||invoice.paid<0||invoice.paid>invoice.total{return Err(io::Error::new(io::ErrorKind::InvalidData,"Montants incohérents dans la facture."));}
    let subtotal=invoice.total.checked_add(doc.discount).ok_or_else(||io::Error::new(io::ErrorKind::InvalidData,"Total hors limites"))?;
    if gross&&doc.lines.iter().try_fold(0i64,|acc,l|acc.checked_add(l.gross?))!=Some(subtotal){return Err(io::Error::new(io::ErrorKind::InvalidData,"Sous-total incohérent."));}
    let (page,top)=header(invoice,doc,1)?;
    let mut pages=vec![page];
    table_head(pages.last_mut().unwrap(),top,gross)?;
    let mut y=top-29;
    for (index,item) in doc.lines.iter().enumerate(){
        let wrapped=wrap(&item.description,43);
        for (i,part) in wrapped.iter().enumerate(){
            if y<76{
                let (page,next_top)=header(invoice,doc,pages.len()+1)?;
                pages.push(page);table_head(pages.last_mut().unwrap(),next_top,gross)?;y=next_top-29;
            }
            let s=pages.last_mut().unwrap();
            if index%2==1{writeln!(s,"0.95 0.97 0.97 rg 42 {} 511 18 re f 0.12 0.19 0.29 rg",y-6).unwrap();}
            line(s,48,y,9,false,part)?;
            if i==0{
                line(s,305,y,9,false,&item.quantity.map(|v|v.to_string()).unwrap_or_else(||"-".into()))?;
                if let Some(v)=item.unit_price{line(s,350,y,8,false,&money(v,"dzd"))?;}
                line(s,455,y,8,false,&money(if gross{item.gross.unwrap_or(item.net)}else{item.net},"dzd"))?;
            }
            y-=18;
        }
        y-=4;
    }
    if y<222{let (page,next_top)=header(invoice,doc,pages.len()+1)?;pages.push(page);y=next_top;}
    let s=pages.last_mut().unwrap();
    writeln!(s,"0.75 0.80 0.83 RG 42 {y} m 553 {y} l S").unwrap();
    for (label,value) in [("Sous-total brut",subtotal),("Remise",doc.discount)]{
        y-=19;line(s,240,y,10,false,label)?;line(s,435,y,10,true,&money(value,"dzd"))?;
    }
    y-=23;
    writeln!(s,"0.08 0.42 0.43 rg 42 {} 511 25 re f 1 1 1 rg",y-7).unwrap();
    line(s,52,y,12,true,"TOTAL NET FACTURE")?;line(s,420,y,11,true,&money(invoice.total,"dzd"))?;
    s.push_str("0.12 0.19 0.29 rg\n");
    for (label,value) in [("Versements sur cette facture",invoice.paid),("Reste sur cette facture",invoice.total-invoice.paid)]{
        y-=20;line(s,240,y,10,false,label)?;line(s,435,y,10,true,&money(value,"dzd"))?;
    }
    y-=22;
    if let Some(prior)=doc.prior{line(s,42,y,9,false,&format!("Ancien solde à l'émission : {}",money(prior,"dzd")))?;}
    else{line(s,42,y,9,false,"Ancien solde à l'émission : non enregistré")?;}
    line(s,42,y-14,9,false,"Ancien solde historique, non ajouté au total de cette facture.")?;
    line(s,42,y-28,9,false,"Consulter le compte client pour le solde global actuel.")?;
    encode_pages(pages)
}
pub(crate) fn encode_pages(pages:Vec<String>)->io::Result<Vec<u8>>{
    encode_sized_pages(pages.into_iter().map(|s|(595,842,s)).collect())
}
pub(crate) fn encode_sized_pages(pages:Vec<(i32,i32,String)>)->io::Result<Vec<u8>>{
    let mut objects=vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec()
    ];
    let mut kids=Vec::new();
    for (width,height,stream) in pages {
        let pid=objects.len()+1;let sid=pid+1;
        kids.push(format!("{pid} 0 R"));
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {sid} 0 R >>").into_bytes());
        let mut bytes=format!("<< /Length {} >>\nstream\n",stream.len()).into_bytes();
        bytes.extend_from_slice(stream.as_bytes());
        bytes.extend_from_slice(b"endstream");
        objects.push(bytes);
    }
    objects[1]=format!("<< /Type /Pages /Count {} /Kids [{}] >>",kids.len(),kids.join(" ")).into_bytes();
    let mut doc=b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets=vec![0];
    for (i,obj) in objects.iter().enumerate(){
        offsets.push(doc.len());
        writeln!(&mut doc,"{} 0 obj",i+1)?;
        doc.extend_from_slice(obj);doc.extend_from_slice(b"\nendobj\n");
    }
    let start=doc.len();
    write!(&mut doc,"xref\n0 {}\n0000000000 65535 f \n",offsets.len())?;
    for off in offsets.iter().skip(1){writeln!(&mut doc,"{off:010} 00000 n ")?;}
    write!(&mut doc,"trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",offsets.len())?;
    Ok(doc)
}
pub fn export(dir:&Path,invoice:&Invoice,doc:&crate::database::InvoiceDocument)->io::Result<PathBuf>{
    let bytes=render_document(invoice,doc)?;
    std::fs::create_dir_all(dir)?;
    // Numeric ID prevents path traversal; create_new prevents silent overwrite.
    for suffix in 0..10000 {
        let path=dir.join(if suffix==0{format!("Facture-{}.pdf",invoice.id)}else{format!("Facture-{}-{}.pdf",invoice.id,suffix)});
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
            Ok(mut f)=>{
                if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&path);return Err(e);}
                return Ok(path);
            },
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>return Err(e)
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Trop de copies de cette facture"))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn invoice()->Invoice{Invoice{id:1,order_id:2,number:"FA-(1)".into(),client:"Dr André".into(),reference:"CMD-1".into(),date:"2026-01-01".into(),total:12000,paid:0}}
    #[test]fn pdf_structure_and_pagination(){
        let mut i=invoice();i.total=480000;
        let items=vec![InvoiceDetail{description:"Couronne céramique (21)".into(),amount:12000};40];
        let bytes=render(&i,&items).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let s=String::from_utf8_lossy(&bytes);
        assert!(!s.contains("/Count 1 /Kids"));
        let pos=s.rfind("startxref\n").unwrap()+10;
        let xref:usize=s[pos..].lines().next().unwrap().parse().unwrap();
        // Header contains non-UTF8 marker: check actual byte offset.
        assert_eq!(&bytes[xref..xref+4],b"xref");
        assert!(literal("سلام").is_err());
        i.total-=1;assert!(render(&i,&items).is_err());
    }
}

pub fn export_work_order(dir:&Path,o:&crate::database::Order,items:&[crate::database::Prosthesis])->io::Result<PathBuf>{
    let mut pages=Vec::new();let mut y=0;
    let mut rows=vec![
        format!("Commande : {}",o.reference),format!("Dentiste : {}",o.dentist),format!("Référence patient : {}",o.patient_ref),
        format!("Réception : {}   Livraison : {}",crate::order_tools::display_date(&o.received),crate::order_tools::display_date(&o.due)),
        format!("Observations : {}",o.notes),String::new()];
    let mut total=Some(0i64);
    for (i,p) in items.iter().enumerate(){
        rows.push(format!("{}. {} / {} / Dents : {}",i+1,p.kind,p.material,crate::dental_catalogue::format_fdi(&p.teeth)));
        rows.push(format!("Teinte : {} {} | {}",p.details.shade_system,p.shade,p.details.method));
        rows.push(format!("Instructions : {}",p.details.instructions));
        rows.push(format!("Prix convenu : {}",p.agreed_price.map(|v|money(v,"dzd")).unwrap_or_else(||"Non renseigné".into())));
        total=total.zip(p.agreed_price).and_then(|(a,b)|a.checked_add(b));rows.push(String::new());
    }
    rows.push(format!("Total convenu : {}",total.map(|n|money(n,"dzd")).unwrap_or_else(||"Incomplet".into())));
    for row in rows{for part in wrap(&row,75){
        if y<65{let mut page=String::new();line(&mut page,42,795,25,true,"NOVALAB")?;line(&mut page,42,760,19,true,"BON DE TRAVAIL")?;line(&mut page,42,735,11,false,"Document interne - ne constitue pas une facture")?;line(&mut page,42,35,9,false,&format!("Page {}",pages.len()+1))?;pages.push(page);y=700;}
        line(pages.last_mut().unwrap(),42,y,10,false,&part)?;y-=18;
    }}
    let bytes=encode_pages(pages)?;std::fs::create_dir_all(dir)?;
    for n in 0..10000{let path=dir.join(format!("Bon-de-travail-{}-{}.pdf",o.id,n));match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
        Ok(mut f)=>{if let Err(e)=f.write_all(&bytes).and_then(|_|f.sync_all()){drop(f);let _=std::fs::remove_file(&path);return Err(e);}return Ok(path);},
        Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e),
    }}
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Trop de bons de travail"))
}

// Reuse an identical immutable invoice export when the preview follows row selection.
// A changed document gets a new file, never overwriting an earlier export.
pub(crate) fn preview_export(dir:&Path,invoice:&Invoice,doc:&crate::database::InvoiceDocument)->io::Result<PathBuf>{
    let bytes=render_document(invoice,doc)?;
    std::fs::create_dir_all(dir)?;
    for suffix in 0..10000{
        let path=dir.join(if suffix==0{format!("Facture-{}.pdf",invoice.id)}else{format!("Facture-{}-{}.pdf",invoice.id,suffix)});
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
            Ok(mut file)=>{
                if let Err(e)=file.write_all(&bytes).and_then(|_|file.sync_all()){drop(file);let _=std::fs::remove_file(&path);return Err(e);}
                return Ok(path);
            },
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>{
                if std::fs::symlink_metadata(&path).is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink()&&m.len()==bytes.len() as u64)&&std::fs::read(&path).is_ok_and(|v|v==bytes){return Ok(path);}
            },
            Err(e)=>return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Trop de copies de facture."))
}


/// A5 work statement, modeled on the approved purple print layout.
/// The statement never posts debt, issues an invoice or mutates a payment.
pub fn render_statement(doc:&crate::database::CustomerStatement)->io::Result<Vec<u8>>{
    use std::fmt::Write as _;
    use crate::database::{CustomerStatement,StatementWork};
    const PURPLE:&str="0.42 0.26 0.61";
    const PALE:&str="0.95 0.93 0.97";
    const INK:&str="0.13 0.15 0.18";
    const MUTED:&str="0.37 0.40 0.46";
    const RULE:&str="0.83 0.84 0.87";
    fn cash(v:i64)->String{let s=money(v,"dzd");if v%100==0{s.replace(",00 DA"," DA")}else{s}}
    // Conservative Helvetica widths in thousandths of an em. Financial amounts
    // have exact digit/space widths; other glyphs get extra room when wrapping.
    fn width(s:&str,size:i32,bold:bool)->f32{
        s.chars().map(|c|match c{'0'..='9'=>556,' '|','|'.'|':'|';'|'/'=>278,'-'=>333,'D'=>722,'A'=>if bold{722}else{667},'I'|'i'|'l'=>278,'M'|'W'|'m'|'w'=>950,'A'..='Z'=>760,_=>620}).sum::<i32>() as f32 * size as f32/1000.0
    }
    fn fit(s:&str,size:i32,max:f32,bold:bool)->i32{
        let mut n=size;while n>5&&width(s,n,bold)>max{n-=1;}n
    }
    fn right(s:&mut String,x:i32,y:i32,size:i32,max:f32,bold:bool,t:&str)->io::Result<()>{
        let n=fit(t,size,max,bold);
        line(s,x-width(t,n,bold).ceil() as i32,y,n,bold,t)
    }
    fn wrapped(t:&str,size:i32,max:f32,bold:bool)->Vec<String>{
        let mut out=Vec::new();let mut part=String::new();
        for word in t.split_whitespace(){
            let candidate=if part.is_empty(){word.to_owned()}else{format!("{part} {word}")};
            if width(&candidate,size,bold)<=max{part=candidate;continue;}
            if !part.is_empty(){out.push(std::mem::take(&mut part));}
            for c in word.chars(){part.push(c);if width(&part,size,bold)>max{part.pop();out.push(std::mem::take(&mut part));part.push(c);}}
        }
        if !part.is_empty(){out.push(part);}
        if out.is_empty(){out.push(String::new());}out
    }
    fn color(s:&mut String,c:&str){writeln!(s,"{c} rg").unwrap();}
    fn rule(s:&mut String,y:i32){writeln!(s,"{RULE} RG 0.5 w 25 {y} m 394 {y} l S").unwrap();}
    fn band(s:&mut String,y:i32,h:i32){
        // Rounded corners, drawn with native PDF Bezier curves (no dependency).
        let (x0,x1,r)=(25,394,5);let b=y-h;let k=3;
        writeln!(s,"{PALE} rg {} {b} m {} {b} l {} {b} {x1} {} {x1} {} c {x1} {} l {x1} {} {} {y} {} {y} c {} {y} l {} {y} {x0} {} {x0} {} c {x0} {} l {x0} {} {} {b} {} {b} c h f",x0+r,x1-r,x1-r+k,b+r-k,b+r,y-r,y-r+k,x1-r+k,x1-r,x0+r,x0+r-k,y-r+k,y-r,b+r,b+r-k,x0+r-k,x0+r).unwrap();
    }
    fn table_head(s:&mut String,y:i32)->io::Result<()>{
        band(s,y,24);color(s,PURPLE);
        line(s,33,y-15,9,true,"Date / Réf.")?;
        line(s,122,y-15,9,true,"Travail")?;
        right(s,305,y-15,9,24.0,true,"Qté")?;
        right(s,386,y-15,9,70.0,true,"Montant")
    }
    fn start(doc:&CustomerStatement,n:usize,table:bool)->io::Result<(String,i32)>{
        let mut s=String::new();
        color(&mut s,PURPLE);line(&mut s,25,557,15,true,"NOVALAB")?;
        color(&mut s,INK);right(&mut s,394,558,13,220.0,true,"RELEVÉ DE TRAVAUX")?;
        color(&mut s,MUTED);line(&mut s,25,542,8,false,"Laboratoire de prothèse dentaire")?;
        right(&mut s,394,542,8,140.0,false,"Suivi interne")?;
        let mut top=527;
        if !doc.issuer.name.trim().is_empty(){color(&mut s,INK);for part in wrapped(&doc.issuer.name,8,210.0,false){line(&mut s,25,top,8,false,&part)?;top-=10;}}
        rule(&mut s,top);top-=21;
        color(&mut s,MUTED);line(&mut s,25,top,8,false,"Cabinet dentaire")?;right(&mut s,394,top,8,150.0,false,"Période")?;
        top-=17;color(&mut s,INK);
        right(&mut s,394,top,9,155.0,false,"Historique complet")?;
        right(&mut s,394,top-12,8,155.0,false,&format!("Au {}",crate::order_tools::display_date(&doc.date)))?;
        for part in wrapped(&doc.client,12,205.0,true){line(&mut s,25,top,12,true,&part)?;top-=14;}
        top-=16;let top=top.min(462);
        if top<240{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Coordonnées trop longues pour le relevé."));}
        rule(&mut s,46);color(&mut s,MUTED);
        line(&mut s,25,33,7,false,"Document de suivi interne - ne constitue pas une facture fiscale.")?;
        right(&mut s,394,19,7,60.0,false,&format!("Page {n}"))?;
        if table{table_head(&mut s,top)?;}
        Ok((s,if table{top-24}else{top}))
    }
    fn space(doc:&CustomerStatement,pages:&mut Vec<String>,y:&mut i32,h:i32,table:bool)->io::Result<()>{
        if *y-h<60{let (s,top)=start(doc,pages.len()+1,table)?;pages.push(s);*y=top;}Ok(())
    }
    fn section(doc:&CustomerStatement,pages:&mut Vec<String>,y:&mut i32,label:&str)->io::Result<()>{
        space(doc,pages,y,50,true)?;let s=pages.last_mut().unwrap();color(s,PURPLE);
        line(s,33,*y-17,9,true,label)?;*y-=25;Ok(())
    }
    fn item(doc:&CustomerStatement,pages:&mut Vec<String>,y:&mut i32,w:&StatementWork)->io::Result<()>{
        let refs=wrapped(&w.reference,7,83.0,false);
        let desc=wrapped(&w.description,9,156.0,false);
        let date=w.date.as_deref().map(crate::order_tools::display_date).unwrap_or_else(||"-".into());
        let qty=w.quantity.map(|n|n.to_string()).unwrap_or_else(||"-".into());
        let amount=w.amount.map(cash).unwrap_or_else(||"À confirmer".into());
        // Split exceptionally long descriptions across pages, never clip or omit them.
        let count=desc.len().max(refs.len()+1);
        for k in 0..count{
            space(doc,pages,y,if k==0{34}else{13},true)?;
            let s=pages.last_mut().unwrap();if k==0{*y-=11;color(s,INK);line(s,33,*y,8,false,&date)?;
                right(s,305,*y,9,23.0,false,&qty)?;right(s,386,*y,9,72.0,false,&amount)?;
            }
            if let Some(part)=desc.get(k){color(s,INK);line(s,122,*y,9,false,part)?;}
            if k>0{if let Some(part)=refs.get(k-1){color(s,MUTED);line(s,33,*y,7,false,part)?;}}
            *y-=11;
        }
        *y-=8;rule(pages.last_mut().unwrap(),*y);Ok(())
    }
    let invalid=||io::Error::new(io::ErrorKind::InvalidData,"Montants incohérents dans le relevé.");
    let mut billed=0i64;let mut paid=0i64;let mut pending=0i64;let mut missing=0usize;
    for i in &doc.invoices{
        if i.total<0||i.paid<0||i.paid>i.total{return Err(invalid());}
        billed=billed.checked_add(i.total).ok_or_else(invalid)?;paid=paid.checked_add(i.paid).ok_or_else(invalid)?;
    }
    for w in &doc.delivered{match w.amount{Some(v) if v>=0=>pending=pending.checked_add(v).ok_or_else(invalid)?,Some(_)=>return Err(invalid()),None=>missing+=1}}
    if doc.advance<0{return Err(invalid());}
    let (page,mut y)=start(doc,1,true)?;let mut pages=vec![page];
    for i in &doc.invoices{
        let sum=i.lines.iter().try_fold(0i64,|acc,w|{let v=w.amount?;if v<0{None}else{acc.checked_add(v)}});
        if !i.lines.is_empty()&&sum==Some(i.total){for w in &i.lines{item(doc,&mut pages,&mut y,w)?;}}
        else{item(doc,&mut pages,&mut y,&StatementWork{reference:i.reference.clone(),date:Some(i.date.clone()),description:"Montant enregistré (détail non rapproché)".into(),quantity:None,amount:Some(i.total)})?;}
    }
    if doc.invoices.is_empty(){section(doc,&mut pages,&mut y,"Aucun travail enregistré au compte")?;}
    // Keep billed debt and unbilled delivered work visible, but distinct.
    if !doc.delivered.is_empty(){
        section(doc,&mut pages,&mut y,"Livré en attente de facturation")?;
        for w in &doc.delivered{item(doc,&mut pages,&mut y,w)?;}
    }
    let mut extra=0;
    if doc.advance>0{extra+=15;}
    if !doc.delivered.is_empty(){extra+=30;}
    if missing>0{extra+=13;}
    let receipt_text=doc.last_receipt.as_ref().map(|r|format!("Dernier règlement : {} - {} - {}",crate::order_tools::display_date(&r.date),r.method,cash(r.amount)));
    let receipt_lines=receipt_text.as_ref().map(|t|wrapped(t,8,360.0,false)).unwrap_or_default();
    let height=110+extra+(receipt_lines.len() as i32)*11;
    space(doc,&mut pages,&mut y,height,false)?;
    let s=pages.last_mut().unwrap();y-=23;
    color(s,MUTED);line(s,33,y,9,false,if doc.delivered.is_empty(){"Total des travaux"}else{"Total des travaux enregistrés"})?;
    color(s,INK);right(s,386,y,11,115.0,true,&cash(billed))?;y-=22;
    color(s,MUTED);line(s,33,y,9,false,"Montant déjà réglé")?;
    color(s,INK);right(s,386,y,11,115.0,true,&cash(paid))?;y-=7;
    band(s,y,38);color(s,PURPLE);line(s,33,y-22,12,true,"Reste à payer")?;
    right(s,386,y-23,17,210.0,true,&cash(billed-paid))?;y-=52;
    color(s,MUTED);
    if doc.advance>0{line(s,33,y,8,false,"Avance disponible (non affectée)")?;right(s,386,y,9,110.0,false,&cash(doc.advance))?;y-=15;}
    if !doc.delivered.is_empty(){
        line(s,33,y,8,false,"Livré non facturé - prix connus")?;right(s,386,y,9,110.0,false,&cash(pending))?;y-=14;
        line(s,33,y,7,false,"Non inclus dans le reste à payer ci-dessus.")?;y-=16;
    }
    if missing>0{line(s,33,y,8,false,&format!("{missing} travail(aux) à prix non renseigné."))?;y-=13;}
    for part in receipt_lines{line(s,25,y,8,false,&part)?;y-=11;}
    encode_sized_pages(pages.into_iter().map(|s|(420,595,s)).collect())
}
pub fn export_statement(dir:&Path,doc:&crate::database::CustomerStatement)->io::Result<PathBuf>{
    let bytes=render_statement(doc)?;std::fs::create_dir_all(dir)?;
    for suffix in 0..10000{
        let path=dir.join(format!("Releve-de-travaux-{}-{suffix}.pdf",doc.dentist_id));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
            Ok(mut file)=>{if let Err(e)=file.write_all(&bytes).and_then(|_|file.sync_all()){drop(file);let _=std::fs::remove_file(&path);return Err(e);}return Ok(path);},
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e)
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Trop de relevés."))
}
#[cfg(test)]
#[test]fn statement_pdf_is_read_only_summary(){
    use crate::database::{CustomerStatement,StatementInvoice,StatementWork};
    let mut d=CustomerStatement{dentist_id:1,client:"Dr Exemple".into(),date:"2026-12-11".into(),issuer:Default::default(),invoices:vec![StatementInvoice{reference:"CMD-1".into(),date:"2026-12-01".into(),total:800000,paid:200000,lines:vec![]}],delivered:vec![StatementWork{reference:"CMD-2".into(),date:None,description:"Couronne".into(),quantity:None,amount:None};100],advance:100000,last_receipt:None};
    let bytes=render_statement(&d).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let text=String::from_utf8_lossy(&bytes);
    assert!(!text.contains("/Count 1 /Kids"));
    assert!(text.contains("/MediaBox [0 0 420 595]"));
    assert!(text.contains(&literal("Document de suivi interne - ne constitue pas une facture fiscale.").unwrap()));
    assert!(text.contains(&literal("Reste à payer").unwrap()));
    assert!(text.contains(&literal("6 000 DA").unwrap()));
    d.delivered.clear();d.advance=0;
    let compact=String::from_utf8_lossy(&render_statement(&d).unwrap()).into_owned();
    assert!(compact.contains("/Count 1 /Kids"));
    d.invoices[0].paid=900000;assert!(render_statement(&d).is_err());
}
