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
