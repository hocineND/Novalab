//! Local case working directories; CAD software remains external.
use std::path::{Path,PathBuf};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Folder{Root,Prescription,Scans,DentalCad,Blender,Fabrication,Quality,Delivery}
impl Folder{
    pub const ALL:[Self;7]=[Self::Prescription,Self::Scans,Self::DentalCad,Self::Blender,Self::Fabrication,Self::Quality,Self::Delivery];
    pub fn name(self)->&'static str{match self{Self::Root=>"",Self::Prescription=>"01_Prescription",Self::Scans=>"02_Scans",Self::DentalCad=>"03_DentalCAD",Self::Blender=>"04_Blender",Self::Fabrication=>"05_Fabrication",Self::Quality=>"06_Controle_qualite",Self::Delivery=>"07_Livraison"}}
    pub fn label(self)->&'static str{match self{Self::Root=>"Dossier complet",Self::Prescription=>"Prescription",Self::Scans=>"Scans",Self::DentalCad=>"DentalCAD",Self::Blender=>"Blender",Self::Fabrication=>"Fabrication",Self::Quality=>"Contrôle qualité",Self::Delivery=>"Livraison"}}
}
impl std::fmt::Display for Folder{
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(self.label())}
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

#[derive(Debug,Clone)]
pub struct CaseEntry{pub folder:Folder,pub name:String,pub bytes:u64,pub directory:bool}
fn safe_meta(path:&Path)->Result<std::fs::Metadata,String>{
    let m=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if m.file_type().is_symlink(){return Err("Lien symbolique refusé".into());}
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes()&0x400!=0{return Err("Point de réanalyse refusé".into());}
    }
    Ok(m)
}
fn category(db:&Path,id:i64,reference:&str,folder:Folder)->Result<PathBuf,String>{
    if folder==Folder::Root{return Err("Sélectionnez une catégorie".into());}
    Ok(ensure(db,id,reference)?.join(folder.name()))
}
pub fn list(db:&Path,id:i64,reference:&str,folder:Folder)->Result<Vec<CaseEntry>,String>{
    let dir=category(db,id,reference,folder)?;
    let mut result=Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e|e.to_string())?{
        let entry=entry.map_err(|e|e.to_string())?;
        let Ok(m)=safe_meta(&entry.path()) else{continue};
        if !m.is_file()&&!m.is_dir(){continue;}
        let Ok(name)=entry.file_name().into_string() else{continue};
        result.push(CaseEntry{folder,name,bytes:m.len(),directory:m.is_dir()});
        if result.len()>5000{return Err("Plus de 5 000 éléments : utilisez l’Explorateur.".into());}
    }
    result.sort_by(|a,b|b.directory.cmp(&a.directory).then_with(||a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(result)
}
pub fn list_all(db:&Path,id:i64,reference:&str)->Result<Vec<CaseEntry>,String>{
    let mut entries=Vec::new();
    for folder in Folder::ALL{
        entries.extend(list(db,id,reference,folder)?);
        if entries.len()>5000{return Err("Plus de 5 000 éléments : utilisez l’Explorateur.".into());}
    }
    entries.sort_by(|a,b|a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(||a.folder.name().cmp(b.folder.name())));
    Ok(entries)
}
fn valid_name(name:&str)->bool{
    !name.is_empty()&&name!="."&&name!=".."&&!name.ends_with(['.',' '])&&!name.chars().any(|c|c.is_control()||"<>:\\/\"|?*".contains(c))&&
    std::path::Path::new(name).components().count()==1
}
/// Resolve only an explicitly named member of the exact legacy order category.
pub(crate) fn migration_source(db:&Path,id:i64,reference:&str,folder:Folder,name:&str)->Result<PathBuf,String>{
    if !valid_name(name){return Err("Nom de fichier invalide.".into());}
    let path=category(db,id,reference,folder)?.join(name);
    let m=safe_meta(&path)?;
    if !m.is_file()&&!m.is_dir(){return Err("Type non pris en charge.".into());}
    Ok(path)
}
pub fn import_file(db:&Path,id:i64,reference:&str,folder:Folder,source:&Path)->Result<String,String>{
    let dir=category(db,id,reference,folder)?;
    let meta=safe_meta(source)?;
    if !meta.is_file(){return Err("Sélectionnez un fichier ordinaire.".into());}
    let name=source.file_name().and_then(|n|n.to_str()).filter(|n|valid_name(n)).ok_or("Nom de fichier non valide")?;
    crate::integrations::import_policy::validate_folder_file(source,name,folder)?;
    let target=dir.join(name);
    let mut input=std::fs::File::open(source).map_err(|e|e.to_string())?;
    let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{"Un fichier de ce nom existe déjà ; aucun écrasement.".into()}else{e.to_string()})?;
    let copied=std::io::copy(&mut input,&mut out).and_then(|n|{out.sync_all()?;Ok(n)});
    drop(out);
    match copied{
        Ok(n) if n==meta.len()=>match crate::integrations::import_policy::validate_folder_file(&target,name,folder){Ok(())=>Ok(name.into()),Err(e)=>{let _=std::fs::remove_file(&target);Err(e)}},
        Ok(_)=>{let _=std::fs::remove_file(&target);Err("Le fichier source a changé pendant la copie.".into())},
        Err(e)=>{let _=std::fs::remove_file(&target);Err(e.to_string())}
    }
}
pub fn pdf_path(db:&Path,id:i64,reference:&str,folder:Folder,name:&str)->Result<PathBuf,String>{
    if !valid_name(name)||!Path::new(name).extension().is_some_and(|e|e.eq_ignore_ascii_case("pdf")){return Err("Fichier PDF requis.".into());}
    let path=category(db,id,reference,folder)?.join(name);
    let meta=safe_meta(&path)?;
    if !meta.is_file(){return Err("Fichier PDF requis.".into());}
    Ok(path)
}
pub fn reveal(db:&Path,id:i64,reference:&str,folder:Folder,name:&str)->Result<(),String>{
    if !valid_name(name){return Err("Nom invalide".into());}
    let path=category(db,id,reference,folder)?.join(name);
    let m=safe_meta(&path)?;
    if !m.is_file()&&!m.is_dir(){return Err("Type non pris en charge".into());}
    #[cfg(windows)]{
        // Reveal, do not automatically execute potentially active CAD or document files.
        let arg=format!("/select,{}",path.display());
        std::process::Command::new("explorer.exe").arg(arg).spawn().map(|_|()).map_err(|e|e.to_string())
    }
    #[cfg(not(windows))]{let _=path;Err("Windows requis".into())}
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
        let src=base.join("upper.stl");std::fs::write(&src,b"scan").unwrap();
        assert_eq!(super::import_file(&db,42,"../CON",super::Folder::Scans,&src).unwrap(),"upper.stl");
        assert!(super::import_file(&db,42,"../CON",super::Folder::Scans,&src).is_err());
        assert_eq!(super::list(&db,42,"../CON",super::Folder::Scans).unwrap().len(),2);
        assert!(super::import_file(&db,42,"../CON",super::Folder::Root,&src).is_err());
        assert!(!super::valid_name("../test.stl"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
