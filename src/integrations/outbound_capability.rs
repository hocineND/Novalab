//! Capability review, not a vendor API or permission to launch/export.
use super::{discovery::Product,version::FileVersion,profiles::{self,Profile},external_identity::ProjectGuid,catalogue::provenance::Provenance};
#[derive(Clone,PartialEq,Eq)]
pub struct Installation{
    pub id:ProjectGuid,pub product:Product,pub version:Option<FileVersion>,
    pub executable_digest:[u8;32],pub configuration_digest:[u8;32],
    pub catalogue:Option<Provenance>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Interface{DocumentedFileImport,DocumentedLocalApi}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{UnsupportedProduct,UnknownBuild,IncompleteIdentity,UnverifiedInterface,StaleEvidence,ReviewRequired}
/// Future evidence record, not a trusted attestation. The application must
/// independently verify documentation, licensing, exact installation and
/// fictional-case round trip before implementing a supported adapter.
#[derive(Clone)]
pub struct Evidence{
    pub installation:Installation,pub interface:Interface,
    pub specification_digest:[u8;32],pub fixture_digest:[u8;32],
    pub acknowledgement_verified:bool,
}
pub struct Capability{
    pub profile:Profile,pub status:Status,pub interface:Option<Interface>,
    pub acknowledgement_candidate:bool,
}
impl Capability{
    /// No approved vendor serializer/transport implemented in this checkpoint.
    pub fn can_export(&self)->bool{false}
}
pub fn assess(target:&Installation,evidence:Option<&Evidence>)->Capability{
    let profile=profiles::classify(target.product,target.version);
    let status=if !matches!(target.product,Product::DentalDb|Product::DentalCad){Status::UnsupportedProduct}
    else if !matches!(profile,Profile::GalwayCandidate|Profile::ElefsinaCandidate){Status::UnknownBuild}
    else if target.executable_digest==[0;32]||target.configuration_digest==[0;32]||target.catalogue.is_none(){Status::IncompleteIdentity}
    else{match evidence{
        None=>Status::UnverifiedInterface,
        Some(e) if &e.installation!=target=>Status::StaleEvidence,
        Some(e) if e.specification_digest==[0;32]||e.fixture_digest==[0;32]=>Status::UnverifiedInterface,
        Some(_)=>Status::ReviewRequired,
    }};
    let candidate=evidence.filter(|_|status==Status::ReviewRequired);
    Capability{profile,status,interface:candidate.map(|e|e.interface),
        acknowledgement_candidate:candidate.is_some_and(|e|e.acknowledgement_verified)}
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::catalogue::provenance::{Snapshot,SourceId,SourceKind};
    fn target()->Installation{
        let xml=b"<WorkParameterDB><Name>Fixture</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>W1</ShortName></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>";
        let s=Snapshot::inspect(SourceId::new("fixture").unwrap(),SourceKind::VendorDefault,xml).unwrap();
        Installation{id:ProjectGuid::parse("12345678-1234-5678-90ab-123456789abc").unwrap(),product:Product::DentalDb,version:Some(FileVersion(3,2,0,1)),executable_digest:[1;32],configuration_digest:[2;32],catalogue:Some(s.provenance().clone())}
    }
    #[test]fn detection_is_not_export_capability(){
        let t=target();let c=assess(&t,None);
        assert_eq!(c.status,Status::UnverifiedInterface);assert!(!c.can_export());
        let e=Evidence{installation:t.clone(),interface:Interface::DocumentedFileImport,specification_digest:[3;32],fixture_digest:[4;32],acknowledgement_verified:true};
        let c=assess(&t,Some(&e));assert_eq!(c.status,Status::ReviewRequired);assert!(!c.can_export());
        let mut changed=t.clone();changed.configuration_digest=[9;32];
        assert_eq!(assess(&changed,Some(&e)).status,Status::StaleEvidence);
        changed.version=None;assert_eq!(assess(&changed,Some(&e)).status,Status::UnknownBuild);
    }
}
