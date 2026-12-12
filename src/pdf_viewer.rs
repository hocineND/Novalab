//! One-page native Windows PDF preview. The UI never retains WinRT objects.
use std::path::{Path,PathBuf};
use std::sync::atomic::{AtomicU64,Ordering};
use iced::widget::{image,pane_grid};

#[derive(Debug,Clone)]
pub(crate) struct Rendered{pub page:u32,pub count:u32,pub width:f32,pub height:f32,pub png:Vec<u8>}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum PrintFormat{Ticket,A4,Barcode}
impl PrintFormat{
    pub(crate) const ALL:[Self;3]=[Self::Ticket,Self::A4,Self::Barcode];
    pub(crate) fn key(self)->&'static str{match self{Self::Ticket=>"ticket",Self::A4=>"a4",Self::Barcode=>"barcode"}}
    pub(crate) fn label(self)->&'static str{match self{Self::Ticket=>"Fiche navette individuelle (rouleau)",Self::A4=>"Fiche navette — A4",Self::Barcode=>"Étiquette code-barres"}}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum Fit{Page,Width,Zoom}
pub(crate) struct Viewer{
    pub path:PathBuf,pub layout:pane_grid::State<bool>,pub expanded:bool,
    pub page:u32,pub count:u32,pub fit:Fit,pub zoom:u32,pub actual_size:bool,
    pub width:f32,pub height:f32,pub bitmap:Option<image::Handle>,
    pub pending:bool,pub token:u64,pub status:String,pub io_status:String,pub error:bool,
}
pub(crate) fn next_token()->u64{static NEXT:AtomicU64=AtomicU64::new(1);NEXT.fetch_add(1,Ordering::Relaxed)}
pub(crate) fn document_format(path:&Path)->&'static str{
    let name=path.file_name().and_then(|v|v.to_str()).unwrap_or("").to_lowercase();
    if name.starts_with("etiquette-"){"barcode"}else if name.starts_with("ticket-"){"ticket"}else if name.starts_with("fiche-navette-"){"a4"}else{"document"}
}
pub(crate) fn is_label(path:&Path)->bool{
    matches!(document_format(path),"barcode"|"ticket"|"a4")
}
impl Viewer{
    pub fn new(path:PathBuf)->Self{
        let (mut layout,left)=pane_grid::State::new(false);
        if let Some((_,split))=layout.split(pane_grid::Axis::Vertical,left,true){layout.resize(split,0.57);}
        let actual_size=is_label(&path);
        Self{path,layout,expanded:false,page:0,count:0,fit:Fit::Page,zoom:100,actual_size,width:0.0,height:0.0,bitmap:None,pending:true,token:next_token(),status:"Chargement du PDF…".into(),io_status:String::new(),error:false}
    }
    pub fn replace(&mut self,path:PathBuf){
        self.path=path;self.page=0;self.count=0;self.io_status.clear();self.actual_size=is_label(&self.path);self.fit=Fit::Page;self.zoom=100;self.request();
    }
    pub fn request(&mut self){self.pending=true;self.token=next_token();self.bitmap=None;self.error=false;self.status="Chargement de la page…".into();}
    pub fn accept(&mut self,result:Result<Rendered,String>){
        match result{
            Ok(p)=>{self.page=p.page;self.count=p.count;self.width=p.width;self.height=p.height;self.bitmap=Some(image::Handle::from_bytes(p.png));self.status.clear();self.error=false;},
            Err(e)=>{self.bitmap=None;self.status=e;self.error=true;}
        }
    }
    pub fn page_delta(&mut self,delta:i32){if self.count==0{return;}let next=(i64::from(self.page)+i64::from(delta)).clamp(0,i64::from(self.count-1)) as u32;if next!=self.page{self.page=next;self.request();}}
    pub fn zoom_delta(&mut self,delta:i32){let z=(i64::from(self.zoom)+i64::from(delta)).clamp(25,300) as u32;self.zoom=z;self.fit=Fit::Zoom;}
}

