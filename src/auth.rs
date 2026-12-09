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
pub struct Account {pub id:i64,pub username:String,pub role:Role,pub active:bool,pub session_version:i64,pub personnel_id:Option<i64>,pub display_name:Option<String>}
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
/// Create a login and its professional identity in one transaction. Existing
/// personnel may be explicitly selected; never infer a link from a name.
pub(crate) enum AccountPerson<'a>{
    New{first:&'a str,last:&'a str,function:&'a str,custom:bool},
    Existing(i64),
}
pub(crate) fn create_linked(path:&Path,actor:i64,username:&str,password:&str,role:Role,person:AccountPerson<'_>)->Result<(),String>{
    let username=username.trim();
    if username.is_empty()||username.len()>64||!username.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.')){
        return Err("Identifiant : lettres ASCII, chiffres, point, tiret ou soulignement.".into());
    }
    // Check privilege before expensive hashing, then again inside the write transaction.
    if current(path,actor)?.role!=Role::Admin{return Err("Accès refusé.".into());}
    let password_hash=hash(password)?;
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    require_admin(&tx,actor)?;
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE username=?1)",[username],|r|r.get::<_,bool>(0)).map_err(err)?{
        return Err("Cet identifiant est déjà utilisé.".into());
    }
    let personnel_id=match person{
        AccountPerson::Existing(id)=>{
            if !tx.query_row("SELECT EXISTS(SELECT 1 FROM personnel p WHERE p.id=?1 AND p.active=1 AND NOT EXISTS(SELECT 1 FROM accounts a WHERE a.personnel_id=p.id))",[id],|r|r.get::<_,bool>(0)).map_err(err)?{
                return Err("Membre indisponible ou déjà associé à un compte.".into());
            }
            id
        },
        AccountPerson::New{first,last,function,custom}=>{
            let (first,last,function)=(first.trim(),last.trim(),function.trim());
            if [first,last,function].iter().any(|s|s.is_empty()||s.chars().count()>120||s.chars().any(char::is_control)){
                return Err("Prénom, nom et fonction sont obligatoires (120 caractères maximum chacun).".into());
            }
            if !custom&&!tx.query_row("SELECT EXISTS(SELECT 1 FROM dental_reference WHERE category=?1 AND label=?2 AND active=1)",params![crate::database::STAFF_FUNCTION_CATEGORY,function],|r|r.get::<_,bool>(0)).map_err(err)?{
                return Err("Fonction indisponible. Choisissez une fonction active.".into());
            }
            let name=format!("{first} {last}");
            tx.execute("INSERT INTO personnel(name,specialty) VALUES(?1,?2)",params![name,function]).map_err(err)?;
            tx.last_insert_rowid()
        }
    };
    tx.execute("INSERT INTO accounts(username,password_hash,role,personnel_id) VALUES(?1,?2,?3,?4)",params![username,password_hash,role.key(),personnel_id]).map_err(err)?;
    let account_id=tx.last_insert_rowid();
    tx.execute("INSERT INTO audit_log(actor,action,target) SELECT username,'Compte créé',?2 FROM accounts WHERE id=?1",params![actor,format!("compte #{account_id}, personnel #{personnel_id}, accès {}",role.key())]).map_err(err)?;
    tx.commit().map_err(err)
}

