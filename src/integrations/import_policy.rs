//! Shared import policy for legacy case folders and verified registry.
use crate::database::AssetCategory as C;
use crate::case_files::Folder;
use super::file_recognition::{self,Confidence};
use std::{path::Path,io::Read};
fn ext(name:&str)->String{Path::new(name).extension().and_then(|e|e.to_str()).unwrap_or("").to_ascii_lowercase()}
fn executable(e:&str)->bool{matches!(e,"exe"|"dll"|"com"|"scr"|"msi"|"msp"|"bat"|"cmd"|"ps1"|"psm1"|"vbs"|"vbe"|"js"|"jse"|"wsf"|"wsh"|"hta"|"lnk"|"url"|"reg"|"cpl"|"sys"|"py"|"sh"|"jar"|"appx"|"msix"|"chm"|"iso"|"docm"|"xlsm"|"pptm")}
fn mesh(e:&str)->bool{matches!(e,"stl"|"ply"|"obj")}
fn cad(e:&str)->bool{matches!(e,"dentalcad"|"dentalproject"|"constructioninfo"|"blend")||mesh(e)}
fn document(e:&str)->bool{matches!(e,"pdf"|"txt"|"docx"|"doc"|"odt"|"xlsx"|"csv")}
fn photo(e:&str)->bool{matches!(e,"png"|"jpg"|"jpeg"|"heic"|"heif")}
fn archive(e:&str)->bool{matches!(e,"zip"|"7z"|"rar")}
pub fn suggested(name:&str)->C{
    let e=ext(name);let e=e.as_str();
    if mesh(e){C::Scan}else if matches!(e,"dentalcad"|"blend"){C::Cad}else if e=="dentalproject"{C::Prescription}else if e=="constructioninfo"{C::Cam}else if document(e){C::Document}else if photo(e){C::Photo}else if archive(e){C::Archive}else{C::Unclassified}
}
pub fn compatible(name:&str,category:C)->bool{
    let e=ext(name);let e=e.as_str();
    if executable(e){return false;}
    match category{
        C::Unclassified|C::Other=>true,
        C::Prescription=>document(e)||photo(e)||e=="dentalproject",
        C::Scan=>mesh(e)||e=="dcm",
        C::Cad=>cad(e)||archive(e),
        C::Cam=>mesh(e)||matches!(e,"constructioninfo"|"gcode"|"nc"|"3mf"),
        C::Photo=>photo(e),C::Document=>document(e),C::Archive=>archive(e),
        C::Quality=>document(e)||photo(e)||mesh(e),
        C::Delivery|C::Certificate=>document(e)||photo(e)
    }
}
/// Validate the actual bytes of a copied payload as well as the source name.
/// Prefix evidence is not complete format decoding. Proprietary CAD is opaque.
pub fn validate_file(path:&Path,name:&str,category:C)->Result<(),String>{
    if !compatible(name,category){return Err("Type de fichier interdit ou incompatible avec la catégorie.".into());}
    let mut file=std::fs::File::open(path).map_err(|_|"Lecture du fichier impossible.")?;
    let size=file.metadata().map_err(|_|"Fichier indisponible.")?.len();
    if size==0{return Err("Fichier vide.".into());}
    let mut prefix=Vec::new();(&mut file).take(file_recognition::PREFIX_LIMIT as u64).read_to_end(&mut prefix).map_err(|_|"Lecture impossible.")?;
    let e=ext(name);
    let r=file_recognition::inspect(&e,&prefix,size).map_err(|_|"Signature invalide.")?;
    if e=="dcm"&&category==C::Scan&&r.signature!=file_recognition::Signature::HpsXmlHint{return Err("DCM dentaire HPS non reconnu ; conservez le fichier sans classification.".into());}
    if r.confidence==Confidence::BlockedExecutable{return Err("Fichier exécutable interdit.".into());}
    // Unknown formats can have vendor-specific container signatures; do not
    // mistake an OOXML/3MF ZIP container for a mislabeled known format.
    if r.confidence==Confidence::Conflict{return Err("Le contenu ne correspond pas à l’extension.".into());}
    Ok(())
}
pub fn folder_category(folder:Folder)->Option<C>{Some(match folder{
    Folder::Root=>return None,Folder::Prescription=>C::Prescription,Folder::Scans=>C::Scan,
    Folder::DentalCad|Folder::Blender=>C::Cad,Folder::Fabrication=>C::Cam,Folder::Quality=>C::Quality,Folder::Delivery=>C::Delivery
})}
pub fn validate_folder_file(path:&Path,name:&str,folder:Folder)->Result<(),String>{
    let e=ext(name);
    if folder==Folder::Blender&&!(mesh(&e)||e=="blend"){return Err("Format Blender incompatible.".into());}
    if folder==Folder::DentalCad&&!(mesh(&e)||matches!(e.as_str(),"dentalcad"|"dentalproject"|"constructioninfo"|"zip"|"7z"|"rar")){return Err("Format DentalCAD incompatible.".into());}
    validate_file(path,name,folder_category(folder).ok_or("Catégorie requise.")?)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn contextual_suggestions_and_restrictions(){
        assert_eq!(suggested("upper.STL"),C::Scan);
        assert_eq!(suggested("scan.dcm"),C::Unclassified);
        assert!(compatible("scan.dcm",C::Scan));assert!(!compatible("scan.dcm",C::Cam));
        assert_eq!(suggested("design.dentalCAD"),C::Cad);
        assert_eq!(suggested("case.blend"),C::Cad);
        assert_eq!(suggested("job.dentalProject"),C::Prescription);
        assert!(!compatible("letter.docx",C::Cad));
        assert!(!compatible("note.txt",C::Scan));
        for category in C::ALL{assert!(!compatible("payload.EXE",category));assert!(!compatible("payload.ps1",category));}
    }
    #[test]fn rejects_disguised_executable(){
        let path=std::env::temp_dir().join(format!("novalab-import-policy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path,b"MZ fixture").unwrap();
        assert!(validate_file(&path,"model.stl",C::Scan).is_err());
        assert!(validate_file(&path,"design.dentalCAD",C::Cad).is_err());
        std::fs::write(&path,b"%PDF-1.7").unwrap();
        assert!(validate_file(&path,"model.stl",C::Scan).is_err());
        assert!(validate_file(&path,"prescription.pdf",C::Prescription).is_ok());
        std::fs::write(&path,b"<HPS version=\"1.1\">").unwrap();
        assert!(validate_file(&path,"model.dcm",C::Scan).is_ok());
        std::fs::write(&path,b"not HPS").unwrap();
        assert!(validate_file(&path,"model.dcm",C::Scan).is_err());
        assert!(validate_file(&path,"model.dcm",C::Unclassified).is_ok());
        std::fs::remove_file(path).unwrap();
    }
}
