//! Stable source-scoped keys and conservative duplicate assessment.
//! No names, filenames, local database writes or automatic merges.
use super::dentaldb::DatabaseIdentity;
use std::collections::{HashMap,HashSet};
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub struct ProjectGuid([u8;16]);
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum GuidError { Missing, Invalid, Nil }
impl ProjectGuid {
    /// Accept standard hyphenated UUID text, optionally braced; never guess
    /// binary byte order or silently strip arbitrary punctuation.
    pub fn parse(raw:&str)->Result<Self,GuidError>{
        let s=raw.trim();
        if s.is_empty(){return Err(GuidError::Missing);}
        let s=if let Some(inner)=s.strip_prefix('{'){inner.strip_suffix('}').ok_or(GuidError::Invalid)?}else{s};
        let b=s.as_bytes();
        if b.len()!=36{return Err(GuidError::Invalid);}
        let mut out=[0u8;16];let mut n=0usize;
        for (i,&c) in b.iter().enumerate(){
            if matches!(i,8|13|18|23){if c!=b'-'{return Err(GuidError::Invalid);}continue;}
            let digit=match c{b'0'..=b'9'=>c-b'0',b'a'..=b'f'=>c-b'a'+10,b'A'..=b'F'=>c-b'A'+10,_=>return Err(GuidError::Invalid)};
            if n%2==0{out[n/2]=digit<<4;}else{out[n/2]|=digit;}
            n+=1;
        }
        if out==[0;16]{return Err(GuidError::Nil);}
        Ok(Self(out))
    }
    pub fn bytes(self)->[u8;16]{self.0}
}
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub enum EntityKey {
    Laboratory(i64),
    Practice{lab:i64,practice:i64},
    Patient{lab:i64,practice:i64,patient:i64},
    Technician{lab:i64,technician:i64},
    Project(ProjectGuid),
}
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub struct ExternalKey { pub source:DatabaseIdentity,pub entity:EntityKey }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Match { New, Existing(i64), ReviewDuplicate, ReviewConflict }
/// Pure import planning index, loaded from future persistent registry.
/// Local IDs are meaningful only within the entity type; no fuzzy matching.
/// Caller must load all relevant mappings and detect source clone conflicts.
#[derive(Default)]
pub struct Index{
    mappings:HashMap<ExternalKey,i64>,
    conflicts:HashSet<ExternalKey>,
    repeated:HashSet<ExternalKey>,
    seen:HashSet<ExternalKey>,
}
impl Index{
    pub fn add_mapping(&mut self,key:ExternalKey,local:i64){
        if local<=0{self.conflicts.insert(key);return;}
        if let Some(old)=self.mappings.get(&key){
            if *old!=local{self.conflicts.insert(key);}
        }else{self.mappings.insert(key,local);}
    }
    /// First pass over incoming identities; every occurrence of a repeated
    /// key must be reviewed, including the first one.
    pub fn observe(&mut self,key:ExternalKey){
        if !self.seen.insert(key){self.repeated.insert(key);}
    }
    /// Call only after all incoming identities have been observed.
    pub fn classify(&self,key:ExternalKey)->Match{
        if self.conflicts.contains(&key){Match::ReviewConflict}
        else if self.repeated.contains(&key){Match::ReviewDuplicate}
        else if let Some(id)=self.mappings.get(&key){Match::Existing(*id)}
        else{Match::New}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn source(n:u8)->DatabaseIdentity{DatabaseIdentity::from_bytes([n;16]).unwrap()}
    fn project(n:u8,s:&str)->ExternalKey{ExternalKey{source:source(n),entity:EntityKey::Project(ProjectGuid::parse(s).unwrap())}}
    const GUID:&str="12345678-1234-5678-90ab-123456789abc";
    #[test]fn normalizes_and_rejects_bad_guids(){
        assert!(ProjectGuid::parse(GUID).ok()==ProjectGuid::parse(" {12345678-1234-5678-90AB-123456789ABC} ").ok());
        for s in ["","00000000-0000-0000-0000-000000000000","123456781234567890ab123456789abc","{bad}","12345678-1234-5678-90ab-123456789abz"]{assert!(ProjectGuid::parse(s).is_err());}
    }
    #[test]fn source_scope_and_duplicates(){
        let a=project(1,GUID);let b=project(2,GUID);
        let mut i=Index::default();
        i.add_mapping(a,42);i.observe(a);i.observe(b);
        assert_eq!(i.classify(a),Match::Existing(42));assert_eq!(i.classify(b),Match::New);
        i.observe(a);assert_eq!(i.classify(a),Match::ReviewDuplicate);
        i.add_mapping(a,43);assert_eq!(i.classify(a),Match::ReviewConflict);
    }
    #[test]fn composite_keys_and_entity_namespaces(){
        let mut i=Index::default();
        let a=ExternalKey{source:source(1),entity:EntityKey::Practice{lab:1,practice:2}};
        let b=ExternalKey{source:source(1),entity:EntityKey::Practice{lab:2,practice:2}};
        let c=ExternalKey{source:source(1),entity:EntityKey::Technician{lab:1,technician:2}};
        i.add_mapping(a,42);
        assert_eq!(i.classify(b),Match::New);assert_eq!(i.classify(c),Match::New);
    }
}
