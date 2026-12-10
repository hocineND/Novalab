//! Narrow elevation protocol foundation. No runas launch or privileged write yet.
//! Command line is an untrusted request, never proof of approval.
use std::ffi::{OsStr,OsString};
use super::change_preview::SnapshotFingerprint;
const SWITCH:&str="--novalab-config-helper-v1";
const ACTION:&str="add-dentaldb-handoff";
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Request { operation:[u8;16] }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { InvalidRequest, Unsupported, Denied, Unverified }
fn decode_id(s:&str)->Result<[u8;16],Error>{
    if s.len()!=32||!s.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b)){return Err(Error::InvalidRequest);}
    let mut id=[0;16];
    for (i,pair) in s.as_bytes().chunks_exact(2).enumerate(){
        let nibble=|b:u8| if b.is_ascii_digit(){b-b'0'}else{b-b'a'+10};
        id[i]=(nibble(pair[0])<<4)|nibble(pair[1]);
    }
    if id==[0;16]{return Err(Error::InvalidRequest);}
    Ok(id)
}
impl Request{
    pub fn new(operation:[u8;16])->Result<Self,Error>{
        if operation==[0;16]{return Err(Error::InvalidRequest);}
        Ok(Self{operation})
    }
    pub fn operation(&self)->[u8;16]{self.operation}
    /// Exact argument vector; no user path, XML, command, executable or shell text.
    pub fn arguments(&self)->[OsString;3]{
        let id=self.operation.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("");
        [SWITCH.into(),ACTION.into(),id.into()]
    }
}
/// Input excludes argv[0]. A malformed helper invocation must not fall through
/// into the main application's startup when eventually wired.
pub fn parse(args:&[OsString])->Result<Option<Request>,Error>{
    if args.first().map(OsString::as_os_str)!=Some(OsStr::new(SWITCH)){
        if args.iter().any(|a|a.to_string_lossy().starts_with("--novalab-config-helper")){return Err(Error::InvalidRequest);}
        return Ok(None);
    }
    if args.len()!=3||args[1].as_os_str()!=OsStr::new(ACTION){return Err(Error::InvalidRequest);}
    let operation=decode_id(args[2].to_str().ok_or(Error::InvalidRequest)?)?;
    Ok(Some(Request{operation}))
}
/// Fingerprints must originate from a future trusted operation registry.
/// This structure is only a comparison aid, not an authenticated grant.
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Scope {
    pub operation:[u8;16],
    pub installation:[u8;32],
    pub defaults:SnapshotFingerprint,
    pub original:SnapshotFingerprint,
    pub proposed:SnapshotFingerprint,
}
impl Scope{
    pub fn matches(&self,request:&Request,observed:&Self)->bool{
        self.operation==request.operation()&&self.operation!=[0;16]&&self.installation!=[0;32]
            && matches!(self.defaults,SnapshotFingerprint::Present(_))
            && matches!(self.proposed,SnapshotFingerprint::Present(_))
            && self.original!=self.proposed&&self==observed
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum TokenStatus { Elevated, Standard, Unknown }
#[cfg(windows)]
pub fn token_status()->TokenStatus{
    use std::ffi::c_void;
    #[link(name="kernel32")]
    extern "system"{
        fn GetCurrentProcess()->isize;
        fn CloseHandle(handle:isize)->i32;
    }
    #[link(name="advapi32")]
    extern "system"{
        fn OpenProcessToken(process:isize,access:u32,token:*mut isize)->i32;
        fn GetTokenInformation(token:isize,class:u32,buffer:*mut c_void,len:u32,returned:*mut u32)->i32;
    }
    let mut token=0isize;
    if unsafe{OpenProcessToken(GetCurrentProcess(),0x0008,&mut token)}==0{return TokenStatus::Unknown;}
    struct Handle(isize);
    impl Drop for Handle{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
    let token=Handle(token);
    let mut elevated=0u32;let mut returned=0u32;
    let ok=unsafe{GetTokenInformation(token.0,20,(&mut elevated as *mut u32).cast(),4,&mut returned)};
    if ok==0||returned!=4{return TokenStatus::Unknown;}
    if elevated==0{TokenStatus::Standard}else{TokenStatus::Elevated}
}
#[cfg(not(windows))]
pub fn token_status()->TokenStatus{TokenStatus::Unknown}
/// Deliberately closed until the installed build, helper identity, requester
/// authorization, durable operation claim, path/ACL confinement and backup
/// access are independently verified. An elevated token alone is insufficient.
pub fn authorize(_request:&Request)->Result<(),Error>{Err(Error::Unverified)}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_protocol_only(){
        let r=Request::new([7;16]).unwrap();
        assert_eq!(parse(&r.arguments()).unwrap(),Some(r));
        let mut a=r.arguments().to_vec();a.push("C:\\arbitrary.xml".into());
        assert_eq!(parse(&a),Err(Error::InvalidRequest));
        let mut a=r.arguments();a[1]="run-command".into();
        assert_eq!(parse(&a),Err(Error::InvalidRequest));
        let mut a=r.arguments();a[2]="00000000000000000000000000000000".into();
        assert_eq!(parse(&a),Err(Error::InvalidRequest));
        assert_eq!(parse(&["--novalab-config-helper-v2".into()]),Err(Error::InvalidRequest));
        assert_eq!(parse(&[]),Ok(None));
        assert_eq!(authorize(&r),Err(Error::Unverified));
    }
    #[test]fn scope_change_invalidates_comparison(){
        let r=Request::new([1;16]).unwrap();
        let s=Scope{operation:r.operation(),installation:[2;32],defaults:SnapshotFingerprint::Present([3;32]),original:SnapshotFingerprint::Missing,proposed:SnapshotFingerprint::Present([4;32])};
        assert!(s.matches(&r,&s));
        let mut changed=s;changed.original=SnapshotFingerprint::Present([5;32]);
        assert!(!s.matches(&r,&changed));
        assert!(!s.matches(&Request::new([9;16]).unwrap(),&s));
    }
}
