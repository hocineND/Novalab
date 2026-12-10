//! Neutral Novalab technical reference; NOT an exocad import format.
use std::{path::Path,io::Write};
use serde::Serialize;
#[derive(Serialize)]
pub(crate) struct TechnicalItem<'a>{
    pub restoration:&'a str,pub material:&'a str,pub teeth_fdi:&'a str,
    pub shade_system:&'a str,pub shade:&'a str,
}
#[derive(Serialize)]
struct Document<'a>{format:&'static str,version:u8,vendor_import_supported:bool,items:&'a [TechnicalItem<'a>]}
pub(crate) fn encode(items:&[TechnicalItem<'_>])->Result<Vec<u8>,String>{
    if items.is_empty()||items.len()>250{return Err("Nombre de prothèses non pris en charge.".into());}
    if items.iter().any(|i|[i.restoration,i.material,i.teeth_fdi,i.shade_system,i.shade].iter().any(|s|s.len()>4096||s.chars().any(char::is_control))){return Err("Valeurs techniques non valides.".into());}
    serde_json::to_vec_pretty(&Document{format:"novalab.technical-reference",version:1,vendor_import_supported:false,items}).map_err(|_|"Export technique impossible.".into())
}
pub(crate) fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|_|"Impossible de créer le fichier ; choisissez un nouveau nom.")?;
    if file.write_all(bytes).and_then(|_|file.sync_all()).is_err(){drop(file);let _=std::fs::remove_file(path);return Err("Export incomplet.".into());}
    Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn neutral_format_is_explicit(){
        let bytes=encode(&[TechnicalItem{restoration:"Couronne",material:"Zircone",teeth_fdi:"26",shade_system:"VITA Classical",shade:"A2"}]).unwrap();
        let value:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["format"],"novalab.technical-reference");
        assert_eq!(value["vendor_import_supported"],false);
        assert!(value.get("patient").is_none());assert!(encode(&[]).is_err());
    }
}
