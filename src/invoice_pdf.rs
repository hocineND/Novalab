//! Small native PDF writer for provisional invoices; standard PDF Type 1 fonts.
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
fn line(out:&mut String,x:i32,y:i32,size:i32,bold:bool,s:&str)->io::Result<()> {
    use std::fmt::Write as _;
    writeln!(out,"BT /F{} {} Tf 1 0 0 1 {} {} Tm {} Tj ET",if bold{2}else{1},size,x,y,literal(s)?).unwrap();
    Ok(())
}
fn wrap(s:&str,limit:usize)->Vec<String>{
    let chars:Vec<char>=s.chars().collect();
    if chars.is_empty(){return vec![String::new()];}
    chars.chunks(limit).map(|p|p.iter().collect()).collect()
}
fn header(invoice:&Invoice,page:usize)->io::Result<String>{
    let mut s=String::from("0.12 0.19 0.29 rg\n");
    line(&mut s,42,795,25,true,"NOVALAB")?;
    line(&mut s,42,770,11,false,"Laboratoire de prothèses dentaires")?;
    line(&mut s,42,742,17,true,"FACTURE — PROTOTYPE")?;
    line(&mut s,42,720,10,false,"Document de test — non validé fiscalement")?;
    let fields=[format!("Facture : {}",invoice.number),format!("Date : {}",invoice.date),format!("Client : {}",invoice.client),format!("Commande : {}",invoice.reference)];
    // Reject overlong header fields rather than clipping identifiable records.
    for (i,f) in fields.iter().enumerate(){
        if f.chars().count()>80{return Err(io::Error::new(io::ErrorKind::InvalidInput,"Champ de facture trop long pour ce modèle PDF."));}
        line(&mut s,42,690-i as i32*19,10,false,f)?;
    }
    s.push_str("0.85 0.88 0.91 rg 42 585 511 26 re f\n0.12 0.19 0.29 rg\n");
    line(&mut s,48,594,11,true,"Désignation")?;
    line(&mut s,420,594,11,true,"Montant (DA)")?;
    line(&mut s,42,35,9,false,&format!("Novalab | Document de test | Page {page}"))?;
    Ok(s)
}
pub fn render(invoice:&Invoice,items:&[InvoiceDetail])->io::Result<Vec<u8>> {
    let mut pages=vec![header(invoice,1)?];
    let mut y=563;
    for item in items {
        let wrapped=wrap(&item.description,53);
        for (i,part) in wrapped.iter().enumerate(){
            if y<95 {
                let page=pages.len()+1;
                pages.push(header(invoice,page)?);
                y=563;
            }
            let s=pages.last_mut().unwrap();
            line(s,48,y,10,false,part)?;
            if i==0 {
                let amount=money(item.amount,"dzd");
                // Right column holds up to i64 centimes without spilling off page.
                line(s,405,y,9,false,&amount)?;
            }
            y-=18;
        }
        y-=8;
    }
    if y<130{let page=pages.len()+1;pages.push(header(invoice,page)?);y=563;}
    let s=pages.last_mut().unwrap();
    use std::fmt::Write as _;
    writeln!(s,"0.7 0.73 0.78 RG 42 {} m 553 {} l S",y,y).unwrap();
    line(s,48,y-25,13,true,"TOTAL")?;
    line(s,320,y-25,13,true,&money(invoice.total,"dzd"))?;
    encode_pages(pages)
}
fn encode_pages(pages:Vec<String>)->io::Result<Vec<u8>>{
    let mut objects=vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec()
    ];
    let mut kids=Vec::new();
    for stream in pages {
        let pid=objects.len()+1;let sid=pid+1;
        kids.push(format!("{pid} 0 R"));
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {sid} 0 R >>").into_bytes());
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
pub fn export(dir:&Path,invoice:&Invoice,items:&[InvoiceDetail])->io::Result<PathBuf>{
    let bytes=render(invoice,items)?;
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
        let i=invoice();
        let items=vec![InvoiceDetail{description:"Couronne céramique (21)".into(),amount:12000};40];
        let bytes=render(&i,&items).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let s=String::from_utf8_lossy(&bytes);
        assert!(s.contains("/Count 3")||s.contains("/Count 2"));
        let pos=s.rfind("startxref\n").unwrap()+10;
        let xref:usize=s[pos..].lines().next().unwrap().parse().unwrap();
        // Header contains non-UTF8 marker: check actual byte offset.
        assert_eq!(&bytes[xref..xref+4],b"xref");
        assert!(literal("سلام").is_err());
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
        rows.push(format!("{}. {} / {} / Dents : {}",i+1,p.kind,p.material,p.teeth));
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
pub(crate) fn preview_export(dir:&Path,invoice:&Invoice,items:&[InvoiceDetail])->io::Result<PathBuf>{
    let bytes=render(invoice,items)?;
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
