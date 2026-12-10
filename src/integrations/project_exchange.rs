//! Internal exchange model. Not an exocad serialization format or import API.
use super::external_identity::{ProjectGuid,ExternalKey,EntityKey};
use super::catalogue::provenance::Provenance;
use super::dentaldb::DatabaseIdentity;
use std::collections::BTreeSet;

#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub enum Namespace{Database(DatabaseIdentity),Installation(ProjectGuid)}
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub struct ProjectIdentity{pub namespace:Namespace,pub guid:ProjectGuid}
impl ProjectIdentity{
    pub fn database_key(self)->Option<ExternalKey>{
        match self.namespace{Namespace::Database(source)=>Some(ExternalKey{source,entity:EntityKey::Project(self.guid)}),Namespace::Installation(_)=>None}
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Direction{IntoNovalab,FromNovalab}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Stage{Prescription,Design,Fabrication}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SourceDocument{PrescriptionMetadata,ConstructionMetadata,LocalDraft}
#[derive(Clone,PartialEq,Eq)]
pub struct Code(String);
impl Code{
    pub fn new(s:&str)->Result<Self,Error>{
        if s.is_empty()||s.len()>256||s.trim()!=s||s.chars().any(char::is_control){return Err(Error::InvalidCode);}
        Ok(Self(s.into()))
    }
    pub fn as_str(&self)->&str{&self.0}
}
#[derive(Clone,PartialEq,Eq)]
pub enum Position{Fdi(u8),Unmapped(Code)}
impl Position{
    /// Call only after a source adapter has established FDI numbering.
    pub fn fdi(n:u8)->Result<Self,Error>{
        let q=n/10;let t=n%10;
        if ((1..=4).contains(&q)&&(1..=8).contains(&t))||((5..=8).contains(&q)&&(1..=5).contains(&t)){Ok(Self::Fdi(n))}else{Err(Error::InvalidPosition)}
    }
}
#[derive(Clone,PartialEq,Eq)]
pub struct TechnicalValues{
    pub work:Option<Code>,pub material:Option<Code>,pub shade_system:Option<Code>,
    pub shade:Option<Code>,pub incisal_shade:Option<Code>,pub gingival_shade:Option<Code>,
    pub catalogue:Option<Provenance>,
}
pub struct ToothRecord{
    pub source_row:Code,pub position:Position,pub stage:Stage,pub values:TechnicalValues,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum AssetRole{Scan,Design,Scene,Preview,Metadata,Unknown}
/// Opaque reference to a separately verified asset manifest, not an executable or path.
pub struct AssetReference{pub manifest_entry:Code,pub role:AssetRole,pub sha256:[u8;32]}
pub struct ExchangeDraft{
    pub exchange_id:ProjectGuid,pub project:ProjectIdentity,pub direction:Direction,
    pub source_document:SourceDocument,pub document_sha256:[u8;32],
    pub teeth:Vec<ToothRecord>,pub assets:Vec<AssetReference>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{InvalidCode,InvalidPosition,Limit,DuplicateRow,DuplicateAsset,StageMismatch,MissingDigest}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ReviewIssue{UnmappedPosition,MissingTechnicalValues,MissingCatalogue,MissingToothRecords}
pub struct ReviewReport{pub issues:Vec<ReviewIssue>}
impl ExchangeDraft{
    pub fn review(&self)->Result<ReviewReport,Error>{
        if self.teeth.len()>4096||self.assets.len()>4096{return Err(Error::Limit);}
        if self.document_sha256==[0;32]{return Err(Error::MissingDigest);}
        let mut rows=BTreeSet::new();let mut assets=BTreeSet::new();let mut issues=Vec::new();
        if self.teeth.is_empty(){issues.push(ReviewIssue::MissingToothRecords);}
        for row in &self.teeth{
            if !rows.insert(row.source_row.as_str()){return Err(Error::DuplicateRow);}
            if matches!((self.source_document,row.stage),(SourceDocument::PrescriptionMetadata,Stage::Design|Stage::Fabrication)|(SourceDocument::ConstructionMetadata,Stage::Prescription|Stage::Fabrication)){return Err(Error::StageMismatch);}
            match &row.position{
                Position::Fdi(n)=>{Position::fdi(*n)?;},
                Position::Unmapped(_)=>issues.push(ReviewIssue::UnmappedPosition),
            }
            if row.values.work.is_none()||row.values.material.is_none(){issues.push(ReviewIssue::MissingTechnicalValues);}
            if row.values.catalogue.is_none(){issues.push(ReviewIssue::MissingCatalogue);}
        }
        for asset in &self.assets{
            if !assets.insert(asset.manifest_entry.as_str()){return Err(Error::DuplicateAsset);}
            if asset.sha256==[0;32]{return Err(Error::MissingDigest);}
        }
        Ok(ReviewReport{issues})
    }
    /// No adapter, authorization, transport or durable import exists at this stage.
    pub fn can_apply(&self)->bool{false}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn guid(s:&str)->ProjectGuid{ProjectGuid::parse(s).unwrap()}
    fn draft()->ExchangeDraft{
        let id=guid("12345678-1234-5678-90ab-123456789abc");
        ExchangeDraft{exchange_id:id,project:ProjectIdentity{namespace:Namespace::Installation(id),guid:id},direction:Direction::IntoNovalab,source_document:SourceDocument::PrescriptionMetadata,document_sha256:[1;32],teeth:vec![ToothRecord{source_row:Code::new("row1").unwrap(),position:Position::fdi(11).unwrap(),stage:Stage::Prescription,values:TechnicalValues{work:Some(Code::new("FutureWork").unwrap()),material:None,shade_system:None,shade:None,incisal_shade:None,gingival_shade:None,catalogue:None}}],assets:vec![]}
    }
    #[test]fn preserves_unknown_codes_without_application(){
        let d=draft();let report=d.review().unwrap();
        assert_eq!(report.issues,vec![ReviewIssue::MissingTechnicalValues,ReviewIssue::MissingCatalogue]);
        assert!(!d.can_apply());assert!(d.project.database_key().is_none());
        assert_eq!(d.teeth[0].values.work.as_ref().unwrap().as_str(),"FutureWork");
    }
    #[test]fn validates_positions_and_stage(){
        assert!(Position::fdi(55).is_ok());assert!(Position::fdi(56).is_err());assert!(Position::fdi(49).is_err());
        let mut d=draft();d.teeth[0].stage=Stage::Design;
        assert!(matches!(d.review(),Err(Error::StageMismatch)));
    }
}
