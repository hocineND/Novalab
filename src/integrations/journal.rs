//! Journal format foundation. Persistence requires a verified private storage provider.
//! No filesystem access, external configuration replacement or write authorization.
use super::{rollback::Backup,change_preview::SnapshotFingerprint};
use sha2::{Digest,Sha256};
const LIMIT:usize=8*1024*1024;
const MAGIC:&[u8;8]=b"NVJRN001";
const HEADER:usize=8+1+32+32+32+4;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Invalid, TooLarge, IdentityMismatch, Integrity, NoChange }

/// Bytes are sensitive: only hand to an authenticated, protected storage provider.
/// Identity is an opaque 32-byte binding assigned by a future installation registry.
pub struct Record {
    identity:[u8;32],
    original:Option<Vec<u8>>,
    proposed:[u8;32],
}
fn hash(b:&[u8])->[u8;32]{Sha256::digest(b).into()}
impl Record {
    pub fn capture(identity:[u8;32],backup:&Backup)->Result<Self,Error>{
        if identity==[0;32]{return Err(Error::Invalid);}
        let SnapshotFingerprint::Present(proposed)=backup.proposed_fingerprint() else{return Err(Error::Invalid);};
        let original=backup.original_bytes().map(|b|b.to_vec());
        Ok(Self{identity,original,proposed})
    }
    pub(super) fn identity(&self)->[u8;32]{self.identity}
    pub fn encode(&self)->Vec<u8>{
        let bytes=self.original.as_deref().unwrap_or(&[]);
        let mut out=Vec::with_capacity(HEADER+bytes.len()+32);
        out.extend_from_slice(MAGIC);
        out.push(u8::from(self.original.is_some()));
        out.extend_from_slice(&self.identity);
        out.extend_from_slice(&self.proposed);
        out.extend_from_slice(&hash(bytes));
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
        let checksum=hash(&out);
        out.extend_from_slice(&checksum);
        out
    }
    pub fn decode(input:&[u8],expected_identity:[u8;32])->Result<Self,Error>{
        if input.len()>HEADER+LIMIT+32{return Err(Error::TooLarge);}
        if input.len()<HEADER+32 || &input[..8]!=MAGIC || input[8]>1{return Err(Error::Invalid);}
        let identity:[u8;32]=input[9..41].try_into().map_err(|_|Error::Invalid)?;
        if identity==[0;32]||identity!=expected_identity{return Err(Error::IdentityMismatch);}
        let proposed:[u8;32]=input[41..73].try_into().map_err(|_|Error::Invalid)?;
        let original_hash:[u8;32]=input[73..105].try_into().map_err(|_|Error::Invalid)?;
        let len=u32::from_le_bytes(input[105..109].try_into().map_err(|_|Error::Invalid)?) as usize;
        if len>LIMIT||input.len()!=HEADER+len+32||input[8]==0&&len!=0{return Err(Error::Invalid);}
        let bytes=&input[HEADER..HEADER+len];
        if hash(bytes)!=original_hash||hash(&input[..HEADER+len]).as_slice()!=&input[HEADER+len..]{return Err(Error::Integrity);}
        if input[8]==1&&original_hash==proposed{return Err(Error::NoChange);}
        Ok(Self{identity,original:if input[8]==1{Some(bytes.to_vec())}else{None},proposed})
    }
    pub fn original_fingerprint(&self)->SnapshotFingerprint{
        match &self.original{None=>SnapshotFingerprint::Missing,Some(bytes)=>SnapshotFingerprint::Present(hash(bytes))}
    }
    pub fn proposed_fingerprint(&self)->SnapshotFingerprint{SnapshotFingerprint::Present(self.proposed)}
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::configuration::{ConfigFile,ConfigKind,FileState};
    fn record(state:FileState)->Record{
        let file=ConfigFile{kind:ConfigKind::UserOverride,path:"fixture.xml".into(),state};
        Record::capture([7;32],&Backup::capture(&file,b"new").unwrap()).unwrap()
    }
    #[test]fn roundtrip_and_identity(){
        for state in [FileState::Missing,FileState::Present{bytes:vec![]},FileState::Present{bytes:b"old".to_vec()}]{
            let original=record(state);
            let bytes=original.encode();
            let decoded=Record::decode(&bytes,[7;32]).unwrap();
            assert_eq!(decoded.original_fingerprint(),original.original_fingerprint());
            assert_eq!(decoded.proposed_fingerprint(),original.proposed_fingerprint());
            assert!(matches!(Record::decode(&bytes,[8;32]),Err(Error::IdentityMismatch)));
            for n in 0..bytes.len(){assert!(Record::decode(&bytes[..n],[7;32]).is_err());}
        }
    }
    #[test]fn corruption_detected(){
        let mut bytes=record(FileState::Present{bytes:b"old".to_vec()}).encode();
        bytes[HEADER]^=1;
        assert!(matches!(Record::decode(&bytes,[7;32]),Err(Error::Integrity)));
    }
}
