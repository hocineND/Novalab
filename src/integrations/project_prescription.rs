//! Review-only technical prescription mapping. No vendor XML assumptions.
use super::project_exchange::{ExchangeDraft,Code,Position,Stage,TechnicalValues,Direction,SourceDocument};
use super::project_inbound::{Plan,Disposition};
use super::catalogue::{PairEvidence,ShadeEvidence,MaterialRole,WorkRole};
use super::catalogue::provenance::Snapshot;
use super::catalogue::labels::{self,Domain,Language};
use std::collections::BTreeMap;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Issue{UnknownPosition,RepeatedPosition,MissingWork,MissingMaterial,MissingCatalogue,WrongCatalogue,UnknownWork,UnknownMaterial,PairNotDeclared,PairIncomplete,ShadeUnverified,ShadePlaceholder,AdditionalShadeReview,ShadeSystemUnverified,ReferenceConflict}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum RowRole{ReferenceOnly,TechnicalCandidate,Unresolved}
pub struct RowDraft{
    pub source_row:Code,pub position:Position,pub values:TechnicalValues,
    pub work_label:Option<String>,pub material_label:Option<String>,
    pub role:RowRole,pub issues:Vec<Issue>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Blocker{WrongDirectionOrStage,InvalidExchange,IdentityMismatch,IdentityBlocked,EmptyPrescription}
pub struct PrescriptionDraft{
    pub disposition:Disposition,pub rows:Vec<RowDraft>,pub blockers:Vec<Blocker>,
}
impl PrescriptionDraft{
    pub fn requires_review(&self)->bool{!self.blockers.is_empty()||self.rows.iter().any(|r|!r.issues.is_empty())}
    pub fn can_apply(&self)->bool{false}
}
/// Identity and catalogue evidence must originate from authorized adapters.
/// No defaults, grouping of bridges, or commercial variant substitutions are inferred.
pub fn prepare(exchange:&ExchangeDraft,identity:&Plan,catalogue:Option<&Snapshot>,language:Language)->PrescriptionDraft{
    let mut out=PrescriptionDraft{disposition:Disposition::Blocked,rows:Vec::new(),blockers:Vec::new()};
    if exchange.direction!=Direction::IntoNovalab||exchange.source_document!=SourceDocument::PrescriptionMetadata||exchange.teeth.iter().any(|r|r.stage!=Stage::Prescription){
        out.blockers.push(Blocker::WrongDirectionOrStage);return out;
    }
    if exchange.review().is_err(){out.blockers.push(Blocker::InvalidExchange);return out;}
    if identity.identity!=Some(exchange.project){out.blockers.push(Blocker::IdentityMismatch);return out;}
    if identity.disposition==Disposition::Blocked||!identity.blockers.is_empty()||identity.practice.is_none()||identity.patient.is_none(){
        out.blockers.push(Blocker::IdentityBlocked);return out;
    }
    if exchange.teeth.is_empty(){out.blockers.push(Blocker::EmptyPrescription);return out;}
    out.disposition=identity.disposition;
    let mut positions=BTreeMap::new();
    for row in &exchange.teeth{if let Position::Fdi(n)=&row.position{*positions.entry(*n).or_insert(0usize)+=1;}}
    for row in &exchange.teeth{
        let v=&row.values;
        let mut r=RowDraft{source_row:row.source_row.clone(),position:row.position.clone(),values:v.clone(),
            work_label:v.work.as_ref().map(|c|labels::label(Domain::Work,language,c.as_str()).text.to_owned()),
            material_label:v.material.as_ref().map(|c|labels::label(Domain::Material,language,c.as_str()).text.to_owned()),
            role:RowRole::Unresolved,issues:Vec::new()};
        match &row.position{
            Position::Unmapped(_)=>r.issues.push(Issue::UnknownPosition),
            Position::Fdi(n) if positions.get(n).copied().unwrap_or(0)>1=>r.issues.push(Issue::RepeatedPosition),
            _=>(),
        }
        if v.work.is_none(){r.issues.push(Issue::MissingWork);}
        if v.material.is_none(){r.issues.push(Issue::MissingMaterial);}
        if v.shade_system.is_some(){r.issues.push(Issue::ShadeSystemUnverified);}
        if v.incisal_shade.is_some()||v.gingival_shade.is_some(){r.issues.push(Issue::AdditionalShadeReview);}
        match (v.catalogue.as_ref(),catalogue){
            (Some(p),Some(s)) if p==s.provenance()=>{
                let c=s.catalogue();
                let w=v.work.as_ref().and_then(|x|c.work_index.get(x.as_str()));
                let m=v.material.as_ref().and_then(|x|c.material_index.get(x.as_str()));
                if v.work.is_some()&&w.is_none(){r.issues.push(Issue::UnknownWork);}
                if v.material.is_some()&&m.is_none(){r.issues.push(Issue::UnknownMaterial);}
                if let (Some(w),Some(m))=(w,m){
                    match c.work_index.pair(&c.material_index,&w.code,&m.code){
                        PairEvidence::Declared=>r.role=RowRole::TechnicalCandidate,
                        PairEvidence::ReferenceOnly if w.role==WorkRole::ReferenceOnly&&m.role==MaterialRole::ReferenceOnly=>r.role=RowRole::ReferenceOnly,
                        PairEvidence::ReferenceOnly=>r.issues.push(Issue::ReferenceConflict),
                        PairEvidence::Incomplete=>r.issues.push(Issue::PairIncomplete),
                        _=>r.issues.push(Issue::PairNotDeclared),
                    }
                }
                if let Some(shade)=&v.shade{
                    match m.and_then(|m|m.shades.as_ref()).map(|s|s.evidence(shade.as_str())){
                        Some(ShadeEvidence::Declared)=>(),
                        Some(ShadeEvidence::Placeholder)=>r.issues.push(Issue::ShadePlaceholder),
                        _=>r.issues.push(Issue::ShadeUnverified),
                    }
                }
            },
            (Some(_),Some(_))=>r.issues.push(Issue::WrongCatalogue),
            _=>r.issues.push(Issue::MissingCatalogue),
        }
        out.rows.push(r);
    }
    out
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::project_exchange::{Namespace,ProjectIdentity,ToothRecord};
    use super::super::external_identity::ProjectGuid;
    use super::super::catalogue::provenance::{SourceId,SourceKind};
    const XML:&str=r#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>AnatomicCrown</ShortName><MaterialList><Material Id="M1"/></MaterialList></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    #[test]fn preserves_codes_and_requires_matching_revision(){
        let id=ProjectGuid::parse("12345678-1234-5678-90ab-123456789abc").unwrap();
        let project=ProjectIdentity{namespace:Namespace::Installation(id),guid:id};
        let s=Snapshot::inspect(SourceId::new("fixture").unwrap(),SourceKind::VendorDefault,XML.as_bytes()).unwrap();
        let p=Plan{identity:Some(project),disposition:Disposition::ProposeNew,blockers:vec![],practice:Some(1),patient:Some(2)};
        let d=ExchangeDraft{exchange_id:id,project,direction:Direction::IntoNovalab,source_document:SourceDocument::PrescriptionMetadata,document_sha256:[1;32],assets:vec![],teeth:vec![ToothRecord{source_row:Code::new("1").unwrap(),position:Position::fdi(26).unwrap(),stage:Stage::Prescription,values:TechnicalValues{work:Some(Code::new("AnatomicCrown").unwrap()),material:Some(Code::new("M1").unwrap()),shade:Some(Code::new("A2").unwrap()),shade_system:None,incisal_shade:None,gingival_shade:None,catalogue:Some(s.provenance().clone())}}]};
        let result=prepare(&d,&p,Some(&s),Language::French);
        assert_eq!(result.rows[0].role,RowRole::TechnicalCandidate);
        assert_eq!(result.rows[0].work_label.as_deref(),Some("Couronne anatomique"));
        assert_eq!(result.rows[0].values.shade.as_ref().unwrap().as_str(),"A2");
        assert!(result.rows[0].issues.contains(&Issue::ShadeUnverified));assert!(!result.can_apply());
        let newer=Snapshot::inspect(SourceId::new("fixture").unwrap(),SourceKind::VendorDefault,format!("{XML}\n").as_bytes()).unwrap();
        assert!(prepare(&d,&p,Some(&newer),Language::French).rows[0].issues.contains(&Issue::WrongCatalogue));
    }
}
