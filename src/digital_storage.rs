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
struct Pending(Option<PathBuf>);
impl Drop for Pending{fn drop(&mut self){if let Some(path)=&self.0{let _=std::fs::remove_dir_all(path);}}}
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
    import_reviewed(db,actor,source,category,false)
}
fn import_reviewed(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory,allow_duplicate:bool)->Result<i64,String>{
    let current=crate::auth::current(db,actor.id)?;
    if current.session_version!=actor.session_version||current.role!=actor.role{return Err("Session indisponible.".into());}
    let m=meta(source)?;
    let base=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?;
    let canonical_base=base.canonicalize().map_err(|e|e.to_string())?;
    let canonical_source=source.canonicalize().map_err(|e|e.to_string())?;
    if canonical_source.starts_with(&canonical_base)||canonical_base.starts_with(&canonical_source){return Err("Choisissez une source extérieure aux données actives.".into());}
    if m.is_dir(){return import_project(db,actor,source,category,allow_duplicate);}
    if !m.is_file()||m.len()>MAX_BYTES{return Err("Fichier ordinaire de 8 Gio maximum requis.".into());}
    let name=source.file_name().and_then(|n|n.to_str()).ok_or("Nom de fichier invalide.")?;
    if !allow_duplicate{let (bytes,digest)=hash(source)?;crate::database::check_duplicate(db,actor,bytes,&digest)?;}
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("digital");
    dir(&root)?;
    let mut random=[0u8;32];OsRng.try_fill_bytes(&mut random).map_err(|e|e.to_string())?;
    let key=random.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    // Exclusive per-asset directory; no rename over an existing payload.
    let target=root.join(&key);std::fs::create_dir(&target).map_err(|e|e.to_string())?;
    let mut guard=Pending(Some(target.clone()));
    let payload=target.join("payload");
    let mut input=std::fs::File::open(source).map_err(|e|e.to_string())?;
    let mut output=std::fs::OpenOptions::new().create_new(true).write(true).open(&payload).map_err(|e|e.to_string())?;
    let mut digest=Sha256::new();let mut size=0u64;let mut buf=[0u8;65536];
    loop{let n=input.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}size+=n as u64;if size>MAX_BYTES{return Err("Fichier trop volumineux.".into());}digest.update(&buf[..n]);output.write_all(&buf[..n]).map_err(|e|e.to_string())?;}
    output.sync_all().map_err(|e|e.to_string())?;drop(output);
    let digest=format!("{:x}",digest.finalize());
    if size!=m.len()||hash(source)?!=(size,digest.clone())||hash(&payload)?!=(size,digest.clone()){return Err("Fichier modifié pendant la copie.".into());}
    let id=crate::database::stage_asset(db,actor,&key,name,size,&digest,category,allow_duplicate)?;
    // Once metadata exists, preserve the payload if the final transaction fails.
    // Reconciliation will handle interrupted staged rows/orphan directories.
    guard.0=None;
    crate::database::finish_asset(db,actor,id,&key)?;
    Ok(id)
}
pub(crate) fn max_items()->usize{MAX_ITEMS}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn imports_preserve_sources_and_distinct_identity(){
        let root=std::env::temp_dir().join(format!("novalab-digital-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();
        let db=root.join("lab/data/novalab.db");crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let source=root.join("test.stl");std::fs::write(&source,b"fixture").unwrap();
        let a=import_file(&db,&actor,&source).unwrap();assert_eq!(import_file(&db,&actor,&source).unwrap_err(),crate::database::DUPLICATE_MESSAGE);
        assert_eq!(crate::database::digital_inbox(&db,&actor).unwrap().len(),1);
        let b=import_reviewed(&db,&actor,&source,crate::database::AssetCategory::Unclassified,true).unwrap();assert_ne!(a,b);
        let assets=crate::database::digital_inbox(&db,&actor).unwrap();assert_eq!(assets.len(),2);assert_eq!(assets[0].sha256,assets[1].sha256);
        for asset in assets{assert_eq!(std::fs::read(root.join("lab/digital").join(asset.storage_key).join("payload")).unwrap(),b"fixture");}
        assert_eq!(std::fs::read(&source).unwrap(),b"fixture");assert!(import_file(&db,&actor,&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[derive(Debug,Clone)]
pub(crate) struct ImportEntry{pub path:PathBuf,pub category:crate::database::AssetCategory,pub allow_duplicate:bool,pub duplicate_detected:bool}
impl ImportEntry{
    pub fn new(path:PathBuf)->Self{
        let category=crate::database::AssetCategory::suggested(&path.to_string_lossy());Self{path,category,allow_duplicate:false,duplicate_detected:false}
    }
}
/// Each file is independently committed; failures remain visible and retryable.
pub(crate) fn import_batch(db:&Path,actor:&crate::auth::Account,entries:Vec<ImportEntry>)->(usize,Vec<(ImportEntry,String)>){
    let mut count=0;let mut failures=Vec::new();
    for mut entry in entries{
        match import_reviewed(db,actor,&entry.path,entry.category,entry.allow_duplicate){Ok(_)=>count+=1,Err(e)=>{entry.duplicate_detected=e==crate::database::DUPLICATE_MESSAGE;entry.allow_duplicate=false;failures.push((entry,e));}}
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
    if meta(&source)?.is_dir(){
        let manifest=tree_manifest(&source)?;
        if manifest_identity(&manifest)!=(bytes,expected.to_owned()){return Err("Intégrité du projet non confirmée.".into());}
        let target=dest.join(name);
        std::fs::create_dir(&target).map_err(|e|e.to_string())?;
        let mut guard=Pending(Some(target.clone()));
        copy_tree(&source,&target,&manifest)?;
        if tree_manifest(&target)?!=manifest||tree_manifest(&source)?!=manifest{return Err("Projet modifié pendant la copie.".into());}
        guard.0=None;return Ok(target);
    }
    if hash(&source)?!=(bytes,expected.to_owned()){return Err("Intégrité du fichier non confirmée.".into());}
    let target=dest.join(name);
    let mut input=std::fs::File::open(&source).map_err(|e|e.to_string())?;
    let mut output=std::fs::OpenOptions::new().create_new(true).write(true).open(&target).map_err(|e|e.to_string())?;
    let result=std::io::copy(&mut input,&mut output).and_then(|_|output.sync_all());
    drop(output);
    if result.is_err()||hash(&target).ok()!=Some((bytes,expected.to_owned())){let _=std::fs::remove_file(&target);return Err("Copie non vérifiée.".into());}
    Ok(target)
}

const MAX_TREE_ENTRIES:usize=20000;
const MAX_TREE_DEPTH:usize=64;
const MAX_TREE_BYTES:u64=64*1024*1024*1024;
#[derive(Debug,Clone,PartialEq,Eq)]
struct TreeEntry{relative:PathBuf,directory:bool,bytes:u64,hash:String}
fn safe_component(name:&str)->bool{
    if name.is_empty()||matches!(name,"."|"..")||name.ends_with(['.',' '])||name.chars().any(|c|c.is_control()||"<>:\\/\"|?*".contains(c)){return false;}
    let stem=name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$")&&!((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.chars().count()==4&&stem.chars().last().is_some_and(|c|c.is_ascii_digit()||matches!(c,'¹'|'²'|'³')))
}
fn tree_manifest(root:&Path)->Result<Vec<TreeEntry>,String>{
    fn walk(root:&Path,relative:&Path,depth:usize,entries:&mut Vec<TreeEntry>,total:&mut u64)->Result<(),String>{
        if depth>MAX_TREE_DEPTH{return Err("Projet trop profond.".into());}
        let current=root.join(relative);
        if !meta(&current)?.is_dir(){return Err("Dossier non valide.".into());}
        for item in std::fs::read_dir(&current).map_err(|e|e.to_string())?{
            let item=item.map_err(|e|e.to_string())?;
            if entries.len()>=MAX_TREE_ENTRIES{return Err("Projet : limite de 20 000 éléments.".into());}
            let name=item.file_name();let name=name.to_str().filter(|n|safe_component(n)).ok_or("Nom de fichier non compatible avec Windows.")?;
            let path=relative.join(name);let full=root.join(&path);let m=meta(&full)?;
            if m.is_dir(){
                entries.push(TreeEntry{relative:path.clone(),directory:true,bytes:0,hash:String::new()});
                walk(root,&path,depth+1,entries,total)?;
            }else if m.is_file(){
                let (bytes,hash)=hash(&full)?;*total=total.checked_add(bytes).ok_or("Projet trop volumineux.")?;
                if *total>MAX_TREE_BYTES{return Err("Projet : limite de 64 Gio.".into());}
                entries.push(TreeEntry{relative:path,directory:false,bytes,hash});
            }else{return Err("Type de fichier non pris en charge.".into());}
        }
        Ok(())
    }
    let mut entries=Vec::new();let mut total=0;walk(root,Path::new(""),0,&mut entries,&mut total)?;
    entries.sort_by(|a,b|a.relative.cmp(&b.relative));
    // Reject case-insensitive collisions before copying onto Windows.
    let mut names=std::collections::BTreeSet::new();
    for entry in &entries{if !names.insert(entry.relative.to_string_lossy().to_lowercase()){return Err("Noms de fichiers en conflit.".into());}}
    Ok(entries)
}
fn manifest_identity(entries:&[TreeEntry])->(u64,String){
    let mut digest=Sha256::new();digest.update(b"Novalab-project-tree-v1\\0");
    let mut bytes=0;
    for entry in entries{
        let name=entry.relative.components().map(|c|c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        digest.update((name.len() as u64).to_le_bytes());digest.update(name.as_bytes());digest.update([entry.directory as u8]);
        digest.update(entry.bytes.to_le_bytes());digest.update(entry.hash.as_bytes());bytes+=entry.bytes;
    }
    (bytes,format!("{:x}",digest.finalize()))
}
fn copy_tree(source:&Path,target:&Path,entries:&[TreeEntry])->Result<(),String>{
    for entry in entries{
        let from=source.join(&entry.relative);let to=target.join(&entry.relative);
        if entry.directory{
            if !meta(&from)?.is_dir(){return Err("Structure du projet modifiée.".into());}
            std::fs::create_dir(&to).map_err(|e|e.to_string())?;
        }else{
            if !meta(&from)?.is_file(){return Err("Fichier non valide.".into());}
            let mut input=std::fs::File::open(&from).map_err(|e|e.to_string())?;
            let mut output=std::fs::OpenOptions::new().create_new(true).write(true).open(&to).map_err(|e|e.to_string())?;
            // Bound copying even if an external program grows the source.
            let copied=std::io::copy(&mut Read::by_ref(&mut input).take(entry.bytes+1),&mut output).map_err(|e|e.to_string())?;
            output.sync_all().map_err(|e|e.to_string())?;
            if copied!=entry.bytes{return Err("Taille du fichier modifiée.".into());}
        }
    }
    Ok(())
}
fn import_project(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory,allow_duplicate:bool)->Result<i64,String>{
    let name=source.file_name().and_then(|n|n.to_str()).filter(|n|safe_component(n)).ok_or("Nom du projet invalide.")?;
    let manifest=tree_manifest(source)?;let (bytes,digest)=manifest_identity(&manifest);
    if !allow_duplicate{crate::database::check_duplicate(db,actor,bytes,&digest)?;}
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("digital");dir(&root)?;
    let mut random=[0u8;32];OsRng.try_fill_bytes(&mut random).map_err(|e|e.to_string())?;
    let key=random.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    let target=root.join(&key);std::fs::create_dir(&target).map_err(|e|e.to_string())?;
    let mut guard=Pending(Some(target.clone()));let payload=target.join("payload");
    std::fs::create_dir(&payload).map_err(|e|e.to_string())?;
    copy_tree(source,&payload,&manifest)?;
    if tree_manifest(source)?!=manifest||tree_manifest(&payload)?!=manifest{return Err("Projet modifié pendant la copie.".into());}
    let id=crate::database::stage_asset(db,actor,&key,name,bytes,&digest,category,allow_duplicate)?;
    guard.0=None;crate::database::finish_asset(db,actor,id,&key)?;Ok(id)
}
#[cfg(test)]mod project_tests{
    use super::*;
    #[test]fn hierarchy_integrity_and_export(){
        let root=std::env::temp_dir().join(format!("novalab-project-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _cleanup=Pending(Some(root.clone()));
        let source=root.join("source/Project");let lab=root.join("lab");let out=root.join("out");
        std::fs::create_dir_all(source.join("textures/empty")).unwrap();std::fs::create_dir_all(lab.join("data")).unwrap();std::fs::create_dir_all(&out).unwrap();
        std::fs::write(source.join("design.blend"),b"fictional project").unwrap();std::fs::write(source.join("textures/model.stl"),b"mesh").unwrap();
        let db=lab.join("data/novalab.db");crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        import_classified(&db,&actor,&source,crate::database::AssetCategory::Cad).unwrap();
        assert_eq!(import_classified(&db,&actor,&source,crate::database::AssetCategory::Cad).unwrap_err(),crate::database::DUPLICATE_MESSAGE);
        let asset=crate::database::digital_inbox(&db,&actor).unwrap().remove(0);
        let target=export_payload(&db,&asset.storage_key,&asset.original_name,asset.bytes as u64,&asset.sha256,&out).unwrap();
        assert_eq!(tree_manifest(&source).unwrap(),tree_manifest(&target).unwrap());assert!(target.join("textures/empty").is_dir());
        assert!(export_payload(&db,&asset.storage_key,&asset.original_name,asset.bytes as u64,&asset.sha256,&out).is_err());
        let payload=lab.join("digital").join(&asset.storage_key).join("payload");std::fs::write(payload.join("design.blend"),b"altered").unwrap();
        assert!(export_payload(&db,&asset.storage_key,"Other",asset.bytes as u64,&asset.sha256,&out).is_err());
        assert!(!out.join("Other").exists());
    }
}
