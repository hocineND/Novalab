//! Local workstation settings and isolated thermal print worker.
use std::path::{Path,PathBuf};
#[derive(Debug,Clone)]
pub struct Settings{pub width:u16,pub printer:String}
impl Default for Settings{fn default()->Self{Self{width:80,printer:String::new()}}}
fn path(db:Option<&Path>)->Option<PathBuf>{Some(db?.parent()?.parent()?.join("thermal-printer.json"))}
pub fn valid_name(s:&str)->bool{s.chars().count()<=240&&!s.chars().any(char::is_control)}
pub fn load(db:Option<&Path>)->Settings{
    let Some(raw)=path(db).and_then(|p|std::fs::read_to_string(p).ok())else{return Settings::default();};
    let Ok(v)=serde_json::from_str::<serde_json::Value>(&raw)else{return Settings::default();};
    let width=match v["width"].as_u64(){Some(58)=>58,_=>80};
    let printer=v["printer"].as_str().filter(|s|valid_name(s)).unwrap_or("").to_string();
    Settings{width,printer}
}
pub fn save(db:Option<&Path>,s:&Settings)->Result<(),String>{
    if !matches!(s.width,58|80)||!valid_name(&s.printer){return Err("Paramètres d’impression invalides.".into());}
    let path=path(db).ok_or("Dossier local indisponible.")?;
    std::fs::write(path,serde_json::json!({"width":s.width,"printer":s.printer.trim()}).to_string()).map_err(|e|e.to_string())
}
pub fn print(path:&Path,printer:&str,width:u16)->Result<String,String>{
    if printer.trim().is_empty()||!valid_name(printer)||!matches!(width,58|80){return Err("Configurez l’imprimante thermique dans Paramètres.".into());}
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let output=std::process::Command::new(exe).arg("--novalab-thermal-print").arg(path).arg(printer).arg(width.to_string()).output().map_err(|e|e.to_string())?;
    let status=String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if output.status.success(){Ok(if status.is_empty(){"Ticket envoyé au spouleur Windows.".into()}else{status})}
    else{Err(if status.is_empty(){"Le processus d’impression a échoué. Vérifiez le pilote et le spouleur Windows ; contrôlez la file avant de réimprimer.".into()}else{status})}
}
pub fn worker_entry()->Option<i32>{
    let mut args=std::env::args_os().skip(1);
    if args.next()?.to_str()!=Some("--novalab-thermal-print"){return None;}
    let result=(||->Result<String,String>{
        let path=PathBuf::from(args.next().ok_or("PDF absent.")?);
        let printer=args.next().and_then(|s|s.into_string().ok()).ok_or("Imprimante absente.")?;
        let width=args.next().and_then(|s|s.into_string().ok()).and_then(|s|s.parse::<u16>().ok()).ok_or("Format invalide.")?;
        if args.next().is_some()||!matches!(width,58|80)||printer.trim().is_empty()||!valid_name(&printer){return Err("Paramètres invalides.".into());}
        crate::pdf_viewer::print_thermal(&path,&printer,width)
    })();
    Some(match result{Ok(s)=>{println!("{s}");0},Err(e)=>{println!("{e}");1}})
}
#[cfg(test)]mod tests{use super::*;#[test]fn defaults(){assert_eq!(Settings::default().width,80);assert!(!valid_name("a\nb"));assert!(valid_name("EPSON TM-T20"));}}
