//! Review-only asset references over the verified 1.2 storage manifest.
//! No filesystem traversal, path resolution, vendor reference parsing or writes.
use super::project_exchange::{Code,AssetRole,ExchangeDraft,ProjectIdentity,SourceDocument};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_ENTRIES:usize=20000;
pub const MAX_FILE_BYTES:u64=8*1024*1024*1024;
pub const MAX_TREE_BYTES:u64=64*1024*1024*1024;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Limit,InvalidDigest,DuplicateId,UnsafePath,PathCollision,InvalidDirectory,MissingParent,InvalidExchange,ProjectMismatch,MissingEntry,AssetMismatch,DocumentMissing,RoleMismatch}
#[derive(Clone,PartialEq,Eq)]
pub struct Entry{
    pub id:Code,
    /// Relative slash-separated path from trusted storage traversal, not a
    /// path supplied by external XML. Never use directly to open a file.
    pub relative:String,
    pub directory:bool,pub bytes:u64,pub digest:Option<[u8;32]>,
}
pub struct Manifest{
    project:ProjectIdentity,tree_digest:[u8;32],entries:BTreeMap<String,Entry>,
}
fn component(s:&str)->bool{
    if s.is_empty()||s.len()>255||matches!(s,"."|"..")||s.ends_with(['.',' '])
        ||s.chars().any(|c|c.is_control()||"<>:\\/\"|?*".contains(c)){return false;}
    let stem=s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$")
        &&!((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.chars().count()==4
            &&stem.chars().last().is_some_and(|c|c.is_ascii_digit()||matches!(c,'¹'|'²'|'³')))
}
fn safe_relative(s:&str)->bool{
    s.len()<=4096&&s.split('/').count()<=64&&s.split('/').all(component)
}
impl Manifest{
    /// Caller must obtain entries and tree digest from the same authorized,
    /// verified storage snapshot. The digest is not recomputed here and this
    /// type is not an authenticated capability. Do not construct from XML.
    pub fn from_verified_snapshot(project:ProjectIdentity,tree_digest:[u8;32],entries:Vec<Entry>)->Result<Self,Error>{
        if tree_digest==[0;32]{return Err(Error::InvalidDigest);}
        if entries.len()>MAX_ENTRIES{return Err(Error::Limit);}
        let mut map=BTreeMap::new();let mut paths=BTreeMap::new();let mut total=0u64;
        for e in entries{
            if !safe_relative(&e.relative){return Err(Error::UnsafePath);}
            if e.directory{
                if e.bytes!=0||e.digest.is_some(){return Err(Error::InvalidDirectory);}
            }else{
                if e.digest.is_none()||e.digest==Some([0;32]){return Err(Error::InvalidDigest);}
                if e.bytes>MAX_FILE_BYTES{return Err(Error::Limit);}
                total=total.checked_add(e.bytes).ok_or(Error::Limit)?;
                if total>MAX_TREE_BYTES{return Err(Error::Limit);}
            }
            if paths.insert(e.relative.to_lowercase(),(e.relative.clone(),e.directory)).is_some(){return Err(Error::PathCollision);}
            if map.insert(e.id.as_str().to_owned(),e).is_some(){return Err(Error::DuplicateId);}
        }
        for e in map.values(){
            if let Some((parent,_))=e.relative.rsplit_once('/'){
                match paths.get(&parent.to_lowercase()){
                    Some((actual,true)) if actual==parent=>(),
                    _=>return Err(Error::MissingParent),
                }
            }
        }
        Ok(Self{project,tree_digest,entries:map})
    }
    pub fn tree_digest(&self)->[u8;32]{self.tree_digest}
    pub fn len(&self)->usize{self.entries.len()}
    pub fn get(&self,id:&Code)->Option<&Entry>{self.entries.get(id.as_str())}
}
#[derive(Clone,PartialEq,Eq)]
pub struct LinkedAsset{
    pub entry:Code,pub digest:[u8;32],pub role:AssetRole,
}
pub struct Revision{
    project:ProjectIdentity,tree_digest:[u8;32],document_digest:[u8;32],
    source:SourceDocument,assets:Vec<LinkedAsset>,
}
impl Revision{
    pub fn assets(&self)->&[LinkedAsset]{&self.assets}
    pub fn tree_digest(&self)->[u8;32]{self.tree_digest}
    pub fn can_apply(&self)->bool{false}
}
/// Document must be explicitly identified in the snapshot; merely finding
/// identical bytes elsewhere does not establish its role.
pub fn link(draft:&ExchangeDraft,manifest:&Manifest,document:&Code)->Result<Revision,Error>{
    draft.review().map_err(|_|Error::InvalidExchange)?;
    if draft.project!=manifest.project{return Err(Error::ProjectMismatch);}
    let doc=manifest.get(document).ok_or(Error::DocumentMissing)?;
    if doc.directory||doc.digest!=Some(draft.document_sha256){return Err(Error::AssetMismatch);}
    let mut assets=Vec::with_capacity(draft.assets.len());
    for r in &draft.assets{
        let e=manifest.get(&r.manifest_entry).ok_or(Error::MissingEntry)?;
        if e.directory||e.digest!=Some(r.sha256){return Err(Error::AssetMismatch);}
        if r.manifest_entry==*document&&r.role!=AssetRole::Metadata{return Err(Error::RoleMismatch);}
        assets.push(LinkedAsset{entry:r.manifest_entry.clone(),digest:r.sha256,role:r.role});
    }
    assets.sort_by(|a,b|a.entry.as_str().cmp(b.entry.as_str()));
    Ok(Revision{project:draft.project,tree_digest:manifest.tree_digest,document_digest:draft.document_sha256,source:draft.source_document,assets})
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum RevisionStatus{DifferentProject,SeparateDocumentStage,IdenticalEvidence,ReviewChanged}
pub struct Change{
    pub status:RevisionStatus,pub added:usize,pub removed:usize,pub changed:usize,
}
/// Compare only source-scoped revisions. Changed trees remain reviewable even
/// when the referenced assets are identical; no automatic deletion/overwrite.
pub fn compare(old:&Revision,new:&Revision)->Change{
    let mut result=Change{status:RevisionStatus::ReviewChanged,added:0,removed:0,changed:0};
    if old.project!=new.project{result.status=RevisionStatus::DifferentProject;return result;}
    if old.source!=new.source{result.status=RevisionStatus::SeparateDocumentStage;return result;}
    if old.tree_digest==new.tree_digest&&old.document_digest==new.document_digest&&old.assets==new.assets{
        result.status=RevisionStatus::IdenticalEvidence;return result;
    }
    let a:BTreeMap<_,_>=old.assets.iter().map(|x|(x.entry.as_str(),x)).collect();
    let b:BTreeMap<_,_>=new.assets.iter().map(|x|(x.entry.as_str(),x)).collect();
    let keys:BTreeSet<_>=a.keys().chain(b.keys()).copied().collect();
    for k in keys{
        match (a.get(k),b.get(k)){
            (None,Some(_))=>result.added+=1,
            (Some(_),None)=>result.removed+=1,
            (Some(x),Some(y)) if x!=y=>result.changed+=1,
            _=>(),
        }
    }
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{external_identity::ProjectGuid,project_exchange::{Namespace,Direction,AssetReference}};
    fn project()->ProjectIdentity{
        let guid=ProjectGuid::parse("12345678-1234-5678-90ab-123456789abc").unwrap();
        ProjectIdentity{namespace:Namespace::Installation(guid),guid}
    }
    fn code(s:&str)->Code{Code::new(s).unwrap()}
    fn file(id:&str,path:&str,n:u8)->Entry{Entry{id:code(id),relative:path.into(),directory:false,bytes:10,digest:Some([n;32])}}
    fn draft(n:u8)->ExchangeDraft{
        let p=project();
        ExchangeDraft{exchange_id:p.guid,project:p,direction:Direction::IntoNovalab,source_document:SourceDocument::ConstructionMetadata,document_sha256:[1;32],teeth:vec![],assets:vec![AssetReference{manifest_entry:code("mesh"),role:AssetRole::Design,sha256:[n;32]}]}
    }
    #[test]fn rejects_unsafe_and_ambiguous_paths(){
        for p in ["../outside","C:/file","a//b","CON.txt","a/../b","x:stream","a\\b","x."]{
            assert!(matches!(Manifest::from_verified_snapshot(project(),[1;32],vec![file("a",p,1)]),Err(Error::UnsafePath)));
        }
        assert!(matches!(Manifest::from_verified_snapshot(project(),[1;32],vec![file("a","A.stl",1),file("b","a.STL",2)]),Err(Error::PathCollision)));
        assert!(matches!(Manifest::from_verified_snapshot(project(),[1;32],vec![file("a","folder/a.stl",1)]),Err(Error::MissingParent)));
    }
    #[test]fn exact_asset_and_revision_evidence(){
        let a=Manifest::from_verified_snapshot(project(),[3;32],vec![file("doc","case.constructionInfo",1),file("mesh","design.stl",2)]).unwrap();
        let b=Manifest::from_verified_snapshot(project(),[4;32],vec![file("doc","case.constructionInfo",1),file("mesh","design.stl",5)]).unwrap();
        let old=link(&draft(2),&a,&code("doc")).unwrap();
        assert!(matches!(link(&draft(2),&b,&code("doc")),Err(Error::AssetMismatch)));
        let new=link(&draft(5),&b,&code("doc")).unwrap();
        assert_eq!(compare(&old,&old).status,RevisionStatus::IdenticalEvidence);
        let c=compare(&old,&new);assert_eq!(c.status,RevisionStatus::ReviewChanged);assert_eq!(c.changed,1);assert!(!new.can_apply());
    }
}
