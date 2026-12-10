//! Exact-byte catalogue identity and conservative revision review.
//! An unchanged parsed identifier is not proof of unchanged technical semantics.
use super::{Catalogue,Revision,Error};
use std::collections::BTreeSet;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SourceKind{VendorDefault,LocalOverride,ImportedSnapshot}
#[derive(Clone,PartialEq,Eq)]
pub struct SourceId(String);
impl SourceId{
    /// Caller-assigned stable local identity, not a file path or vendor signature.
    pub fn new(id:&str)->Result<Self,Error>{
        if id.is_empty()||id.len()>128||!id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'){return Err(Error::InvalidText);}
        Ok(Self(id.to_owned()))
    }
}
#[derive(Clone,PartialEq,Eq)]
pub struct Provenance{pub source:SourceId,pub kind:SourceKind,pub revision:Revision}
pub struct Snapshot{provenance:Provenance,catalogue:Catalogue}
impl Snapshot{
    pub fn inspect(source:SourceId,kind:SourceKind,bytes:&[u8])->Result<Self,Error>{
        let catalogue=super::inspect(bytes)?;
        Ok(Self{provenance:Provenance{source,kind,revision:catalogue.revision},catalogue})
    }
    pub fn provenance(&self)->&Provenance{&self.provenance}
    pub fn catalogue(&self)->&Catalogue{&self.catalogue}
    pub fn compare(&self,new:&Self)->RevisionReview{
        if self.provenance.source!=new.provenance.source||self.provenance.kind!=new.provenance.kind{return RevisionReview::DifferentSource;}
        if self.provenance.revision==new.provenance.revision{return RevisionReview::Identical;}
        RevisionReview::Changed(ChangeSummary{
            materials:delta(&self.catalogue.materials,&new.catalogue.materials),
            work_types:delta(&self.catalogue.work_types,&new.catalogue.work_types),
            numeric:delta(&self.catalogue.numeric_parameters,&new.catalogue.numeric_parameters),
            textual:delta(&self.catalogue.textual_parameters,&new.catalogue.textual_parameters),
            properties:delta(&self.catalogue.material_properties,&new.catalogue.material_properties),
            name_changed:self.catalogue.name!=new.catalogue.name,
        })
    }
}
pub struct CodeDelta{pub added:Vec<String>,pub removed:Vec<String>}
fn delta(old:&[String],new:&[String])->CodeDelta{
    let a=old.iter().collect::<BTreeSet<_>>();let b=new.iter().collect::<BTreeSet<_>>();
    CodeDelta{added:b.difference(&a).map(|s|(**s).clone()).collect(),removed:a.difference(&b).map(|s|(**s).clone()).collect()}
}
pub struct ChangeSummary{pub materials:CodeDelta,pub work_types:CodeDelta,pub numeric:CodeDelta,pub textual:CodeDelta,pub properties:CodeDelta,pub name_changed:bool}
pub enum RevisionReview{Identical,DifferentSource,Changed(ChangeSummary)}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReferenceState{ExactRevision,ReviewChangedRevision,DifferentSource,MissingIdentifier}
/// Historical reference stays pinned; checking it never rewrites it.
pub struct PinnedReference{pub provenance:Provenance,pub work:String,pub material:String,pub shade:Option<String>}
impl PinnedReference{
    pub fn assess(&self,current:&Snapshot)->ReferenceState{
        let p=current.provenance();
        if self.provenance.source!=p.source||self.provenance.kind!=p.kind{return ReferenceState::DifferentSource;}
        if current.catalogue.work_index.get(&self.work).is_none()||current.catalogue.material_index.get(&self.material).is_none(){return ReferenceState::MissingIdentifier;}
        if self.provenance.revision==p.revision{ReferenceState::ExactRevision}else{ReferenceState::ReviewChangedRevision}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const XML:&str=r#"<WorkParameterDB><Name>Test</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>W1</ShortName></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    fn snap(id:&str,xml:&str)->Snapshot{Snapshot::inspect(SourceId::new(id).unwrap(),SourceKind::VendorDefault,xml.as_bytes()).unwrap()}
    #[test]fn byte_changes_require_review_even_with_same_codes(){
        let a=snap("local1",XML);let b=snap("local1",&format!("{XML}\n"));
        let p=PinnedReference{provenance:a.provenance().clone(),work:"W1".into(),material:"M1".into(),shade:None};
        assert_eq!(p.assess(&a),ReferenceState::ExactRevision);
        assert_eq!(p.assess(&b),ReferenceState::ReviewChangedRevision);
        match a.compare(&b){RevisionReview::Changed(c)=>assert!(c.materials.added.is_empty()&&c.materials.removed.is_empty()),_=>panic!("expected change")}
        assert_eq!(p.assess(&snap("local2",XML)),ReferenceState::DifferentSource);
        assert_eq!(p.assess(&snap("local1",&XML.replace("M1","M2"))),ReferenceState::MissingIdentifier);
    }
}
