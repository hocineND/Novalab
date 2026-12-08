use rusqlite::{Connection,OpenFlags,backup::Backup};
use std::path::{Path,PathBuf};
use std::time::{Duration,SystemTime,UNIX_EPOCH};
fn check(c:&Connection)->Result<(),String>{
    let integrity:String=c.query_row("PRAGMA integrity_check",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if integrity!="ok"{return Err("Base corrompue.".into());}
    let version:i64=c.query_row("SELECT version FROM schema_version",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !matches!(version,25|26|27|28|29){return Err("Version de sauvegarde incompatible (25 à 29 requise).".into());}
    let admin:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE role='admin' AND active=1)",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if !admin{return Err("Aucun administrateur actif dans la sauvegarde.".into());}
    let mut s=c.prepare("PRAGMA foreign_key_check").map_err(|e|e.to_string())?;
    if s.exists([]).map_err(|e|e.to_string())?{return Err("Relations invalides dans la sauvegarde.".into());}
    Ok(())
}
fn copy(src:&Connection,dst:&mut Connection)->Result<(),String>{
    let b=Backup::new(src,dst).map_err(|e|e.to_string())?;
    b.run_to_completion(128,Duration::from_millis(20),None).map_err(|e|e.to_string())
}
pub fn directory(db:&Path)->Result<PathBuf,String>{
    Ok(db.parent().and_then(|p|p.parent()).ok_or("Dossier Novalab introuvable")?.join("backups"))
}
pub fn create(db:&Path,dir:&Path)->Result<PathBuf,String>{
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let n=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let path=dir.join(format!("Novalab-{n}.sqlite"));
    std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e|e.to_string())?;
    let result=(||{
        let src=Connection::open_with_flags(db,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
        let mut dst=Connection::open(&path).map_err(|e|e.to_string())?;
        copy(&src,&mut dst)?;
        check(&dst)
    })();
    if let Err(e)=result{let _=std::fs::remove_file(&path);return Err(e);}
    Ok(path)
}
pub fn daily(db:&Path)->Result<Option<PathBuf>,String>{
    if !crate::database::daily_backup_enabled(db).map_err(|e|e.to_string())?{return Ok(None);}
    let dir=directory(db)?;
    let c=crate::database::open(db).map_err(|e|e.to_string())?;
    let today:String=c.query_row("SELECT date('now','localtime')",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    let last:String=c.query_row("SELECT COALESCE((SELECT value FROM preferences WHERE key='last_daily_backup'),'')",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if last==today{return Ok(None);}
    let p=create(db,&dir)?;
    c.execute("INSERT INTO preferences(key,value) VALUES('last_daily_backup',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",[today]).map_err(|e|e.to_string())?;
    Ok(Some(p))
}
pub fn restore(db:&Path,source:&Path,dir:&Path)->Result<PathBuf,String>{
    if std::fs::canonicalize(db).map_err(|e|e.to_string())?==std::fs::canonicalize(source).map_err(|e|e.to_string())?{return Err("La source est la base active.".into());}
    let src=Connection::open_with_flags(source,OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e|e.to_string())?;
    // Freeze a validated snapshot in memory so the checked source cannot change before copying.
    let mut staged=Connection::open_in_memory().map_err(|e|e.to_string())?;
    copy(&src,&mut staged)?;
    check(&staged)?;
    let safety=create(db,dir)?;
    let mut dst=crate::database::open(db).map_err(|e|e.to_string())?;
    copy(&staged,&mut dst)?;
    check(&dst)?;
    drop(dst);
    crate::database::initialize(db).map_err(|e|e.to_string())?;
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
        crate::database::add_dentist(&db,"Dr Autre").unwrap();
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        let invalid=dir.join("invalid.sqlite");std::fs::write(&invalid,b"not sqlite").unwrap();
        assert!(restore(&db,&invalid,&dir).is_err());
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),2);
        let safety=restore(&db,&saved,&dir).unwrap();
        assert_eq!(crate::database::load_dentists(&db).unwrap().len(),1);
        assert_eq!(crate::database::load_dentists(&safety).unwrap().len(),2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