pub fn login(path:&Path,username:&str,password:&str)->Result<Account,String>{
    if password.len()>1024{return Err("Identifiants invalides.".into());}
    let c=crate::database::open(path).map_err(err)?;
    let row:Option<(i64,String,String,String,bool,i64)>=c.query_row("SELECT id,username,password_hash,role,active,session_version FROM accounts WHERE username=?1",[username.trim()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(err)?;
    let (id,username,hash,role,active,session_version)=row.ok_or("Identifiants invalides.")?;
    let parsed=PasswordHash::new(&hash).map_err(|_|"Identifiants invalides.")?;
    if Argon2::default().verify_password(password.as_bytes(),&parsed).is_err() || !active{return Err("Identifiants invalides.".into());}
    current(path,id)
}
pub fn current(path:&Path,id:i64)->Result<Account,String>{
    let c=crate::database::open(path).map_err(err)?;
    let (username,role,active,session_version,personnel_id,display_name):(String,String,bool,i64,Option<i64>,Option<String>)=c.query_row("SELECT a.username,a.role,a.active,a.session_version,a.personnel_id,p.name FROM accounts a LEFT JOIN personnel p ON p.id=a.personnel_id WHERE a.id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(err)?;
    if !active{return Err("Compte désactivé.".into());}
    Ok(Account{id,username,role:Role::parse(&role)?,active,session_version,personnel_id,display_name})
}
pub fn list(path:&Path,actor:i64)->Result<Vec<Account>,String>{
    if current(path,actor)?.role!=Role::Admin{return Err("Accès refusé.".into());}
    let c=crate::database::open(path).map_err(err)?;
    let mut s=c.prepare("SELECT a.id,a.username,a.role,a.active,a.session_version,a.personnel_id,p.name FROM accounts a LEFT JOIN personnel p ON p.id=a.personnel_id ORDER BY a.username").map_err(err)?;
    let rows=s.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,bool>(3)?,r.get::<_,i64>(4)?,r.get::<_,Option<i64>>(5)?,r.get::<_,Option<String>>(6)?))).map_err(err)?;
    rows.map(|r|{let (id,username,role,active,session_version,personnel_id,display_name)=r.map_err(err)?;Ok(Account{id,username,role:Role::parse(&role)?,active,session_version,personnel_id,display_name})}).collect()
}
/// Explicit, audited one-to-one link. Never merge by name or replace an existing link.
pub fn link_personnel(path:&Path,actor:i64,account:i64,person:i64)->Result<(),String>{
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    require_admin(&tx,actor)?;
    if tx.execute("UPDATE accounts SET personnel_id=?1 WHERE id=?2 AND personnel_id IS NULL AND EXISTS(SELECT 1 FROM personnel WHERE id=?1) AND NOT EXISTS(SELECT 1 FROM accounts WHERE personnel_id=?1)",params![person,account]).map_err(err)?!=1{return Err("Compte ou membre déjà associé, ou introuvable.".into());}
    audit_link(&tx,actor,account,person)?;
    tx.commit().map_err(err)
}
fn require_admin(tx:&rusqlite::Transaction<'_>,actor:i64)->Result<(),String>{
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND role='admin' AND active=1)",[actor],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Accès refusé.".into());}Ok(())
}
fn audit_link(tx:&rusqlite::Transaction<'_>,actor:i64,account:i64,person:i64)->Result<(),String>{
    tx.execute("INSERT INTO audit_log(actor,action,target) SELECT username,'Identité associée',?2 FROM accounts WHERE id=?1",params![actor,format!("compte #{account}, personnel #{person}")]).map_err(err)?;Ok(())
}
pub fn create_personnel_for_account(path:&Path,actor:i64,account:i64,name:&str,specialty:&str)->Result<(),String>{
    if name.trim().is_empty(){return Err("Nom complet obligatoire.".into());}
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    require_admin(&tx,actor)?;
    tx.execute("INSERT INTO personnel(name,specialty) VALUES(?1,?2)",params![name.trim(),specialty.trim()]).map_err(err)?;
    let person=tx.last_insert_rowid();
    if tx.execute("UPDATE accounts SET personnel_id=?1 WHERE id=?2 AND personnel_id IS NULL",params![person,account]).map_err(err)?!=1{return Err("Compte déjà associé ou introuvable.".into());}
    audit_link(&tx,actor,account,person)?;
    tx.commit().map_err(err)
}
pub fn set_active(path:&Path,actor:i64,id:i64,active:bool)->Result<(),String>{
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    let allowed:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND role='admin' AND active=1)",[actor],|r|r.get(0)).map_err(err)?;
    if !allowed || actor==id{return Err("Accès refusé.".into());}
    if tx.execute("UPDATE accounts SET active=?1,session_version=session_version+1 WHERE id=?2",params![active,id]).map_err(err)?!=1{return Err("Compte introuvable.".into());}
    tx.commit().map_err(err)
}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub(crate) struct ContactDetails{pub email:String,pub phone:String}

