//! In-memory delivery lifecycle; no IPC listener, startup wiring or import.
use super::{import_request::{Request,Origin},import_review::{self,Session,Review,SourceAdapter}};
use std::time::{Duration,Instant};
const MAX_AGE:Duration=Duration::from_secs(300);
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{Empty,AwaitingLogin,AwaitingReview,Reviewed}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Busy,WrongOrigin,Session,Expired,Empty,ReviewFailed}
struct Pending{request:Request,received:Instant,bound:Option<Session>}
#[derive(Default)]
pub struct Handoff{session:Option<Session>,pending:Option<Pending>,review:Option<Review>}
fn valid(s:Session)->bool{s.account>0&&s.generation!=[0;16]}
impl Handoff{
    /// Called only from the actual authenticated application session lifecycle.
    pub fn session_changed(&mut self,new:Option<Session>){
        let new=new.filter(|s|valid(*s));
        if self.session==new{return;}
        // Cold-start intent may survive first login; subsequent session
        // changes discard all pending intent and review.
        if self.session.is_some(){self.clear();}
        self.review=None;self.session=new;
        if let (Some(p),Some(s))=(&mut self.pending,new){p.bound=Some(s);}
    }
    fn clear(&mut self){self.pending=None;self.review=None;}
    pub fn cancel(&mut self){self.clear();}
    fn expire(&mut self,now:Instant)->bool{
        if self.pending.as_ref().is_some_and(|p|now.checked_duration_since(p.received).map_or(true,|age|age>=MAX_AGE)){
            self.clear();true
        }else{false}
    }
    pub fn state(&mut self,now:Instant)->State{
        self.expire(now);
        match (&self.pending,&self.review,self.session){
            (None,_,_)=>State::Empty,
            (Some(_),_,None)=>State::AwaitingLogin,
            (Some(_),Some(_),Some(_))=>State::Reviewed,
            _=>State::AwaitingReview,
        }
    }
    /// Single pending request, never silently replace an existing review.
    /// Transport must independently enforce Windows user/instance isolation.
    pub fn receive(&mut self,request:Request,now:Instant)->Result<(),Error>{
        self.expire(now);
        if request.origin()!=Origin::DentalDbCandidate{return Err(Error::WrongOrigin);}
        if self.pending.is_some(){return Err(Error::Busy);}
        self.pending=Some(Pending{request,received:now,bound:self.session});
        Ok(())
    }
    /// Explicit action in authenticated UI. Never inspect on receipt or login.
    pub fn review(&mut self,session:Session,now:Instant,adapter:&mut impl SourceAdapter)->Result<(),Error>{
        if self.expire(now){return Err(Error::Expired);}
        if !valid(session)||self.session!=Some(session){return Err(Error::Session);}
        let p=self.pending.as_ref().ok_or(Error::Empty)?;
        if p.bound!=Some(session){return Err(Error::Session);}
        self.review=None;
        let result=import_review::prepare(&p.request,session,adapter);
        match result{
            Ok(review) if review.belongs_to(session)=>{
                if self.expire(Instant::now().max(now)){return Err(Error::Expired);}
                self.review=Some(review);Ok(())
            },
            _=>{self.clear();Err(Error::ReviewFailed)}
        }
    }
    /// Live adapter authorization must hold before displaying metadata.
    /// No import grant exists.
    pub fn visible(&mut self,session:Session,now:Instant,adapter:&mut impl SourceAdapter)->Option<&Review>{
        if self.expire(now)||!valid(session)||self.session!=Some(session){return None;}
        if !adapter.authorized(session,Origin::DentalDbCandidate){self.clear();return None;}
        self.review.as_ref().filter(|r|r.belongs_to(session))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{import_request::parse_external,import_review::{Evidence,SourceError}};
    use std::ffi::OsStr;
    struct Fixture{reads:usize,allowed:bool}
    impl SourceAdapter for Fixture{
        fn authorized(&mut self,_:Session,_:Origin)->bool{self.allowed}
        fn inspect(&mut self,_:Session,_:Origin,_:&OsStr,_:usize)->Result<Evidence,SourceError>{
            self.reads+=1;let p=b"<Fixture/>";Ok(Evidence::File{size:p.len() as u64,prefix:p.to_vec(),digest:None})
        }
    }
    fn req()->Request{parse_external(&["--novalab-import-project-v1".into(),r"C:\Fixture\case.dentalProject".into()]).unwrap().unwrap()}
    fn session(n:u8)->Session{Session{account:1,generation:[n;16]}}
    #[test]fn login_never_reads_and_session_change_discards(){
        let now=Instant::now();let mut h=Handoff::default();let mut a=Fixture{reads:0,allowed:true};
        h.receive(req(),now).unwrap();assert_eq!(h.state(now),State::AwaitingLogin);
        assert_eq!(h.review(session(1),now,&mut a),Err(Error::Session));assert_eq!(a.reads,0);
        h.session_changed(Some(session(1)));assert_eq!(h.state(now),State::AwaitingReview);assert_eq!(a.reads,0);
        h.review(session(1),now,&mut a).unwrap();assert_eq!(a.reads,1);
        assert!(h.visible(session(1),now,&mut a).is_some());
        h.session_changed(Some(session(2)));assert_eq!(h.state(now),State::Empty);
        assert!(h.visible(session(1),now,&mut a).is_none());
    }
    #[test]fn expiry_busy_and_revocation(){
        let now=Instant::now();let mut h=Handoff::default();let mut a=Fixture{reads:0,allowed:true};
        h.session_changed(Some(session(1)));h.receive(req(),now).unwrap();
        assert_eq!(h.receive(req(),now),Err(Error::Busy));
        assert_eq!(h.review(session(1),now+MAX_AGE,&mut a),Err(Error::Expired));assert_eq!(a.reads,0);
        h.receive(req(),now).unwrap();h.review(session(1),now,&mut a).unwrap();
        a.allowed=false;assert!(h.visible(session(1),now,&mut a).is_none());assert_eq!(h.state(now),State::Empty);
    }
}
