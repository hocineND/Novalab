//! Advisory routing only. No database lookup, authorization or association.
//! Format evidence does not establish a patient, project or clinical role.
use super::file_recognition::{Confidence,Destination,Format};
use super::file_presentation::{self,ContextStatus,ReviewedContext,WorkflowStage};
use super::file_preview::{Preview,PreviewState};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Route{Inbox,Documents,Photos,Archives,Prescription,Scan,Cad,Cam}
impl Route{
    /// Exact existing digital registry category keys, not a write API.
    pub fn category_key(self)->&'static str{match self{
        Self::Inbox=>"unclassified",Self::Documents=>"document",Self::Photos=>"photo",
        Self::Archives=>"archive",Self::Prescription=>"prescription",Self::Scan=>"scan",
        Self::Cad=>"cad",Self::Cam=>"cam",
    }}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reason{InsufficientEvidence,FormatHint,ReviewedStage,ReviewedPrescription,ActiveOrder,ConfirmedTarget,FormatConflict,PreviewReview,ContextConflict,TargetConflict}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Target{pub order:i64,pub prosthesis:Option<i64>}
impl Target{fn valid(self)->bool{self.order>0&&self.prosthesis.map_or(true,|id|id>0)}}
/// Caller must supply targets already authorized and validated against current
/// local state (including prosthesis membership). These values are not proof.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct ReviewedTarget{pub digest:[u8;32],pub target:Target}
/// Construct only after supported vendor schema and prescription identity review.
/// A .dentalProject extension or XML element count is not sufficient.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct ReviewedPrescription{pub digest:[u8;32]}
pub struct Context<'a>{
    pub workflow:Option<&'a ReviewedContext>,
    pub prescription:Option<ReviewedPrescription>,
    pub active_target:Option<Target>,
    pub reviewed_target:Option<ReviewedTarget>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Suggestion{
    pub route:Route,pub target:Option<Target>,pub reason:Reason,
    pub target_reason:Option<Reason>,pub review_required:bool,
}
impl Suggestion{
    fn inbox(reason:Reason)->Self{Self{route:Route::Inbox,target:None,reason,target_reason:None,review_required:true}}
    /// Explicit confirmation, fresh authorization and storage binding are
    /// separate application operations, never performed by this module.
    pub fn can_apply(&self)->bool{false}
}
pub fn suggest(preview:&Preview,digest:[u8;32],context:Context<'_>)->Suggestion{
    let r=&preview.recognition;
    if matches!(r.confidence,Confidence::Conflict|Confidence::BlockedExecutable){return Suggestion::inbox(Reason::FormatConflict);}
    if preview.state==PreviewState::NeedsReview{return Suggestion::inbox(Reason::PreviewReview);}
    let presentation=file_presentation::select(r,digest,context.workflow);
    if !matches!(presentation.context_status,ContextStatus::Absent|ContextStatus::Accepted){return Suggestion::inbox(Reason::ContextConflict);}
    if let Some(p)=context.prescription{
        if digest==[0;32]||p.digest!=digest||r.format!=Format::DentalProject
            ||!matches!(r.confidence,Confidence::ConsistentPrefix|Confidence::ContentOnly)
            ||context.workflow.is_some_and(|c|c.stage!=WorkflowStage::Unknown){
            return Suggestion::inbox(Reason::ContextConflict);
        }
    }
    let (route,reason)=if context.prescription.is_some(){(Route::Prescription,Reason::ReviewedPrescription)}
        else if presentation.context_status==ContextStatus::Accepted{
            match presentation.stage{
                WorkflowStage::RawScan|WorkflowStage::ProcessedScan=>(Route::Scan,Reason::ReviewedStage),
                WorkflowStage::CadDesign=>(Route::Cad,Reason::ReviewedStage),
                WorkflowStage::ManufacturingInput|WorkflowStage::ManufacturingOutput=>(Route::Cam,Reason::ReviewedStage),
                // A finished restoration does not establish a CAM file.
                WorkflowStage::FinalRestoration=>(Route::Inbox,Reason::InsufficientEvidence),
                WorkflowStage::ClinicalPhoto if r.destination==Destination::Photos=>(Route::Photos,Reason::ReviewedStage),
                _=>coarse(r.destination),
            }
        }else{coarse(r.destination)};
    let mut s=Suggestion{route,target:None,reason,target_reason:None,review_required:true};
    if let Some(t)=context.reviewed_target{
        if digest==[0;32]||t.digest!=digest||!t.target.valid(){return Suggestion::inbox(Reason::TargetConflict);}
        if let Some(a)=context.active_target{
            if !a.valid()||a.order!=t.target.order
                ||matches!((a.prosthesis,t.target.prosthesis),(Some(x),Some(y)) if x!=y){
                return Suggestion::inbox(Reason::TargetConflict);
            }
        }
        if route!=Route::Inbox{s.target=Some(t.target);s.target_reason=Some(Reason::ConfirmedTarget);}
    }else if let Some(t)=context.active_target{
        if !t.valid(){return Suggestion::inbox(Reason::TargetConflict);}
        // Current screen is a suggestion, never a proof of patient identity.
        if route!=Route::Inbox{s.target=Some(t);s.target_reason=Some(Reason::ActiveOrder);}
    }
    s
}
fn coarse(d:Destination)->(Route,Reason){
    match d{
        Destination::Documents=>(Route::Documents,Reason::FormatHint),
        Destination::Photos=>(Route::Photos,Reason::FormatHint),
        Destination::Archives=>(Route::Archives,Reason::FormatHint),
        Destination::Unclassified=>(Route::Inbox,Reason::InsufficientEvidence),
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{file_preview::inspect,file_presentation::Subject};
    fn context()->Context<'static>{Context{workflow:None,prescription:None,active_target:None,reviewed_target:None}}
    #[test]fn ambiguous_mesh_and_project_stay_unclassified(){
        let mut stl=[0u8;84];stl[80]=2;
        let p=inspect("stl",&stl,184).unwrap();
        let target=Target{order:1,prosthesis:Some(2)};
        let mut c=context();c.active_target=Some(target);
        assert_eq!(suggest(&p,[1;32],c).route,Route::Inbox);
        let x=b"<Fixture/>";
        let p=inspect("dentalProject",x,x.len() as u64).unwrap();
        assert_eq!(suggest(&p,[1;32],context()).route,Route::Inbox);
        let mut c=context();c.prescription=Some(ReviewedPrescription{digest:[1;32]});
        assert_eq!(suggest(&p,[1;32],c).route,Route::Prescription);
    }
    #[test]fn reviewed_stage_and_target_require_matching_context(){
        let mut stl=[0u8;84];stl[80]=2;
        let p=inspect("stl",&stl,184).unwrap();
        let w=ReviewedContext{asset_digest:[1;32],stage:WorkflowStage::CadDesign,subject:Subject::None};
        let t=Target{order:7,prosthesis:Some(8)};
        let c=Context{workflow:Some(&w),prescription:None,active_target:Some(t),reviewed_target:None};
        let s=suggest(&p,[1;32],c);
        assert_eq!(s.route,Route::Cad);assert_eq!(s.target,Some(t));assert!(s.review_required);assert!(!s.can_apply());
        let c=Context{workflow:Some(&w),prescription:None,active_target:Some(t),reviewed_target:Some(ReviewedTarget{digest:[1;32],target:Target{order:9,prosthesis:None}})};
        assert_eq!(suggest(&p,[1;32],c).reason,Reason::TargetConflict);
        let c=Context{workflow:Some(&w),prescription:None,active_target:None,reviewed_target:None};
        assert_eq!(suggest(&p,[2;32],c).reason,Reason::ContextConflict);
    }
    #[test]fn blocked_and_heif_are_distinct(){
        let p=inspect("pdf",b"MZ",2).unwrap();
        assert_eq!(suggest(&p,[1;32],context()).reason,Reason::FormatConflict);
        let x=b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
        let p=inspect("heic",x,x.len() as u64).unwrap();
        assert_eq!(suggest(&p,[1;32],context()).route,Route::Photos);
        assert_eq!(suggest(&p,[1;32],context()).target,None);
    }
}
