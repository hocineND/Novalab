//! Local case working directories; CAD software remains external.
use std::path::{Path,PathBuf};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Folder{Root,Prescription,Scans,DentalCad,Blender,Fabrication,Quality,Delivery}
impl Folder{
    pub const ALL:[Self;7]=[Self::Prescription,Self::Scans,Self::DentalCad,Self::Blender,Self::Fabrication,Self::Quality,Self::Delivery];
    pub fn name(self)->&'static str{match self{Self::Root=>"",Self::Prescription=>"01_Prescription",Self::Scans=>"02_Scans",Self::DentalCad=>"03_DentalCAD",Self::Blender=>"04_Blender",Self::Fabrication=>"05_Fabrication",Self::Quality=>"06_Controle_qualite",Self::Delivery=>"07_Livraison"}}
    pub fn label(self)->&'static str{match self{Self::Root=>"Dossier complet",Self::Prescription=>"Prescription",Self::Scans=>"Scans",Self::DentalCad=>"DentalCAD",Self::Blender=>"Blender",Self::Fabrication=>"Fabrication",Self::Quality=>"Contrôle qualité",Self::Delivery=>"Livraison"}}
}
fn ensure_dir(path:&Path)->Result<(),String>{
    match std::fs::create_dir(path){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}
    let meta=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !meta.is_dir()||meta.file_type().is_symlink(){return Err("Dossier non valide ou lien symbolique".into());}
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes()&0x400!=0{return Err("Point de réanalyse Windows refusé".into());}
    }
    Ok(())
}
pub fn ensure(db:&Path,id:i64,reference:&str)->Result<PathBuf,String>{
    if id<=0||reference.trim().is_empty(){return Err("Commande invalide".into());}
    let base=db.parent().and_then(Path::parent).ok_or("Dossier local indisponible")?;
    let cases=base.join("cases");ensure_dir(&cases)?;
    // Numeric ID plus full reference digest keeps restored/reused IDs with different references separate.
    use sha2::{Digest,Sha256};
    let digest=format!("{:x}",Sha256::digest(reference.as_bytes()));
    let root=cases.join(format!("NOV-{id:08}-{digest}"));ensure_dir(&root)?;
    for folder in Folder::ALL{ensure_dir(&root.join(folder.name()))?;}
    Ok(root)
}
pub fn open(db:&Path,id:i64,reference:&str,folder:Folder)->Result<(),String>{
    let root=ensure(db,id,reference)?;
    let path=if folder==Folder::Root{root}else{root.join(folder.name())};
    #[cfg(windows)] {std::process::Command::new("explorer.exe").arg(path).spawn().map(|_|()).map_err(|e|e.to_string())}
    #[cfg(not(windows))] {let _=path;Err("Windows requis".into())}
}
#[cfg(test)]
mod tests{
    #[test]fn stable_and_preserves_existing_files(){
        let base=std::env::temp_dir().join(format!("novalab-cases-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(base.join("data")).unwrap();
        let db=base.join("data/novalab.db");
        let p=super::ensure(&db,42,"../CON").unwrap();
        assert_eq!(p.parent().unwrap(),base.join("cases"));
        for f in super::Folder::ALL{assert!(p.join(f.name()).is_dir());}
        let scan=p.join("02_Scans/model.stl");std::fs::write(&scan,b"test").unwrap();
        assert_eq!(super::ensure(&db,42,"../CON").unwrap(),p);
        assert_eq!(std::fs::read(scan).unwrap(),b"test");
        assert_ne!(super::ensure(&db,42,"Other").unwrap(),p);
        assert!(super::ensure(&db,0,"invalid").is_err());
        std::fs::remove_dir_all(base).unwrap();
    }
}
