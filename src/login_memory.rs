//! Device-local remembered identities, never credentials or authorization.
use std::{io::Read,path::{Path,PathBuf}};
use crate::auth::Account;

const LIMIT:usize=16;
#[derive(Clone,Debug)]
pub(crate) struct Identity{
    pub id:i64,pub username:String,pub name:String,pub profession:String,pub role:String,pub photo:Option<iced::widget::image::Handle>,
}
type Key=(i64,String);
fn file(db:&Path)->Result<PathBuf,String>{
    db.parent().and_then(Path::parent).map(|p|p.join("remembered-accounts.txt")).ok_or_else(||"Dossier des préférences indisponible.".into())
}
fn parse(s:&str)->Vec<Key>{
    let mut keys=Vec::new();
    for line in s.lines(){
        let Some((id,name))=line.split_once('\t') else{continue;};
        let Ok(id)=id.parse::<i64>() else{continue;};
        if id<=0||name.is_empty()||name.len()>64||!name.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.')){continue;}
        if !keys.iter().any(|(i,_)|*i==id){keys.push((id,name.to_owned()));}
        if keys.len()==LIMIT{break;}
    }
    keys
}
fn read(db:&Path)->Result<Vec<Key>,String>{
    let f=match std::fs::File::open(file(db)?){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(vec![]),Err(e)=>return Err(e.to_string())};
    let mut s=String::new();
    f.take(4097).read_to_string(&mut s).map_err(|e|e.to_string())?;
    if s.len()>4096{return Err("Liste des comptes mémorisés trop volumineuse.".into());}
    Ok(parse(&s))
}
fn write(db:&Path,keys:&[Key])->Result<(),String>{
    let path=file(db)?;
    let temp=path.with_extension(format!("{}.tmp",std::process::id()));
    let data:String=keys.iter().take(LIMIT).map(|(id,name)|format!("{id}\t{name}\n")).collect();
    std::fs::write(&temp,data).map_err(|e|e.to_string())?;
    if let Err(e)=std::fs::rename(&temp,&path){let _=std::fs::remove_file(&temp);return Err(e.to_string());}
    Ok(())
}
pub(crate) fn load(db:&Path)->Result<Vec<Identity>,String>{
    let keys=read(db)?;
    if keys.is_empty(){return Ok(vec![]);}
    let c=crate::database::open(db).map_err(|e|e.to_string())?;
    let mut q=c.prepare("SELECT a.id,a.username,COALESCE(p.name,a.username),COALESCE(p.specialty,''),a.role,a.profile_photo FROM accounts a LEFT JOIN personnel p ON p.id=a.personnel_id WHERE a.id=?1 AND a.username=?2 AND a.active=1").map_err(|e|e.to_string())?;
    let mut items=Vec::new();
    for (id,name) in &keys{
        use rusqlite::OptionalExtension;
        if let Some(identity)=q.query_row(rusqlite::params![id,name],|r|Ok(Identity{id:r.get(0)?,username:r.get(1)?,name:r.get(2)?,profession:r.get(3)?,role:r.get(4)?,photo:crate::profiles::photo_handle(r.get(5)?)})).optional().map_err(|e|e.to_string())?{items.push(identity);}
    }
    // Prune disabled or missing accounts; never enumerate unremembered accounts.
    if items.len()!=keys.len(){write(db,&items.iter().map(|i|(i.id,i.username.clone())).collect::<Vec<_>>())?;}
    Ok(items)
}
pub(crate) fn remember(db:&Path,account:&Account)->Result<(),String>{
    let mut keys=read(db)?;
    keys.retain(|(id,_)|*id!=account.id);
    keys.insert(0,(account.id,account.username.clone()));
    keys.truncate(LIMIT);
    write(db,&keys)
}
pub(crate) fn forget(db:&Path,id:i64)->Result<(),String>{
    let mut keys=read(db)?;
    keys.retain(|(key,_)|*key!=id);
    write(db,&keys)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn parse_limits_and_rejects_malformed_entries(){
        assert_eq!(parse("1\tadmin\n1\tduplicate\n0\tinvalid\n2\ttech\n3\tbad name\n"),vec![(1,"admin".into()),(2,"tech".into())]);
        let s:String=(1..30).map(|i|format!("{i}\tu{i}\n")).collect();
        assert_eq!(parse(&s).len(),LIMIT);
    }
    #[test]fn remembers_only_opted_in_active_accounts(){
        let root=std::env::temp_dir().join(format!("novalab-login-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let db=root.join("data").join("novalab.db");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"admin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let admin=crate::auth::login(&db,"admin","Test-only-password-123").unwrap();
        crate::auth::create(&db,Some(admin.id),"tech","Test-only-password-456",crate::auth::Role::Technician).unwrap();
        let tech=crate::auth::login(&db,"tech","Test-only-password-456").unwrap();
        assert!(load(&db).unwrap().is_empty());
        remember(&db,&admin).unwrap();remember(&db,&tech).unwrap();remember(&db,&admin).unwrap();
        assert_eq!(load(&db).unwrap().iter().map(|i|i.id).collect::<Vec<_>>(),vec![admin.id,tech.id]);
        assert!(!std::fs::read_to_string(file(&db).unwrap()).unwrap().contains("password"));
        crate::auth::set_active(&db,admin.id,tech.id,false).unwrap();
        assert_eq!(load(&db).unwrap().len(),1);
        forget(&db,admin.id).unwrap();
        assert!(load(&db).unwrap().is_empty());
        assert!(crate::auth::login(&db,"admin","Test-only-password-123").is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }
}