#[cfg(windows)]
mod native{
    use super::*;
    use windows::{core::{HSTRING,PCWSTR},Data::Pdf::{PdfDocument,PdfPage,PdfPageRenderOptions},Storage::{StorageFile,Streams::{InMemoryRandomAccessStream,DataReader,DataWriter}},Graphics::Imaging::{BitmapEncoder,BitmapDecoder,BitmapTransform,BitmapPixelFormat,BitmapAlphaMode,ExifOrientationMode,ColorManagementMode},Win32::{System::WinRT::{RoInitialize,RoUninitialize,RO_INIT_MULTITHREADED,RO_INIT_SINGLETHREADED},Foundation::{GlobalFree,HWND},Graphics::Gdi::*,Storage::Xps::*,UI::{Controls::Dialogs::*,Shell::ShellExecuteW,WindowsAndMessaging::{SW_SHOWNORMAL,GetForegroundWindow,GetWindowThreadProcessId}}}};
    use std::os::windows::ffi::OsStrExt;
    struct Apartment;
    impl Apartment{fn enter()->windows::core::Result<Self>{unsafe{RoInitialize(RO_INIT_MULTITHREADED)?;}Ok(Self)}fn shell()->windows::core::Result<Self>{unsafe{RoInitialize(RO_INIT_SINGLETHREADED)?;}Ok(Self)}}
    impl Drop for Apartment{fn drop(&mut self){unsafe{RoUninitialize();}}}
    fn checked_file(path:&Path)->Result<PathBuf,String>{
        let p=std::fs::canonicalize(path).map_err(|e|e.to_string())?;
        let m=std::fs::metadata(&p).map_err(|e|e.to_string())?;
        if !m.is_file()||m.len()>128*1024*1024{return Err("PDF absent ou supérieur à 128 Mio.".into());}
        // StorageFile requires a normal absolute DOS or UNC path, not a verbatim prefix.
        let raw=p.as_os_str().to_string_lossy();
        let normal=if let Some(rest)=raw.strip_prefix(r"\\?\UNC\"){PathBuf::from(format!(r"\\{rest}"))}else if let Some(rest)=raw.strip_prefix(r"\\?\"){PathBuf::from(rest)}else{p.clone()};
        Ok(normal)
    }
    fn document(path:&Path)->Result<PdfDocument,String>{
        let path=checked_file(path)?;
        let file=StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str())).and_then(|op|op.get()).map_err(|e|format!("Fichier PDF inaccessible : {e}"))?;
        PdfDocument::LoadFromFileAsync(&file).and_then(|op|op.get()).map_err(|e|format!("PDF illisible ou protégé : {e}"))
    }
    fn dims(page:&PdfPage)->Result<(f32,f32),String>{
        let size=page.Size().map_err(|e|e.to_string())?;
        if !size.Width.is_finite()||!size.Height.is_finite()||size.Width<=0.0||size.Height<=0.0||size.Width>30000.0||size.Height>30000.0{return Err("Dimensions PDF non prises en charge.".into());}
        Ok((size.Width,size.Height))
    }
    fn render_stream(page:&PdfPage,w:u32,h:u32)->windows::core::Result<InMemoryRandomAccessStream>{
        let stream=InMemoryRandomAccessStream::new()?;
        let options=PdfPageRenderOptions::new()?;
        options.SetDestinationWidth(w.max(1))?;
        options.SetDestinationHeight(h.max(1))?;
        options.SetBitmapEncoderId(BitmapEncoder::PngEncoderId()?)?;
        page.RenderWithOptionsToStreamAsync(&stream,&options)?.get()?;
        stream.Seek(0)?;
        Ok(stream)
    }
    pub(super) fn render(path:&Path,index:u32)->Result<Rendered,String>{
        let _apartment=Apartment::enter().map_err(|e|e.to_string())?;
        let doc=document(path)?;
        render_document(&doc,index)
    }
    // Render exact verified managed bytes, without a temporary patient file.
    pub(super) fn render_bytes(bytes:&[u8],index:u32)->Result<Rendered,String>{
        let _apartment=Apartment::enter().map_err(|e|e.to_string())?;
        let stream=InMemoryRandomAccessStream::new().map_err(|e|e.to_string())?;
        let output=stream.GetOutputStreamAt(0).map_err(|e|e.to_string())?;
        let writer=DataWriter::CreateDataWriter(&output).map_err(|e|e.to_string())?;
        writer.WriteBytes(bytes).map_err(|e|e.to_string())?;
        let count=writer.StoreAsync().and_then(|op|op.get()).map_err(|e|e.to_string())?;
        if count as usize!=bytes.len(){return Err("Flux PDF incomplet.".into());}
        if !writer.FlushAsync().and_then(|op|op.get()).map_err(|e|e.to_string())?{return Err("Flux PDF indisponible.".into());}
        let _=writer.DetachStream().map_err(|e|e.to_string())?;
        stream.Seek(0).map_err(|e|e.to_string())?;
        let doc=PdfDocument::LoadFromStreamAsync(&stream).and_then(|op|op.get()).map_err(|_|"PDF illisible ou protégé.".to_string())?;
        render_document(&doc,index)
    }
    fn render_document(doc:&PdfDocument,index:u32)->Result<Rendered,String>{
        let count=doc.PageCount().map_err(|e|e.to_string())?;
        if count==0{return Err("PDF vide.".into());}
        let index=index.min(count-1);let page=doc.GetPage(index).map_err(|e|e.to_string())?;
        let (width,height)=dims(&page)?;
        let scale=(2400.0f32/width.max(height)).min(3.0).max(0.01);
        let stream=render_stream(&page,(width*scale).round().max(1.0) as u32,(height*scale).round().max(1.0) as u32).map_err(|e|format!("Rendu PDF impossible : {e}"))?;
        let len=stream.Size().map_err(|e|e.to_string())?;
        if len==0||len>40*1024*1024{return Err("Aperçu PDF trop volumineux.".into());}
        let input=stream.GetInputStreamAt(0).map_err(|e|e.to_string())?;
        let reader=DataReader::CreateDataReader(&input).map_err(|e|e.to_string())?;
        if u64::from(reader.LoadAsync(len as u32).and_then(|op|op.get()).map_err(|e|e.to_string())?)!=len{return Err("Aperçu incomplet.".into());}
        let mut png=vec![0u8;len as usize];reader.ReadBytes(&mut png).map_err(|e|e.to_string())?;
        let _=page.Close();
        Ok(Rendered{page:index,count,width,height,png})
    }
    fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
    pub(super) fn open(path:&Path)->Result<String,String>{
        let _apartment=Apartment::shell().map_err(|e|e.to_string())?;
        let path=checked_file(path)?;let file=wide(&path);let verb:Vec<u16>="open".encode_utf16().chain(Some(0)).collect();
        let result=unsafe{ShellExecuteW(HWND::default(),PCWSTR(verb.as_ptr()),PCWSTR(file.as_ptr()),PCWSTR::null(),PCWSTR::null(),SW_SHOWNORMAL)};
        if result.0 as isize<=32{return Err("Aucune application PDF par défaut disponible.".into());}
        Ok("PDF ouvert dans l’application par défaut.".into())
    }
    struct Printer{dc:HDC}
    impl Drop for Printer{fn drop(&mut self){unsafe{let _=DeleteDC(self.dc);}}}
    pub(super) fn print(path:&Path,actual:bool,named:Option<(&str,u16)>,preferences:Option<&Path>)->Result<String,String>{
        let _apartment=Apartment::enter().map_err(|e|e.to_string())?;
        let doc=document(path)?;let count=doc.PageCount().map_err(|e|e.to_string())?;
        if count==0||count>500{return Err("Impression limitée à 500 pages par document.".into());}
        let dc=if let Some((name,_))=named{
            let device:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();
            unsafe{CreateDCW(PCWSTR::null(),PCWSTR(device.as_ptr()),PCWSTR::null(),None)}
        }else{
        let owner=unsafe{let window=GetForegroundWindow();let mut pid=0u32;GetWindowThreadProcessId(window,Some(&mut pid));if pid==std::process::id(){window}else{HWND::default()}};
        let mut dlg=PRINTDLGW{hwndOwner:owner,lStructSize:std::mem::size_of::<PRINTDLGW>() as u32,
            Flags:PD_RETURNDC|PD_NOSELECTION|PD_NOPAGENUMS|PD_USEDEVMODECOPIESANDCOLLATE|PD_DISABLEPRINTTOFILE|PD_HIDEPRINTTOFILE,nCopies:1,nMinPage:1,nMaxPage:count as u16,..Default::default()};
        // Driver settings are owned by Windows. Store the selected printer name
        // and paper geometry for diagnostics; always reopen the native dialog.
        let accepted=unsafe{PrintDlgW(&mut dlg).as_bool()};
        let dialog_error=if accepted{0}else{unsafe{CommDlgExtendedError().0}};
        unsafe{if !dlg.hDevMode.0.is_null(){let _=GlobalFree(dlg.hDevMode);}if !dlg.hDevNames.0.is_null(){let _=GlobalFree(dlg.hDevNames);}}
        if !accepted{if !dlg.hDC.0.is_null(){unsafe{let _=DeleteDC(dlg.hDC);}}return if dialog_error==0{Ok("Impression annulée.".into())}else{Err(format!("Dialogue d’impression : erreur {dialog_error}."))};}
        dlg.hDC};
        if dc.0.is_null(){return Err("Imprimante indisponible.".into());}
        let printer=Printer{dc};let dc=printer.dc;
        let (dpi_x,dpi_y,area_w,area_h,off_x,off_y,physical_w,physical_h)=unsafe{(GetDeviceCaps(dc,LOGPIXELSX),GetDeviceCaps(dc,LOGPIXELSY),GetDeviceCaps(dc,HORZRES),GetDeviceCaps(dc,VERTRES),GetDeviceCaps(dc,PHYSICALOFFSETX),GetDeviceCaps(dc,PHYSICALOFFSETY),GetDeviceCaps(dc,PHYSICALWIDTH),GetDeviceCaps(dc,PHYSICALHEIGHT))};
        if dpi_x<=0||dpi_y<=0||area_w<=0||area_h<=0{return Err("Dimensions de l’imprimante indisponibles.".into());}
        if let Some(file)=preferences{
            let value=serde_json::json!({"width_mm":f64::from(physical_w)*25.4/f64::from(dpi_x),"height_mm":f64::from(physical_h)*25.4/f64::from(dpi_y),"dpi_x":dpi_x,"dpi_y":dpi_y});
            let _=std::fs::write(file,value.to_string());
        }
        if let Some((_,width))=named{
            let physical_mm=f64::from(physical_w)*25.4/f64::from(dpi_x);
            if (physical_mm-f64::from(width)).abs()>3.0{return Err(format!("Format du pilote : {physical_mm:.0} mm. Configurez le rouleau {width} mm dans Windows."));}
        }
        // Preflight all page sizes before starting the job. At 100%, keep the
        // physical PDF coordinates; printer hardware margins may clip the edges.
        let mut sizes=Vec::new();
        for index in 0..count{let page=doc.GetPage(index).map_err(|e|e.to_string())?;let (w,h)=dims(&page)?;let _=page.Close();
            let desired_w=w as f64*f64::from(dpi_x)/96.0;let desired_h=h as f64*f64::from(dpi_y)/96.0;
            if actual&&(desired_w>f64::from(physical_w)+f64::from(dpi_x)/25.4*2.0||desired_h>f64::from(physical_h)+f64::from(dpi_y)/25.4*2.0){return Err("Papier trop petit pour une impression à 100 %. Choisissez le format de papier correct.".into());}
            if named.is_some()&&(desired_h>f64::from(physical_h)||off_x>dpi_x*5/25||off_y>dpi_y*4/25||physical_w-area_w-off_x>dpi_x*5/25){return Err("Marges ou longueur du rouleau incompatibles. Ajustez le format du pilote Windows.".into());}
            let scale=if actual{1.0}else{(f64::from(area_w)/desired_w).min(f64::from(area_h)/desired_h).min(1.0)};
            let dw=(desired_w*scale).round().max(1.0) as i32;let dh=(desired_h*scale).round().max(1.0) as i32;
            let (x,y)=if actual{(-off_x,-off_y)}else{((area_w-dw)/2,(area_h-dh)/2)};
            sizes.push((w,h,x,y,dw,dh));
        }
        let name=wide(Path::new(path.file_name().unwrap_or_else(||std::ffi::OsStr::new("Novalab.pdf"))));
        let info=DOCINFOW{cbSize:std::mem::size_of::<DOCINFOW>() as i32,lpszDocName:PCWSTR(name.as_ptr()),..Default::default()};
        if unsafe{StartDocW(dc,&info)}<=0{return Err("Impossible de démarrer l’impression.".into());}
        let result=(||->Result<(),String>{
            for (index,(w,h,x,y,dw,dh)) in sizes.into_iter().enumerate(){
                let page=doc.GetPage(index as u32).map_err(|e|e.to_string())?;
                // Up to printer resolution or 600 dpi, bounded memory; preserve physical size.
                let scale=((dpi_x.max(dpi_y) as f32).min(600.0)/96.0).min(4200.0/w.max(h));
                let stream=render_stream(&page,(w*scale).round().max(1.0) as u32,(h*scale).round().max(1.0) as u32).map_err(|e|e.to_string())?;
                let decoder=BitmapDecoder::CreateAsync(&stream).and_then(|op|op.get()).map_err(|e|e.to_string())?;
                let sw=decoder.PixelWidth().map_err(|e|e.to_string())?;let sh=decoder.PixelHeight().map_err(|e|e.to_string())?;
                if sw==0||sh==0||u64::from(sw)*u64::from(sh)>20_000_000{return Err("Page trop volumineuse pour l’impression.".into());}
                let transform=BitmapTransform::new().map_err(|e|e.to_string())?;
                let provider=decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Bgra8,BitmapAlphaMode::Ignore,&transform,ExifOrientationMode::IgnoreExifOrientation,ColorManagementMode::DoNotColorManage).and_then(|op|op.get()).map_err(|e|e.to_string())?;
                let pixels=provider.DetachPixelData().map_err(|e|e.to_string())?;
                if pixels.len()!=sw as usize*sh as usize*4{return Err("Image d’impression invalide.".into());}
                let bmi=BITMAPINFO{bmiHeader:BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:sw as i32,biHeight:-(sh as i32),biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,..Default::default()},..Default::default()};
                if unsafe{StartPage(dc)}<=0{return Err("Impossible de démarrer une page.".into());}
                let lines=unsafe{StretchDIBits(dc,x,y,dw,dh,0,0,sw as i32,sh as i32,Some(pixels.as_ptr().cast()),&bmi,DIB_RGB_COLORS,SRCCOPY)};
                if lines==0||lines==-1||unsafe{EndPage(dc)}<=0{return Err("Échec de l’envoi de la page à l’imprimante.".into());}
                let _=page.Close();
            }
            if unsafe{EndDoc(dc)}<=0{return Err("Impossible de terminer l’impression.".into());}
            Ok(())
        })();
        if result.is_err(){unsafe{AbortDoc(dc);}}
        result?;
        Ok(format!("{count} page(s) transmise(s) au spouleur Windows. Vérifiez la file pour le résultat final."))
    }
}
fn preference_file(db:&Path)->Option<PathBuf>{Some(db.parent()?.parent()?.join("print-preferences.json"))}
pub(crate) fn saved_actual(db:&Path,path:&Path)->bool{
    preference_file(db).and_then(|p|std::fs::read_to_string(p).ok()).and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|v|v[document_format(path)].as_bool()).unwrap_or_else(||is_label(path))
}
pub(crate) fn save_actual(db:&Path,path:&Path,actual:bool)->Result<(),String>{
    let file=preference_file(db).ok_or("Dossier local indisponible.")?;
    let mut v=std::fs::read_to_string(&file).ok().and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok()).filter(|v|v.is_object()).unwrap_or_else(||serde_json::json!({}));
    v[document_format(path)]=serde_json::Value::Bool(actual);
    std::fs::write(file,v.to_string()).map_err(|e|e.to_string())
}
pub(crate) fn render(path:&Path,page:u32)->Result<Rendered,String>{
    #[cfg(windows)]{native::render(path,page)}
    #[cfg(not(windows))]{let _=(path,page);Err("Aperçu PDF disponible sous Windows.".into())}
}
pub(crate) const MAX_PDF_BYTES:u64=128*1024*1024;
pub(crate) fn render_verified_bytes(bytes:&[u8],page:u32)->Result<Rendered,String>{
    if bytes.len() as u64>MAX_PDF_BYTES||!bytes.starts_with(b"%PDF-"){
        return Err("PDF non reconnu ou supérieur à 128 Mio.".into());
    }
    #[cfg(windows)]{native::render_bytes(bytes,page)}
    #[cfg(not(windows))]{let _=page;Err("Aperçu PDF disponible sous Windows.".into())}
}
pub(crate) fn print(path:&Path,actual:bool,db:Option<&Path>)->Result<String,String>{
    #[cfg(windows)]{
        // Reuse the same executable as an isolated print worker. A defective
        // native printer driver cannot crash the main application's process.
        let exe=std::env::current_exe().map_err(|e|e.to_string())?;
        let mut command=std::process::Command::new(exe);
        command.arg("--novalab-native-print").arg(path).arg(if actual{"actual"}else{"fit"});
        if let Some(dir)=db.and_then(|p|p.parent()).and_then(|p|p.parent()){command.arg(dir.join(format!("print-paper-{}.json",document_format(path))));}
        let output=command.output().map_err(|e|format!("Processus d’impression indisponible : {e}"))?;
        let status=String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if output.status.success(){if status.is_empty(){Err("Résultat d’impression inconnu ; vérifiez la file Windows avant de réimprimer.".into())}else{Ok(status)}}
        else{Err(if status.is_empty(){"Le processus d’impression a échoué. Vérifiez le pilote et la file Windows avant de réimprimer.".into()}else{status})}
    }
    #[cfg(not(windows))]{let _=(path,actual,db);Err("Impression disponible sous Windows.".into())}
}
/// Entry point before Iced or the database is initialized.
pub(crate) fn print_worker_entry()->Option<i32>{
    let mut args=std::env::args_os().skip(1);
    if args.next()?.to_str()!=Some("--novalab-native-print"){return None;}
    let result=(||->Result<String,String>{
        let path=PathBuf::from(args.next().ok_or("PDF absent.")?);
        let actual=match args.next().as_deref().and_then(std::ffi::OsStr::to_str){Some("actual")=>true,Some("fit")=>false,_=>return Err("Mode d’impression invalide.".into())};
        let preferences=args.next().map(PathBuf::from);
        if args.next().is_some(){return Err("Paramètres d’impression invalides.".into());}
        if preferences.as_ref().is_some_and(|p|p.file_name().and_then(|n|n.to_str())!=Some(format!("print-paper-{}.json",document_format(&path)).as_str())){return Err("Fichier de préférences invalide.".into());}
        #[cfg(windows)]{native::print(&path,actual,None,preferences.as_deref())}
        #[cfg(not(windows))]{let _=(path,actual,preferences);Err("Impression disponible sous Windows.".into())}
    })();
    Some(match result{Ok(s)=>{println!("{s}");0},Err(e)=>{println!("{e}");1}})
}
pub(crate) fn print_thermal(path:&Path,printer:&str,width:u16)->Result<String,String>{
    #[cfg(windows)]{native::print(path,true,Some((printer,width)),None)}
    #[cfg(not(windows))]{let _=(path,printer,width);Err("Impression thermique disponible sous Windows.".into())}
}
pub(crate) fn open(path:&Path)->Result<String,String>{
    #[cfg(windows)]{native::open(path)}
    #[cfg(not(windows))]{let _=path;Err("Windows requis.".into())}
}
pub(crate) fn save_copy(path:&Path,share:bool)->Result<String,String>{
    let name=path.file_name().and_then(|s|s.to_str()).unwrap_or("Novalab.pdf");
    let Some(mut target)=rfd::FileDialog::new().add_filter("PDF",&["pdf"]).set_file_name(name).save_file() else{return Ok("Export annulé.".into());};
    if !target.extension().is_some_and(|e|e.eq_ignore_ascii_case("pdf")){target.set_extension("pdf");if target.exists(){return Err("Le fichier PDF existe déjà ; choisissez son nom complet pour confirmer le remplacement.".into());}}
    if std::fs::canonicalize(&target).ok().zip(std::fs::canonicalize(path).ok()).is_some_and(|(a,b)|a==b){return Ok("Le PDF est déjà à cet emplacement.".into());}
    std::fs::copy(path,&target).map_err(|e|format!("Copie impossible : {e}"))?;
    if share{
        #[cfg(windows)]{std::process::Command::new("explorer.exe").arg(format!("/select,{}",target.display())).spawn().map_err(|e|format!("Copie enregistrée, Explorateur indisponible : {e}"))?;}
    }
    Ok(format!("Copie PDF enregistrée : {}",target.display()))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn navigation_and_zoom_are_bounded(){
        let mut v=Viewer::new(PathBuf::from("Etiquette-12-0.pdf"));assert!(v.actual_size);
        v.count=3;v.page_delta(-1);assert_eq!(v.page,0);v.page_delta(10);assert_eq!(v.page,2);
        v.zoom_delta(1000);assert_eq!(v.zoom,300);v.zoom_delta(-1000);assert_eq!(v.zoom,25);
        v.replace(PathBuf::from("Facture-1.pdf"));assert!(!v.actual_size);assert_eq!(v.page,0);assert!(v.pending);
    }
}
