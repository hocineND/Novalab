//! Untrusted import intent only. No path opening, launch, IPC or authorization.
use std::ffi::{OsStr,OsString};
const SWITCH:&str="--novalab-import-project-v1";
pub const MAX_SELECTION:usize=500;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Origin{Manual,Drop,DentalDbCandidate}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{InvalidArguments,InvalidPath,Limit,Duplicate}
/// Deliberately no Debug implementation: paths may contain patient names.
pub struct Request{origin:Origin,paths:Vec<OsString>}
fn component(s:&str)->bool{
    if s.is_empty()||s.encode_utf16().count()>255||matches!(s,"."|"..")||s.ends_with(['.',' '])
        ||s.chars().any(|c|c.is_control()||"<>:\\/\"|?*".contains(c)){return false;}
    let stem=s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    !matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$")
        &&!((stem.starts_with("COM")||stem.starts_with("LPT"))&&stem.chars().count()==4
            &&stem.chars().last().is_some_and(|c|c.is_ascii_digit()||matches!(c,'¹'|'²'|'³')))
}
/// Lexical Windows drive path check, independently testable on other hosts.
/// No UNC, device paths, alternate streams, relative segments or root-only
/// selections. Does not prove local storage, existence or safe ancestors.
fn checked_path(path:&OsStr)->Result<String,Error>{
    let s=path.to_str().ok_or(Error::InvalidPath)?;
    let b=s.as_bytes();
    if s.encode_utf16().count()>4096||b.len()<4||!b[0].is_ascii_alphabetic()
        ||b[1]!=b':'||!matches!(b[2],b'\\'|b'/'){return Err(Error::InvalidPath);}
    let tail=&s[3..];
    if tail.split(['\\','/']).count()>64||!tail.split(['\\','/']).all(component){return Err(Error::InvalidPath);}
    Ok(s.replace('/',"\\").to_lowercase())
}
impl Request{
    fn new(origin:Origin,paths:Vec<OsString>)->Result<Self,Error>{
        if paths.is_empty()||paths.len()>MAX_SELECTION{return Err(Error::Limit);}
        let mut seen=std::collections::BTreeSet::new();
        for p in &paths{if !seen.insert(checked_path(p)?){return Err(Error::Duplicate);}}
        Ok(Self{origin,paths})
    }
    pub fn manual(paths:Vec<OsString>)->Result<Self,Error>{Self::new(Origin::Manual,paths)}
    pub fn dropped(paths:Vec<OsString>)->Result<Self,Error>{Self::new(Origin::Drop,paths)}
    pub fn origin(&self)->Origin{self.origin}
    pub fn paths(&self)->&[OsString]{&self.paths}
    pub fn can_apply(&self)->bool{false}
}
/// argv excludes executable name. Exact versioned switch plus one absolute
/// project-document path. Sender label is a hint, not process authentication.
/// No shell parsing, environment expansion, target ID or privileged action.
pub fn parse_external(args:&[OsString])->Result<Option<Request>,Error>{
    if args.first().map(OsString::as_os_str)!=Some(OsStr::new(SWITCH)){
        if args.iter().any(|a|a.to_string_lossy().to_ascii_lowercase().starts_with("--novalab-import-project")){
            return Err(Error::InvalidArguments);
        }
        return Ok(None);
    }
    if args.len()!=2{return Err(Error::InvalidArguments);}
    checked_path(&args[1])?;
    let s=args[1].to_str().ok_or(Error::InvalidPath)?;
    let ext=s.rsplit_once('.').map(|(_,e)|e).unwrap_or("");
    if !ext.eq_ignore_ascii_case("dentalProject"){return Err(Error::InvalidPath);}
    Request::new(Origin::DentalDbCandidate,vec![args[1].clone()]).map(Some)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_external_protocol(){
        let a=[SWITCH.into(),r"C:\CAD Data\Case\case.dentalProject".into()];
        let r=parse_external(&a).unwrap().unwrap();
        assert_eq!(r.origin(),Origin::DentalDbCandidate);assert!(!r.can_apply());
        assert!(parse_external(&[a[0].clone(),a[1].clone(),"--admin".into()]).is_err());
        assert!(parse_external(&["--novalab-import-project-v2".into(),a[1].clone()]).is_err());
        assert!(parse_external(&[SWITCH.into(),r"C:\CAD\design.stl".into()]).is_err());
        assert!(parse_external(&[]).unwrap().is_none());
    }
    #[test]fn rejects_unsafe_paths_and_duplicates(){
        for p in [r"\\server\share\a",r"\\?\C:\a",r"C:relative",r"C:\a\..\b",r"C:\a:stream",r"C:\NUL.txt",r"C:\",r"C:\a."]{
            assert!(Request::manual(vec![p.into()]).is_err());
        }
        assert!(matches!(Request::dropped(vec![r"C:\A.JPG".into(),"c:/a.jpg".into()]),Err(Error::Duplicate)));
        assert!(Request::manual(vec![r"C:\Photos\IMG_2048.HEIC".into(),r"C:\CAD\project".into()]).is_ok());
    }
}
