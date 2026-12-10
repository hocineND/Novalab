//! Reviewed links to existing commercial variants; no inventory or cost mutation.
use super::{MaterialRole,PairEvidence,ShadeEvidence};
use super::provenance::{Provenance,Snapshot};
use std::collections::BTreeSet;
#[derive(Clone,PartialEq,Eq)]
pub struct TechnicalKey{
    pub provenance:Provenance,
    pub work:String,
    pub material:String,
    pub shade:Option<String>,
}
/// Values supplied from the local database by an authorized application adapter.
pub struct ProductCandidate{
    pub variant_id:i64,
    pub active:bool,
    pub family:String,
    pub manufacturer:String,
    pub reference:String,
    pub shade:Option<String>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Blocker{RevisionMismatch,UnknownOrReferenceMaterial,WorkMaterialNotDeclared,ShadeNotDeclared,InactiveOrInvalidProduct,DuplicateProductId,InvalidReview}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReviewState{Unmapped,ReviewRequired,ReviewedCandidates,Blocked}
/// Explicit review assertion from the caller; not an authentication credential.
/// A database adapter must validate actor authorization and record audit evidence.
pub struct Review{
    pub actor_id:i64,
    pub evidence:String,
}
pub struct Mapping{
    key:TechnicalKey,
    variant_id:i64,
    review:Review,
}
impl Mapping{
    pub fn key(&self)->&TechnicalKey{&self.key}
    pub fn variant_id(&self)->i64{self.variant_id}
    pub fn review(&self)->&Review{&self.review}
}
pub fn check_key(key:&TechnicalKey,snapshot:&Snapshot)->Result<(),Blocker>{
    if &key.provenance!=snapshot.provenance(){return Err(Blocker::RevisionMismatch);}
    let cat=snapshot.catalogue();
    let m=cat.material_index.get(&key.material).filter(|m|m.role==MaterialRole::TechnicalCandidate).ok_or(Blocker::UnknownOrReferenceMaterial)?;
    if cat.work_index.pair(&cat.material_index,&key.work,&key.material)!=PairEvidence::Declared{return Err(Blocker::WorkMaterialNotDeclared);}
    if let Some(shade)=key.shade.as_deref(){
        if m.shades.as_ref().map(|s|s.evidence(shade))!=Some(ShadeEvidence::Declared){return Err(Blocker::ShadeNotDeclared);}
    }
    Ok(())
}
fn valid_review(r:&Review)->bool{
    r.actor_id>0&&!r.evidence.trim().is_empty()&&r.evidence.len()<=1024&&!r.evidence.chars().any(char::is_control)
}
fn valid_product(p:&ProductCandidate)->bool{p.active&&p.variant_id>0&&!p.family.trim().is_empty()}
pub fn record_review(key:TechnicalKey,snapshot:&Snapshot,product:&ProductCandidate,review:Review)->Result<Mapping,Blocker>{
    check_key(&key,snapshot)?;
    if !valid_product(product){return Err(Blocker::InactiveOrInvalidProduct);}
    if !valid_review(&review){return Err(Blocker::InvalidReview);}
    Ok(Mapping{key,variant_id:product.variant_id,review})
}
pub struct Resolution{
    pub state:ReviewState,
    pub variant_ids:Vec<i64>,
    pub blockers:Vec<Blocker>,
}
/// Never selects a product automatically, even if only one reviewed candidate exists.
pub fn resolve(key:&TechnicalKey,snapshot:&Snapshot,products:&[ProductCandidate],mappings:&[Mapping])->Resolution{
    let blocked=|b|Resolution{state:ReviewState::Blocked,variant_ids:Vec::new(),blockers:vec![b]};
    if let Err(b)=check_key(key,snapshot){return blocked(b);}
    let mut ids=BTreeSet::new();
    for p in products{if !ids.insert(p.variant_id){return blocked(Blocker::DuplicateProductId);}}
    let mut candidates=BTreeSet::new();let mut stale=false;let mut blockers=Vec::new();
    for m in mappings{
        // A previous revision of the same source and exact technical selection is stale evidence.
        if m.key.work!=key.work||m.key.material!=key.material||m.key.shade!=key.shade||
            m.key.provenance.source!=key.provenance.source||m.key.provenance.kind!=key.provenance.kind{continue;}
        if &m.key!=key{stale=true;continue;}
        if !products.iter().any(|p|p.variant_id==m.variant_id&&valid_product(p)){
            if !blockers.contains(&Blocker::InactiveOrInvalidProduct){blockers.push(Blocker::InactiveOrInvalidProduct);}
            continue;
        }
        candidates.insert(m.variant_id);
    }
    if stale{blockers.push(Blocker::RevisionMismatch);}
    let state=if !blockers.is_empty(){ReviewState::ReviewRequired}else if !candidates.is_empty(){ReviewState::ReviewedCandidates}else{ReviewState::Unmapped};
    Resolution{state,variant_ids:candidates.into_iter().collect(),blockers}
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::provenance::{SourceId,SourceKind};
    const XML:&str=r#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>W1</ShortName><MaterialList><Material Id="M1"/></MaterialList></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    fn snap(xml:&str)->Snapshot{Snapshot::inspect(SourceId::new("local1").unwrap(),SourceKind::VendorDefault,xml.as_bytes()).unwrap()}
    fn key(s:&Snapshot)->TechnicalKey{TechnicalKey{provenance:s.provenance().clone(),work:"W1".into(),material:"M1".into(),shade:None}}
    fn product(id:i64)->ProductCandidate{ProductCandidate{variant_id:id,active:true,family:"cad_disc".into(),manufacturer:"Fixture".into(),reference:"ABC".into(),shade:None}}
    #[test]fn no_automatic_match_and_revision_review(){
        let a=snap(XML);let p=product(1);let k=key(&a);
        assert_eq!(resolve(&k,&a,&[product(1)],&[]).state,ReviewState::Unmapped);
        let m=record_review(k.clone(),&a,&p,Review{actor_id:1,evidence:"Verified fixture".into()}).unwrap();
        let mappings=[m];
        let r=resolve(&k,&a,&[product(1)],&mappings);
        assert_eq!(r.state,ReviewState::ReviewedCandidates);assert_eq!(r.variant_ids,vec![1]);
        let b=snap(&format!("{XML}\n"));
        assert_eq!(resolve(&key(&b),&b,&[product(1)],&mappings).state,ReviewState::ReviewRequired);
        assert_eq!(resolve(&k,&a,&[],&mappings).state,ReviewState::ReviewRequired);
        let mut shade=k;shade.shade=Some("A2".into());
        assert_eq!(check_key(&shade,&a),Err(Blocker::ShadeNotDeclared));
    }
}

