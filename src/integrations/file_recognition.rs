//! Bounded format hints and signature evidence, not decoding or clinical classification.
pub const PREFIX_LIMIT:usize=4096;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Format{Stl,Obj,Ply,Dcm,DentalProject,ConstructionInfo,Xml,Blend,Pdf,Png,Jpeg,Heif,Zip,SevenZip,Rar,Raw,Unknown}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Signature{BinaryStlLength,AsciiStlHint,ObjHint,PlyHeader,HpsXmlHint,XmlHint,BlendHeader,PdfHeader,PngHeader,JpegHeader,HeifBrand,ZipHeader,SevenZipHeader,RarHeader,Executable,Unknown}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Confidence{ExtensionOnly,ConsistentPrefix,ContentOnly,Conflict,BlockedExecutable,Unknown}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum FileGlyph{Mesh,Project,Construction,Code,Design,Document,Image,Archive,Raw,Generic,Warning}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Destination{Unclassified,Documents,Photos,Archives}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{InvalidPrefix}
pub struct Recognition{
    pub format:Format,pub signature:Signature,pub confidence:Confidence,
    pub glyph:FileGlyph,pub destination:Destination,pub bytes:u64,
    pub stl_declared_triangles:Option<u32>,
}
pub fn extension(ext:&str)->Format{
    match ext.to_ascii_lowercase().as_str(){
        "stl"=>Format::Stl,"obj"=>Format::Obj,"ply"=>Format::Ply,
        // .dcm may instead be medical DICOM; only HPS content establishes Dcm.
        "dentalproject"=>Format::DentalProject,"constructioninfo"=>Format::ConstructionInfo,
        "xml"=>Format::Xml,"blend"=>Format::Blend,"pdf"=>Format::Pdf,
        "heic"|"heif"=>Format::Heif,"png"=>Format::Png,"jpg"|"jpeg"=>Format::Jpeg,"zip"=>Format::Zip,
        "7z"=>Format::SevenZip,"rar"=>Format::Rar,"raw"=>Format::Raw,_=>Format::Unknown,
    }
}
fn signature(p:&[u8],bytes:u64)->(Signature,Option<u32>){
    use Signature::*;
    if p.starts_with(b"MZ")||p.starts_with(b"\x7fELF")||p.starts_with(b"#!"){return (Executable,None);}
    let fixed=[
        (b"\x89PNG\r\n\x1a\n".as_slice(),PngHeader),(b"\xff\xd8\xff".as_slice(),JpegHeader),
        (b"%PDF-".as_slice(),PdfHeader),(b"BLENDER".as_slice(),BlendHeader),
        (b"PK\x03\x04".as_slice(),ZipHeader),(b"PK\x05\x06".as_slice(),ZipHeader),
        (b"7z\xbc\xaf\x27\x1c".as_slice(),SevenZipHeader),(b"Rar!\x1a\x07".as_slice(),RarHeader),
    ];
    for (magic,s) in fixed{if p.starts_with(magic){return(s,None);}}
    if super::photo_metadata::heif_brand(p,bytes).is_some(){return(HeifBrand,None);}
    if p.starts_with(b"ply\n")||p.starts_with(b"ply\r\n"){return(PlyHeader,None);}
    let text=p.strip_prefix(b"\xef\xbb\xbf").unwrap_or(p);
    let text=&text[text.iter().position(|b|!b.is_ascii_whitespace()).unwrap_or(text.len())..];
    // Recognize a bounded HPS root, optionally after an XML declaration.
    // This is a prefix hint, not complete XML/schema/mesh validation.
    let trim=|s:&[u8]|s.iter().position(|b|!b.is_ascii_whitespace()).unwrap_or(s.len());
    let root=if text.starts_with(b"<?xml"){
        text.windows(2).position(|w|w==b"?>").map(|i|&text[i+2..]).unwrap_or(&[])
    }else{text};
    let root=&root[trim(root)..];
    if root.starts_with(b"<HPS")&&root.get(4).is_some_and(|b|b.is_ascii_whitespace()||*b==b'>'){
        return(HpsXmlHint,None);
    }
    if text.starts_with(b"<")||p.starts_with(b"\xff\xfe<\0")||p.starts_with(b"\xfe\xff\0<"){return(XmlHint,None);}
    if p.len()>=84{
        let n=u32::from_le_bytes([p[80],p[81],p[82],p[83]]);
        if 84+50*u64::from(n)==bytes{return(BinaryStlLength,Some(n));}
    }
    if text.starts_with(b"solid ")||text.starts_with(b"solid\n"){return(AsciiStlHint,None);}
    if let Ok(t)=std::str::from_utf8(text){
        let vertex=t.lines().any(|l|l.trim_start().starts_with("v "));
        let face=t.lines().any(|l|l.trim_start().starts_with("f "));
        if vertex&&face{return(ObjHint,None);}
    }
    (Unknown,None)
}
fn format_of(s:Signature)->Option<Format>{
    use Signature::*;
    Some(match s{BinaryStlLength|AsciiStlHint=>Format::Stl,ObjHint=>Format::Obj,PlyHeader=>Format::Ply,HpsXmlHint=>Format::Dcm,
        XmlHint=>Format::Xml,BlendHeader=>Format::Blend,PdfHeader=>Format::Pdf,PngHeader=>Format::Png,JpegHeader=>Format::Jpeg,HeifBrand=>Format::Heif,
        ZipHeader=>Format::Zip,SevenZipHeader=>Format::SevenZip,RarHeader=>Format::Rar,Executable|Unknown=>return None})
}
pub fn inspect(ext:&str,prefix:&[u8],bytes:u64)->Result<Recognition,Error>{
    if prefix.len()>PREFIX_LIMIT||prefix.len() as u64>bytes{return Err(Error::InvalidPrefix);}
    let hint=extension(ext);
    let (signature,n)=signature(prefix,bytes);
    let observed=if signature==Signature::HpsXmlHint&&!ext.eq_ignore_ascii_case("dcm"){Some(Format::Xml)}else{format_of(signature)};
    let confidence=if signature==Signature::Executable{Confidence::BlockedExecutable}
        else{match (hint,observed){
            (Format::Unknown,None)=>Confidence::Unknown,
            (Format::Unknown,Some(_))=>Confidence::ContentOnly,
            (_,None)=>Confidence::ExtensionOnly,
            (h,Some(o)) if h==o||matches!((h,o),(Format::DentalProject|Format::ConstructionInfo,Format::Xml))=>Confidence::ConsistentPrefix,
            _=>Confidence::Conflict,
        }};
    let format=if hint==Format::Unknown{observed.unwrap_or(hint)}else{hint};
    let glyph=if matches!(confidence,Confidence::Conflict|Confidence::BlockedExecutable){FileGlyph::Warning}else{
        match format{Format::Stl|Format::Obj|Format::Ply|Format::Dcm=>FileGlyph::Mesh,Format::DentalProject=>FileGlyph::Project,
        Format::ConstructionInfo=>FileGlyph::Construction,Format::Xml=>FileGlyph::Code,Format::Blend=>FileGlyph::Design,
        Format::Pdf=>FileGlyph::Document,Format::Png|Format::Jpeg|Format::Heif=>FileGlyph::Image,
        Format::Zip|Format::SevenZip|Format::Rar=>FileGlyph::Archive,Format::Raw=>FileGlyph::Raw,Format::Unknown=>FileGlyph::Generic}
    };
    // These are coarse review suggestions only. Mesh/project stages need metadata.
    let destination=if matches!(confidence,Confidence::ConsistentPrefix|Confidence::ContentOnly){
        match format{Format::Pdf=>Destination::Documents,Format::Png|Format::Jpeg|Format::Heif=>Destination::Photos,
            Format::Zip|Format::SevenZip|Format::Rar=>Destination::Archives,_=>Destination::Unclassified}
    }else{Destination::Unclassified};
    Ok(Recognition{format,signature,confidence,glyph,destination,bytes,stl_declared_triangles:n})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn signatures_never_establish_clinical_role(){
        let mut stl=[0u8;84];stl[80]=2;
        let r=inspect("STL",&stl,184).unwrap();
        assert_eq!(r.confidence,Confidence::ConsistentPrefix);assert_eq!(r.stl_declared_triangles,Some(2));
        assert_eq!(r.destination,Destination::Unclassified);
        let x=inspect("dentalProject",b"<Fixture/>",10).unwrap();
        assert_eq!(x.confidence,Confidence::ConsistentPrefix);assert_eq!(x.destination,Destination::Unclassified);
    }
    #[test]fn dental_hps_requires_content_not_dcm_extension(){
        for xml in [b"<HPS version=\"1.1\">".as_slice(),b"<?xml version=\"1.0\"?>\n<HPS>"]{
            let r=inspect("DCM",xml,xml.len() as u64).unwrap();
            assert_eq!(r.format,Format::Dcm);assert_eq!(r.glyph,FileGlyph::Mesh);
            assert_eq!(r.signature,Signature::HpsXmlHint);assert_eq!(r.destination,Destination::Unclassified);
        }
        let mut dicom=vec![0;132];dicom[128..].copy_from_slice(b"DICM");
        assert_ne!(inspect("dcm",&dicom,132).unwrap().glyph,FileGlyph::Mesh);
        assert_ne!(inspect("dcm",b"<HPSOther>",10).unwrap().glyph,FileGlyph::Mesh);
        assert_eq!(inspect("xml",b"<HPS>",5).unwrap().format,Format::Xml);
    }
    #[test]fn conflict_and_unknown_remain_visible(){
        let p=inspect("pdf",b"MZ",2).unwrap();assert_eq!(p.confidence,Confidence::BlockedExecutable);
        assert_eq!(inspect("stl",b"%PDF-",5).unwrap().confidence,Confidence::Conflict);
        assert_eq!(inspect("raw",b"data",4).unwrap().glyph,FileGlyph::Raw);
        assert_eq!(inspect("png",b"data",4).unwrap().destination,Destination::Unclassified);
        assert!(inspect("pdf",b"123",2).is_err());
    }
}
