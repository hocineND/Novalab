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


/// A read-only customer statement, intentionally distinct from an issued invoice.
/// Uses recorded invoice totals, not a recalculation from current prices.
pub fn render_statement(doc:&crate::database::CustomerStatement)->io::Result<Vec<u8>>{
    use std::fmt::Write as _;
    let invalid=||io::Error::new(io::ErrorKind::InvalidData,"Montants incohérents dans le relevé.");
    let mut billed=0i64;let mut paid=0i64;let mut unbilled=0i64;let mut missing=0usize;
    for i in &doc.invoices{
        if i.total<0||i.paid<0||i.paid>i.total{return Err(invalid());}
        billed=billed.checked_add(i.total).ok_or_else(invalid)?;
        paid=paid.checked_add(i.paid).ok_or_else(invalid)?;
    }
    for w in &doc.delivered{match w.amount{Some(v) if v>=0=>unbilled=unbilled.checked_add(v).ok_or_else(invalid)?,Some(_)=>return Err(invalid()),None=>missing+=1}}
    if doc.advance<0{return Err(invalid());}
    let mut pages=Vec::new();let mut y=0;
    fn start(doc:&crate::database::CustomerStatement,n:usize)->io::Result<String>{
        let mut s=String::from("0.12 0.19 0.29 rg\n");
        line(&mut s,42,800,21,true,"RELEVÉ DE TRAVAUX")?;
        line(&mut s,42,779,10,false,"Document de suivi - ne constitue pas une facture")?;
        line(&mut s,42,757,10,true,&format!("Situation au {} - historique complet",doc.date))?;
        for (i,p) in wrap(&doc.client,70).into_iter().take(3).enumerate(){line(&mut s,42,739-i as i32*12,10,false,&p)?;}
        let name=if doc.issuer.name.trim().is_empty(){"Laboratoire de prothèses dentaires"}else{&doc.issuer.name};
        for (i,p) in wrap(name,70).into_iter().take(2).enumerate(){line(&mut s,42,700-i as i32*12,9,false,&p)?;}
        line(&mut s,42,35,9,false,&format!("Novalab | Relevé de travaux | Page {n}"))?;
        Ok(s)
    }
    fn room(doc:&crate::database::CustomerStatement,pages:&mut Vec<String>,y:&mut i32,need:i32)->io::Result<()>{
        if *y-need<65{pages.push(start(doc,pages.len()+1)?);*y=665;}Ok(())
    }
    fn row(doc:&crate::database::CustomerStatement,pages:&mut Vec<String>,y:&mut i32,label:&str,value:&str,bold:bool)->io::Result<()>{
        for (index,part) in wrap(label,65).iter().enumerate(){
            room(doc,pages,y,16)?;
            let s=pages.last_mut().unwrap();line(s,42,*y,10,bold,part)?;
            if index==0&&!value.is_empty(){line(s,443,*y,9,bold,value)?;}
            *y-=16;
        }
        Ok(())
    }
    room(doc,&mut pages,&mut y,16)?;
    row(doc,&mut pages,&mut y,"Travaux enregistrés au compte","",true)?;
    if doc.invoices.is_empty(){row(doc,&mut pages,&mut y,"Aucun montant facturé enregistré.","",false)?;}
    for i in &doc.invoices{
        room(doc,&mut pages,&mut y,48)?;
        row(doc,&mut pages,&mut y,&format!("{} - {}",i.date,i.reference),&money(i.total,"dzd"),true)?;
        for item in &i.lines{row(doc,&mut pages,&mut y,&item.description,&money(item.amount,"dzd"),false)?;}
        row(doc,&mut pages,&mut y,"Règlements affectés",&money(i.paid,"dzd"),false)?;
        row(doc,&mut pages,&mut y,"Reste dû",&money(i.total-i.paid,"dzd"),false)?;
        y-=8;
    }
    room(doc,&mut pages,&mut y,48)?;
    row(doc,&mut pages,&mut y,"Travaux livrés en attente de facturation","",true)?;
    if doc.delivered.is_empty(){row(doc,&mut pages,&mut y,"Aucun travail livré en attente.","",false)?;}
    for w in &doc.delivered{
        row(doc,&mut pages,&mut y,&format!("{} - {}",w.reference,w.description),&w.amount.map(|v|money(v,"dzd")).unwrap_or_else(||"À confirmer".into()),false)?;
    }
    room(doc,&mut pages,&mut y,150)?;
    writeln!(pages.last_mut().unwrap(),"0.65 0.70 0.75 RG 42 {y} m 553 {y} l S").unwrap();y-=20;
    row(doc,&mut pages,&mut y,"Total facturé",&money(billed,"dzd"),false)?;
    row(doc,&mut pages,&mut y,"Règlements affectés",&money(paid,"dzd"),false)?;
    row(doc,&mut pages,&mut y,"Solde facturé restant dû",&money(billed-paid,"dzd"),true)?;
    row(doc,&mut pages,&mut y,"Avance disponible (non affectée)",&money(doc.advance,"dzd"),false)?;
    row(doc,&mut pages,&mut y,"Livré non facturé - prix convenus connus",&money(unbilled,"dzd"),false)?;
    if missing>0{row(doc,&mut pages,&mut y,&format!("{missing} travail(aux) sans prix convenu : montant incomplet."),"",true)?;}
    row(doc,&mut pages,&mut y,"Les travaux non facturés ne sont pas inclus dans le solde facturé.","",false)?;
    encode_pages(pages)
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
    let mut d=CustomerStatement{dentist_id:1,client:"Dr Exemple".into(),date:"2026-12-11".into(),issuer:Default::default(),invoices:vec![StatementInvoice{reference:"CMD-1".into(),date:"2026-12-01".into(),total:800000,paid:200000,lines:vec![]}],delivered:vec![StatementWork{reference:"CMD-2".into(),description:"Couronne".into(),amount:None};100],advance:100000};
    let bytes=render_statement(&d).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    let text=String::from_utf8_lossy(&bytes);
    assert!(!text.contains("/Count 1 /Kids"));
    assert!(text.contains(&literal("Document de suivi - ne constitue pas une facture").unwrap()));
    assert!(text.contains(&literal("Solde facturé restant dû").unwrap()));
    assert!(text.contains(&literal(&money(600000,"dzd")).unwrap()));
    d.invoices[0].paid=900000;assert!(render_statement(&d).is_err());
}