/// Lightweight UI report; exact source bytes are retained only for the current review.
#[derive(Debug,Clone)]
pub struct CatalogueReview{
    pub bytes:std::sync::Arc<Vec<u8>>,
    pub name:String,
    pub digest:String,
    pub works:Vec<String>,
    pub materials:Vec<(String,String)>,
}
pub fn read_review(path:&std::path::Path)->Result<CatalogueReview,String>{
    use std::io::Read;
    if !super::super::discovery::safe_ancestors(path)||!super::super::discovery::safe_metadata(path).is_some_and(|m|m.is_file()){return Err("Fichier local non autorisé.".into());}
    let mut bytes=Vec::new();
    std::fs::File::open(path).map_err(|_|"Catalogue inaccessible.")?.take(8*1024*1024+1).read_to_end(&mut bytes).map_err(|_|"Lecture impossible.")?;
    let snapshot=imported_snapshot(&bytes)?;
    let c=snapshot.catalogue();
    let mut materials=Vec::new();
    for work in &c.work_types{
        if let Some(def)=c.work_index.get(work){for m in &def.materials{
            if c.work_index.pair(&c.material_index,work,&m.code)==PairEvidence::Declared{
                if materials.len()>=20000{return Err("Catalogue trop volumineux pour la revue.".into());}
                materials.push((work.clone(),m.code.clone()));
            }
        }}
    }
    let digest=c.revision.bytes().iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
    Ok(CatalogueReview{bytes:std::sync::Arc::new(bytes),name:c.name.clone(),digest,works:c.work_types.iter().filter(|w|materials.iter().any(|(x,_)|x==*w)).cloned().collect(),materials})
}
pub fn imported_snapshot(bytes:&[u8])->Result<Snapshot,String>{
    let id=super::provenance::SourceId::new("manual_catalogue").map_err(|_|"Identité invalide.")?;
    Snapshot::inspect(id,super::provenance::SourceKind::ImportedSnapshot,bytes).map_err(|_|"Catalogue WorkParameterDB non reconnu ou hors limites.".into())
}
