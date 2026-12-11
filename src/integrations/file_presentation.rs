//! Presentation choices, independent of Iced and existing dental SVG rendering.
//! Semantic inputs must be explicitly reviewed and bound to the exact asset.
use super::file_recognition::{Recognition,Confidence,FileGlyph,Format};
use super::project_exchange::Code;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WorkflowStage{RawScan,ProcessedScan,CadDesign,ManufacturingInput,ManufacturingOutput,FinalRestoration,ClinicalPhoto,Unknown}
#[derive(Clone,PartialEq,Eq)]
pub enum Subject{Restoration{kind:Code,material:Option<Code>},Material{family:Code},None}
/// Only construct after authorized confirmation of the association.
/// Digest must identify the stored file, not just its project or filename.
pub struct ReviewedContext{
    pub asset_digest:[u8;32],pub stage:WorkflowStage,pub subject:Subject,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Illustration<'a>{File(FileGlyph),Restoration(&'a str),Material(&'a str)}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ContextStatus{Absent,Accepted,DigestMismatch,FormatConflict,StageConflict}
pub struct Presentation<'a>{
    pub illustration:Illustration<'a>,pub format:Format,pub stage:WorkflowStage,
    pub material_label:Option<&'a str>,pub context_status:ContextStatus,
}
/// These keys are the existing restoration_icons::icon API's exact local labels.
/// Do not translate vendor codes to these keys without a reviewed mapping.
fn restoration_key(s:&str)->Option<&str>{
    match s{
        "Couronne"|"Bridge"|"Facette"|"Inlay / Onlay"|"Overlay"|
        "Couronne sur implant"|"Bridge sur implants"|"Pilier implantaire"|
        "Prothèse amovible partielle"|"Prothèse amovible complète"|
        "Prothèse provisoire"|"Gouttière"=>Some(s),_=>None,
    }
}
fn material_key(s:&str)->Option<&str>{
    match s{"Zircone"|"PMMA"|"Titane"|"Métal"|"Résine acrylique"|
        "Résine photopolymérisable"|"Céramique feldspathique"=>Some(s),_=>None}
}
pub fn select<'a>(recognition:&Recognition,digest:[u8;32],context:Option<&'a ReviewedContext>)->Presentation<'a>{
    let mut p=Presentation{illustration:Illustration::File(recognition.glyph),format:recognition.format,
        stage:WorkflowStage::Unknown,material_label:None,context_status:ContextStatus::Absent};
    if matches!(recognition.confidence,Confidence::Conflict|Confidence::BlockedExecutable){
        p.illustration=Illustration::File(FileGlyph::Warning);
        p.context_status=ContextStatus::FormatConflict;return p;
    }
    let Some(c)=context else{return p;};
    if digest==[0;32]||digest!=c.asset_digest{p.context_status=ContextStatus::DigestMismatch;return p;}
    let image=matches!(recognition.format,Format::Png|Format::Jpeg|Format::Heif);
    let mesh=matches!(recognition.format,Format::Stl|Format::Obj|Format::Ply);
    let scan=mesh||recognition.format==Format::Dcm;
    let model=mesh||recognition.format==Format::Blend;
    let valid=match c.stage{
        WorkflowStage::ClinicalPhoto=>image,
        WorkflowStage::RawScan=>scan||matches!(recognition.format,Format::Raw|Format::Unknown),
        WorkflowStage::ProcessedScan=>scan,
        WorkflowStage::CadDesign=>model||recognition.format==Format::ConstructionInfo,
        WorkflowStage::ManufacturingInput|WorkflowStage::ManufacturingOutput|WorkflowStage::FinalRestoration=>model,
        WorkflowStage::Unknown=>true,
    };
    if !valid{p.context_status=ContextStatus::StageConflict;return p;}
    p.context_status=ContextStatus::Accepted;p.stage=c.stage;
    // Keep actual photographs and raw/processed scan formats visually distinct.
    // Never use a crown icon merely because a scan belongs to a crown order.
    if !matches!(recognition.confidence,Confidence::ConsistentPrefix|Confidence::ContentOnly)
        ||!matches!(c.stage,WorkflowStage::CadDesign|WorkflowStage::ManufacturingInput|WorkflowStage::ManufacturingOutput|WorkflowStage::FinalRestoration){return p;}
    match &c.subject{
        Subject::Restoration{kind,material}=>{
            if let Some(key)=restoration_key(kind.as_str()){
                p.illustration=Illustration::Restoration(key);
                p.material_label=material.as_ref().map(Code::as_str);
            }
        },
        Subject::Material{family}=>{
            if let Some(key)=material_key(family.as_str()){p.illustration=Illustration::Material(key);}
        },
        Subject::None=>(),
    }
    p
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::file_recognition::inspect;
    #[test]fn reuse_only_for_matching_reviewed_asset(){
        let mut bytes=[0u8;84];bytes[80]=2;
        let r=inspect("stl",&bytes,184).unwrap();
        let mut c=ReviewedContext{asset_digest:[1;32],stage:WorkflowStage::CadDesign,subject:Subject::Restoration{kind:Code::new("Couronne").unwrap(),material:Some(Code::new("Zircone").unwrap())}};
        let p=select(&r,[1;32],Some(&c));
        assert_eq!(p.illustration,Illustration::Restoration("Couronne"));assert_eq!(p.material_label,Some("Zircone"));
        assert_eq!(select(&r,[2;32],Some(&c)).context_status,ContextStatus::DigestMismatch);
        c.stage=WorkflowStage::RawScan;
        assert_eq!(select(&r,[1;32],Some(&c)).illustration,Illustration::File(FileGlyph::Mesh));
        let bad=inspect("stl",b"MZ",2).unwrap();
        assert_eq!(select(&bad,[1;32],Some(&c)).illustration,Illustration::File(FileGlyph::Warning));
    }
}
