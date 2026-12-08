use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand_core::OsRng;
use rusqlite::{params, OptionalExtension};
use std::path::Path;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Role {Admin,Secretary,Technician}
impl Role {
    pub fn key(self)->&'static str {match self{Self::Admin=>"admin",Self::Secretary=>"secretary",Self::Technician=>"technician"}}
    pub fn label(self)->&'static str {match self{Self::Admin=>"Administrateur",Self::Secretary=>"Secrétaire",Self::Technician=>"Technicien"}}
    fn parse(s:&str)->Result<Self,String>{match s{"admin"=>Ok(Self::Admin),"secretary"=>Ok(Self::Secretary),"technician"=>Ok(Self::Technician),_=>Err("Rôle invalide".into())}}
}
#[derive(Clone,Debug)]
pub struct Account {pub id:i64,pub username:String,pub role:Role,pub active:bool}
fn err(e:rusqlite::Error)->String {e.to_string()}
pub fn needs_setup(path:&Path)->Result<bool,String>{
    crate::database::open(path).map_err(err)?.query_row("SELECT NOT EXISTS(SELECT 1 FROM accounts)",[],|r|r.get(0)).map_err(err)
}
fn hash(password:&str)->Result<String,String>{
    if password.chars().count()<12 || password.len()>1024{return Err("Mot de passe : 12 caractères minimum, 1024 octets maximum.".into());}
    let salt=SaltString::generate(&mut OsRng);
    Argon2::default().hash_password(password.as_bytes(),&salt).map(|p|p.to_string()).map_err(|e|e.to_string())
}
pub fn create(path:&Path,actor:Option<i64>,username:&str,password:&str,role:Role)->Result<(),String>{
    let username=username.trim();
    if username.is_empty() || username.len()>64 || !username.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'_' || b==b'-' || b==b'.'){return Err("Identifiant : lettres ASCII, chiffres, point, tiret ou soulignement.".into());}
    let password_hash=hash(password)?;
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    let allowed:bool=match actor {
        None=>role==Role::Admin && tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM accounts)",[],|r|r.get::<_,bool>(0)).map_err(err)?,
        Some(id)=>tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND role='admin' AND active=1)",[id],|r|r.get(0)).map_err(err)?
    };
    if !allowed{return Err("Accès refusé.".into());}
    tx.execute("INSERT INTO accounts(username,password_hash,role) VALUES(?1,?2,?3)",params![username,password_hash,role.key()]).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn login(path:&Path,username:&str,password:&str)->Result<Account,String>{
    if password.len()>1024{return Err("Identifiants invalides.".into());}
    let c=crate::database::open(path).map_err(err)?;
    let row:Option<(i64,String,String,String,bool)>=c.query_row("SELECT id,username,password_hash,role,active FROM accounts WHERE username=?1",[username.trim()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(err)?;
    let (id,username,hash,role,active)=row.ok_or("Identifiants invalides.")?;
    let parsed=PasswordHash::new(&hash).map_err(|_|"Identifiants invalides.")?;
    if Argon2::default().verify_password(password.as_bytes(),&parsed).is_err() || !active{return Err("Identifiants invalides.".into());}
    Ok(Account{id,username,role:Role::parse(&role)?,active})
}
pub fn current(path:&Path,id:i64)->Result<Account,String>{
    let c=crate::database::open(path).map_err(err)?;
    let (username,role,active):(String,String,bool)=c.query_row("SELECT username,role,active FROM accounts WHERE id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(err)?;
    if !active{return Err("Compte désactivé.".into());}
    Ok(Account{id,username,role:Role::parse(&role)?,active})
}
pub fn list(path:&Path,actor:i64)->Result<Vec<Account>,String>{
    if current(path,actor)?.role!=Role::Admin{return Err("Accès refusé.".into());}
    let c=crate::database::open(path).map_err(err)?;
    let mut s=c.prepare("SELECT id,username,role,active FROM accounts ORDER BY username").map_err(err)?;
    let rows=s.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?))).map_err(err)?;
    rows.map(|r|{let (id,username,role,active)=r.map_err(err)?;Ok(Account{id,username,role:Role::parse(&role)?,active})}).collect()
}
pub fn set_active(path:&Path,actor:i64,id:i64,active:bool)->Result<(),String>{
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    let allowed:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND role='admin' AND active=1)",[actor],|r|r.get(0)).map_err(err)?;
    if !allowed || actor==id{return Err("Accès refusé.".into());}
    if tx.execute("UPDATE accounts SET active=?1 WHERE id=?2",params![active,id]).map_err(err)?!=1{return Err("Compte introuvable.".into());}
    tx.commit().map_err(err)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn accounts(){
        let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let p=std::env::temp_dir().join(format!("novalab-auth-{n}.db"));
        crate::database::initialize(&p).unwrap();
        assert!(needs_setup(&p).unwrap());
        create(&p,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        assert!(create(&p,None,"other","Test-only-password-123",Role::Admin).is_err());
        assert!(login(&p,"admin","wrong").is_err());
        let a=login(&p,"ADMIN","Test-only-password-123").unwrap();
        create(&p,Some(a.id),"tech","Test-only-password-456",Role::Technician).unwrap();
        let t=login(&p,"tech","Test-only-password-456").unwrap();
        assert!(list(&p,t.id).is_err());
        assert!(set_active(&p,a.id,a.id,false).is_err());
        set_active(&p,a.id,t.id,false).unwrap();
        assert!(login(&p,"tech","Test-only-password-456").is_err());
        std::fs::remove_file(p).unwrap();
    }
}
