//! Self-service profiles, identity approval and durable recipient-scoped notifications.
use crate::auth::{Account,Role};
use rusqlite::{params,Connection,OptionalExtension,TransactionBehavior};
use std::path::Path;
use iced::{Element,widget::image::{self,Handle}};
pub const PHOTO_SIZE:u32=128;
const PHOTO_BYTES:usize=(PHOTO_SIZE*PHOTO_SIZE*4) as usize;
fn err(e:rusqlite::Error)->String{e.to_string()}
fn session(c:&Connection,a:&Account)->rusqlite::Result<()>{
    if c.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND session_version=?2 AND role=?3)",params![a.id,a.session_version,a.role.key()],|r|r.get::<_,bool>(0))?{Ok(())}else{Err(rusqlite::Error::InvalidQuery)}
}
pub fn decode_photo(path:&Path)->Result<Vec<u8>,String>{
    use std::io::{Cursor,Read};
    let mut bytes=Vec::new();
    std::fs::File::open(path).map_err(|e|e.to_string())?.take(8*1024*1024+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>8*1024*1024{return Err("Image trop volumineuse (8 Mio maximum).".into());}
    let format=::image::guess_format(&bytes).map_err(|_|"Image invalide.")?;
    if !matches!(format,::image::ImageFormat::Png|::image::ImageFormat::Jpeg){return Err("Choisissez une image PNG ou JPEG.".into());}
    let mut reader=::image::io::Reader::with_format(Cursor::new(bytes),format);
    let mut limits=::image::io::Limits::default();
    limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(96*1024*1024);
    reader.limits(limits);
    let decoded=reader.decode().map_err(|_|"Image invalide ou dimensions trop grandes (4096 pixels maximum).")?;
    // Crop and normalize; do not retain file paths, EXIF or original bytes.
    Ok(decoded.resize_to_fill(PHOTO_SIZE,PHOTO_SIZE,::image::imageops::FilterType::Triangle).to_rgba8().into_raw())
}
pub fn photo_handle(bytes:Option<Vec<u8>>)->Option<Handle>{
    bytes.filter(|b|b.len()==PHOTO_BYTES).map(|b|Handle::from_rgba(PHOTO_SIZE,PHOTO_SIZE,b))
}
pub fn avatar(photo:Option<&Handle>,profession:&str,role:&str,dark:bool,size:u16)->Element<'static,crate::Message>{
    match photo{Some(h)=>image::Image::new(h.clone()).width(u32::from(size)).height(u32::from(size)).into(),None=>crate::profession_icons::account(profession,role,dark,size)}
}
pub fn load_photo(path:&Path,a:&Account)->rusqlite::Result<Option<Handle>>{
    let c=crate::database::open(path)?;session(&c,a)?;
    let bytes=c.query_row("SELECT profile_photo FROM accounts WHERE id=?1",[a.id],|r|r.get::<_,Option<Vec<u8>>>(0))?;
    Ok(photo_handle(bytes))
}
pub fn save_photo(path:&Path,a:&Account,bytes:Option<&[u8]>)->Result<(),String>{
    if bytes.is_some_and(|b|b.len()!=PHOTO_BYTES){return Err("Image invalide.".into());}
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    session(&tx,a).map_err(err)?;
    tx.execute("UPDATE accounts SET profile_photo=?1 WHERE id=?2",params![bytes,a.id]).map_err(err)?;
    audit(&tx,a,"Photo de profil modifiée","").map_err(err)?;
    tx.commit().map_err(err)
}
fn audit(c:&Connection,a:&Account,action:&str,target:&str)->rusqlite::Result<()>{
    c.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,?2,?3)",params![a.username,action,target])?;Ok(())
}
#[derive(Clone,Debug)]
pub struct Request{
    pub id:i64,pub account_id:i64,pub username:String,pub old_name:String,pub old_function:String,
    pub new_name:Option<String>,pub new_function:Option<String>,pub status:String,pub created:String,pub decision_note:String,
}
#[derive(Clone,Debug)]
pub struct Notice{pub request_id:Option<i64>,pub id:i64,pub title:String,pub body:String,pub created:String,pub read:bool,pub stock_item_id:Option<i64>,pub stock_lot_id:Option<i64>}
fn request_row(r:&rusqlite::Row<'_>)->rusqlite::Result<Request>{
    Ok(Request{id:r.get(0)?,account_id:r.get(1)?,username:r.get(2)?,old_name:r.get(3)?,old_function:r.get(4)?,new_name:r.get(5)?,new_function:r.get(6)?,status:r.get(7)?,created:r.get(8)?,decision_note:r.get(9)?})
}
const REQUEST_SELECT:&str="SELECT r.id,r.account_id,a.username,r.old_name,r.old_function,r.new_name,r.new_function,r.status,r.created_at,r.decision_note FROM identity_requests r JOIN accounts a ON a.id=r.account_id";
pub fn own_requests(path:&Path,a:&Account)->rusqlite::Result<Vec<Request>>{
    let c=crate::database::open(path)?;session(&c,a)?;
    let mut q=c.prepare(&format!("{REQUEST_SELECT} WHERE r.account_id=?1 ORDER BY (r.status='pending') DESC,r.id DESC LIMIT 50"))?;
    let rows=q.query_map([a.id],request_row)?;rows.collect()
}
pub fn pending_requests(path:&Path,a:&Account)->rusqlite::Result<Vec<Request>>{
    let c=crate::database::open(path)?;session(&c,a)?;
    if a.role!=Role::Admin{return Err(rusqlite::Error::InvalidQuery);}
    let mut q=c.prepare(&format!("{REQUEST_SELECT} WHERE r.status='pending' ORDER BY r.id"))?;
    let rows=q.query_map([],request_row)?;rows.collect()
}
fn valid_text(s:&str,max:usize)->bool{s.chars().count()<=max&&!s.chars().any(char::is_control)}
pub fn submit(path:&Path,a:&Account,name:&str,function:&str)->Result<(),String>{
    let (name,function)=(name.trim(),function.trim());
    if !valid_text(name,240)||!valid_text(function,120){return Err("Nom ou fonction trop long ou invalide.".into());}
    if a.role==Role::Admin{return change_admin_identity(path,a,name,function);}
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    session(&tx,a).map_err(err)?;
    let (person,old_name,old_function):(i64,String,String)=tx.query_row("SELECT p.id,p.name,p.specialty FROM accounts a JOIN personnel p ON p.id=a.personnel_id WHERE a.id=?1",[a.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?.ok_or("Associez d’abord votre compte à un membre de l’équipe.")?;
    let new_name=(!name.is_empty()&&name!=old_name).then_some(name);
    let new_function=(!function.is_empty()&&function!=old_function).then_some(function);
    if new_name.is_none()&&new_function.is_none(){return Err("Indiquez une modification.".into());}
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM identity_requests WHERE account_id=?1 AND status='pending')",[a.id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Une demande est déjà en attente.".into());}
    if !tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE role='admin' AND active=1 AND id<>?1)",[a.id],|r|r.get::<_,bool>(0)).map_err(err)?{return Err("Un autre administrateur actif est nécessaire pour valider cette demande.".into());}
    tx.execute("INSERT INTO identity_requests(account_id,personnel_id,old_name,old_function,new_name,new_function) VALUES(?1,?2,?3,?4,?5,?6)",params![a.id,person,old_name,old_function,new_name,new_function]).map_err(err)?;
    let id=tx.last_insert_rowid();
    tx.execute("INSERT INTO notifications(account_id,title,body,identity_request_id) SELECT id,'Demande de modification d’identité',?2,?3 FROM accounts WHERE role='admin' AND active=1 AND id<>?1",params![a.id,format!("Une demande de {} attend votre décision.",a.username),id]).map_err(err)?;
    audit(&tx,a,"Demande d’identité créée",&format!("#{id}")).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn decide(path:&Path,a:&Account,id:i64,approve:bool,note:&str)->Result<(),String>{
    let note=note.trim();
    if !valid_text(note,500)||(!approve&&note.is_empty()){return Err("Indiquez un motif de refus (500 caractères maximum).".into());}
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    session(&tx,a).map_err(err)?;
    if a.role!=Role::Admin{return Err("Accès refusé.".into());}
    let r=tx.query_row(&format!("{REQUEST_SELECT} WHERE r.id=?1 AND r.status='pending'"),[id],request_row).optional().map_err(err)?.ok_or("Demande déjà traitée ou introuvable.")?;
    if r.account_id==a.id{return Err("Vous ne pouvez pas valider votre propre demande.".into());}
    if approve{
        let n=tx.execute("UPDATE personnel SET name=COALESCE(?1,name),specialty=COALESCE(?2,specialty) WHERE id=(SELECT personnel_id FROM identity_requests WHERE id=?3) AND name=?4 AND specialty=?5 AND EXISTS(SELECT 1 FROM accounts WHERE id=?6 AND active=1 AND personnel_id=personnel.id)",params![r.new_name,r.new_function,id,r.old_name,r.old_function,r.account_id]).map_err(err)?;
        if n!=1{return Err("Identité modifiée depuis la demande ou compte indisponible. Refusez la demande et demandez une nouvelle soumission.".into());}
    }
    let status=if approve{"approved"}else{"rejected"};
    tx.execute("UPDATE identity_requests SET status=?1,decided_by=?2,decided_at=datetime('now'),decision_note=?3 WHERE id=?4 AND status='pending'",params![status,a.id,note,id]).map_err(err)?;
    resolve_request_notices(&tx,id).map_err(err)?;
    let title=if approve{"Modification d’identité acceptée"}else{"Modification d’identité refusée"};
    tx.execute("INSERT INTO notifications(account_id,title,body) VALUES(?1,?2,?3)",params![r.account_id,title,if note.is_empty(){"Votre demande a été traitée."}else{note}]).map_err(err)?;
    audit(&tx,a,title,&format!("#{id}")).map_err(err)?;
    tx.commit().map_err(err)
}
pub fn notices(path:&Path,a:&Account)->rusqlite::Result<(Vec<Notice>,i64)>{
    let c=crate::database::open(path)?;session(&c,a)?;
    let count=c.query_row("SELECT count(*) FROM notifications WHERE account_id=?1 AND read_at IS NULL AND ((identity_request_id IS NULL AND title<>'Demande de modification d’identité') OR EXISTS(SELECT 1 FROM identity_requests r WHERE r.id=identity_request_id AND r.status='pending'))",[a.id],|r|r.get(0))?;
    let mut q=c.prepare("SELECT id,title,body,created_at,read_at IS NOT NULL,stock_item_id,stock_lot_id,identity_request_id FROM notifications WHERE account_id=?1 AND ((identity_request_id IS NULL AND title<>'Demande de modification d’identité') OR EXISTS(SELECT 1 FROM identity_requests r WHERE r.id=identity_request_id AND r.status='pending')) ORDER BY (read_at IS NULL) DESC,id DESC LIMIT 100")?;
    let rows=q.query_map([a.id],|r|Ok(Notice{id:r.get(0)?,title:r.get(1)?,body:r.get(2)?,created:r.get(3)?,read:r.get(4)?,stock_item_id:r.get(5)?,stock_lot_id:r.get(6)?,request_id:r.get(7)?}))?;
    Ok((rows.collect::<rusqlite::Result<Vec<_>>>()?,count))
}
pub fn mark_read(path:&Path,a:&Account,id:Option<i64>)->Result<(),String>{
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    session(&tx,a).map_err(err)?;
    tx.execute("UPDATE notifications SET read_at=datetime('now') WHERE account_id=?1 AND read_at IS NULL AND (?2 IS NULL OR id=?2)",params![a.id,id]).map_err(err)?;
    tx.commit().map_err(err)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn administrator_can_correct_own_identity_without_approval(){
        let root=std::env::temp_dir().join(format!("novalab-admin-profile-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let path=root.join("novalab.db");crate::database::initialize(&path).unwrap();
        crate::auth::create(&path,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let a=crate::auth::login(&path,"admin","Test-only-password-123").unwrap();
        submit(&path,&a,"Nom corrigé","Prothésiste dentaire").unwrap();
        let current=crate::auth::current(&path,a.id).unwrap();
        assert_eq!(current.display_name.as_deref(),Some("Nom corrigé"));
        assert_eq!(current.username,"admin");assert_eq!(current.role,Role::Admin);
        assert!(pending_requests(&path,&current).unwrap().is_empty());
        assert_eq!(notices(&path,&current).unwrap().1,0);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn approval_notification_and_photo_boundaries(){
        let root=std::env::temp_dir().join(format!("novalab-profile-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let p=root.join("data").join("novalab.db");
        crate::database::initialize(&p).unwrap();
        crate::auth::create(&p,None,"admin","Test-only-password-123",Role::Admin).unwrap();
        let a=crate::auth::login(&p,"admin","Test-only-password-123").unwrap();
        crate::auth::create_linked(&p,a.id,"tech","Test-only-password-456",Role::Technician,crate::auth::AccountPerson::New{first:"Test",last:"Person",function:"Céramiste",custom:false}).unwrap();
        let t=crate::auth::login(&p,"tech","Test-only-password-456").unwrap();
        assert!(submit(&p,&t,"New Name","Technicien polyvalent").is_ok());
        assert!(submit(&p,&t,"Duplicate","").is_err());
        let r=pending_requests(&p,&a).unwrap().remove(0);
        assert!(pending_requests(&p,&t).is_err());
        assert!(decide(&p,&t,r.id,true,"").is_err());
        assert_eq!(notices(&p,&a).unwrap().1,1);
        assert_eq!(notices(&p,&t).unwrap().1,0);
        mark_read(&p,&t,Some(notices(&p,&a).unwrap().0[0].id)).unwrap();
        assert_eq!(notices(&p,&a).unwrap().1,1);
        decide(&p,&a,r.id,true,"").unwrap();
        assert_eq!(notices(&p,&a).unwrap().1,0);
        assert!(notices(&p,&a).unwrap().0.iter().all(|n|n.request_id!=Some(r.id)));
        assert!(decide(&p,&a,r.id,true,"").is_err());
        assert_eq!(crate::auth::current(&p,t.id).unwrap().display_name.as_deref(),Some("New Name"));
        assert_eq!(crate::auth::current(&p,t.id).unwrap().role,Role::Technician);
        assert_eq!(notices(&p,&t).unwrap().1,1);
        mark_read(&p,&t,None).unwrap();assert_eq!(notices(&p,&t).unwrap().1,0);
        submit(&p,&t,"Rejected Name","").unwrap();
        let r=pending_requests(&p,&a).unwrap().remove(0);
        assert!(decide(&p,&a,r.id,false,"").is_err());
        decide(&p,&a,r.id,false,"Motif de test").unwrap();
        assert_eq!(notices(&p,&a).unwrap().1,0);
        assert_eq!(crate::auth::current(&p,t.id).unwrap().display_name.as_deref(),Some("New Name"));
        assert!(save_photo(&p,&t,Some(&[1,2,3])).is_err());
        let rgba=vec![255;PHOTO_BYTES];save_photo(&p,&t,Some(&rgba)).unwrap();
        assert!(load_photo(&p,&t).unwrap().is_some());assert!(load_photo(&p,&a).unwrap().is_none());
        save_photo(&p,&t,None).unwrap();assert!(load_photo(&p,&t).unwrap().is_none());
        crate::auth::set_active(&p,a.id,t.id,false).unwrap();assert!(save_photo(&p,&t,Some(&rgba)).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

// Link only unambiguous legacy alerts; obsolete legacy request alerts are archived,
// while unrelated stock alerts and requester decision notices remain intact.
pub(crate) fn migrate_request_notices(c:&Connection)->rusqlite::Result<()>{
    c.execute_batch("ALTER TABLE notifications ADD COLUMN identity_request_id INTEGER REFERENCES identity_requests(id);
        CREATE INDEX notification_identity_request ON notifications(identity_request_id);
        UPDATE notifications SET identity_request_id=(
            SELECT r.id FROM identity_requests r JOIN accounts a ON a.id=r.account_id
            WHERE notifications.body='Une demande de '||a.username||' attend votre décision.'
            AND notifications.created_at=r.created_at
            AND notifications.account_id<>r.account_id
            AND (SELECT COUNT(*) FROM identity_requests r2 WHERE r2.account_id=r.account_id AND r2.created_at=r.created_at)=1
        ) WHERE title='Demande de modification d’identité';
        UPDATE notifications SET read_at=COALESCE(read_at,datetime('now'))
        WHERE title='Demande de modification d’identité' AND (identity_request_id IS NULL OR EXISTS(SELECT 1 FROM identity_requests r WHERE r.id=identity_request_id AND r.status<>'pending'));
        INSERT INTO notifications(account_id,title,body,identity_request_id)
        SELECT a.id,'Demande de modification d’identité','Une demande de '||requester.username||' attend votre décision.',r.id
        FROM identity_requests r JOIN accounts requester ON requester.id=r.account_id
        JOIN accounts a ON a.role='admin' AND a.active=1 AND a.id<>r.account_id
        WHERE r.status='pending' AND requester.role<>'admin'
        AND NOT EXISTS(SELECT 1 FROM notifications n WHERE n.account_id=a.id AND n.identity_request_id=r.id);")
}
fn resolve_request_notices(c:&Connection,id:i64)->rusqlite::Result<()>{
    c.execute("UPDATE notifications SET read_at=COALESCE(read_at,datetime('now')) WHERE identity_request_id=?1",[id])?;Ok(())
}
/// Administrative profile correction is not a permission or login change.
fn change_admin_identity(path:&Path,a:&Account,name:&str,function:&str)->Result<(),String>{
    let mut c=crate::database::open(path).map_err(err)?;
    let tx=c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(err)?;
    session(&tx,a).map_err(err)?;if a.role!=Role::Admin{return Err("Accès refusé.".into());}
    let existing:Option<(i64,String,String)>=tx.query_row("SELECT p.id,p.name,p.specialty FROM accounts a JOIN personnel p ON p.id=a.personnel_id WHERE a.id=?1",[a.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
    let (person,old_name,old_function)=match existing{
        Some(row)=>row,
        None=>{
            if name.is_empty()||function.is_empty(){return Err("Renseignez votre nom et votre fonction pour créer votre identité professionnelle.".into());}
            tx.execute("INSERT INTO personnel(name,specialty) VALUES(?1,?2)",params![name,function]).map_err(err)?;
            let id=tx.last_insert_rowid();
            tx.execute("UPDATE accounts SET personnel_id=?1 WHERE id=?2 AND personnel_id IS NULL",params![id,a.id]).map_err(err)?;
            (id,String::new(),String::new())
        }
    };
    let pending:Option<i64>=tx.query_row("SELECT id FROM identity_requests WHERE account_id=?1 AND status='pending'",[a.id],|r|r.get(0)).optional().map_err(err)?;
    let new_name=if name.is_empty(){old_name.as_str()}else{name};
    let new_function=if function.is_empty(){old_function.as_str()}else{function};
    if new_name==old_name&&new_function==old_function&&pending.is_none(){return Err("Indiquez une modification.".into());}
    tx.execute("UPDATE personnel SET name=?1,specialty=?2 WHERE id=?3",params![new_name,new_function,person]).map_err(err)?;
    if let Some(id)=pending{
        tx.execute("UPDATE identity_requests SET status='rejected',decided_by=?1,decided_at=datetime('now'),decision_note='Remplacée par une modification administrative directe.' WHERE id=?2 AND status='pending'",params![a.id,id]).map_err(err)?;
        resolve_request_notices(&tx,id).map_err(err)?;
    }
    audit(&tx,a,"Identité administrative modifiée",&format!("Personnel #{person} : {old_name} → {new_name} ; {old_function} → {new_function}")).map_err(err)?;
    tx.commit().map_err(err)
}
pub const REVIEW_REASONS:&[&str]=&[
    "Correction d’une erreur de saisie.",
    "Identité vérifiée et confirmée.",
    "Fonction professionnelle confirmée.",
    "Modification non justifiée.",
    "Fonction non conforme à l’affectation actuelle.",
    "Informations insuffisantes ; veuillez préciser la demande.",
    "Veuillez fournir un justificatif ou contacter l’administration.",
];
