//! Static preview-pane handler. COM stream lives on the owning apartment;
//! only bounded bytes cross into the rendering thread. The window owns the
//! render result and cancels pending work on destruction. No GPU or file path.
use super::{fail,Permit,read_stream,run_worker,module_handle,MAX_SIZE,TIMEOUT};
use std::{cell::RefCell,sync::{Arc,OnceLock,atomic::{AtomicBool,Ordering},mpsc},time::Instant};
use windows::{core::{implement,w,Error,Result},Win32::{
    Foundation::{HWND,HINSTANCE,RECT,WPARAM,LPARAM,LRESULT,COLORREF,E_POINTER,E_UNEXPECTED,S_FALSE},
    Graphics::Gdi::{BeginPaint,EndPaint,FillRect,GetSysColorBrush,GetSysColor,SetTextColor,SetBkMode,TextOutW,StretchDIBits,InvalidateRect,PAINTSTRUCT,BITMAPINFO,BITMAPINFOHEADER,DIB_RGB_COLORS,BI_RGB,SRCCOPY,COLOR_WINDOW,COLOR_WINDOWTEXT,TRANSPARENT},
    System::Com::IStream,
    UI::{Shell::{IPreviewHandler,IPreviewHandler_Impl,PropertiesSystem::{IInitializeWithStream,IInitializeWithStream_Impl}},
        WindowsAndMessaging::{self as wm,MSG},Input::KeyboardAndMouse::{GetFocus,SetFocus}}
}};
const TIMER:usize=1;
static CLASS:OnceLock<bool>=OnceLock::new();
type RenderResult=Result<Vec<u8>>;
struct PaintState{
    receiver:Option<mpsc::Receiver<RenderResult>>,
    cancel:Arc<AtomicBool>,
    pixels:Option<Vec<u8>>,
    failed:bool,
    size:u32,
}
impl Drop for PaintState{fn drop(&mut self){self.cancel.store(true,Ordering::Release);}}
fn dimensions(rect:RECT)->(i32,i32){(rect.right.saturating_sub(rect.left).max(0),rect.bottom.saturating_sub(rect.top).max(0))}
fn class()->Result<HINSTANCE>{
    let module=module_handle()?;let instance=HINSTANCE(module.0);
    if !*CLASS.get_or_init(||{
        let wc=wm::WNDCLASSW{lpfnWndProc:Some(window_proc),hInstance:instance,
            lpszClassName:w!("Novalab.NovaViewer.Preview.Static.1"),..Default::default()};
        unsafe{wm::RegisterClassW(&wc)!=0}
    }){return Err(fail());}
    Ok(instance)
}
unsafe extern "system" fn window_proc(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{
    // All window data is confined to the preview window's owning UI thread.
    // Detach the pointer before freeing on NCDESTROY. Never pass it to workers.
    let pointer=wm::GetWindowLongPtrW(hwnd,wm::GWLP_USERDATA) as *mut PaintState;
    match msg{
        wm::WM_NCDESTROY=>{
            let _=wm::KillTimer(hwnd,TIMER);
            wm::SetWindowLongPtrW(hwnd,wm::GWLP_USERDATA,0);
            if !pointer.is_null(){drop(Box::from_raw(pointer));}
            wm::DefWindowProcW(hwnd,msg,wp,lp)
        },
        wm::WM_TIMER if wp.0==TIMER&&!pointer.is_null()=>{
            let state=&mut *pointer;
            let result=state.receiver.as_ref().map(|r|r.try_recv());
            match result{
                Some(Ok(Ok(mut pixels)))=>{
                    // GDI ignores alpha in StretchDIBits. Composite onto a
                    // neutral fixed background once; thumbnail alpha is unchanged.
                    for p in pixels.chunks_exact_mut(4){if p[3]==0{p.copy_from_slice(&[238,238,238,255]);}}
                    state.pixels=Some(pixels);state.receiver=None;
                    let _=wm::KillTimer(hwnd,TIMER);
                    let _=InvalidateRect(hwnd,None,false);
                },
                Some(Ok(Err(_)))|Some(Err(mpsc::TryRecvError::Disconnected))=>{
                    state.failed=true;state.receiver=None;let _=wm::KillTimer(hwnd,TIMER);
                    let _=InvalidateRect(hwnd,None,false);
                },
                _=>{}
            }
            LRESULT(0)
        },
        wm::WM_SIZE=>{let _=InvalidateRect(hwnd,None,false);LRESULT(0)},
        wm::WM_ERASEBKGND=>LRESULT(1),
        wm::WM_PAINT=>{
            let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(hwnd,&mut ps);
            let mut rect=RECT::default();
            if !dc.is_invalid()&&wm::GetClientRect(hwnd,&mut rect).is_ok(){
                let _=FillRect(dc,&rect,GetSysColorBrush(COLOR_WINDOW));
                let (width,height)=dimensions(rect);
                let state=pointer.as_ref();
                if let Some((size,pixels))=state.and_then(|s|s.pixels.as_ref().map(|p|(s.size,p))){
                    let side=width.min(height).max(0);
                    if side>0{
                        let mut info=BITMAPINFO::default();
                        info.bmiHeader=BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:size as i32,biHeight:-(size as i32),biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,biSizeImage:pixels.len() as u32,..Default::default()};
                        let _=StretchDIBits(dc,(width-side)/2,(height-side)/2,side,side,0,0,size as i32,size as i32,Some(pixels.as_ptr().cast()),&info,DIB_RGB_COLORS,SRCCOPY);
                    }
                }else{
                    let label=if state.is_some_and(|s|s.failed){"Aperçu indisponible"}else{"Chargement de l’aperçu…"};
                    let text:Vec<u16>=label.encode_utf16().collect();
                    let _=SetBkMode(dc,TRANSPARENT);let _=SetTextColor(dc,COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
                    let _=TextOutW(dc,8,8,&text);
                }
            }
            let _=EndPaint(hwnd,&ps);
            LRESULT(0)
        },
        _=>wm::DefWindowProcW(hwnd,msg,wp,lp)
    }
}
#[derive(Default)]
struct State{stream:Option<IStream>,parent:HWND,rect:RECT,child:HWND,child_data:isize}
impl State{
    fn destroy_child(&mut self){
        let child=std::mem::take(&mut self.child);let data=std::mem::take(&mut self.child_data);
        if !child.is_invalid(){
            unsafe{
                // Host can destroy a child before calling Unload. Check the
                // class data before touching the window; avoid stale HWND reuse.
                if wm::IsWindow(child).as_bool()&&data!=0&&wm::GetWindowLongPtrW(child,wm::GWLP_USERDATA)==data{
                    let _=wm::DestroyWindow(child);
                }
            }
        }
    }
    fn resize(&self)->Result<()>{
        if self.child.is_invalid(){return Ok(());}
        let (w,h)=dimensions(self.rect);
        unsafe{wm::SetWindowPos(self.child,HWND::default(),self.rect.left,self.rect.top,w,h,wm::SWP_NOZORDER|wm::SWP_NOACTIVATE)}
    }
}
impl Drop for State{fn drop(&mut self){self.destroy_child();}}
#[implement(IInitializeWithStream,IPreviewHandler)]
pub(super) struct Preview{state:RefCell<State>}
impl Preview{pub(super) fn new()->Self{Self{state:RefCell::new(State::default())}}}
impl IInitializeWithStream_Impl for Preview_Impl{
    fn Initialize(&self,stream:Option<&IStream>,_mode:u32)->Result<()>{
        let mut state=self.state.try_borrow_mut().map_err(|_|fail())?;
        if state.stream.is_some(){return Err(Error::from_hresult(E_UNEXPECTED));}
        state.stream=Some(stream.ok_or_else(||Error::from_hresult(E_POINTER))?.clone());
        Ok(())
    }
}
impl IPreviewHandler_Impl for Preview_Impl{
    fn SetWindow(&self,hwnd:HWND,rect:*const RECT)->Result<()>{
        if hwnd.is_invalid()||rect.is_null(){return Err(Error::from_hresult(E_POINTER));}
        let mut state=self.state.try_borrow_mut().map_err(|_|fail())?;
        if !state.child.is_invalid()&&state.parent!=hwnd{
            unsafe{wm::SetParent(state.child,hwnd)?;}
        }
        state.parent=hwnd;state.rect=unsafe{*rect};state.resize()
    }
    fn SetRect(&self,rect:*const RECT)->Result<()>{
        if rect.is_null(){return Err(Error::from_hresult(E_POINTER));}
        let mut state=self.state.try_borrow_mut().map_err(|_|fail())?;
        state.rect=unsafe{*rect};state.resize()
    }
    fn DoPreview(&self)->Result<()>{
        let (stream,parent,rect)={
            let mut state=self.state.try_borrow_mut().map_err(|_|fail())?;
            if state.parent.is_invalid(){return Err(fail());}
            let stream=state.stream.clone().ok_or_else(fail)?;
            state.destroy_child();(stream,state.parent,state.rect)
        };
        let permit=Permit::take()?;
        let deadline=Instant::now()+TIMEOUT;
        // IStream is apartment-bound. Reading can block in the external
        // provider; only rendering/child-process transport is asynchronous.
        let bytes=read_stream(&stream,deadline)?;
        let instance=class()?;
        let (w,h)=dimensions(rect);
        let hwnd=unsafe{wm::CreateWindowExW(wm::WINDOW_EX_STYLE(0),w!("Novalab.NovaViewer.Preview.Static.1"),w!("NovaViewer"),wm::WS_CHILD|wm::WS_VISIBLE|wm::WS_CLIPSIBLINGS|wm::WS_TABSTOP,
            rect.left,rect.top,w,h,parent,wm::HMENU::default(),instance,None)?};
        let cancel=Arc::new(AtomicBool::new(false));let token=cancel.clone();
        let (tx,rx)=mpsc::sync_channel(1);
        let size=MAX_SIZE;
        let paint=Box::new(PaintState{receiver:Some(rx),cancel,pixels:None,failed:false,size});
        let data=Box::into_raw(paint) as isize;
        unsafe{wm::SetWindowLongPtrW(hwnd,wm::GWLP_USERDATA,data);}
        // This custom class has its own user-data slot; start a short-lived
        // polling timer only while one bounded result is outstanding.
        if unsafe{wm::SetTimer(hwnd,TIMER,50,None)}==0{
            unsafe{let _=wm::DestroyWindow(hwnd);}return Err(fail());
        }
        if std::thread::Builder::new().name("nova-preview-render".into()).spawn(move||{
            let _permit=permit;
            let result=run_worker(bytes,size,deadline,Some(&token));
            let _=tx.send(result);
        }).is_err(){unsafe{let _=wm::DestroyWindow(hwnd);}return Err(fail());}
        let mut state=match self.state.try_borrow_mut(){Ok(state)=>state,Err(_)=>{unsafe{let _=wm::DestroyWindow(hwnd);}return Err(fail());}};
        state.child=hwnd;state.child_data=data;
        Ok(())
    }
    fn Unload(&self)->Result<()>{
        let mut state=self.state.try_borrow_mut().map_err(|_|fail())?;
        state.destroy_child();state.stream=None;Ok(())
    }
    fn SetFocus(&self)->Result<()>{
        let child=self.state.try_borrow().map_err(|_|fail())?.child;
        if child.is_invalid(){return Err(fail());}
        // SetFocus returns the previous focus, which may legitimately be NULL.
        unsafe{let _=SetFocus(child);}
        Ok(())
    }
    fn QueryFocus(&self)->Result<HWND>{Ok(unsafe{GetFocus()})}
    fn TranslateAccelerator(&self,_msg:*const MSG)->Result<()>{
        // S_FALSE lets the shell host handle all keys. No captured shortcuts.
        Err(Error::from_hresult(S_FALSE))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use windows::core::Interface;
    #[test]fn preview_stream_init_and_unload(){
        let handler:IPreviewHandler=Preview::new().into();
        let init:IInitializeWithStream=handler.cast().unwrap();
        let stream=unsafe{windows::Win32::UI::Shell::SHCreateMemStream(Some(b"v 0 0 0\n"))}.unwrap();
        unsafe{init.Initialize(&stream,0).unwrap();assert!(init.Initialize(&stream,0).is_err());handler.Unload().unwrap();init.Initialize(&stream,0).unwrap();}
    }
    #[test]fn rectangle_sizes_are_nonnegative(){
        assert_eq!(dimensions(RECT{left:10,top:20,right:410,bottom:320}),(400,300));
        assert_eq!(dimensions(RECT{left:9,top:9,right:0,bottom:0}),(0,0));
    }
}
