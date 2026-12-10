//! Transaction state and recovery assessment, independent of UI and vendor formats.
//! No public live-file mutation API. Authorization and verified path confinement pending.
use super::{change_preview::SnapshotFingerprint,configuration::FileState,journal::Record};
use sha2::{Digest,Sha256};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Assessment { OriginalIntact, ProposedPresent, Conflict, Unavailable }
pub fn assess(record:&Record,current:&FileState)->Assessment{
    let observed=match current{
        FileState::Missing=>SnapshotFingerprint::Missing,
        FileState::Present{bytes} if bytes.len()<=8*1024*1024=>SnapshotFingerprint::Present(Sha256::digest(bytes).into()),
        _=>return Assessment::Unavailable,
    };
    if observed==record.original_fingerprint(){Assessment::OriginalIntact}
    else if observed==record.proposed_fingerprint(){Assessment::ProposedPresent}
    else{Assessment::Conflict}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Phase { Prepared, BackupVerified, StagedVerified, Published, Verified, ReviewRequired }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Observation { BackupVerified, StageVerified, PublicationReported, Current(Assessment), Failure }
/// Advisory state machine; callers cannot turn it into authorization.
/// A reported publication is not proof of success.
pub fn advance(phase:Phase,event:Observation)->Phase{
    use Phase::*;
    match (phase,event){
        (Prepared,Observation::BackupVerified)=>BackupVerified,
        (BackupVerified,Observation::StageVerified)=>StagedVerified,
        (StagedVerified,Observation::PublicationReported)=>Published,
        (Published,Observation::Current(Assessment::ProposedPresent))=>Verified,
        (_,Observation::Failure)=>ReviewRequired,
        (ReviewRequired,_)=>ReviewRequired,
        _=>ReviewRequired,
    }
}
// Keep the native primitive test-only until trusted paths, ACLs, operation
// authorization and a verified vendor contract are available.
#[cfg(all(windows,test))]
mod native_fixture {
    use std::{path::Path,os::windows::ffi::OsStrExt};
    #[link(name="kernel32")]
    extern "system"{
        fn ReplaceFileW(replaced:*const u16,replacement:*const u16,backup:*const u16,flags:u32,exclude:*mut std::ffi::c_void,reserved:*mut std::ffi::c_void)->i32;
        fn MoveFileExW(existing:*const u16,new:*const u16,flags:u32)->i32;
    }
    fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
    // Only exercised on owned synthetic fixtures. ReplaceFileW preserves
    // target metadata where Windows supports it; failure requires inspection.
    pub(super) fn publish(stage:&Path,target:&Path,existing:bool)->std::io::Result<()>{
        if stage.parent()!=target.parent()||stage==target{return Err(std::io::ErrorKind::InvalidInput.into());}
        let s=wide(stage);let t=wide(target);
        let ok=unsafe{
            if existing{ReplaceFileW(t.as_ptr(),s.as_ptr(),std::ptr::null(),0,std::ptr::null_mut(),std::ptr::null_mut())}
            else{MoveFileExW(s.as_ptr(),t.as_ptr(),8)}
        };
        if ok==0{Err(std::io::Error::last_os_error())}else{Ok(())}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{configuration::{ConfigFile,ConfigKind},rollback::Backup};
    fn state(b:&[u8])->FileState{FileState::Present{bytes:b.to_vec()}}
    #[test]fn recovery_classification(){
        let f=ConfigFile{kind:ConfigKind::UserOverride,path:"fixture.xml".into(),state:state(b"original")};
        let r=Record::capture([1;32],&Backup::capture(&f,b"proposed").unwrap()).unwrap();
        assert_eq!(assess(&r,&f.state),Assessment::OriginalIntact);
        assert_eq!(assess(&r,&state(b"proposed")),Assessment::ProposedPresent);
        assert_eq!(assess(&r,&state(b"third party edit")),Assessment::Conflict);
        assert_eq!(assess(&r,&FileState::Unreadable),Assessment::Unavailable);
    }
    #[test]fn ordering_and_verification_required(){
        use Phase::*;
        assert_eq!(advance(Prepared,Observation::StageVerified),ReviewRequired);
        let p=advance(Prepared,Observation::BackupVerified);
        let p=advance(p,Observation::StageVerified);
        let p=advance(p,Observation::PublicationReported);
        assert_eq!(p,Published);
        assert_eq!(advance(p,Observation::Current(Assessment::Conflict)),ReviewRequired);
        assert_eq!(advance(p,Observation::Current(Assessment::ProposedPresent)),Verified);
    }
    #[cfg(windows)]
    #[test]fn native_replacement_and_no_clobber_creation(){
        use std::{fs,io::Write};
        let mut random=[0u8;16];
        use rand_core::{OsRng,RngCore};
        OsRng.fill_bytes(&mut random);
        let dir=std::env::temp_dir().join(format!("novalab-replace-{:032x}",u128::from_le_bytes(random)));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(dir.clone());
        let target=dir.join("fixture.xml");let stage=dir.join("stage.xml");
        let write=|p:&std::path::Path,b:&[u8]|{let mut f=fs::OpenOptions::new().create_new(true).write(true).open(p).unwrap();f.write_all(b).unwrap();f.sync_all().unwrap();};
        write(&target,b"old");write(&stage,b"new");
        assert!(super::native_fixture::publish(&stage,&target,false).is_err());
        assert_eq!(fs::read(&target).unwrap(),b"old");
        super::native_fixture::publish(&stage,&target,true).unwrap();
        assert_eq!(fs::read(&target).unwrap(),b"new");
        assert!(!stage.exists());
        write(&stage,b"created");
        let absent=dir.join("new.xml");
        super::native_fixture::publish(&stage,&absent,false).unwrap();
        assert_eq!(fs::read(&absent).unwrap(),b"created");
    }
}
