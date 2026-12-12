//! Native, read-only local media frames for NovaViewer. No database or browser.
//! Reuse bounded photo decoding and Windows PDF rendering; no new dependencies.
use std::{io::Read,path::{Path,PathBuf},sync::Arc};
use iced::widget::image::Handle;
use sha2::{Digest,Sha256};
use crate::integrations::file_preview;

pub(crate) const MAX_PHOTOS:usize=64;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(crate) enum Kind{Photo,Pdf}
pub(crate) fn kind(path:&Path)->Option<Kind>{
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str(){
        "png"|"jpg"|"jpeg"=>Some(Kind::Photo),
        "pdf"=>Some(Kind::Pdf),
        _=>None,
    }
}
#[derive(Debug,Clone)]
pub(crate) struct Request{
    pub paths:Arc<Vec<PathBuf>>,
    pub index:usize,
    pub kind:Kind,
    pub page:u32,
    pub turns:u8,
    pub mirror:bool,
}
impl Request{
    pub fn new(paths:Vec<PathBuf>)->Result<Self,String>{
        let kind=paths.first().and_then(|p|kind(p)).ok_or("Format non pris en charge.")?;
        if paths.len()>MAX_PHOTOS||paths.iter().any(|p|self::kind(p)!=Some(kind))||
            (kind==Kind::Pdf&&paths.len()!=1){
            return Err("Sélectionnez un seul PDF ou jusqu’à 64 photos PNG/JPEG, sans mélanger les formats de visionneuse.".into());
        }
        Ok(Self{paths:Arc::new(paths),index:0,kind,page:0,turns:0,mirror:false})
    }
    pub fn path(&self)->&Path{&self.paths[self.index]}
    pub fn moved(&self,delta:i32,pages:u32)->Option<Self>{
        let mut next=self.clone();
        match self.kind{
            Kind::Photo=>{
                let i=(self.index as i64+i64::from(delta)).clamp(0,self.paths.len() as i64-1) as usize;
                if i==self.index{return None;}
                next.index=i;next.turns=0;next.mirror=false;
            },
            Kind::Pdf=>{
                if pages==0{return None;}
                let p=(i64::from(self.page)+i64::from(delta)).clamp(0,i64::from(pages-1)) as u32;
                if p==self.page{return None;}
                next.page=p;
            },
        }
        Some(next)
    }
}
#[derive(Debug,Clone)]
pub(crate) struct Frame{
    pub bitmap:Handle,
    pub detail:String,
    pub pages:u32,
    pub page:u32,
}
fn read_photo(path:&Path)->Result<file_preview::Thumbnail,String>{
    let file=std::fs::File::open(path).map_err(|e|format!("Lecture de la photo impossible : {e}"))?;
    let meta=file.metadata().map_err(|e|e.to_string())?;
    if !meta.is_file()||meta.len()==0||meta.len()>file_preview::MAX_IMAGE_BYTES as u64{
        return Err("Photo absente ou supérieure à 32 Mio.".into());
    }
    let mut bytes=Vec::new();
    file.take(file_preview::MAX_IMAGE_BYTES as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len() as u64!=meta.len(){return Err("La taille de la photo a changé pendant la lecture.".into());}
    let ext=path.extension().and_then(|e|e.to_str()).unwrap_or("");
    let digest:[u8;32]=Sha256::digest(&bytes).into();
    file_preview::full_image(ext,&bytes,digest).map_err(|e|format!("Aperçu photo indisponible : {e:?}. PNG/JPEG, 16 Mpx maximum."))
}
pub(crate) fn render(request:&Request)->Result<Frame,String>{
    match request.kind{
        Kind::Photo=>{
            let p=read_photo(request.path())?;
            let orientation=p.orientation;
            let source=image::RgbaImage::from_raw(p.width,p.height,p.rgba).ok_or("Dimensions de photo invalides.")?;
            let mut pixels=match request.turns%4{
                1=>image::imageops::rotate90(&source),2=>image::imageops::rotate180(&source),
                3=>image::imageops::rotate270(&source),_=>source,
            };
            if request.mirror{image::imageops::flip_horizontal_in_place(&mut pixels);}
            let (width,height)=pixels.dimensions();
            let orientation_note=if matches!(orientation,crate::integrations::photo_metadata::OrientationEvidence::Unknown){" · Orientation à vérifier"}else{""};
            Ok(Frame{bitmap:Handle::from_rgba(width,height,pixels.into_raw()),detail:format!("{width} × {height} px · Couleurs indicatives{orientation_note}"),pages:1,page:0})
        },
        Kind::Pdf=>{
            let p=crate::pdf_viewer::render(request.path(),request.page)?;
            Ok(Frame{bitmap:Handle::from_bytes(p.png),detail:format!("Page {} / {} · PDF en lecture seule",p.page+1,p.count),pages:p.count,page:p.page})
        },
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn dispatch_and_selection_are_bounded(){
        assert_eq!(kind(Path::new("Photo.JPG")),Some(Kind::Photo));
        assert_eq!(kind(Path::new("Case.pdf")),Some(Kind::Pdf));
        assert_eq!(kind(Path::new("scan.dcm")),None);
        assert!(Request::new(vec![]).is_err());
        assert!(Request::new(vec!["a.png".into(),"b.stl".into()]).is_err());
        assert!(Request::new(vec!["a.pdf".into(),"b.pdf".into()]).is_err());
        assert!(Request::new(vec!["a.jpg".into();MAX_PHOTOS+1]).is_err());
    }
    #[test]fn navigation_stays_inside_selection_and_resets_photo_transforms(){
        let mut r=Request::new(vec!["a.png".into(),"b.jpeg".into()]).unwrap();
        assert!(r.moved(-1,1).is_none());
        r.turns=2;r.mirror=true;
        let r=r.moved(1,1).unwrap();
        assert_eq!(r.index,1);assert_eq!(r.turns,0);assert!(!r.mirror);
        assert!(r.moved(1,1).is_none());
        let pdf=Request::new(vec!["a.pdf".into()]).unwrap();
        assert_eq!(pdf.moved(99,3).unwrap().page,2);
        assert!(pdf.moved(-1,3).is_none());
    }
}
