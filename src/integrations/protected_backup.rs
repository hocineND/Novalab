//! Windows current-user DPAPI protection for recovery records.
//! No external configuration writes. No machine-scope or plaintext fallback.
use super::journal::Record;
const MAX_CIPHER:usize=9*1024*1024;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Unsupported, Protection, InvalidRecord, UnsafeDirectory, Io, Exists, TooLarge }

#[cfg(windows)]
mod native {
    use super::{Error,MAX_CIPHER};
    use std::{ffi::c_void,ptr};
    #[repr(C)]
    struct Blob { size:u32, data:*mut u8 }
    #[link(name="crypt32")]
    extern "system" {
        fn CryptProtectData(input:*const Blob,description:*const u16,entropy:*const Blob,reserved:*mut c_void,prompt:*mut c_void,flags:u32,output:*mut Blob)->i32;
        fn CryptUnprotectData(input:*const Blob,description:*mut *mut u16,entropy:*const Blob,reserved:*mut c_void,prompt:*mut c_void,flags:u32,output:*mut Blob)->i32;
    }
    #[link(name="kernel32")]
    extern "system" { fn LocalFree(memory:*mut c_void)->*mut c_void; }
    struct Output(Blob);
    impl Drop for Output {
        fn drop(&mut self){
            if !self.0.data.is_null(){
                if self.0.size as usize<=MAX_CIPHER {
                    for i in 0..self.0.size as usize {unsafe{ptr::write_volatile(self.0.data.add(i),0);}}
                }
                unsafe{LocalFree(self.0.data.cast());}
            }
        }
    }
    pub(super) fn transform(input:&[u8],protect:bool)->Result<Vec<u8>,Error>{
        if input.is_empty()||input.len()>MAX_CIPHER{return Err(Error::TooLarge);}
        // Purpose-specific entropy is public domain separation, not a secret key.
        let purpose=b"Novalab/configuration-recovery/v1";
        let entropy=Blob{size:purpose.len() as u32,data:purpose.as_ptr() as *mut u8};
        let blob=Blob{size:input.len() as u32,data:input.as_ptr() as *mut u8};
        let mut output=Output(Blob{size:0,data:ptr::null_mut()});
        let success=unsafe{
            if protect {CryptProtectData(&blob,ptr::null(),&entropy,ptr::null_mut(),ptr::null_mut(),1,&mut output.0)}
            else {CryptUnprotectData(&blob,ptr::null_mut(),&entropy,ptr::null_mut(),ptr::null_mut(),1,&mut output.0)}
        };
        if success==0||output.0.data.is_null()||output.0.size==0||output.0.size as usize>MAX_CIPHER{return Err(Error::Protection);}
        Ok(unsafe{std::slice::from_raw_parts(output.0.data,output.0.size as usize)}.to_vec())
    }
}
fn transform(input:&[u8],protect:bool)->Result<Vec<u8>,Error>{
    #[cfg(windows)] { native::transform(input,protect) }
    #[cfg(not(windows))] { let _=(input,protect); Err(Error::Unsupported) }
}
fn wipe(bytes:&mut [u8]) {
    for b in bytes { unsafe{std::ptr::write_volatile(b,0);} }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}
