//! Bounded structural photograph metadata, never image decoding or EXIF identity.
//! HEIF brand evidence does not establish a supported codec or primary image.
pub const MAX_PREFIX:usize=256*1024;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum HeifBrand{HevcCandidate,GenericImageContainer}
/// Only a complete, bounded first ftyp box is inspected. AVIF and sequence
/// brands are excluded from this still-image candidate recognizer.
pub fn heif_brand(p:&[u8],bytes:u64)->Option<HeifBrand>{
    if p.len()<16||p.len() as u64>bytes||&p[4..8]!=b"ftyp"{return None;}
    let n=u32::from_be_bytes(p[..4].try_into().ok()?) as usize;
    if n<16||n>p.len()||n>4096||(n-16)%4!=0{return None;}
    let mut brands=std::iter::once(&p[8..12]).chain(p[16..n].chunks_exact(4));
    let mut hevc=false;let mut generic=false;let mut excluded=false;
    for b in &mut brands{
        if matches!(b,b"avif"|b"avis"|b"msf1"|b"hevc"|b"hevx"){excluded=true;}
        if matches!(b,b"heic"|b"heix"){hevc=true;}
        if b==b"mif1"{generic=true;}
    }
    if excluded{None}else if hevc{Some(HeifBrand::HevcCandidate)}
    else if generic{Some(HeifBrand::GenericImageContainer)}else{None}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Dimensions{pub width:u32,pub height:u32}
impl Dimensions{
    fn new(width:u32,height:u32)->Option<Self>{
        if width==0||height==0{None}else{Some(Self{width,height})}
    }
    /// Advisory allocation gate; decoder must independently enforce limits.
    pub fn within_preview_budget(self)->bool{
        self.width<=16384&&self.height<=16384&&u64::from(self.width)*u64::from(self.height)<=40_000_000
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Orientation{Normal,MirrorHorizontal,Rotate180,MirrorVertical,Transpose,Rotate90,Transverse,Rotate270}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum OrientationEvidence{Unknown,Declared(Orientation),ConflictOrMalformed}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct PhotoFacts{
    pub dimensions:Option<Dimensions>,pub orientation:OrientationEvidence,
    pub heif:Option<HeifBrand>,pub complete_header:bool,
}
fn exif_orientation(t:&[u8])->Result<Option<Orientation>,()>{
    if t.len()<8{return Err(());}
    let le=match &t[..2]{b"II"=>true,b"MM"=>false,_=>return Err(())};
    let u16at=|i:usize|->Option<u16>{let b:[u8;2]=t.get(i..i.checked_add(2)?)?.try_into().ok()?;Some(if le{u16::from_le_bytes(b)}else{u16::from_be_bytes(b)})};
    let u32at=|i:usize|->Option<u32>{let b:[u8;4]=t.get(i..i.checked_add(4)?)?.try_into().ok()?;Some(if le{u32::from_le_bytes(b)}else{u32::from_be_bytes(b)})};
    if u16at(2)!=Some(42){return Err(());}
    let start=u32at(4).ok_or(())? as usize;
    if start<8{return Err(());}
    let count=u16at(start).ok_or(())? as usize;
    if count>1024{return Err(());}
    let first=start.checked_add(2).ok_or(())?;
    if first.checked_add(count*12+4).ok_or(())?>t.len(){return Err(());}
    let mut result=None;
    for k in 0..count{
        let i=first+k*12;
        if u16at(i)!=Some(0x0112){continue;}
        if result.is_some()||u16at(i+2)!=Some(3)||u32at(i+4)!=Some(1){return Err(());}
        result=Some(match u16at(i+8).ok_or(())?{
            1=>Orientation::Normal,2=>Orientation::MirrorHorizontal,3=>Orientation::Rotate180,
            4=>Orientation::MirrorVertical,5=>Orientation::Transpose,6=>Orientation::Rotate90,
            7=>Orientation::Transverse,8=>Orientation::Rotate270,_=>return Err(()),
        });
    }
    Ok(result)
}
/// Read JPEG SOF and EXIF IFD0 orientation only; never follow GPS, maker notes,
/// sub-IFDs or embedded thumbnail pointers. Stop at start of compressed scan.
pub fn inspect(prefix:&[u8],bytes:u64)->Option<PhotoFacts>{
    if prefix.len()>MAX_PREFIX||prefix.len() as u64>bytes{return None;}
    let mut out=PhotoFacts{dimensions:None,orientation:OrientationEvidence::Unknown,heif:None,complete_header:false};
    if let Some(brand)=heif_brand(prefix,bytes){out.heif=Some(brand);return Some(out);}
    if prefix.starts_with(b"\x89PNG\r\n\x1a\n"){
        if prefix.len()>=33&&prefix[8..12]==[0,0,0,13]&&&prefix[12..16]==b"IHDR"{
            out.dimensions=Dimensions::new(u32::from_be_bytes(prefix[16..20].try_into().ok()?),u32::from_be_bytes(prefix[20..24].try_into().ok()?));
        }
        // IHDR only; no CRC or later eXIf/animation verification.
        return Some(out);
    }
    if !prefix.starts_with(b"\xff\xd8"){return None;}
    let mut i=2usize;let mut exif_seen=false;let mut sof_seen=false;
    for _ in 0..4096{
        if prefix.get(i)!=Some(&0xff){break;}
        while prefix.get(i)==Some(&0xff){i+=1;}
        let Some(&m)=prefix.get(i)else{break;};i+=1;
        if m==0xd9{break;}
        if m==0x00||m==0xd8||(0xd0..=0xd7).contains(&m){break;}
        if m==0x01{continue;}
        let Some(len)=prefix.get(i..i+2)else{break;};
        let n=u16::from_be_bytes([len[0],len[1]]) as usize;
        if n<2{break;}
        let Some(seg)=prefix.get(i+2..i+n)else{break;};i+=n;
        if m==0xda{out.complete_header=sof_seen&&out.dimensions.is_some();break;}
        if matches!(m,0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf){
            if sof_seen||seg.len()<6{return None;}
            sof_seen=true;
            out.dimensions=Dimensions::new(u16::from_be_bytes([seg[3],seg[4]]) as u32,u16::from_be_bytes([seg[1],seg[2]]) as u32);
        }
        if m==0xe1&&seg.starts_with(b"Exif\0\0"){
            if exif_seen{out.orientation=OrientationEvidence::ConflictOrMalformed;}
            else{out.orientation=match exif_orientation(&seg[6..]){
                Ok(Some(o))=>OrientationEvidence::Declared(o),Ok(None)=>OrientationEvidence::Unknown,Err(_)=>OrientationEvidence::ConflictOrMalformed,
            };}
            exif_seen=true;
        }
    }
    // A truncated prefix cannot exclude later conflicting orientation records.
    if !out.complete_header&&matches!(out.orientation,OrientationEvidence::Declared(_)){out.orientation=OrientationEvidence::Unknown;}
    Some(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn heif_brand_is_only_a_candidate(){
        let p=b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
        assert_eq!(heif_brand(p,p.len() as u64),Some(HeifBrand::HevcCandidate));
        let r=super::super::file_recognition::inspect("HEIC",p,p.len() as u64).unwrap();
        assert_eq!(r.format,super::super::file_recognition::Format::Heif);
        assert!(inspect(p,p.len() as u64).unwrap().dimensions.is_none());
        let avif=b"\0\0\0\x18ftypavif\0\0\0\0mif1avif";
        assert_eq!(heif_brand(avif,avif.len() as u64),None);
        assert_eq!(heif_brand(&p[..16],p.len() as u64),None);
    }
    #[test]fn orientation_and_dimensions_are_bounded(){
        let t=b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        assert_eq!(exif_orientation(t),Ok(Some(Orientation::Rotate90)));
        assert!(exif_orientation(&t[..20]).is_err());
        let mut png=vec![0;33];png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");png[8..16].copy_from_slice(b"\0\0\0\x0dIHDR");png[16..20].copy_from_slice(&4032u32.to_be_bytes());png[20..24].copy_from_slice(&3024u32.to_be_bytes());
        assert!(inspect(&png,33).unwrap().dimensions.unwrap().within_preview_budget());
        assert!(!Dimensions{width:65535,height:65535}.within_preview_budget());
    }
}
