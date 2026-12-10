//! Local opaque asset storage. No execution, parsing or implicit association.
use std::{path::{Path,PathBuf},io::{Read,Write}};
use sha2::{Digest,Sha256};
use rand_core::{OsRng,RngCore};
const MAX_ITEMS:usize=500;
const MAX_BYTES:u64=8*1024*1024*1024;
fn meta(path:&Path)->Result<std::fs::Metadata,String>{
    let m=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if m.file_type().is_symlink(){return Err("Lien symbolique refusé.".into());}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Point de réanalyse refusé.".into());}}
    Ok(m)
}
fn dir(path:&Path)->Result<(),String>{
    match std::fs::create_dir(path){Ok(())=>{},Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(e.to_string())}
    if !meta(path)?.is_dir(){return Err("Dossier de stockage invalide.".into());}Ok(())
}
struct Pending(PathBuf);
impl Drop for Pending{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn hash(path:&Path)->Result<(u64,String),String>{
    if !meta(path)?.is_file(){return Err("Fichier ordinaire requis.".into());}
    let mut f=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut h=Sha256::new();let mut size=0u64;let mut buf=[0u8;65536];
    loop{let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}size+=n as u64;if size>MAX_BYTES{return Err("Fichier trop volumineux.".into());}h.update(&buf[..n]);}
    Ok((size,format!("{:x}",h.finalize())))
}
pub(crate) fn import_file(db:&Path,actor:&crate::auth::Account,source:&Path)->Result<i64,String>{
    import_classified(db,actor,source,crate::database::AssetCategory::Unclassified)
}
pub(crate) fn import_classified(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory)->Result<i64,String>{
    if actor.role!=crate::auth::Role::Admin{return Err("Import numérique réservé à l’administrateur pendant cette étape.".into());}
    let m=meta(source)?;if !m.is_file()||m.len()>MAX_BYTES{return Err("Fichier ordinaire de 8 Gio maximum requis.".into());}
    let name=source.file_name().and_then(|n|n.to_str()).ok_or("Nom de fichier invalide.")?;
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("digital");
    dir(&root)?;
    let mut random=[0u8;32];OsRng.try_fill_bytes(&mut random).map_err(|e|e.to_string())?;
    let key=random.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    // Exclusive per-asset directory; no rename over an existing payload.
    let target=root.join(&key);std::fs::create_dir(&target).map_err(|e|e.to_string())?;
    let guard=Pending(target.clone());
    let payload=target.join("payload");
    let mut input=std::fs::File::open(source).map_err(|e|e.to_string())?;
    let mut output=std::fs::OpenOptions::new().create_new(true).write(true).open(&payload).map_err(|e|e.to_string())?;
    let mut digest=Sha256::new();let mut size=0u64;let mut buf=[0u8;65536];
    loop{let n=input.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}size+=n as u64;if size>MAX_BYTES{return Err("Fichier trop volumineux.".into());}digest.update(&buf[..n]);output.write_all(&buf[..n]).map_err(|e|e.to_string())?;}
    output.sync_all().map_err(|e|e.to_string())?;drop(output);
    let digest=format!("{:x}",digest.finalize());
    if size!=m.len()||hash(source)?!=(size,digest.clone())||hash(&payload)?!=(size,digest.clone()){return Err("Fichier modifié pendant la copie.".into());}
    let id=crate::database::stage_asset(db,actor,&key,name,size,&digest,category)?;
    // Once metadata exists, preserve the payload if the final transaction fails.
    // Reconciliation will handle interrupted staged rows/orphan directories.
    let _preserved=std::mem::ManuallyDrop::new(guard);
    crate::database::finish_asset(db,actor,id,&key)?;
    Ok(id)
}
pub(crate) fn max_items()->usize{MAX_ITEMS}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn imports_preserve_sources_and_distinct_identity(){
        let root=std::env::temp_dir().join(format!("novalab-digital-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let db=root.join("data/novalab.db");crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let source=root.join("test.stl");std::fs::write(&source,b"fixture").unwrap();
        let a=import_file(&db,&actor,&source).unwrap();let b=import_file(&db,&actor,&source).unwrap();assert_ne!(a,b);
        let assets=crate::database::digital_inbox(&db,&actor).unwrap();assert_eq!(assets.len(),2);assert_eq!(assets[0].sha256,assets[1].sha256);
        for asset in assets{assert_eq!(std::fs::read(root.join("digital").join(asset.storage_key).join("payload")).unwrap(),b"fixture");}
        assert_eq!(std::fs::read(&source).unwrap(),b"fixture");assert!(import_file(&db,&actor,&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[derive(Debug,Clone)]
pub(crate) struct ImportEntry{pub path:PathBuf,pub category:crate::database::AssetCategory}
impl ImportEntry{
    pub fn new(path:PathBuf)->Self{
        let category=crate::database::AssetCategory::suggested(&path.to_string_lossy());Self{path,category}
    }
}
/// Each file is independently committed; failures remain visible and retryable.
pub(crate) fn import_batch(db:&Path,actor:&crate::auth::Account,entries:Vec<ImportEntry>)->(usize,Vec<(ImportEntry,String)>){
    let mut count=0;let mut failures=Vec::new();
    for entry in entries{
        match import_classified(db,actor,&entry.path,entry.category){Ok(_)=>count+=1,Err(e)=>failures.push((entry,e))}
    }
    (count,failures)
}

pub(crate) fn export_payload(db:&Path,key:&str,name:&str,bytes:u64,expected:&str,folder:&Path)->Result<PathBuf,String>{
    if key.len()!=64||!key.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')){return Err("Identifiant invalide.".into());}
    if name.is_empty()||matches!(name,"."|"..")||name.ends_with(['.',' '])||name.chars().any(|c|c.is_control()||"<>:\\/\"|?*".contains(c)){return Err("Nom de fichier invalide.".into());}
    let stem=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    if matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL")||((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.len()==4&&stem.as_bytes()[3].is_ascii_digit()){return Err("Nom Windows réservé.".into());}
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?;
    let digital=root.join("digital");let entry=digital.join(key);
    if !meta(&digital)?.is_dir()||!meta(&entry)?.is_dir()||!meta(folder)?.is_dir(){return Err("Dossier non valide.".into());}
    let dest=folder.canonicalize().map_err(|e|e.to_string())?;
    if dest.starts_with(root.canonicalize().map_err(|e|e.to_string())?){return Err("Choisissez un dossier extérieur aux données actives.".into());}
    let source=entry.join("payload");
    if hash(&source)?!=(bytes,expected.to_owned()){return Err("Intégrité du fichier non confirmée.".into());}
    let target=dest.join(name);
    let mut input=std::fs::File::open(&source).map_err(|e|e.to_string())?;
    let mut output=std::fs::OpenOptions::new().create_new(true).write(true).open(&target).map_err(|e|e.to_string())?;
    let result=std::io::copy(&mut input,&mut output).and_then(|_|output.sync_all());
    drop(output);
    if result.is_err()||hash(&target).ok()!=Some((bytes,expected.to_owned())){let _=std::fs::remove_file(&target);return Err("Copie non vérifiée.".into());}
    Ok(target)
}
