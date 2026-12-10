use rusqlite::{Connection,OpenFlags,backup::{Backup,StepResult}};
use std::path::{Path,PathBuf};
use std::time::{Duration,Instant,SystemTime,UNIX_EPOCH};
const MIN_BACKUP_VERSION:i64=25;
fn check(c:&Connection)->Result<(),String>{
    let integrity:String=c.query_row("PRAGMA integrity_check",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if integrity!="ok"{return Err("Base corrompue.".into());}
    let version:i64=c.query_row("SELECT version FROM schema_version",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !(MIN_BACKUP_VERSION..=crate::database::SCHEMA_VERSION).contains(&version){return Err(format!("Version de sauvegarde incompatible ({MIN_BACKUP_VERSION} à {} requise).",crate::database::SCHEMA_VERSION));}
    if c.query_row("SELECT COUNT(*) FROM schema_version",[],|r|r.get::<_,i64>(0)).map_err(|e|e.to_string())?!=1{return Err("Version de base ambiguë.".into());}
    let admin:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE role='admin' AND active=1)",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !admin{return Err("Aucun administrateur actif dans la sauvegarde.".into());}
    let mut s=c.prepare("PRAGMA foreign_key_check").map_err(|e|e.to_string())?;
    if s.exists([]).map_err(|e|e.to_string())?{return Err("Relations invalides dans la sauvegarde.".into());}
    Ok(())
}
fn copy(src:&Connection,dst:&mut Connection)->Result<(),String>{
    let b=Backup::new(src,dst).map_err(|e|e.to_string())?;
    let deadline=Instant::now()+Duration::from_secs(120);
    loop{
        match b.step(128).map_err(|e|e.to_string())?{
            StepResult::Done=>return Ok(()),
            StepResult::More=>{},
            StepResult::Busy|StepResult::Locked=>std::thread::sleep(Duration::from_millis(50)),
            _=>return Err("État de sauvegarde inattendu.".into()),
        }
        if Instant::now()>=deadline{return Err("Sauvegarde interrompue : base occupée ou copie trop longue.".into());}
    }
}
// Verify all required tables and triggers against the application schema.
// Older supported snapshots are checked after migration, not before.
fn check_current(c:&Connection)->Result<(),String>{
    check(c)?;
    let version:i64=c.query_row("SELECT version FROM schema_version",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if version!=crate::database::SCHEMA_VERSION{return Err("Migration de sauvegarde incomplète.".into());}
    let mut expected=Connection::open_in_memory().map_err(|e|e.to_string())?;
    crate::database::initialize_connection(&mut expected).map_err(|e|e.to_string())?;
    let mut q=expected.prepare("SELECT type,name FROM sqlite_schema WHERE type IN ('table','trigger') AND name NOT LIKE 'sqlite_%'").map_err(|e|e.to_string())?;
    let rows=q.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).map_err(|e|e.to_string())?;
    for row in rows{
        let (kind,name)=row.map_err(|e|e.to_string())?;
        let exists:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type=?1 AND name=?2)",rusqlite::params![kind,name],|r|r.get(0)).map_err(|e|e.to_string())?;
        if !exists{return Err(format!("Schéma incomplet : {name}."));}
        if kind=="table"{
            let columns=|db:&Connection|->Result<Vec<String>,String>{
                let mut stmt=db.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY name").map_err(|e|e.to_string())?;
                let rows=stmt.query_map([&name],|r|r.get::<_,String>(0)).map_err(|e|e.to_string())?;
                rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())
            };
            let actual=columns(c)?;
            if columns(&expected)?.iter().any(|column|!actual.contains(column)){return Err(format!("Colonnes manquantes : {name}."));}
        }
    }
    Ok(())
}
pub fn directory(db:&Path)->Result<PathBuf,String>{
    Ok(db.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?.join("backups"))
}
// A failed or interrupted copy never acquires the final .sqlite name.
struct PendingFile(PathBuf);
impl Drop for PendingFile{
    fn drop(&mut self){
        let _=std::fs::remove_file(&self.0);
        for suffix in ["-journal","-wal","-shm"]{
            let mut path=self.0.as_os_str().to_os_string();path.push(suffix);
            let _=std::fs::remove_file(PathBuf::from(path));
        }
    }
}
fn pending(dir:&Path,prefix:&str)->Result<PendingFile,String>{
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let n=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let path=dir.join(format!("{prefix}-{n}.partial"));
    std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e|e.to_string())?;
    Ok(PendingFile(path))
}
pub fn create(db:&Path,dir:&Path)->Result<PathBuf,String>{
    let staged=pending(dir,"Novalab")?;
    let path=staged.0.with_extension("sqlite");
    {
        let src=Connection::open_with_flags(db,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
        let mut dst=Connection::open(&staged.0).map_err(|e|e.to_string())?;
        copy(&src,&mut dst)?;
        check_current(&dst)?;
        dst.pragma_update(None,"journal_mode","DELETE").map_err(|e|e.to_string())?;
        dst.close().map_err(|(_,e)|e.to_string())?;
    }
    std::fs::OpenOptions::new().write(true).open(&staged.0).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;
    // Same-directory publication; Windows rename refuses an existing file.
    #[cfg(windows)]
    std::fs::rename(&staged.0,&path).map_err(|e|format!("Publication de la sauvegarde impossible : {e}"))?;
    #[cfg(not(windows))]
    std::fs::hard_link(&staged.0,&path).map_err(|e|format!("Publication de la sauvegarde impossible : {e}"))?;
    Ok(path)
}
pub fn daily(db:&Path)->Result<Option<PathBuf>,String>{
    if !crate::database::daily_backup_enabled(db).map_err(|e|e.to_string())?{return Ok(None);}
    let dir=directory(db)?;
    let c=crate::database::open(db).map_err(|e|e.to_string())?;
    let today:String=c.query_row("SELECT date('now','localtime')",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    let last:String=c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='last_daily_backup'),'')",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    let last_file:String=c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='last_daily_backup_file'),'')",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if last==today&&!last_file.is_empty()&&Path::new(&last_file).file_name().and_then(|n|n.to_str())==Some(last_file.as_str())&&dir.join(&last_file).is_file(){return Ok(None);}
    let p=create(db,&dir)?;
    let name=p.file_name().and_then(|n|n.to_str()).ok_or("Nom de sauvegarde invalide.")?;
    let tx=c.unchecked_transaction().map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO preferences(key,value) VALUES('last_daily_backup',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[today]).map_err(|e|e.to_string())?;
    tx.execute("INSERT INTO preferences(key,value) VALUES('last_daily_backup_file',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[name]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e|e.to_string())?;
    Ok(Some(p))
}
pub fn restore(db:&Path,source:&Path,dir:&Path)->Result<PathBuf,String>{
    let _lock=crate::digital_storage::storage_lock(db)?;
    if std::fs::canonicalize(db).map_err(|e|e.to_string())?==std::fs::canonicalize(source).map_err(|e|e.to_string())?{return Err("La source est la base active.".into());}
    let src=Connection::open_with_flags(source,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
    // Stage on disk so large databases do not require a second full copy in RAM.
    let pending=pending(dir,"Restore")?;
    let mut staged=Connection::open(&pending.0).map_err(|e|e.to_string())?;
    copy(&src,&mut staged)?;
    check(&staged)?;
    // All upgrades and structural validation happen off the live database.
    // SQLite's backup API commits the destination only on completion.
    crate::database::initialize_connection(&mut staged).map_err(|e|format!("Migration de la sauvegarde impossible : {e}"))?;
    check_current(&staged)?;
    // A DB-only rollback must not detach or replace the digital registry.
    let live=crate::database::open(db).map_err(|e|e.to_string())?;
    for c in [&live,&staged]{
        let has_assets:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM digital_assets)",[],|r|r.get(0)).map_err(|e|e.to_string())?;
        if has_assets{return Err("Restauration SQLite seule indisponible avec des fichiers numériques. Utilisez une sauvegarde complète.".into());}
    }
    drop(live);
    let safety=create(db,dir)?;
    let mut dst=crate::database::open(db).map_err(|e|e.to_string())?;
    copy(&staged,&mut dst).map_err(|e|format!("Restauration interrompue : {e}. Copie de sécurité : {}",safety.display()))?;
    check_current(&dst).map_err(|e|format!("Vérification après restauration impossible : {e}. Copie de sécurité : {}",safety.display()))?;
    Ok(safety)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn roundtrip(){
        let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("novalab-backup-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        let db=dir.join("live.sqlite");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        crate::database::add_dentist(&db,"Dr Exemple").unwrap();
        let saved=create(&db,&dir).unwrap();
        assert_eq!(saved.extension().and_then(|s|s.to_str()),Some("sqlite"));
        assert!(!std::fs::read_dir(&dir).unwrap().any(|e|e.unwrap().path().extension().is_some_and(|x|x=="partial")));
        // Failed publication cannot leave a finished-looking file.
        let empty=dir.join("empty.sqlite");Connection::open(&empty).unwrap();
        assert!(create(&empty,&dir).is_err());
        assert!(!std::fs::read_dir(&dir).unwrap().any(|e|e.unwrap().path().extension().is_some_and(|x|x=="partial")));
        crate::database::add_dentist(&db,"Dr Autre").unwrap();
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        let invalid=dir.join("invalid.sqlite");std::fs::write(&invalid,b"not sqlite").unwrap();
        assert!(restore(&db,&invalid,&dir).is_err());
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        let malformed=dir.join("malformed.sqlite");
        std::fs::copy(&saved,&malformed).unwrap();
        let bad=Connection::open(&malformed).unwrap();
        bad.execute_batch("DROP TRIGGER tariff_history_no_delete;").unwrap();drop(bad);
        assert!(restore(&db,&malformed,&dir).is_err());
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        // An older schema whose migration fails must never replace the live database.
        let incompatible=dir.join("incompatible.sqlite");
        std::fs::copy(&saved,&incompatible).unwrap();
        let bad=Connection::open(&incompatible).unwrap();
        bad.execute("UPDATE schema_version SET version=28",[]).unwrap();drop(bad);
        assert!(restore(&db,&incompatible,&dir).is_err());
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        let safety=restore(&db,&saved,&dir).unwrap();
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),1);
        assert_eq!(crate::database::load_dentists(&safety).unwrap().len(),2);
        assert!(!std::fs::read_dir(&dir).unwrap().any(|e|e.unwrap().path().extension().is_some_and(|x|x=="partial")));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// Versioned local bundle. No cloud transport and no automatic execution.
#[derive(serde::Serialize,serde::Deserialize,Clone,Debug,PartialEq,Eq)]
struct BundleEntry{path:String,bytes:u64,sha256:String}
#[derive(serde::Serialize,serde::Deserialize)]
struct BundleManifest{format:u32,entries:Vec<BundleEntry>,directories:Vec<String>}
struct PendingBundle(PathBuf);
impl Drop for PendingBundle{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
fn safe_bundle_meta(path:&Path)->Result<std::fs::Metadata,String>{
    let m=std::fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if m.file_type().is_symlink(){return Err("Lien symbolique refusé dans la sauvegarde.".into());}
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return Err("Point de réanalyse Windows refusé dans la sauvegarde.".into());}}
    Ok(m)
}
fn bundle_name(path:&Path)->Result<String,String>{
    path.components().map(|c|match c{std::path::Component::Normal(n)=>n.to_str().filter(|s|!s.contains('\\')&&!s.contains(':')).map(str::to_owned).ok_or("Nom de fichier non pris en charge.".to_owned()),_=>Err("Chemin de sauvegarde invalide.".into())}).collect::<Result<Vec<_>,_>>().map(|v|v.join("/"))
}
fn hash_file(path:&Path)->Result<(u64,String),String>{
    use std::io::Read;use sha2::{Sha256,Digest};
    let m=safe_bundle_meta(path)?;if !m.is_file(){return Err("Fichier ordinaire requis.".into());}
    let mut f=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut h=Sha256::new();let mut size=0u64;let mut buf=[0u8;65536];
    loop{let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}h.update(&buf[..n]);size+=n as u64;}
    if size!=m.len(){return Err("Fichier modifié pendant la lecture.".into());}
    Ok((size,format!("{:x}",h.finalize())))
}
fn scan_bundle(root:&Path,rel:&Path,entries:&mut Vec<BundleEntry>,dirs:&mut Vec<String>,depth:usize)->Result<(),String>{
    if depth>68{return Err("Arborescence trop profonde.".into());}
    let path=root.join(rel);let m=safe_bundle_meta(&path)?;
    if m.is_dir(){
        if !rel.as_os_str().is_empty(){dirs.push(bundle_name(rel)?);}
        for item in std::fs::read_dir(&path).map_err(|e|e.to_string())?{
            let item=item.map_err(|e|e.to_string())?;
            scan_bundle(root,&rel.join(item.file_name()),entries,dirs,depth+1)?;
        }
    }else if m.is_file(){
        let (bytes,sha256)=hash_file(&path)?;entries.push(BundleEntry{path:bundle_name(rel)?,bytes,sha256});
    }else{return Err("Type de fichier non pris en charge.".into());}
    Ok(())
}
fn copy_bundle_file(src:&Path,dst:&Path,expected:&BundleEntry)->Result<(),String>{
    safe_bundle_meta(src)?;
    let mut input=std::fs::File::open(src).map_err(|e|e.to_string())?;
    let mut output=std::fs::OpenOptions::new().write(true).create_new(true).open(dst).map_err(|e|e.to_string())?;
    std::io::copy(&mut input,&mut output).and_then(|_|output.sync_all()).map_err(|e|e.to_string())?;
    drop(output);
    if hash_file(dst)?!=(expected.bytes,expected.sha256.clone()){return Err(format!("Fichier modifié pendant la copie : {}",expected.path));}
    Ok(())
}
fn inventory(root:&Path)->Result<(Vec<BundleEntry>,Vec<String>),String>{
    let mut files=vec![];let mut dirs=vec![];
    for folder in ["cases","exports","digital"]{
        match std::fs::symlink_metadata(root.join(folder)){
            Ok(_)=>scan_bundle(root,Path::new(folder),&mut files,&mut dirs,0)?,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
            Err(e)=>return Err(e.to_string())
        }
    }
    files.sort_by(|a,b|a.path.cmp(&b.path));dirs.sort();Ok((files,dirs))
}
pub fn create_complete(db:&Path)->Result<PathBuf,String>{
    let dir=directory(db)?;std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    create_complete_at(db,&dir)
}
/// Explicit, existing destination only. Never fall back to the local drive
/// when an external disk is disconnected.
pub fn create_complete_at(db:&Path,destination:&Path)->Result<PathBuf,String>{
    let _lock=crate::digital_storage::storage_lock(db)?;
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab introuvable.")?;
    if !safe_bundle_meta(destination)?.is_dir(){return Err("Choisissez un dossier de destination existant.".into());}
    let dir=std::fs::canonicalize(destination).map_err(|e|e.to_string())?;
    let canonical_root=std::fs::canonicalize(root).map_err(|e|e.to_string())?;
    if dir==canonical_root||["cases","exports","digital","data"].iter().any(|name|dir.starts_with(canonical_root.join(name))){
        return Err("Choisissez un dossier distinct des données actives.".into());
    }
    // Never nest snapshots inside an earlier bundle or unfinished export.
    if dir.ancestors().any(|p|p.extension().is_some_and(|e|e=="novalab-backup"||e=="partial")){
        return Err("Choisissez un dossier extérieur aux sauvegardes existantes.".into());
    }
    let n=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let staged=dir.join(format!("Novalab-complet-{n}.partial"));
    std::fs::create_dir(&staged).map_err(|e|e.to_string())?;
    let guard=PendingBundle(staged.clone());
    let (files,dirs)=inventory(root)?;
    let snapshot=create(db,&staged)?;
    let saved=staged.join("database.sqlite");std::fs::rename(snapshot,&saved).map_err(|e|e.to_string())?;
    for name in &dirs{std::fs::create_dir_all(staged.join(name)).map_err(|e|e.to_string())?;}
    for entry in &files{copy_bundle_file(&root.join(&entry.path),&staged.join(&entry.path),entry)?;}
    // Detect ordinary concurrent edits, new/deleted files, and directory changes.
    // External CAD tools must still be closed for a consistent multi-file snapshot.
    if inventory(root)?!=(files.clone(),dirs.clone()){return Err("Les dossiers ont changé pendant la sauvegarde. Fermez les logiciels externes et réessayez.".into());}
    let (bytes,sha256)=hash_file(&saved)?;
    let mut entries=files;entries.push(BundleEntry{path:"database.sqlite".into(),bytes,sha256});
    let manifest=BundleManifest{format:1,entries,directories:dirs};
    let bytes=serde_json::to_vec_pretty(&manifest).map_err(|e|e.to_string())?;
    use std::io::Write;
    let mut output=std::fs::OpenOptions::new().write(true).create_new(true).open(staged.join("manifest.json")).map_err(|e|e.to_string())?;
    output.write_all(&bytes).and_then(|_|output.sync_all()).map_err(|e|e.to_string())?;drop(output);
    verify_complete(&staged)?;
    let published=staged.with_extension("novalab-backup");
    if published.exists(){return Err("Destination déjà existante.".into());}
    std::fs::rename(&staged,&published).map_err(|e|e.to_string())?;
    drop(guard);Ok(published)
}
pub fn verify_complete(path:&Path)->Result<(),String>{
    if !safe_bundle_meta(path)?.is_dir(){return Err("Dossier de sauvegarde requis.".into());}
    let manifest_path=path.join("manifest.json");
    let m=safe_bundle_meta(&manifest_path)?;
    if !m.is_file()||m.len()>64*1024*1024{return Err("Manifeste invalide.".into());}
    let manifest:BundleManifest=serde_json::from_slice(&std::fs::read(manifest_path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if manifest.format!=1{return Err("Format de sauvegarde incompatible.".into());}
    let (mut entries,dirs)=inventory(path)?;
    let (bytes,sha256)=hash_file(&path.join("database.sqlite"))?;
    entries.push(BundleEntry{path:"database.sqlite".into(),bytes,sha256});
    if entries!=manifest.entries||dirs!=manifest.directories{return Err("Contenu de sauvegarde incomplet ou modifié.".into());}
    let c=Connection::open_with_flags(path.join("database.sqlite"),OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
    check(&c)?;
    let version:i64=c.query_row("SELECT version FROM schema_version",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if version==crate::database::SCHEMA_VERSION{
        check_current(&c)?;
        crate::digital_storage::verify_ready_assets(&c,path)?;
    }else{
        // Migrate on disk to avoid loading a large legacy database into RAM.
        // Temporary snapshot is removed by PendingFile; source remains read-only.
        let scratch=pending(&std::env::temp_dir(),"Novalab-legacy-check")?;
        let mut migrated=Connection::open(&scratch.0).map_err(|e|e.to_string())?;
        copy(&c,&mut migrated)?;
        crate::database::initialize_connection(&mut migrated).map_err(|e|e.to_string())?;
        check_current(&migrated)?;
        crate::digital_storage::verify_ready_assets(&migrated,path)?;
    }
    Ok(())
}

#[cfg(test)]mod bundle_tests{
    use super::*;
    #[test]fn complete_bundle_detects_changed_file(){
        let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("novalab-bundle-{n}"));
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::create_dir_all(root.join("cases/case/Scans")).unwrap();
        std::fs::create_dir_all(root.join("exports")).unwrap();
        let db=root.join("data/novalab.db");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        std::fs::write(root.join("cases/case/Scans/model.stl"),b"scan").unwrap();
        std::fs::write(root.join("exports/invoice.pdf"),b"example").unwrap();
        assert!(create_complete_at(&db,&root.join("cases")).is_err());
        assert!(create_complete_at(&db,&root.join("missing-drive")).is_err());
        let target=root.join("external-test");std::fs::create_dir(&target).unwrap();
        let bundle=create_complete_at(&db,&target).unwrap();
        assert_eq!(bundle.parent().unwrap().canonicalize().unwrap(),target.canonicalize().unwrap());
        verify_complete(&bundle).unwrap();
        assert!(bundle.join("exports/invoice.pdf").is_file());
        let recovered=recover_complete(&bundle,&target).unwrap();
        assert_eq!(std::fs::read(recovered.join("cases/case/Scans/model.stl")).unwrap(),b"scan");
        assert_eq!(std::fs::read(recovered.join("exports/invoice.pdf")).unwrap(),b"example");
        assert!(crate::auth::login(&recovered.join("data/novalab.db"),"testadmin","Test-only-password-123").is_ok());
        assert!(recover_complete(&bundle,&bundle).is_err());
        std::fs::write(bundle.join("cases/case/Scans/model.stl"),b"changed").unwrap();
        assert!(verify_complete(&bundle).is_err());
        assert!(recover_complete(&bundle,&target).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

pub fn recover_complete(source:&Path,destination:&Path)->Result<PathBuf,String>{
    verify_complete(source)?;
    let source=std::fs::canonicalize(source).map_err(|e|e.to_string())?;
    if !safe_bundle_meta(destination)?.is_dir(){return Err("Dossier de récupération requis.".into());}
    let destination=std::fs::canonicalize(destination).map_err(|e|e.to_string())?;
    if destination.starts_with(&source)||destination.ancestors().any(|p|p.extension().is_some_and(|e|e=="novalab-backup"||e=="partial")){
        return Err("Choisissez un dossier extérieur à la sauvegarde.".into());
    }
    let (files,dirs)=inventory(&source)?;
    let (bytes,sha256)=hash_file(&source.join("database.sqlite"))?;
    let db_entry=BundleEntry{path:"database.sqlite".into(),bytes,sha256};
    let n=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let staged=destination.join(format!("Novalab-recovery-{n}.partial"));
    std::fs::create_dir(&staged).map_err(|e|e.to_string())?;
    let guard=PendingBundle(staged.clone());
    std::fs::create_dir(staged.join("data")).map_err(|e|e.to_string())?;
    let db=staged.join("data/novalab.db");
    copy_bundle_file(&source.join("database.sqlite"),&db,&db_entry)?;
    for name in &dirs{std::fs::create_dir_all(staged.join(name)).map_err(|e|e.to_string())?;}
    for entry in &files{copy_bundle_file(&source.join(&entry.path),&staged.join(&entry.path),entry)?;}
    verify_complete(&source)?;
    // Compare the extracted tree against the verified manifest, not just
    // a second reading of the source. Never trust a manifest path for writes.
    let manifest:BundleManifest=serde_json::from_slice(&std::fs::read(source.join("manifest.json")).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    let (mut extracted,extracted_dirs)=inventory(&staged)?;
    let (bytes,sha256)=hash_file(&db)?;
    extracted.push(BundleEntry{path:"database.sqlite".into(),bytes,sha256});
    if extracted!=manifest.entries||extracted_dirs!=manifest.directories{return Err("Récupération incomplète.".into());}
    {let mut c=Connection::open(&db).map_err(|e|e.to_string())?;crate::database::initialize_connection(&mut c).map_err(|e|e.to_string())?;check_current(&c)?;crate::digital_storage::verify_ready_assets(&c,&staged)?;c.pragma_update(None,"journal_mode","DELETE").map_err(|e|e.to_string())?;c.close().map_err(|(_,e)|e.to_string())?;}
    let published=staged.with_extension("recovered");
    if published.exists(){return Err("Destination déjà existante.".into());}
    std::fs::rename(&staged,&published).map_err(|e|e.to_string())?;
    drop(guard);Ok(published)
}

#[cfg(test)]
mod digital_bundle_regression{
    use super::*;
    fn fixture()->(PendingBundle,PathBuf){
        let n=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("novalab-digital-bundle-{}-{n}",std::process::id()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();
        let db=root.join("lab/data/novalab.db");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        (PendingBundle(root),db)
    }
    fn rewrite_manifest(bundle:&Path){
        let (mut entries,directories)=inventory(bundle).unwrap();
        let (bytes,sha256)=hash_file(&bundle.join("database.sqlite")).unwrap();
        entries.push(BundleEntry{path:"database.sqlite".into(),bytes,sha256});
        std::fs::write(bundle.join("manifest.json"),serde_json::to_vec_pretty(&BundleManifest{format:1,entries,directories}).unwrap()).unwrap();
    }
    #[test]fn schema51_bundle_migrates_without_changing_source(){
        let (root,db)=fixture();
        crate::database::add_dentist(&db,"Legacy fixture").unwrap();
        let bundle=create_complete_at(&db,&root.0).unwrap();
        {
            let c=Connection::open(bundle.join("database.sqlite")).unwrap();
            c.execute_batch("DROP TABLE material_recipe_cad_sources; DROP TABLE cad_stock_mappings; DROP TABLE digital_asset_revisions; DROP TABLE digital_asset_links; DROP TABLE digital_assets; UPDATE schema_version SET version=51;").unwrap();
        }
        rewrite_manifest(&bundle);
        let before=hash_file(&bundle.join("database.sqlite")).unwrap();
        verify_complete(&bundle).unwrap();
        let restored=recover_complete(&bundle,&root.0).unwrap();
        assert_eq!(hash_file(&bundle.join("database.sqlite")).unwrap(),before);
        let c=Connection::open(restored.join("data/novalab.db")).unwrap();
        assert_eq!(c.query_row("SELECT version FROM schema_version",[],|r|r.get::<_,i64>(0)).unwrap(),crate::database::SCHEMA_VERSION);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM digital_assets",[],|r|r.get::<_,i64>(0)).unwrap(),0);
        assert_eq!(crate::database::load_dentists(&restored.join("data/novalab.db")).unwrap().len(),1);
    }
    #[test]fn complete_project_roundtrip_and_registry_mismatch(){
        let (root,db)=fixture();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let source=root.0.join("Project");
        std::fs::create_dir_all(source.join("textures/empty")).unwrap();
        std::fs::write(source.join("design.blend"),b"fictional design").unwrap();
        let prior=create(&db,&root.0).unwrap();
        crate::digital_storage::import_classified(&db,&actor,&source,crate::database::AssetCategory::Cad).unwrap();
        let asset=crate::database::digital_inbox(&db,&actor).unwrap().remove(0);
        assert!(restore(&db,&prior,&root.0).is_err());
        let bundle=create_complete_at(&db,&root.0).unwrap();
        let restored=recover_complete(&bundle,&root.0).unwrap();
        let rel=PathBuf::from("digital").join(&asset.storage_key).join("payload");
        assert!(restored.join(&rel).join("textures/empty").is_dir());
        assert_eq!(std::fs::read(restored.join(&rel).join("design.blend")).unwrap(),b"fictional design");
        std::fs::write(bundle.join(&rel).join("design.blend"),b"tampered").unwrap();
        rewrite_manifest(&bundle); // valid bundle hashes, invalid registry identity
        assert!(verify_complete(&bundle).is_err());
        assert!(recover_complete(&bundle,&root.0).is_err());
        assert_eq!(std::fs::read(source.join("design.blend")).unwrap(),b"fictional design");
    }
}
