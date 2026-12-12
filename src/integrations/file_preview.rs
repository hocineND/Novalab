//! On-demand metadata and bounded local JPEG/PNG thumbnails.
//! Caller must authorize the selected asset before reading bytes and displaying
//! derived pixels; no file IO, persistence, network, or global thumbnail cache.
use super::{file_recognition as recognition,photo_metadata as photo,project_schema};
use recognition::{Format,Confidence,Recognition};
use photo::{Orientation,OrientationEvidence,PhotoFacts};
use sha2::{Digest,Sha256};
use std::io::Cursor;

pub const MAX_IMAGE_BYTES:usize=32*1024*1024;
pub const THUMBNAIL_EDGE:u32=320;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum PreviewState{MetadataOnly,ThumbnailCandidate,NativeCodecPending,NeedsReview}
pub struct Preview{
    pub recognition:Recognition,pub photo:Option<PhotoFacts>,
    pub xml_elements:Option<usize>,pub state:PreviewState,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{InvalidInput,TooLarge,DigestMismatch,Unsupported,Unverified,Dimensions,Orientation,Decode}
/// Prefix may contain up to 256 KiB; XML structural inspection only when the
/// complete document is available within that budget. No values are returned.
pub fn inspect(ext:&str,prefix:&[u8],size:u64)->Result<Preview,Error>{
    if prefix.len()>photo::MAX_PREFIX||prefix.len() as u64>size{return Err(Error::InvalidInput);}
    let r=recognition::inspect(ext,&prefix[..prefix.len().min(recognition::PREFIX_LIMIT)],size).map_err(|_|Error::InvalidInput)?;
    let mut p=Preview{recognition:r,photo:None,xml_elements:None,state:PreviewState::MetadataOnly};
    if matches!(p.recognition.confidence,Confidence::Conflict|Confidence::BlockedExecutable){p.state=PreviewState::NeedsReview;return Ok(p);}
    if !matches!(p.recognition.confidence,Confidence::ConsistentPrefix|Confidence::ContentOnly){return Ok(p);}
    match p.recognition.format{
        Format::Png|Format::Jpeg|Format::Heif=>{
            p.photo=photo::inspect(prefix,size);
            p.state=match p.recognition.format{
                Format::Heif=>PreviewState::NativeCodecPending,
                _ if p.photo.is_some_and(|f|f.dimensions.is_some_and(|d|d.within_preview_budget()&&u64::from(d.width)*u64::from(d.height)<=16_000_000)&&f.orientation!=OrientationEvidence::ConflictOrMalformed&&(p.recognition.format!=Format::Jpeg||f.complete_header))
                    && size<=MAX_IMAGE_BYTES as u64=>PreviewState::ThumbnailCandidate,
                _=>PreviewState::NeedsReview,
            };
        },
        Format::DentalProject|Format::ConstructionInfo if prefix.len() as u64==size=>{
            let hint=if p.recognition.format==Format::DentalProject{project_schema::DocumentHint::DentalProject}else{project_schema::DocumentHint::ConstructionInfo};
            match project_schema::inspect(hint,prefix){
                Ok(x)=>p.xml_elements=Some(x.elements),
                Err(_)=>p.state=PreviewState::NeedsReview,
            }
        },
        _=>(),
    }
    Ok(p)
}
/// Derived raw pixels only, without original EXIF, filenames or device data.
/// Orientation uncertainty and uncalibrated color must remain visible in UI.
pub struct Thumbnail{
    pub width:u32,pub height:u32,pub rgba:Vec<u8>,
    pub orientation:OrientationEvidence,pub color_calibrated:bool,
}
/// Accept immutable bytes for a previously authorized asset revision.
/// Never open paths or invoke a system codec from an imported file.
pub fn thumbnail(ext:&str,bytes:&[u8],expected_digest:[u8;32])->Result<Thumbnail,Error>{
    decode_photo(ext,bytes,expected_digest,Some(THUMBNAIL_EDGE))
}
/// Full-resolution display pixels, subject to the same 32 MiB/16 MP and
/// orientation gates as thumbnails. Never modifies original bytes.
pub(crate) fn full_image(ext:&str,bytes:&[u8],expected_digest:[u8;32])->Result<Thumbnail,Error>{
    decode_photo(ext,bytes,expected_digest,None)
}
fn decode_photo(ext:&str,bytes:&[u8],expected_digest:[u8;32],edge:Option<u32>)->Result<Thumbnail,Error>{
    if bytes.len()>MAX_IMAGE_BYTES{return Err(Error::TooLarge);}
    let actual:[u8;32]=Sha256::digest(bytes).into();
    if actual!=expected_digest||expected_digest==[0;32]{return Err(Error::DigestMismatch);}
    let p=inspect(ext,&bytes[..bytes.len().min(photo::MAX_PREFIX)],bytes.len() as u64)?;
    let format=match p.recognition.format{Format::Png=>image::ImageFormat::Png,Format::Jpeg=>image::ImageFormat::Jpeg,_=>return Err(Error::Unsupported)};
    if p.state!=PreviewState::ThumbnailCandidate{return Err(Error::Unverified);}
    let facts=p.photo.ok_or(Error::Unverified)?;
    let dims=facts.dimensions.ok_or(Error::Dimensions)?;
    if !dims.within_preview_budget(){return Err(Error::Dimensions);}
    // More conservative than the structural metadata budget: limit full decode
    // to 16 MP, then shrink before orientation to avoid a second large buffer.
    if u64::from(dims.width)*u64::from(dims.height)>16_000_000{return Err(Error::Dimensions);}
    if format==image::ImageFormat::Jpeg&&!facts.complete_header{return Err(Error::Unverified);}
    if facts.orientation==OrientationEvidence::ConflictOrMalformed{return Err(Error::Orientation);}
    let mut reader=image::io::Reader::with_format(Cursor::new(bytes),format);
    let mut limits=image::io::Limits::default();
    limits.max_image_width=Some(dims.width);
    limits.max_image_height=Some(dims.height);
    limits.max_alloc=Some(128*1024*1024);
    reader.limits(limits);
    let decoded=reader.decode().map_err(|_|Error::Decode)?;
    if decoded.width()!=dims.width||decoded.height()!=dims.height{return Err(Error::Dimensions);}
    let small=match edge{Some(edge)=>decoded.thumbnail(edge,edge),None=>decoded};
    let small=match facts.orientation{
        OrientationEvidence::Declared(Orientation::MirrorHorizontal)=>small.fliph(),
        OrientationEvidence::Declared(Orientation::Rotate180)=>small.rotate180(),
        OrientationEvidence::Declared(Orientation::MirrorVertical)=>small.flipv(),
        OrientationEvidence::Declared(Orientation::Transpose)=>small.rotate90().fliph(),
        OrientationEvidence::Declared(Orientation::Rotate90)=>small.rotate90(),
        OrientationEvidence::Declared(Orientation::Transverse)=>small.rotate90().flipv(),
        OrientationEvidence::Declared(Orientation::Rotate270)=>small.rotate270(),
        _=>small,
    };
    let rgba=small.to_rgba8();
    Ok(Thumbnail{width:rgba.width(),height:rgba.height(),rgba:rgba.into_raw(),orientation:facts.orientation,color_calibrated:false})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn technical_preview_is_not_a_viewer(){
        let mut b=[0u8;84];b[80]=2;
        let p=inspect("stl",&b,184).unwrap();
        assert_eq!(p.recognition.stl_declared_triangles,Some(2));assert_eq!(p.state,PreviewState::MetadataOnly);
        assert_eq!(inspect("pdf",b"MZ",2).unwrap().state,PreviewState::NeedsReview);
        let x=b"<Fixture><Item/></Fixture>";
        assert_eq!(inspect("dentalProject",x,x.len() as u64).unwrap().xml_elements,Some(2));
    }
    #[test]fn thumbnail_uses_exact_revision_and_bounded_pixels(){
        let image=image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(640,320,image::Rgba([1,2,3,255])));
        let mut data=Cursor::new(Vec::new());
        image.write_to(&mut data,image::ImageOutputFormat::Png).unwrap();
        let data=data.into_inner();let hash:[u8;32]=Sha256::digest(&data).into();
        assert!(matches!(thumbnail("png",&data,[9;32]),Err(Error::DigestMismatch)));
        let t=thumbnail("png",&data,hash).unwrap();
        assert_eq!((t.width,t.height),(320,160));assert_eq!(t.rgba.len(),320*160*4);assert!(!t.color_calibrated);
        let full=full_image("png",&data,hash).unwrap();assert_eq!((full.width,full.height),(640,320));assert_eq!(full.rgba.len(),640*320*4);
        assert!(full_image("png",&data,[9;32]).is_err());
        assert!(thumbnail("jpg",&data,hash).is_err());
    }
}