/// Only the authenticated account's own contact details are available here.
/// No change to identity, professional function or authorization.
pub(crate) fn contact_details(path:&Path,account:&Account)->rusqlite::Result<ContactDetails>{
    crate::database::open(path)?.query_row("SELECT profile_email,profile_phone FROM accounts WHERE id=?1 AND active=1 AND session_version=?2 AND role=?3",params![account.id,account.session_version,account.role.key()],|r|Ok(ContactDetails{email:r.get(0)?,phone:r.get(1)?}))
}
fn validate_contact(email:&str,phone:&str)->Result<(),String>{
    if email.len()>254||email.chars().any(|c|c.is_control()||c.is_whitespace()){
        return Err("Adresse e-mail invalide.".into());
    }
    if !email.is_empty(){
        let (local,domain)=email.split_once('@').ok_or("Adresse e-mail invalide.")?;
        if local.is_empty()||domain.is_empty()||domain.contains('@')||!domain.contains('.')||domain.starts_with('.')||domain.ends_with('.')||domain.split('.').any(str::is_empty){
            return Err("Adresse e-mail invalide.".into());
        }
    }
    if phone.chars().count()>40||!phone.chars().all(|c|c.is_ascii_digit()||matches!(c,'+'|' '|'-'|'('|')'|'.'|'/' ))||(!phone.is_empty()&&!phone.bytes().any(|b|b.is_ascii_digit())){
        return Err("Numéro de téléphone invalide.".into());
    }
    Ok(())
}
pub(crate) fn save_contact(path:&Path,account:&Account,email:&str,phone:&str)->Result<ContactDetails,String>{
    let (email,phone)=(email.trim(),phone.trim());
    validate_contact(email,phone)?;
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    let previous:Option<(String,String)>=tx.query_row("SELECT profile_email,profile_phone FROM accounts WHERE id=?1 AND active=1 AND session_version=?2 AND role=?3",params![account.id,account.session_version,account.role.key()],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(err)?;
    let (old_email,old_phone)=previous.ok_or("Session expirée.")?;
    if old_email!=email||old_phone!=phone{
        tx.execute("UPDATE accounts SET profile_email=?1,profile_phone=?2 WHERE id=?3",params![email,phone,account.id]).map_err(err)?;
        // Record the action, not the personal contact values.
        tx.execute("INSERT INTO audit_log(actor,action,target) SELECT username,'Coordonnées personnelles modifiées','' FROM accounts WHERE id=?1",[account.id]).map_err(err)?;
    }
    tx.commit().map_err(err)?;
    Ok(ContactDetails{email:email.into(),phone:phone.into()})
}

pub fn change_password(path:&Path,id:i64,old:&str,new:&str)->Result<(),String>{
    let u=current(path,id)?;
    let verified=login(path,&u.username,old)?;
    let new_hash=hash(new)?;
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(err)?;
    if tx.execute("UPDATE accounts SET password_hash=?1,session_version=session_version+1 WHERE id=?2 AND active=1 AND session_version=?3",params![new_hash,id,verified.session_version]).map_err(err)?!=1{return Err("Session modifiée.".into());}
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Mot de passe modifié','')",[u.username]).map_err(err)?;
    tx.commit().map_err(err)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn personal_contacts_are_scoped_and_audited(){
        let root=std::env::temp_dir().join(format!("novalab-contact-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let p=root.join("data").join("novalab.db");
        crate::database::initialize(&p).unwrap();
        create(&p,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let a=login(&p,"admin","Test-only-password-123").unwrap();
        create(&p,Some(a.id),"tech","Test-only-password-456",Role::Technician).unwrap();
        let t=login(&p,"tech","Test-only-password-456").unwrap();
        assert_eq!(contact_details(&p,&t).unwrap(),ContactDetails::default());
        let saved=save_contact(&p,&t," tech@example.test ","+213 555 123 456").unwrap();
        assert_eq!(saved.email,"tech@example.test");
        assert_eq!(contact_details(&p,&t).unwrap(),saved);
        assert_eq!(contact_details(&p,&a).unwrap(),ContactDetails::default());
        assert!(save_contact(&p,&t,"invalid","123").is_err());
        assert!(save_contact(&p,&t,"","invalid").is_err());
        assert_eq!(contact_details(&p,&t).unwrap(),saved);
        save_contact(&p,&t,&saved.email,&saved.phone).unwrap();
        let count:i64=crate::database::open(&p).unwrap().query_row("SELECT count(*) FROM audit_log WHERE action='Coordonnées personnelles modifiées'",[],|r|r.get(0)).unwrap();
        assert_eq!(count,1);
        set_active(&p,a.id,t.id,false).unwrap();
        assert!(save_contact(&p,&t,"","").is_err());
        assert!(contact_details(&p,&t).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn linked_creation_is_atomic_and_role_independent(){
        let root=std::env::temp_dir().join(format!("novalab-linked-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let p=root.join("data").join("novalab.db");
        crate::database::initialize(&p).unwrap();
        create(&p,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let a=login(&p,"admin","Test-only-password-123").unwrap();
        let person=||AccountPerson::New{first:"Test",last:"Person",function:"Prothésiste dentaire",custom:false};
        create_linked(&p,a.id,"manager","Test-only-password-456",Role::Admin,person()).unwrap();
        let manager=login(&p,"manager","Test-only-password-456").unwrap();
        assert_eq!(manager.role,Role::Admin);
        assert_eq!(manager.display_name.as_deref(),Some("Test Person"));
        assert_eq!(crate::database::load_personnel(&p).unwrap().len(),1);
        assert!(create_linked(&p,a.id,"manager","Test-only-password-456",Role::Technician,person()).is_err());
        assert_eq!(crate::database::load_personnel(&p).unwrap().len(),1);
        assert!(create_linked(&p,a.id,"other","Test-only-password-456",Role::Technician,AccountPerson::Existing(manager.personnel_id.unwrap())).is_err());
        create(&p,Some(a.id),"tech","Test-only-password-456",Role::Technician).unwrap();
        let tech=login(&p,"tech","Test-only-password-456").unwrap();
        assert!(create_linked(&p,tech.id,"denied","Test-only-password-456",Role::Admin,person()).is_err());
        create_linked(&p,a.id,"custom","Test-only-password-456",Role::Technician,AccountPerson::New{first:"A",last:"B",function:"Spécialiste",custom:true}).unwrap();
        assert_eq!(crate::database::load_personnel(&p).unwrap().len(),2);
        crate::database::add_personnel(&p,"Existing Person","Céramiste").unwrap();
        let existing=crate::database::load_personnel(&p).unwrap().into_iter().find(|p|p.name=="Existing Person").unwrap();
        create_linked(&p,a.id,"existing","Test-only-password-456",Role::Secretary,AccountPerson::Existing(existing.id)).unwrap();
        assert_eq!(login(&p,"existing","Test-only-password-456").unwrap().personnel_id,Some(existing.id));
        assert_eq!(crate::database::load_personnel(&p).unwrap().len(),3);
        std::fs::remove_dir_all(root).unwrap();
    }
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
        crate::database::add_personnel(&p,"Test Person","Prothésiste").unwrap();
        let person=crate::database::load_personnel(&p).unwrap()[0].id;
        assert!(link_personnel(&p,t.id,t.id,person).is_err());
        link_personnel(&p,a.id,a.id,person).unwrap();
        assert_eq!(current(&p,a.id).unwrap().personnel_id,Some(person));
        assert!(link_personnel(&p,a.id,t.id,person).is_err());
        create_personnel_for_account(&p,a.id,t.id,"Other Person","Technicien").unwrap();
        assert!(create_personnel_for_account(&p,a.id,t.id,"Duplicate","").is_err());
        assert_eq!(crate::database::load_personnel(&p).unwrap().len(),2);
        assert!(set_active(&p,a.id,a.id,false).is_err());
        change_password(&p,t.id,"Test-only-password-456","Test-only-password-789").unwrap();
        assert!(login(&p,"tech","Test-only-password-456").is_err());
        assert_ne!(login(&p,"tech","Test-only-password-789").unwrap().session_version,t.session_version);
        set_active(&p,a.id,t.id,false).unwrap();
        assert!(login(&p,"tech","Test-only-password-456").is_err());
        std::fs::remove_file(p).unwrap();
    }
}