pub fn protect(record:&Record)->Result<Vec<u8>,Error>{
    let mut plain=record.encode();
    let result=transform(&plain,true);
    wipe(&mut plain);
    result
}
pub fn unprotect(cipher:&[u8],identity:[u8;32])->Result<Record,Error>{
    let mut plain=transform(cipher,false)?;
    let result=Record::decode(&plain,identity).map_err(|_|Error::InvalidRecord);
    wipe(&mut plain);
    result
}
#[cfg(windows)]
mod disk {
    use super::*;
    use std::{io::{Read,Write},path::{Path,PathBuf},fs::{self,OpenOptions}};
    use std::os::windows::fs::OpenOptionsExt;
    fn directory()->Result<PathBuf,Error>{
        let root=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or(Error::UnsafeDirectory)?;
        use std::path::{Component,Prefix};
        if !root.is_absolute()||!matches!(root.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))||root.components().any(|c|matches!(c,Component::ParentDir)){return Err(Error::UnsafeDirectory);}
        for p in root.ancestors().filter(|p|!p.as_os_str().is_empty()){
            if !super::super::discovery::safe_metadata(p).is_some_and(|m|m.is_dir()){return Err(Error::UnsafeDirectory);}
        }
        let mut dir=root;
        for name in ["Novalab","integration-recovery-v1"] {
            dir.push(name);
            match fs::create_dir(&dir) {
                Ok(())=>{},
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>{},
                Err(_)=>return Err(Error::Io),
            }
            if !super::super::discovery::safe_metadata(&dir).is_some_and(|m|m.is_dir()){return Err(Error::UnsafeDirectory);}
        }
        Ok(dir)
    }
    fn name(id:[u8;16])->Result<String,Error>{
        if id==[0;16]{return Err(Error::InvalidRecord);}
        Ok(id.iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("")+".dpapi")
    }
    // The operation ID is included inside the DPAPI authenticated payload.
    // A copied/renamed journal cannot be loaded as another operation.
    fn sealed(id:[u8;16],record:&Record)->Result<Vec<u8>,Error>{
        let mut plain=record.encode();
        let mut payload=Vec::with_capacity(16+plain.len());
        payload.extend_from_slice(&id);
        payload.extend_from_slice(&plain);
        wipe(&mut plain);
        let result=transform(&payload,true);
        wipe(&mut payload);
        result
    }
    fn opened(cipher:&[u8],id:[u8;16],identity:[u8;32])->Result<Record,Error>{
        let mut payload=transform(cipher,false)?;
        let result=if payload.get(..16)==Some(id.as_slice()){
            Record::decode(&payload[16..],identity).map_err(|_|Error::InvalidRecord)
        }else{Err(Error::InvalidRecord)};
        wipe(&mut payload);
        result
    }
    fn read(path:&Path)->Result<Vec<u8>,Error>{
        let meta=super::super::discovery::safe_metadata(path).ok_or(Error::Io)?;
        if !meta.is_file(){return Err(Error::Io);}
        if meta.len()>MAX_CIPHER as u64{return Err(Error::TooLarge);}
        let mut bytes=Vec::new();
        OpenOptions::new().read(true).share_mode(0).custom_flags(0x00200000).open(path).map_err(|_|Error::Io)?.take(MAX_CIPHER as u64+1).read_to_end(&mut bytes).map_err(|_|Error::Io)?;
        if bytes.len()>MAX_CIPHER{return Err(Error::TooLarge);}
        Ok(bytes)
    }
    fn identical(a:&Record,b:&Record)->bool{
        a.original_fingerprint()==b.original_fingerprint()&&a.proposed_fingerprint()==b.proposed_fingerprint()
    }
    // MoveFileExW without REPLACE_EXISTING or COPY_ALLOWED: same-directory
    // publication must not replace an existing journal or fall back to copying.
    fn publish(stage:&Path,target:&Path)->Result<(),Error>{
        use std::os::windows::ffi::OsStrExt;
        #[link(name="kernel32")]
        extern "system" {fn MoveFileExW(existing:*const u16,new:*const u16,flags:u32)->i32;}
        let from:Vec<u16>=stage.as_os_str().encode_wide().chain(Some(0)).collect();
        let to:Vec<u16>=target.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe{MoveFileExW(from.as_ptr(),to.as_ptr(),0x8)}==0 {
            return Err(match std::io::Error::last_os_error().raw_os_error(){Some(80|183)=>Error::Exists,_=>Error::Io});
        }
        Ok(())
    }
    pub(super) fn save(id:[u8;16],record:&Record)->Result<(),Error>{
        let name=name(id)?;
        let cipher=sealed(id,record)?;
        let dir=directory()?;
        let path=dir.join(&name);
        let stage=dir.join(format!("{name}.partial"));
        let mut file=OpenOptions::new().write(true).create_new(true).share_mode(0).open(&stage).map_err(|e|if e.kind()==std::io::ErrorKind::AlreadyExists{Error::Exists}else{Error::Io})?;
        // Never delete a partial automatically: it may be needed for diagnostics.
        file.write_all(&cipher).and_then(|_|file.sync_all()).map_err(|_|Error::Io)?;
        drop(file);
        let identity=record.identity();
        let staged=opened(&read(&stage)?,id,identity)?;
        if !identical(record,&staged){return Err(Error::InvalidRecord);}
        if directory()?!=dir{return Err(Error::UnsafeDirectory);}
        publish(&stage,&path)?;
        let published=opened(&read(&path)?,id,identity)?;
        if !identical(record,&published){return Err(Error::InvalidRecord);}
        Ok(())
    }
    pub(super) fn load(id:[u8;16],identity:[u8;32])->Result<Record,Error>{
        let path=directory()?.join(name(id)?);
        opened(&read(&path)?,id,identity)
    }
    #[cfg(test)]
    mod tests{
        use super::*;
        #[test]fn operation_binding(){
            let r=super::super::tests::fixture();
            let cipher=sealed([1;16],&r).unwrap();
            assert!(opened(&cipher,[1;16],[3;32]).is_ok());
            assert!(matches!(opened(&cipher,[2;16],[3;32]),Err(Error::InvalidRecord)));
        }
    }
}
/// IDs must be unique operation identifiers from the future transaction coordinator.
/// Does not authorize a configuration change; protected record must be read back and
/// compared before any later mutation. No automatic replay.
pub fn save(id:[u8;16],record:&Record)->Result<(),Error>{
    #[cfg(windows)] { disk::save(id,record) }
    #[cfg(not(windows))] { let _=(id,record); Err(Error::Unsupported) }
}
pub fn load(id:[u8;16],identity:[u8;32])->Result<Record,Error>{
    #[cfg(windows)] { disk::load(id,identity) }
    #[cfg(not(windows))] { let _=(id,identity); Err(Error::Unsupported) }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{configuration::{ConfigFile,ConfigKind,FileState},rollback::Backup};
    fn fixture()->Record{
        let file=ConfigFile{kind:ConfigKind::UserOverride,path:"fixture.xml".into(),state:FileState::Present{bytes:b"synthetic configuration".to_vec()}};
        Record::capture([3;32],&Backup::capture(&file,b"new").unwrap()).unwrap()
    }
    #[cfg(windows)]
    #[test]fn dpapi_roundtrip(){
        let r=fixture();
        let mut cipher=protect(&r).unwrap();
        assert!(!cipher.windows(b"synthetic configuration".len()).any(|w|w==b"synthetic configuration"));
        let restored=unprotect(&cipher,[3;32]).unwrap();
        assert_eq!(restored.original_fingerprint(),r.original_fingerprint());
        assert!(unprotect(&cipher,[4;32]).is_err());
        let index=cipher.len()/2;cipher[index]^=1;
        assert!(unprotect(&cipher,[3;32]).is_err());
    }
    #[cfg(not(windows))]
    #[test]fn no_plaintext_fallback(){assert!(matches!(protect(&fixture()),Err(Error::Unsupported)));}
}
