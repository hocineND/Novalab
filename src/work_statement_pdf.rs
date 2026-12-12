//! Internal, non-fiscal summary of selected delivered laboratory work.
use std::{io::{self,Write},path::{Path,PathBuf}};

#[derive(Debug,Clone)]
pub(crate) struct WorkLine{pub order:String,pub description:String,pub amount:i64,pub provisional:bool}

fn wrap(s:&str,limit:usize)->Vec<String>{
    let mut lines=Vec::new();let mut line=String::new();
    for word in s.split_whitespace(){
        if !line.is_empty()&&line.chars().count()+1+word.chars().count()>limit{lines.push(std::mem::take(&mut line));}
        if !line.is_empty(){line.push(' ');}line.push_str(word);
    }
    if !line.is_empty(){lines.push(line);}if lines.is_empty(){lines.push(String::new());}lines
}
fn page_header(dentist:&str,date:&str,page:usize)->io::Result<String>{
    let mut out=String::from("0.12 0.19 0.29 rg 0 744 595 98 re f\n1 1 1 rg\n");
    crate::invoice_pdf::line(&mut out,42,807,22,true,"NOVALAB")?;
    crate::invoice_pdf::line(&mut out,42,780,17,true,"RELEVÉ DE TRAVAUX")?;
    crate::invoice_pdf::line(&mut out,42,759,9,false,"Document interne non fiscal - ne constitue pas une facture")?;
    out.push_str("0.08 0.53 0.52 rg 0 738 595 6 re f\n0.12 0.19 0.29 rg\n");
    crate::invoice_pdf::line(&mut out,42,714,10,false,&format!("Dentiste : {dentist}"))?;
    crate::invoice_pdf::line(&mut out,42,696,10,false,&format!("Préparé le : {date}"))?;
    crate::invoice_pdf::line(&mut out,42,678,8,false,"Montants avant remise éventuelle.")?;
    crate::invoice_pdf::line(&mut out,42,35,9,false,&format!("Releve interne non fiscal | Page {page}"))?;
    Ok(out)
}
pub(crate) fn render(dentist:&str,date:&str,lines:&[WorkLine])->io::Result<Vec<u8>>{
    if dentist.trim().is_empty()||lines.is_empty()||lines.iter().any(|l|l.order.trim().is_empty()||l.amount<0){return Err(io::Error::new(io::ErrorKind::InvalidInput,"Releve incomplet."));}
    let total=lines.iter().try_fold(0i64,|sum,l|sum.checked_add(l.amount)).ok_or_else(||io::Error::new(io::ErrorKind::InvalidInput,"Total hors limites."))?;
    let provisional=lines.iter().any(|l|l.provisional);
    let mut pages=vec![page_header(dentist,date,1)?];let mut y=650;
    crate::invoice_pdf::line(pages.last_mut().unwrap(),42,y,9,true,"COMMANDE / TRAVAUX")?;
    crate::invoice_pdf::line(pages.last_mut().unwrap(),470,y,9,true,"MONTANT")?;y-=22;
    for line in lines{
        for (index,part) in wrap(&format!("{} - {}",line.order,line.description),68).iter().enumerate(){
            if y<66{pages.push(page_header(dentist,date,pages.len()+1)?);y=650;}
            crate::invoice_pdf::line(pages.last_mut().unwrap(),42,y,9,false,part)?;
            if index==0{crate::invoice_pdf::line(pages.last_mut().unwrap(),470,y,8,false,&crate::database::money(line.amount,"dzd"))?;}
            y-=16;
        }
        if line.provisional{
            if y<66{pages.push(page_header(dentist,date,pages.len()+1)?);y=650;}
            crate::invoice_pdf::line(pages.last_mut().unwrap(),52,y,8,false,"Tarif actuel indicatif - a confirmer")?;y-=16;
        }
        y-=4;
    }
    if y<85{pages.push(page_header(dentist,date,pages.len()+1)?);y=650;}
    let label=if provisional{"TOTAL INDICATIF - À CONFIRMER"}else{"TOTAL DES TRAVAUX SÉLECTIONNÉS"};
    crate::invoice_pdf::line(pages.last_mut().unwrap(),42,y,10,true,label)?;
    crate::invoice_pdf::line(pages.last_mut().unwrap(),440,y,10,true,&crate::database::money(total,"dzd"))?;y-=20;
    crate::invoice_pdf::line(pages.last_mut().unwrap(),42,y,8,false,"Aucun numéro de facture, taxe ou paiement n’est créé par ce relevé.")?;
    crate::invoice_pdf::encode_pages(pages)
}
pub(crate) fn export(dir:&Path,dentist_id:i64,dentist:&str,date:&str,lines:&[WorkLine])->io::Result<PathBuf>{
    let bytes=render(dentist,date,lines)?;std::fs::create_dir_all(dir)?;
    for suffix in 0..10000{
        let name=if suffix==0{format!("Releve-travaux-dentiste-{dentist_id}-{date}.pdf")}else{format!("Releve-travaux-dentiste-{dentist_id}-{date}-{suffix}.pdf")};
        let path=dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path){
            Ok(mut file)=>{if let Err(e)=file.write_all(&bytes).and_then(|_|file.sync_all()){drop(file);let _=std::fs::remove_file(&path);return Err(e);}return Ok(path);},
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists,"Trop de copies de ce releve."))
}
