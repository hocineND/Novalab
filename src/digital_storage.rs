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
    import_with_fingerprint(db,actor,source,category,allow_duplicate,None)
}
fn import_with_fingerprint(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory,allow_duplicate:bool,approved:Option<&RevisionFingerprint>)->Result<i64,String>{
    import_with_origin(db,actor,source,category,allow_duplicate,approved,None)
}
fn import_with_origin(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory,allow_duplicate:bool,approved:Option<&RevisionFingerprint>,legacy:Option<(i64,&str,crate::case_files::Folder,&str)>)->Result<i64,String>{
    let _lock=storage_lock(db)?;
    let current=crate::auth::current(db,actor.id)?;
    if current.session_version!=actor.session_version||current.role!=actor.role{return Err("Session indisponible.".into());}
    let m=meta(source)?;
    let base=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?;
    let canonical_base=base.canonicalize().map_err(|e|e.to_string())?;
    let canonical_source=source.canonicalize().map_err(|e|e.to_string())?;
    if let Some((order,reference,folder,name))=legacy{
        if crate::database::order_reference(db,order).ok().as_deref()!=Some(reference){return Err("Commande modifiée.".into());}
        let exact=crate::case_files::migration_source(db,order,reference,folder,name)?;
        if exact!=source||exact.canonicalize().map_err(|e|e.to_string())?!=canonical_source||!canonical_source.starts_with(canonical_base.join("cases")){
            return Err("Source historique non autorisée.".into());
        }
        let expected=crate::integrations::import_policy::folder_category(folder).ok_or("Catégorie historique invalide.")?;
        if expected!=category{return Err("Catégorie historique invalide.".into());}
        if m.is_file(){crate::integrations::import_policy::validate_folder_file(source,name,folder)?;}
    }else if canonical_source.starts_with(&canonical_base)||canonical_base.starts_with(&canonical_source){return Err("Choisissez une source extérieure aux données actives.".into());}
    if approved.is_some_and(|f| f.0!=m.is_dir()){return Err(REVISION_CHANGED.into());}
    if m.is_dir(){return import_project(db,actor,source,category,allow_duplicate,approved);}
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
    verify_approved(approved,false,size,&digest)?;
    crate::integrations::import_policy::validate_file(&payload,name,category)?;
    let id=crate::database::stage_asset(db,actor,&key,name,size,&digest,category,allow_duplicate)?;
    // Once metadata exists, preserve the payload if the final transaction fails.
    // Reconciliation will handle interrupted staged rows/orphan directories.
    guard.0=None;
    crate::database::finish_asset(db,actor,id,&key)?;
    Ok(id)
}
/// Explicit direct order import. On a late link failure the verified copy
/// remains in the inbox, and its ID is reported; never silently discard it.
pub(crate) fn import_for_order(db:&Path,actor:&crate::auth::Account,order:i64,reference:&str,source:&Path,category:crate::database::AssetCategory)->Result<(),String>{
    let approved=revision_identity(source)?;
    if crate::database::order_import_duplicate(db,actor,order,reference,approved.1,&approved.2)?{
        return Ok(());
    }
    if crate::database::link_existing_order_import(db,actor,order,reference,approved.1,&approved.2,category)?.is_some(){
        return Ok(());
    }
    let id=import_with_fingerprint(db,actor,source,category,false,Some(&approved))?;
    crate::database::link_order_import(db,actor,id,order,reference).map_err(|e|format!("{e} Copie vérifiée #{id} conservée dans la boîte numérique ; association à vérifier."))
}
/// Migrate one explicitly selected old case member without moving/deleting it.
pub(crate) fn migrate_case_member(db:&Path,actor:&crate::auth::Account,order:i64,reference:&str,folder:crate::case_files::Folder,name:&str)->Result<bool,String>{
    let source=crate::case_files::migration_source(db,order,reference,folder,name)?;
    let category=crate::integrations::import_policy::folder_category(folder).ok_or("Catégorie historique invalide.")?;
    let approved=revision_identity(&source)?;
    if crate::database::order_import_duplicate(db,actor,order,reference,approved.1,&approved.2)?{return Ok(false);}
    if crate::database::link_existing_order_import(db,actor,order,reference,approved.1,&approved.2,category)?.is_some(){return Ok(true);}
    let id=import_with_origin(db,actor,&source,category,false,Some(&approved),Some((order,reference,folder,name)))?;
    crate::database::link_order_import(db,actor,id,order,reference).map_err(|e|format!("{e} Copie vérifiée #{id} conservée dans la boîte numérique."))?;
    Ok(true)
}
pub(crate) fn max_items()->usize{MAX_ITEMS}
#[cfg(test)]mod tests{
    use super::*;
    #[test]
    fn direct_order_retry_reuses_verified_inbox_copy_and_is_idempotent(){
        let root=std::env::temp_dir().join(format!("novalab-order-retry-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();
        let db=root.join("lab/data/novalab.db");
        crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        crate::database::add_dentist(&db,"Dentiste test").unwrap();
        let dentist=crate::database::load_dentists(&db).unwrap()[0].id;
        let draft=crate::database::PrescriptionDraft{kind:"Couronne".into(),material:"Zircone".into(),teeth:"11".into(),..Default::default()};
        let order=crate::database::register_order(&db,"RETRY-1",dentist,"2026-12-11","","","",&[draft]).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let source=root.join("scan.stl");std::fs::write(&source,b"verified fixture").unwrap();
        let orphan=import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Scan,false,None).unwrap();
        assert_eq!(crate::database::digital_inbox(&db,&actor).unwrap().len(),1);
        import_for_order(&db,&actor,order,"RETRY-1",&source,crate::database::AssetCategory::Cad).unwrap();
        import_for_order(&db,&actor,order,"RETRY-1",&source,crate::database::AssetCategory::Cad).unwrap();
        assert_eq!(crate::database::digital_inbox(&db,&actor).unwrap().len(),0);
        let linked=crate::database::linked_assets(&db,&actor,order).unwrap();
        assert_eq!(linked.len(),1);
        assert_eq!(linked[0].id,orphan);
        assert_eq!(linked[0].category,crate::database::AssetCategory::Cad.key());
        let (key,name,bytes,digest)=crate::database::linked_payload(&db,&actor,order,orphan).unwrap();
        assert_eq!(name,"scan.stl");
        assert_eq!(bytes,b"verified fixture".len() as u64);
        assert_eq!(std::fs::read(root.join("lab/digital").join(key).join("payload")).unwrap(),b"verified fixture");
        assert_eq!(digest,format!("{:x}",Sha256::digest(b"verified fixture")));
        let second=crate::database::register_order(&db,"RETRY-2",dentist,"2026-12-11","","","",&[crate::database::PrescriptionDraft{
            kind:"Couronne".into(),material:"Zircone".into(),teeth:"12".into(),..Default::default()
        }]).unwrap();
        let legacy=crate::case_files::ensure(&db,second,"RETRY-2").unwrap()
            .join(crate::case_files::Folder::Scans.name()).join("legacy.stl");
        std::fs::write(&legacy,b"legacy fixture").unwrap();
        let legacy_source=root.join("legacy.stl");
        std::fs::write(&legacy_source,b"legacy fixture").unwrap();
        let legacy_copy=import_with_fingerprint(&db,&actor,&legacy_source,crate::database::AssetCategory::Scan,false,None).unwrap();
        assert!(migrate_case_member(&db,&actor,second,"RETRY-2",crate::case_files::Folder::Scans,"legacy.stl").unwrap());
        assert_eq!(crate::database::linked_assets(&db,&actor,second).unwrap()[0].id,legacy_copy);
        assert!(crate::database::digital_inbox(&db,&actor).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn corrected_target_reuses_the_verified_inbox_copy_without_duplicate_import(){
        let root=std::env::temp_dir().join(format!("novalab-target-retry-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();let db=root.join("lab/data/novalab.db");
        crate::database::initialize(&db).unwrap();crate::auth::create(&db,None,"targetadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        crate::database::add_dentist(&db,"Dentiste test").unwrap();let dentist=crate::database::load_dentists(&db).unwrap()[0].id;
        let order=crate::database::register_order(&db,"TARGET-1",dentist,"2026-12-11","","","",&[crate::database::PrescriptionDraft{kind:"Couronne".into(),material:"Zircone".into(),teeth:"11".into(),..Default::default()}]).unwrap();
        let actor=crate::auth::login(&db,"targetadmin","Test-only-password-123").unwrap();let source=root.join("reviewed.stl");std::fs::write(&source,b"reviewed mesh").unwrap();
        let incorrect=crate::database::AssetTarget{order:order+1,prosthesis:None,label:"Cible devenue indisponible".into()};
        let(count,failures)=import_target_batch(&db,&actor,&incorrect,vec![ImportEntry::new(source.clone())]);
        assert_eq!(count,0);assert_eq!(failures.len(),1);
        // An invalid destination is rejected before copying; do not weaken that
        // authorization/target guard to simulate a late association failure.
        assert!(crate::database::digital_inbox(&db,&actor).unwrap().is_empty());
        assert_eq!(std::fs::read(&source).unwrap(),b"reviewed mesh");
        // Exercise the retry path with an existing verified inbox copy, as
        // would remain after a failure that happened after the copy committed.
        let orphan=import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Scan,false,None).unwrap();
        assert_eq!(crate::database::digital_inbox(&db,&actor).unwrap().len(),1);
        let corrected=crate::database::AssetTarget{order,prosthesis:None,label:"Commande confirmée".into()};
        let(count,failures)=import_target_batch(&db,&actor,&corrected,failures.into_iter().map(|(entry,_)|entry).collect());
        assert_eq!(count,1);assert!(failures.is_empty());assert!(crate::database::digital_inbox(&db,&actor).unwrap().is_empty());
        let linked=crate::database::linked_assets(&db,&actor,order).unwrap();
        assert_eq!(linked.len(),1);assert_eq!(linked[0].id,orphan);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]fn imports_preserve_sources_and_distinct_identity(){
        let root=std::env::temp_dir().join(format!("novalab-digital-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("lab/data")).unwrap();
        let db=root.join("lab/data/novalab.db");crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let source=root.join("test.stl");std::fs::write(&source,b"fixture").unwrap();
        let approved=revision_identity(&source).unwrap();
        std::fs::write(&source,b"changed").unwrap();
        assert_eq!(import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Cad,false,Some(&approved)).unwrap_err(),REVISION_CHANGED);
        assert!(crate::database::digital_inbox(&db,&actor).unwrap().is_empty());
        std::fs::write(&source,b"fixture").unwrap();
        let a=import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Unclassified,false,Some(&approved)).unwrap();assert_eq!(import_file(&db,&actor,&source).unwrap_err(),crate::database::DUPLICATE_MESSAGE);
        assert_eq!(crate::database::digital_inbox(&db,&actor).unwrap().len(),1);
        let b=import_reviewed(&db,&actor,&source,crate::database::AssetCategory::Unclassified,true).unwrap();assert_ne!(a,b);
        let assets=crate::database::digital_inbox(&db,&actor).unwrap();assert_eq!(assets.len(),2);assert_eq!(assets[0].sha256,assets[1].sha256);
        for asset in assets{assert_eq!(std::fs::read(root.join("lab/digital").join(asset.storage_key).join("payload")).unwrap(),b"fixture");}
        assert_eq!(std::fs::read(&source).unwrap(),b"fixture");assert!(import_file(&db,&actor,&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[derive(Debug,Clone)]
pub(crate) struct ImportReviewSummary{pub format:String,pub confidence:String,pub category:crate::database::AssetCategory,pub detail:String,pub can_import:bool}
#[derive(Debug,Clone)]
pub(crate) struct ImportEntry{pub path:PathBuf,pub category:crate::database::AssetCategory,pub allow_duplicate:bool,pub duplicate_detected:bool,pub review:Option<ImportReviewSummary>}
impl ImportEntry{
    pub fn new(path:PathBuf)->Self{
        let category=crate::database::AssetCategory::suggested(&path.to_string_lossy());Self{path,category,allow_duplicate:false,duplicate_detected:false,review:None}
    }
}
/// Destination is captured at selection time and revalidated by import_for_order.
pub(crate) fn import_order_batch(db:&Path,actor:&crate::auth::Account,order:i64,reference:&str,entries:Vec<ImportEntry>)->(usize,Vec<(ImportEntry,String)>){
    let mut count=0;let mut failures=Vec::new();
    for mut entry in entries{
        match import_for_order(db,actor,order,reference,&entry.path,entry.category){Ok(())=>count+=1,Err(e)=>{entry.allow_duplicate=false;entry.duplicate_detected=false;failures.push((entry,e));}}
    }
    (count,failures)
}
/// Import and associate each reviewed item with one explicit order/prosthesis.
/// A failed link leaves the verified copy in the inbox for safe recovery.
pub(crate) fn import_target_batch(db:&Path,actor:&crate::auth::Account,target:&crate::database::AssetTarget,entries:Vec<ImportEntry>)->(usize,Vec<(ImportEntry,String)>){
    let mut count=0;let mut failures=Vec::new();
    for mut entry in entries{
        let result=(||->Result<(),String>{
            let approved=revision_identity(&entry.path)?;
            if !entry.allow_duplicate&&crate::database::link_existing_target_import(db,actor,target,approved.1,&approved.2,entry.category)?.is_some(){return Ok(());}
            let asset=import_with_fingerprint(db,actor,&entry.path,entry.category,entry.allow_duplicate,Some(&approved))?;
            crate::database::link_inbox_asset(db,actor,asset,target).map_err(|error|format!("{error} Copie vérifiée #{asset} conservée dans la boîte à classer."))
        })();
        match result{Ok(())=>count+=1,Err(error)=>{entry.duplicate_detected=error==crate::database::DUPLICATE_MESSAGE;entry.allow_duplicate=false;failures.push((entry,error));}}
    }
    (count,failures)
}
/// Each file is independently committed; failures remain visible and retryable.
pub(crate) fn import_batch(db:&Path,actor:&crate::auth::Account,entries:Vec<ImportEntry>)->(usize,Vec<(ImportEntry,String)>){
    let mut count=0;let mut failures=Vec::new();
    for mut entry in entries{
        match import_reviewed(db,actor,&entry.path,entry.category,entry.allow_duplicate){Ok(_)=>count+=1,Err(e)=>{entry.duplicate_detected=e==crate::database::DUPLICATE_MESSAGE;entry.allow_duplicate=false;failures.push((entry,e));}}
    }
    (count,failures)
}

/// Read one authorized stored file on demand, with an explicit size bound.
pub(crate) type PreviewRevision=(String,String,u64,String);
#[derive(Debug,Clone)]
pub(crate) struct PdfPreview{
    pub page:u32,pub count:u32,
    pub revision:PreviewRevision,
}
impl PdfPreview{
    pub(crate) fn step(&self,delta:i32)->Option<u32>{
        if self.count==0{return None;}
        let next=(i64::from(self.page)+i64::from(delta)).clamp(0,i64::from(self.count-1)) as u32;
        (next!=self.page).then_some(next)
    }
}
#[derive(Debug,Clone)]
pub(crate) struct AssetPreview{
    pub glyph:crate::integrations::file_recognition::FileGlyph,
    pub detail:String,
    pub image:Option<iced::widget::image::Handle>,
    pub pdf:Option<PdfPreview>,
    pub revision:Option<PreviewRevision>,
    pub bitmap_actual:bool,
    pub bitmap_expanded:bool,
    pub bitmap_epoch:u64,
    pub mesh:Option<std::sync::Arc<crate::mesh_viewer::Mesh>>,
    pub yaw:f32,
    pub pitch:f32,
    pub zoom:f32,
    pub pan:[f32;2],
}
pub(crate) fn preview_inbox(db:&Path,actor:&crate::auth::Account,id:i64)->Result<AssetPreview,String>{
    preview_with_mesh(db,actor,None,id)
}
pub(crate) fn preview_linked(db:&Path,actor:&crate::auth::Account,order:i64,id:i64)->Result<AssetPreview,String>{
    preview_with_mesh(db,actor,Some(order),id)
}
/// Load only explicitly selected, authorized members of the same case.
pub(crate) fn preview_scene(db:&Path,actor:&crate::auth::Account,order:i64,ids:&[i64])->Result<AssetPreview,String>{
    use crate::mesh_viewer::{self,scene::{Assembly,MAX_MODELS}};
    if !(2..=MAX_MODELS).contains(&ids.len())||ids.iter().enumerate().any(|(i,id)|ids[..i].contains(id)){
        return Err("Sélection de modèles invalide.".into());
    }
    let mut total=0u64;
    for &id in ids{
        let (_,name,bytes,_)=crate::database::linked_payload(db,actor,order,id)?;
        if mesh_viewer::Format::from_name(&name).is_none(){return Err("Format de modèle non pris en charge.".into());}
        total=total.checked_add(bytes).ok_or("Scène trop volumineuse.")?;
        if total>mesh_viewer::MAX_SOURCE_BYTES{return Err("Scène trop volumineuse : limite totale de 128 Mio.".into());}
    }
    let mut assembly=Assembly::default();
    for &id in ids{
        let source=load_mesh_source(db,actor,Some(order),id)?;
        assembly.push(&mesh_viewer::parse(&source)?)?;
    }
    let mesh=assembly.finish()?;
    Ok(AssetPreview{glyph:crate::integrations::file_recognition::FileGlyph::Mesh,
        detail:format!("{} modèles · {} sommets · {} triangles · coordonnées source communes supposées, alignement non vérifié",ids.len(),mesh.positions().len(),mesh.triangles().len()),
        image:None,pdf:None,revision:None,bitmap_actual:false,bitmap_expanded:false,bitmap_epoch:0,mesh:Some(std::sync::Arc::new(mesh)),yaw:0.65,pitch:0.38,zoom:1.0,pan:[0.0,0.0]})
}
fn preview_with_mesh(db:&Path,actor:&crate::auth::Account,order:Option<i64>,id:i64)->Result<AssetPreview,String>{
    let mut preview=preview_asset(db,actor,order,id,0,None)?;
    if preview.glyph==crate::integrations::file_recognition::FileGlyph::Mesh{
        match load_mesh_source(db,actor,order,id).and_then(|source|crate::mesh_viewer::parse(&source)){
            Ok(mesh)=>{
                // The native shader owns rendering; do not generate a fixed-size CPU image.
                preview.image=None;
                preview.detail.push_str(&format!(" · {} sommets · {} triangles · unités inconnues · vue indicative",mesh.positions().len(),mesh.triangles().len()));
                preview.mesh=Some(std::sync::Arc::new(mesh));
            },
            Err(error)=>preview.detail.push_str(&format!(" · Aperçu 3D indisponible : {error}")),
        }
    }
    Ok(preview)
}
pub(crate) fn preview_pdf_page(db:&Path,actor:&crate::auth::Account,order:Option<i64>,id:i64,page:u32,revision:&PreviewRevision)->Result<AssetPreview,String>{
    let preview=preview_asset(db,actor,order,id,page,Some(revision))?;
    if preview.pdf.is_none(){return Err("Le document PDF n’est plus disponible.".into());}
    Ok(preview)
}
fn preview_asset(db:&Path,actor:&crate::auth::Account,order:Option<i64>,id:i64,page:u32,required:Option<&PreviewRevision>)->Result<AssetPreview,String>{
    use crate::integrations::{file_preview as preview,file_recognition::{Confidence,FileGlyph},file_art};
    let _lock=storage_lock(db)?;
    let resolve=||match order{
        Some(order)=>crate::database::linked_payload(db,actor,order,id),
        None=>crate::database::inbox_payload(db,actor,id),
    };
    let original=resolve()?;
    if required.is_some_and(|r|r!=&original){return Err("Le document a changé.".into());}
    let (key,name,size,expected)=original.clone();
    if !valid_key(&key)||!valid_key(&expected){return Err("Identité du fichier invalide.".into());}
    let root=db.parent().and_then(Path::parent).ok_or("Stockage indisponible.")?.join("digital");
    let entry=root.join(&key);let path=entry.join("payload");
    if !crate::integrations::discovery::safe_ancestors(&path)||!meta(&root)?.is_dir()||!meta(&entry)?.is_dir(){return Err("Stockage indisponible.".into());}
    let m=meta(&path)?;
    if m.is_dir(){
        let manifest=tree_manifest(&path)?;
        if manifest_identity(&manifest)!=(size,expected.clone()){return Err("Intégrité du projet non confirmée.".into());}
        let mut evidence=crate::integrations::production_evidence::Evidence::default();
        for item in manifest.iter().filter(|e|!e.directory){
            if let Some(name)=item.relative.file_name().and_then(|n|n.to_str()){evidence.observe(name,item.bytes);}
        }
        if resolve()? != (key,name,size,expected){return Err("Fichier indisponible.".into());}
        return Ok(AssetPreview{glyph:FileGlyph::Project,detail:format!("Dossier vérifié · {} éléments. {}",manifest.len(),evidence.description()),image:None,pdf:None,revision:Some(original),bitmap_actual:false,bitmap_expanded:false,bitmap_epoch:0,mesh:None,yaw:0.65,pitch:0.38,zoom:1.0,pan:[0.0,0.0]});
    }
    if !m.is_file()||m.len()!=size{return Err("Taille du fichier non confirmée.".into());}
    let ext=Path::new(&name).extension().and_then(|e|e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("pdf"){
        if size==0||size>crate::pdf_viewer::MAX_PDF_BYTES{return Err("PDF absent ou supérieur à 128 Mio.".into());}
        let mut bytes=Vec::new();
        std::fs::File::open(&path).map_err(|_|"Lecture PDF impossible.")?.take(size+1).read_to_end(&mut bytes).map_err(|_|"Lecture PDF impossible.")?;
        if bytes.len() as u64!=size||format!("{:x}",Sha256::digest(&bytes))!=expected||!bytes.starts_with(b"%PDF-"){
            return Err("Intégrité ou signature PDF non confirmée.".into());
        }
        if resolve()?!=original{return Err("Association modifiée.".into());}
        let frame=crate::pdf_viewer::render_verified_bytes(&bytes,page)?;
        if resolve()?!=original{return Err("Association modifiée.".into());}
        return Ok(AssetPreview{glyph:FileGlyph::Document,detail:"PDF · Lecture seule".into(),
            image:Some(iced::widget::image::Handle::from_bytes(frame.png)),
            pdf:Some(PdfPreview{page:frame.page,count:frame.count,revision:original.clone()}),
            revision:Some(original),bitmap_actual:false,bitmap_expanded:false,bitmap_epoch:0,mesh:None,yaw:0.65,pitch:0.38,zoom:1.0,pan:[0.0,0.0]});
    }
    if required.is_some(){return Err("Le document PDF a changé.".into());}
    let mut file=std::fs::File::open(&path).map_err(|_|"Lecture impossible.")?;
    let limit=if size<=preview::MAX_IMAGE_BYTES as u64{size}else{crate::integrations::photo_metadata::MAX_PREFIX as u64};
    let mut data=Vec::new();(&mut file).take(limit+1).read_to_end(&mut data).map_err(|_|"Lecture impossible.")?;
    if data.len() as u64!=limit && size<=preview::MAX_IMAGE_BYTES as u64{return Err("Fichier modifié.".into());}
    if size>preview::MAX_IMAGE_BYTES as u64{data.truncate(limit as usize);}
    let p=preview::inspect(ext,&data[..data.len().min(crate::integrations::photo_metadata::MAX_PREFIX)],size).map_err(|_|"Format à vérifier.")?;
    let mut detail=file_art::french_label(p.recognition.glyph).to_owned();
    let routing=crate::integrations::file_routing::suggest(&p,[0;32],crate::integrations::file_routing::Context{workflow:None,prescription:None,active_target:None,reviewed_target:None});
    let route_label=match routing.route{
        crate::integrations::file_routing::Route::Inbox=>"à classer",
        crate::integrations::file_routing::Route::Documents=>"document",
        crate::integrations::file_routing::Route::Photos=>"photo clinique",
        crate::integrations::file_routing::Route::Archives=>"archive",
        crate::integrations::file_routing::Route::Prescription=>"prescription",
        crate::integrations::file_routing::Route::Scan=>"scan",
        crate::integrations::file_routing::Route::Cad=>"conception CAO",
        crate::integrations::file_routing::Route::Cam=>"fabrication",
    };
    detail.push_str(&format!(" · Classement suggéré : {route_label}, à confirmer."));
    if routing.route==crate::integrations::file_routing::Route::Inbox{detail.push_str(" Le format ne permet pas de proposer un classement sûr.");}
    detail.push_str(" Aucun patient ni contenu de prescription n’est déduit du fichier.");
    let mut image=None;
    if size<=preview::MAX_IMAGE_BYTES as u64{
        let hash:[u8;32]=Sha256::digest(&data).into();
        if format!("{:x}",Sha256::digest(&data))!=expected{return Err("Intégrité du fichier non confirmée.".into());}
        if p.state==preview::PreviewState::ThumbnailCandidate{
            if let Ok(t)=preview::full_image(ext,&data,hash){
                image=Some(iced::widget::image::Handle::from_rgba(t.width,t.height,t.rgba));
                detail.push_str(" · Couleurs indicatives, orientation à vérifier.");
            }else{detail.push_str(" · Aperçu indisponible.");}
        }
    }else{detail.push_str(" · Signature uniquement, intégrité complète non vérifiée.");}
    if matches!(p.recognition.confidence,Confidence::Conflict|Confidence::BlockedExecutable){detail.push_str(" · Format incohérent ou exécutable. Ne pas ouvrir.");}
    if p.state==preview::PreviewState::NativeCodecPending{detail.push_str(" · HEIC/HEIF : aperçu natif non disponible.");}
    if let Some(n)=p.xml_elements{detail.push_str(&format!(" · XML : {n} éléments. Prescription non vérifiée."));}
    if size<=preview::MAX_IMAGE_BYTES as u64 && !matches!(p.recognition.confidence,Confidence::Conflict|Confidence::BlockedExecutable){
        let mut evidence=crate::integrations::production_evidence::Evidence::default();
        evidence.observe(&name,size);
        if evidence.has_hints(){detail.push_str(" · ");detail.push_str(&evidence.description());}
    }
    if resolve()?!=(key,name,size,expected){return Err("Fichier indisponible.".into());}
    Ok(AssetPreview{glyph:p.recognition.glyph,detail,image,pdf:None,revision:Some(original),bitmap_actual:false,bitmap_expanded:false,bitmap_epoch:0,mesh:None,yaw:0.65,pitch:0.38,zoom:1.0,pan:[0.0,0.0]})
}
/// On-demand verified single-file mesh input. Never reads arbitrary external paths.
pub(crate) fn load_mesh_source(db:&Path,actor:&crate::auth::Account,order:Option<i64>,id:i64)->Result<crate::mesh_viewer::Source,String>{
    use crate::mesh_viewer::{Source,Format,MAX_SOURCE_BYTES};
    let _lock=storage_lock(db)?;
    let resolve=||match order{Some(order)=>crate::database::linked_payload(db,actor,order,id),None=>crate::database::inbox_payload(db,actor,id)};
    let original=resolve()?;
    let (key,name,size,expected)=&original;
    let format=Format::from_name(name).ok_or("Format 3D non pris en charge.")?;
    if !valid_key(key)||!valid_key(expected)||*size==0||*size>MAX_SOURCE_BYTES{return Err("Modèle hors limites ou identité invalide.".into());}
    let root=db.parent().and_then(Path::parent).ok_or("Stockage indisponible.")?.join("digital");
    let entry=root.join(key);let path=entry.join("payload");
    if !crate::integrations::discovery::safe_ancestors(&path)||!meta(&root)?.is_dir()||!meta(&entry)?.is_dir(){return Err("Stockage indisponible.".into());}
    let m=meta(&path)?;
    if !m.is_file()||m.len()!=*size{return Err("Fichier 3D non confirmé.".into());}
    let mut bytes=Vec::new();
    std::fs::File::open(&path).map_err(|_|"Lecture impossible.")?.take(*size+1).read_to_end(&mut bytes).map_err(|_|"Lecture impossible.")?;
    if bytes.len() as u64!=*size{return Err("Fichier modifié.".into());}
    let source=Source::verify(format,bytes,expected)?;
    if resolve()?!=original{return Err("Association modifiée.".into());}
    Ok(source)
}
/// Compare an explicitly selected external revision to a registered asset.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum RevisionComparison{Identical,AlreadyLinked,Changed,StoredConflict,SourceUnstable,DifferentKind}
pub(crate) type RevisionFingerprint=(bool,u64,String);
const REVISION_CHANGED:&str="La source a changé depuis la comparaison. Comparez de nouveau avant de l’enregistrer.";
fn verify_approved(approved:Option<&RevisionFingerprint>,directory:bool,bytes:u64,digest:&str)->Result<(),String>{
    if approved.is_some_and(|f|f.0!=directory||f.1!=bytes||f.2!=digest){return Err(REVISION_CHANGED.into());}
    Ok(())
}
fn revision_identity(path:&Path)->Result<RevisionFingerprint,String>{
    let m=meta(path)?;
    if m.is_dir(){let (size,digest)=manifest_identity(&tree_manifest(path)?);Ok((true,size,digest))}
    else if m.is_file(){let (size,digest)=hash(path)?;Ok((false,size,digest))}
    else{Err("Type de fichier non pris en charge.".into())}
}
pub(crate) fn compare_linked_revision(db:&Path,actor:&crate::auth::Account,order:i64,id:i64,source:&Path)->Result<(RevisionComparison,Option<RevisionFingerprint>),String>{
    use RevisionComparison::*;
    let _lock=storage_lock(db)?;
    let (key,name,size,digest)=crate::database::linked_payload(db,actor,order,id)?;
    if !valid_key(&key)||!valid_key(&digest){return Err("Identité du fichier invalide.".into());}
    let base=db.parent().and_then(Path::parent).ok_or("Stockage indisponible.")?;
    let digital=base.join("digital");let entry=digital.join(&key);let stored=entry.join("payload");
    if !meta(&digital)?.is_dir()||!meta(&entry)?.is_dir(){return Err("Stockage indisponible.".into());}
    if !crate::integrations::discovery::safe_ancestors(source){return Err("Source non autorisée.".into());}
    let source=source.canonicalize().map_err(|_|"Source indisponible.")?;
    let local=base.canonicalize().map_err(|_|"Stockage indisponible.")?;
    if source.starts_with(&local)||local.starts_with(&source){return Err("Choisissez une source extérieure aux données actives.".into());}
    let result=(||->Result<(RevisionComparison,Option<RevisionFingerprint>),String>{
        let old=revision_identity(&stored)?;
        if old.1!=size||old.2!=digest{return Ok((StoredConflict,None));}
        let new=revision_identity(&source)?;
        if new.0!=old.0{return Ok((DifferentKind,None));}
        // Two independent reads catch ordinary concurrent modifications.
        // This is a point-in-time comparison, not a filesystem transaction.
        if revision_identity(&source)?!=new{return Ok((SourceUnstable,None));}
        if revision_identity(&stored)?!=old{return Ok((StoredConflict,None));}
        if old==new{return Ok((Identical,None));}
        if crate::database::linked_revision_duplicate(db,actor,order,id,new.1,&new.2)?{return Ok((AlreadyLinked,None));}
        Ok((Changed,Some(new)))
    })()?;
    if crate::database::linked_payload(db,actor,order,id)?!=(key,name,size,digest){return Err("Association modifiée.".into());}
    Ok(result)
}
/// Import a reviewed revision without replacing the original. If linking fails,
/// the successfully copied asset remains in the normal digital inbox.
pub(crate) fn register_revision(db:&Path,actor:&crate::auth::Account,order:i64,previous:i64,source:&Path,approved:&RevisionFingerprint,reviewed_children:&[i64],allow_parallel:bool)->Result<i64,String>{
    let (status,current)=compare_linked_revision(db,actor,order,previous,source)?;
    if status==RevisionComparison::AlreadyLinked{return Err("Cette révision est déjà associée. Aucun nouvel import nécessaire.".into());}
    if status!=RevisionComparison::Changed||current.as_ref()!=Some(approved){return Err(REVISION_CHANGED.into());}
    let children=crate::database::reviewed_revision_children(db,actor,order,previous)?;
    if children!=reviewed_children||(!children.is_empty()&&!allow_parallel){return Err(crate::database::REVISION_CONFLICT.into());}
    let links=crate::database::linked_assets(db,actor,order)?;
    let mut matches=links.iter().filter(|a|a.id==previous);
    let original=matches.next().ok_or("Fichier indisponible.")?;
    if matches.next().is_some(){return Err("Association d’origine ambiguë.".into());}
    let category=crate::database::AssetCategory::from_key(&original.category).ok_or("Catégorie indisponible.")?;
    let new=import_with_fingerprint(db,actor,source,category,false,Some(approved))?;
    crate::database::link_revision(db,actor,order,previous,new,reviewed_children,allow_parallel).map_err(|e|format!("Copie conservée dans la boîte numérique. {e}"))?;
    Ok(new)
}
/// Export only a verified single-file Blender working copy, never the active payload.
pub(crate) fn export_blender_copy(db:&Path,actor:&crate::auth::Account,order:i64,asset:i64,folder:&Path)->Result<(PathBuf,crate::integrations::blender::Format),String>{
    let _lock=storage_lock(db)?;
    let (key,name,bytes,digest)=crate::database::linked_payload(db,actor,order,asset)?;
    let kind=crate::integrations::blender::format(&name).ok_or("Format Blender non pris en charge.")?;
    if !valid_key(&key){return Err("Identité invalide.".into());}
    let base=db.parent().and_then(Path::parent).ok_or("Stockage indisponible.")?;
    let payload=base.join("digital").join(&key).join("payload");
    if !meta(&payload)?.is_file(){return Err("Sélectionnez un fichier individuel, pas un dossier de projet.".into());}
    let working_name=format!("source.{}",kind.extension());
    let copy=export_payload(db,&key,&working_name,bytes,&digest,folder)?;
    Ok((copy,kind))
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
fn import_project(db:&Path,actor:&crate::auth::Account,source:&Path,category:crate::database::AssetCategory,allow_duplicate:bool,approved:Option<&RevisionFingerprint>)->Result<i64,String>{
    let name=source.file_name().and_then(|n|n.to_str()).filter(|n|safe_component(n)).ok_or("Nom du projet invalide.")?;
    if !matches!(category,crate::database::AssetCategory::Cad|crate::database::AssetCategory::Unclassified|crate::database::AssetCategory::Scan|crate::database::AssetCategory::Cam|crate::database::AssetCategory::Other){return Err("Catégorie incompatible avec un dossier de projet.".into());}
    let manifest=tree_manifest(source)?;let (bytes,digest)=manifest_identity(&manifest);
    verify_approved(approved,true,bytes,&digest)?;
    if !allow_duplicate{crate::database::check_duplicate(db,actor,bytes,&digest)?;}
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("digital");dir(&root)?;
    let mut random=[0u8;32];OsRng.try_fill_bytes(&mut random).map_err(|e|e.to_string())?;
    let key=random.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    let target=root.join(&key);std::fs::create_dir(&target).map_err(|e|e.to_string())?;
    let mut guard=Pending(Some(target.clone()));let payload=target.join("payload");
    std::fs::create_dir(&payload).map_err(|e|e.to_string())?;
    copy_tree(source,&payload,&manifest)?;
    if tree_manifest(source)?!=manifest||tree_manifest(&payload)?!=manifest{return Err("Projet modifié pendant la copie.".into());}
    for item in manifest.iter().filter(|e|!e.directory){let name=item.relative.file_name().and_then(|n|n.to_str()).ok_or("Nom de fichier invalide.")?;crate::integrations::import_policy::validate_file(&payload.join(&item.relative),name,crate::database::AssetCategory::Unclassified)?;}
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
        let approved=revision_identity(&source).unwrap();
        std::fs::write(source.join("textures/model.stl"),b"edit").unwrap();
        assert_eq!(import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Cad,false,Some(&approved)).unwrap_err(),REVISION_CHANGED);
        assert!(crate::database::digital_inbox(&db,&actor).unwrap().is_empty());
        std::fs::write(source.join("textures/model.stl"),b"mesh").unwrap();
        import_with_fingerprint(&db,&actor,&source,crate::database::AssetCategory::Cad,false,Some(&approved)).unwrap();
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


// The lock is held for an entire import or reconciliation. Windows releases
// the exclusive handle on process termination; the file itself is not a marker.
pub(crate) fn storage_lock(db:&Path)->Result<std::fs::File,String>{
    let path=db.parent().ok_or("Dossier de données indisponible.")?.join("digital-import.lock");
    let mut options=std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)] { use std::os::windows::fs::OpenOptionsExt; options.share_mode(0); }
    let file=options.open(path).map_err(|e|format!("Stockage numérique occupé ou indisponible : {e}"))?;
    #[cfg(not(windows))] file.try_lock().map_err(|e|e.to_string())?;
    Ok(file)
}

#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub(crate) struct RecoveryReport{pub recovered:usize,pub unresolved:usize,pub orphaned:usize}

fn valid_key(key:&str)->bool{
    key.len()==64&&key.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f'))
}

// Startup maintenance; no patient/order inference, execution, or removal.
// A staged record is written only AFTER a verified copy in the current importer.
pub(crate) fn reconcile(db:&Path)->Result<RecoveryReport,String>{
    let _lock=storage_lock(db)?;
    let root=db.parent().and_then(Path::parent).ok_or("Dossier Novalab indisponible.")?.join("digital");
    let mut c=crate::database::open(db).map_err(|e|e.to_string())?;
    let staged={
        let mut q=c.prepare("SELECT id,storage_key,bytes,sha256 FROM digital_assets WHERE state='staged' ORDER BY id").map_err(|e|e.to_string())?;
        let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).map_err(|e|e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|e|e.to_string())?
    };
    let mut report=RecoveryReport::default();
    match std::fs::symlink_metadata(&root){
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{report.unresolved=staged.len();return Ok(report);}
        Err(e)=>return Err(e.to_string()),
        Ok(_)=>if !meta(&root)?.is_dir(){return Err("Dossier numérique invalide.".into());}
    }
    for (id,key,bytes,expected) in staged{
        let verified=(||->Result<bool,String>{
            if !valid_key(&key)||bytes<0{return Ok(false);}
            let entry=root.join(&key);
            if !meta(&entry)?.is_dir(){return Ok(false);}
            // Reject unexpected sibling data instead of publishing an ambiguous asset.
            let mut children=std::fs::read_dir(&entry).map_err(|e|e.to_string())?;
            if children.next().transpose().map_err(|e|e.to_string())?.is_none_or(|e|e.file_name()!=std::ffi::OsStr::new("payload"))||children.next().is_some(){return Ok(false);}
            let payload=entry.join("payload");
            let identity=if meta(&payload)?.is_dir(){manifest_identity(&tree_manifest(&payload)?)}else{hash(&payload)?};
            Ok(identity==(bytes as u64,expected.clone()))
        })();
        if !matches!(verified,Ok(true)){report.unresolved+=1;continue;}
        let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(|e|e.to_string())?;
        let changed=tx.execute("UPDATE digital_assets SET state='ready' WHERE id=?1 AND storage_key=?2 AND bytes=?3 AND sha256=?4 AND state='staged' AND NOT EXISTS(SELECT 1 FROM digital_asset_links WHERE asset_id=?1)",rusqlite::params![id,key,bytes,expected]).map_err(|e|e.to_string())?;
        if changed==1{
            tx.execute("INSERT INTO audit_log(actor,action,target) VALUES('Système','Récupération numérique',?1)",[format!("fichier #{id}")]).map_err(|e|e.to_string())?;
        }
        tx.commit().map_err(|e|e.to_string())?;
        report.recovered+=changed;
    }
    // Count only. Unknown ownership and completeness prohibit automatic removal.
    // Use indexed existence lookups instead of loading the whole registry.
    let mut q=c.prepare("SELECT EXISTS(SELECT 1 FROM digital_assets WHERE storage_key=?1)").map_err(|e|e.to_string())?;
    for entry in std::fs::read_dir(&root).map_err(|e|e.to_string())?{
        let entry=entry.map_err(|e|e.to_string())?;
        let name=entry.file_name();
        let registered=match name.to_str().filter(|s|valid_key(s)){
            Some(key)=>q.query_row([key],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?,
            None=>false
        };
        if !registered{report.orphaned+=1;}
    }
    Ok(report)
}

#[cfg(test)]mod recovery_tests{
    use super::*;
    #[test]fn reconcile_verified_file_and_tree_preserves_unknown_and_bad_payloads(){
        let root=std::env::temp_dir().join(format!("novalab-recovery-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _cleanup=Pending(Some(root.clone()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let db=root.join("data/novalab.db");crate::database::initialize(&db).unwrap();
        crate::auth::create(&db,None,"testadmin","Test-only-password-123",crate::auth::Role::Admin).unwrap();
        let actor=crate::auth::login(&db,"testadmin","Test-only-password-123").unwrap();
        let digital=root.join("digital");std::fs::create_dir(&digital).unwrap();
        let mut ids=Vec::new();
        for ch in ['a','b','c','d']{
            let key=ch.to_string().repeat(64);let entry=digital.join(&key);std::fs::create_dir(&entry).unwrap();
            let payload=entry.join("payload");
            let identity=if ch=='b'{
                std::fs::create_dir_all(payload.join("empty")).unwrap();
                std::fs::write(payload.join("design.blend"),b"fixture").unwrap();
                manifest_identity(&tree_manifest(&payload).unwrap())
            }else{
                std::fs::write(&payload,b"fixture").unwrap();hash(&payload).unwrap()
            };
            let id=crate::database::stage_asset(&db,&actor,&key,"fixture",identity.0,&identity.1,crate::database::AssetCategory::Cad,true).unwrap();ids.push(id);
            if ch=='c'{std::fs::write(&payload,b"damaged").unwrap();}
            if ch=='d'{std::fs::remove_file(&payload).unwrap();}
        }
        let orphan=digital.join("e".repeat(64));std::fs::create_dir(&orphan).unwrap();std::fs::write(orphan.join("payload"),b"partial").unwrap();
        assert_eq!(reconcile(&db).unwrap(),RecoveryReport{recovered:2,unresolved:2,orphaned:1});
        let c=crate::database::open(&db).unwrap();
        for (i,id) in ids.iter().enumerate(){let state:String=c.query_row("SELECT state FROM digital_assets WHERE id=?1",[id],|r|r.get(0)).unwrap();assert_eq!(state,if i<2{"ready"}else{"staged"});}
        assert_eq!(reconcile(&db).unwrap(),RecoveryReport{recovered:0,unresolved:2,orphaned:1});
        assert_eq!(std::fs::read(orphan.join("payload")).unwrap(),b"partial");
        assert_eq!(std::fs::read(digital.join("c".repeat(64)).join("payload")).unwrap(),b"damaged");
        assert_eq!(c.query_row("SELECT COUNT(*) FROM audit_log WHERE action='Récupération numérique'",[],|r|r.get::<_,i64>(0)).unwrap(),2);
    }
    #[test]fn reconciliation_cannot_race_import_lock(){
        let root=std::env::temp_dir().join(format!("novalab-recovery-lock-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let _cleanup=Pending(Some(root.clone()));
        std::fs::create_dir_all(root.join("data")).unwrap();
        let db=root.join("data/novalab.db");
        let lock=storage_lock(&db).unwrap();
        assert!(storage_lock(&db).is_err());
        drop(lock);
        assert!(storage_lock(&db).is_ok());
    }
}

/// Validate every published asset against its registered identity; staged and
/// orphaned material is retained by the bundle, not promoted by verification.
pub(crate) fn verify_ready_assets(c:&rusqlite::Connection,root:&Path)->Result<(),String>{
    let mut q=c.prepare("SELECT id,storage_key,bytes,sha256 FROM digital_assets WHERE state='ready'").map_err(|e|e.to_string())?;
    let rows=q.query_map([],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).map_err(|e|e.to_string())?;
    for row in rows{
        let (id,key,bytes,expected)=row.map_err(|e|e.to_string())?;
        let verify=(||->Result<bool,String>{
            if !valid_key(&key)||bytes<0{return Ok(false);}
            let digital=root.join("digital");let entry=digital.join(key);
            if !meta(&digital)?.is_dir()||!meta(&entry)?.is_dir(){return Ok(false);}
            let payload=entry.join("payload");
            let identity=if meta(&payload)?.is_dir(){manifest_identity(&tree_manifest(&payload)?)}else{hash(&payload)?};
            Ok(identity==(bytes as u64,expected))
        })();
        if !matches!(verify,Ok(true)){return Err(format!("Intégrité numérique non confirmée : fichier #{id}."));}
    }
    Ok(())
}
