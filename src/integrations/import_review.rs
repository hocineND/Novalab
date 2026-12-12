//! Unified, bounded review of explicitly selected sources.
//! The application supplies a session-authorized source adapter; this module
//! never opens arbitrary paths, recursively scans, or writes to the registry.
use super::{import_request::{Request,Origin},file_preview::{self,Preview},file_routing::{self,Suggestion,Context},file_recognition::Confidence,photo_metadata};
use std::ffi::OsStr;
pub const MAX_BATCH_PREFIX:usize=16*1024*1024;
pub const MAX_FILE_BYTES:u64=8*1024*1024*1024;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SourceError{Denied,Unavailable,Unsafe,Changed,Unsupported,TooLarge}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Session,Limit,InvalidEvidence}
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Session{pub account:i64,pub generation:[u8;16]}
impl Session{fn valid(self)->bool{self.account>0&&self.generation!=[0;16]}}
/// Adapter contract, not an authenticated grant. Implementations must enforce
/// live role/session, permitted roots, local drive, reparse protection and
/// bounded reads. This is advisory review: the later storage action must reopen
/// the source and verify the full copied revision before it becomes usable.
/// No filesystem reads before authorization; never emit paths in errors/logs.
pub trait SourceAdapter{
    fn authorized(&mut self,session:Session,origin:Origin)->bool;
    fn inspect(&mut self,session:Session,origin:Origin,path:&OsStr,max_prefix:usize)->Result<Evidence,SourceError>;
}
pub enum Evidence{
    /// Directory stays opaque; actual verified storage tree inspection is a
    /// separate explicit operation, never implicit traversal of parent paths.
    Directory,
    File{size:u64,prefix:Vec<u8>,digest:Option<[u8;32]>},
}
pub enum ItemState{
    Unavailable(SourceError),
    DirectoryReview,
    FileReview{preview:Preview,suggestion:Suggestion,digest:Option<[u8;32]>},
}
pub struct Item{pub index:usize,pub state:ItemState}
pub struct Review{
    session:Session,origin:Origin,items:Vec<Item>,
}
impl Review{
    pub fn items(&self)->&[Item]{&self.items}
    pub fn origin(&self)->Origin{self.origin}
    pub fn belongs_to(&self,s:Session)->bool{s.valid()&&self.session==s}
    pub fn can_apply(&self)->bool{false}
}
/// Deliberately no target context from command-line or filename. User may
/// choose an association later using existing authorized registry operations.
pub fn prepare(request:&Request,session:Session,adapter:&mut impl SourceAdapter)->Result<Review,Error>{
    if !session.valid()||!adapter.authorized(session,request.origin()){return Err(Error::Session);}
    if request.paths().len()>super::import_request::MAX_SELECTION{return Err(Error::Limit);}
    let mut budget=MAX_BATCH_PREFIX;
    let mut items=Vec::with_capacity(request.paths().len());
    for (index,path) in request.paths().iter().enumerate(){
        if !adapter.authorized(session,request.origin()){return Err(Error::Session);}
        let cap=budget.min(photo_metadata::MAX_PREFIX);
        if cap==0{items.push(Item{index,state:ItemState::Unavailable(SourceError::TooLarge)});continue;}
        let state=match adapter.inspect(session,request.origin(),path,cap){
            Err(e)=>ItemState::Unavailable(e),
            Ok(Evidence::Directory) if request.origin()==Origin::DentalDbCandidate=>ItemState::Unavailable(SourceError::Unsupported),
            Ok(Evidence::Directory)=>ItemState::DirectoryReview,
            Ok(Evidence::File{size,prefix,digest})=>{
                if prefix.len()>cap||prefix.len() as u64>size||digest==Some([0;32]){return Err(Error::InvalidEvidence);}
                budget-=prefix.len();
                if size>MAX_FILE_BYTES{ItemState::Unavailable(SourceError::TooLarge)}
                else{
                    let ext=path.to_str().and_then(|s|s.rsplit(['\\','/']).next()).and_then(|s|s.rsplit_once('.')).map(|(_,e)|e).unwrap_or("");
                    let preview=file_preview::inspect(ext,&prefix,size).map_err(|_|Error::InvalidEvidence)?;
                    if request.origin()==Origin::DentalDbCandidate
                        &&(preview.recognition.format!=super::file_recognition::Format::DentalProject
                        ||preview.recognition.confidence!=Confidence::ConsistentPrefix){
                        ItemState::Unavailable(SourceError::Unsupported)
                    }else{
                        let suggestion=file_routing::suggest(&preview,digest.unwrap_or([0;32]),Context{workflow:None,prescription:None,active_target:None,reviewed_target:None});
                        ItemState::FileReview{preview,suggestion,digest}
                    }
                }
            },
        };
        items.push(Item{index,state});
    }
    // Discard all review output if session changes during inspection.
    if !adapter.authorized(session,request.origin()){return Err(Error::Session);}
    Ok(Review{session,origin:request.origin(),items})
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::file_routing::Route;
    struct Fixture{allowed:bool,reads:usize,expire_after_read:bool}
    impl SourceAdapter for Fixture{
        fn authorized(&mut self,_:Session,_:Origin)->bool{self.allowed&&!(self.expire_after_read&&self.reads>0)}
        fn inspect(&mut self,_:Session,_:Origin,_:&OsStr,_:usize)->Result<Evidence,SourceError>{
            self.reads+=1;
            Ok(Evidence::File{size:5,prefix:b"%PDF-".to_vec(),digest:None})
        }
    }
    fn session()->Session{Session{account:1,generation:[1;16]}}
    #[test]fn no_read_without_authorization_and_no_output_after_expiry(){
        let r=Request::manual(vec![r"C:\Fixture\file.pdf".into()]).unwrap();
        let mut a=Fixture{allowed:false,reads:0,expire_after_read:false};
        assert!(matches!(prepare(&r,session(),&mut a),Err(Error::Session)));assert_eq!(a.reads,0);
        a.allowed=true;a.expire_after_read=true;
        assert!(matches!(prepare(&r,session(),&mut a),Err(Error::Session)));
    }
    #[test]fn manual_and_drop_share_advisory_review(){
        let path:std::ffi::OsString=r"C:\Fixture\file.pdf".into();
        let mut a=Fixture{allowed:true,reads:0,expire_after_read:false};
        for r in [Request::manual(vec![path.clone()]).unwrap(),Request::dropped(vec![path.clone()]).unwrap()]{
            let v=prepare(&r,session(),&mut a).unwrap();
            assert!(!v.can_apply());assert!(v.belongs_to(session()));
            assert!(!v.belongs_to(Session{account:2,generation:[1;16]}));
            match &v.items()[0].state{
                ItemState::FileReview{suggestion,digest,..}=>{assert_eq!(suggestion.route,Route::Documents);assert!(suggestion.target.is_none());assert!(digest.is_none());},
                _=>panic!("expected file review"),
            }
        }
    }
    #[test]fn vendor_request_cannot_masquerade_as_pdf(){
        let r=super::super::import_request::parse_external(&["--novalab-import-project-v1".into(),r"C:\Fixture\case.dentalProject".into()]).unwrap().unwrap();
        let mut a=Fixture{allowed:true,reads:0,expire_after_read:false};
        let v=prepare(&r,session(),&mut a).unwrap();
        assert!(matches!(&v.items()[0].state,ItemState::Unavailable(SourceError::Unsupported)));
    }
}
