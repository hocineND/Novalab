//! Small stream-only COM bridge. No parser, Iced, GPU or database dependencies.
//! Registration intentionally deferred until actual Windows acceptance.
#![cfg(windows)]
#![allow(non_snake_case)]
mod preview;
use std::{cell::RefCell,ffi::{c_void,OsString},io::{Read,Write},os::windows::{ffi::OsStringExt,process::CommandExt},path::PathBuf,process::{Command,Stdio},sync::{atomic::{AtomicUsize,Ordering},mpsc},time::{Duration,Instant}};
use windows::{core::{implement,Error,GUID,HRESULT,Interface,IUnknown,PCWSTR,Result},Win32::{
    Foundation::{BOOL,HMODULE,HANDLE,E_FAIL,E_POINTER,E_UNEXPECTED,CLASS_E_CLASSNOTAVAILABLE,CLASS_E_NOAGGREGATION,S_FALSE,S_OK},
    Graphics::Gdi::{CreateDIBSection,HBITMAP,HDC,BITMAPINFO,BITMAPINFOHEADER,DIB_RGB_COLORS,BI_RGB},
    System::{Com::{IClassFactory,IClassFactory_Impl,IStream,STREAM_SEEK_SET},LibraryLoader::{GetModuleFileNameW,GetModuleHandleExW,GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT}},
    UI::Shell::{IThumbnailProvider,IThumbnailProvider_Impl,WTS_ALPHATYPE,WTSAT_ARGB,PropertiesSystem::{IInitializeWithStream,IInitializeWithStream_Impl}}
}};
const CLSID:GUID=GUID::from_u128(0xa6c0b7f9_8611_48f6_b7a1_6f5f8c617c42);
const PREVIEW_CLSID:GUID=GUID::from_u128(0x9c41957e_6d28_4d31_9d86_8209d94129e1);
const MAX_FILE:usize=32*1024*1024;
const MAX_SIZE:u32=512;
const TIMEOUT:Duration=Duration::from_secs(5);
static ACTIVE:AtomicUsize=AtomicUsize::new(0);
fn fail()->Error{Error::from_hresult(E_FAIL)}
struct Permit;
impl Permit{
    fn take()->Result<Self>{
        ACTIVE.fetch_update(Ordering::AcqRel,Ordering::Acquire,|n|(n<2).then_some(n+1)).map_err(|_|fail())?;
        Ok(Self)
    }
}
impl Drop for Permit{fn drop(&mut self){ACTIVE.fetch_sub(1,Ordering::AcqRel);}}
fn module_handle()->Result<HMODULE>{
    let mut module=HMODULE::default();
    unsafe{GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS|GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,PCWSTR(module_handle as *const () as *const u16),&mut module)?;}
    Ok(module)
}
fn executable()->Result<PathBuf>{
    // Resolve beside this DLL, not Explorer's directory or an untrusted PATH.
    let module=module_handle()?;
    let mut buf=vec![0u16;32768];
    let len=unsafe{GetModuleFileNameW(module,&mut buf)} as usize;
    if len==0||len>=buf.len(){return Err(fail());}
    let mut path=PathBuf::from(OsString::from_wide(&buf[..len]));path.set_file_name("novalab.exe");Ok(path)
}
fn read_stream(stream:&IStream,deadline:Instant)->Result<Vec<u8>>{
    unsafe{stream.Seek(0,STREAM_SEEK_SET,None)?;}
    let mut bytes=Vec::new();let mut buf=[0u8;64*1024];
    loop{
        if Instant::now()>=deadline{return Err(fail());}
        let mut read=0u32;
        unsafe{stream.Read(buf.as_mut_ptr().cast(),buf.len() as u32,Some(&mut read)).ok()?;}
        if read==0{break;}
        let n=read as usize;if n>buf.len()||bytes.len().saturating_add(n)>MAX_FILE{return Err(fail());}
        bytes.extend_from_slice(&buf[..n]);
    }
    if bytes.is_empty(){return Err(fail());}
    Ok(bytes)
}
fn run_worker(bytes:Vec<u8>,size:u32,deadline:Instant,cancel:Option<&std::sync::atomic::AtomicBool>)->Result<Vec<u8>>{
    let cancelled=||cancel.is_some_and(|flag|flag.load(Ordering::Acquire));
    if Instant::now()>=deadline||cancelled(){return Err(fail());}
    let expected=(size*size*4) as usize;
    let exe=executable()?;
    let mut child=Command::new(exe).arg("--viewer-preview-stream").arg(size.to_string())
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .creation_flags(0x08000000).spawn().map_err(|_|fail())?;
    let result=(||->Result<Vec<u8>>{
        let mut input=child.stdin.take().ok_or_else(fail)?;
        let output=child.stdout.take().ok_or_else(fail)?;
        // Both pipes must be serviced concurrently, otherwise a full pipe
        // can deadlock the worker and thumbnail host. All buffers are bounded.
        let writer=std::thread::Builder::new().name("nova-thumb-input".into()).spawn(move||input.write_all(&bytes)).map_err(|_|fail())?;
        let (tx,rx)=mpsc::sync_channel(1);
        let reader=match std::thread::Builder::new().name("nova-thumb-output".into()).spawn(move||{
            let mut data=Vec::with_capacity(expected);
            let result=output.take(expected as u64+1).read_to_end(&mut data).map(|_|data);
            let _=tx.send(result);
        }){
            Ok(reader)=>reader,
            Err(_)=>{let _=child.kill();let _=child.wait();let _=writer.join();return Err(fail());}
        };
        let result=loop{
            if cancelled()||Instant::now()>=deadline{break Err(mpsc::RecvTimeoutError::Timeout);}
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now()).min(Duration::from_millis(50))){
                Err(mpsc::RecvTimeoutError::Timeout)=>continue,
                result=>break result,
            }
        };
        let mut success=false;
        if result.is_ok(){
            while Instant::now()<deadline&&!cancelled(){
                match child.try_wait(){Ok(Some(status))=>{success=status.success();break;},Ok(None)=>std::thread::sleep(Duration::from_millis(10)),Err(_)=>break}
            }
        }
        if !success{let _=child.kill();}
        let _=child.wait();
        let wrote=writer.join().ok().is_some_and(|r|r.is_ok());
        let _=reader.join();
        if !success||!wrote{return Err(fail());}
        let data=result.map_err(|_|fail())?.map_err(|_|fail())?;
        if data.len()!=expected||!data.chunks_exact(4).any(|p|p[3]!=0){return Err(fail());}
        Ok(data)
    })();
    if result.is_err(){let _=child.kill();let _=child.wait();}
    result
}
fn bitmap(size:u32,data:&[u8])->Result<HBITMAP>{
    if data.len()!=(size*size*4) as usize{return Err(fail());}
    let mut info=BITMAPINFO::default();
    info.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:size as i32,biHeight:-(size as i32),biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,biSizeImage:data.len() as u32,..Default::default()};
    let mut bits=std::ptr::null_mut();
    let bmp=unsafe{CreateDIBSection(HDC::default(),&info,DIB_RGB_COLORS,&mut bits,HANDLE::default(),0)?};
    if bits.is_null(){unsafe{let _=windows::Win32::Graphics::Gdi::DeleteObject(bmp);}return Err(fail());}
    unsafe{std::ptr::copy_nonoverlapping(data.as_ptr(),bits.cast::<u8>(),data.len());}
    Ok(bmp)
}
#[implement(IInitializeWithStream,IThumbnailProvider)]
struct Thumbnail{stream:RefCell<Option<IStream>>}
impl IInitializeWithStream_Impl for Thumbnail_Impl{
    fn Initialize(&self,stream:Option<&IStream>,_mode:u32)->Result<()>{
        let mut slot=self.stream.try_borrow_mut().map_err(|_|fail())?;
        if slot.is_some(){return Err(Error::from_hresult(E_UNEXPECTED));}
        *slot=Some(stream.ok_or_else(||Error::from_hresult(E_POINTER))?.clone());
        Ok(())
    }
}
impl IThumbnailProvider_Impl for Thumbnail_Impl{
    fn GetThumbnail(&self,cx:u32,output:*mut HBITMAP,alpha:*mut WTS_ALPHATYPE)->Result<()>{
        if output.is_null()||alpha.is_null(){return Err(Error::from_hresult(E_POINTER));}
        unsafe{*output=HBITMAP::default();*alpha=WTS_ALPHATYPE(0);}
        if cx==0{return Err(fail());}
        let _permit=Permit::take()?;
        let deadline=Instant::now()+TIMEOUT;
        let stream=self.stream.try_borrow().map_err(|_|fail())?.clone().ok_or_else(fail)?;
        let data=read_stream(&stream,deadline)?;
        // The worker has a minimum render dimension. Keep the output no
        // larger than the requested size (small requests are not supported).
        if cx<32{return Err(fail());}
        let size=cx.min(MAX_SIZE);
        let pixels=run_worker(data,size,deadline,None)?;
        let handle=bitmap(size,&pixels)?;
        unsafe{*output=handle;*alpha=WTSAT_ARGB;}
        Ok(())
    }
}
#[implement(IClassFactory)]
struct Factory{preview:bool}
impl IClassFactory_Impl for Factory_Impl{
    fn CreateInstance(&self,outer:Option<&IUnknown>,iid:*const GUID,out:*mut *mut c_void)->Result<()>{
        if iid.is_null()||out.is_null(){return Err(Error::from_hresult(E_POINTER));}
        unsafe{*out=std::ptr::null_mut();}
        if outer.is_some(){return Err(Error::from_hresult(CLASS_E_NOAGGREGATION));}
        if self.preview{
            let obj:windows::Win32::UI::Shell::IPreviewHandler=preview::Preview::new().into();
            unsafe{obj.query(iid,out).ok()}
        }else{
            let obj:IThumbnailProvider=Thumbnail{stream:RefCell::new(None)}.into();
            unsafe{obj.query(iid,out).ok()}
        }
    }
    fn LockServer(&self,_lock:BOOL)->Result<()>{Ok(())}
}
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid:*const GUID,iid:*const GUID,out:*mut *mut c_void)->HRESULT{
    if out.is_null()||iid.is_null()||clsid.is_null(){return E_POINTER;}
    *out=std::ptr::null_mut();
    if *clsid!=CLSID&&*clsid!=PREVIEW_CLSID{return CLASS_E_CLASSNOTAVAILABLE;}
    let factory:IClassFactory=Factory{preview:*clsid==PREVIEW_CLSID}.into();
    factory.query(iid,out)
}
/// The isolated surrogate owns DLL lifetime; never unload while pipe
/// workers may be unwinding. No DLL process detach work.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow()->HRESULT{S_FALSE}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn factory_rejects_unknown_class(){
        let mut out=std::ptr::null_mut();
        let result=unsafe{DllGetClassObject(&GUID::zeroed(),&IClassFactory::IID,&mut out)};
        assert_eq!(result,CLASS_E_CLASSNOTAVAILABLE);assert!(out.is_null());
    }
    #[test]fn query_factory_and_stream_contract(){
        let mut out=std::ptr::null_mut();
        let result=unsafe{DllGetClassObject(&CLSID,&IClassFactory::IID,&mut out)};
        assert_eq!(result,S_OK);
        let factory=unsafe{IClassFactory::from_raw(out)};
        let _:IUnknown=factory.cast().unwrap();
        let handler:IThumbnailProvider=Thumbnail{stream:RefCell::new(None)}.into();
        let init:IInitializeWithStream=handler.cast().unwrap();
        let stream=unsafe{windows::Win32::UI::Shell::SHCreateMemStream(Some(b"v 0 0 0\n"))}.unwrap();
        unsafe{init.Initialize(&stream,0).unwrap();}
        assert!(unsafe{init.Initialize(&stream,0)}.is_err());
    }
    #[test]fn permits_are_bounded(){
        let a=Permit::take().unwrap();let b=Permit::take().unwrap();
        assert!(Permit::take().is_err());drop(a);drop(b);
    }
}
