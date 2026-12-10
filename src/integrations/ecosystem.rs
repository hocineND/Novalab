//! Discover configured external tools without executing vendor commands.
//! A definition is not proof of installation, vendor identity, license or compatibility.
use super::{configuration::{self, ConfigKind, FileState}, discovery::{self, Product}, effective_settings, DetectedApplication};
use std::path::{Path, PathBuf};

const MAX_ACTIONS: usize = 512;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source { Defaults, Override }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status { DefinitionOnly, ExecutableFound, WrapperOnly, UnresolvedPath }
pub struct Entry {
    pub caption: String,
    pub source: Source,
    pub executable: Option<PathBuf>,
    pub status: Status,
}
#[derive(Default)]
pub struct Report {
    pub entries: Vec<Entry>,
    pub incomplete: bool,
}
fn one<'a,'input>(node: roxmltree::Node<'a,'input>, name: &str) -> Option<roxmltree::Node<'a,'input>> {
    let mut items=node.children().filter(|n|n.is_element() && n.tag_name().namespace().is_none() && n.tag_name().name()==name);
    let first=items.next()?;
    if items.next().is_some() {return None;}
    Some(first)
}
fn expand_env(raw: &str) -> Option<String> {
    if raw.len()>4096 || raw.chars().any(|c|c.is_control()) {return None;}
    let mut rest=raw;
    let mut result=String::new();
    while let Some(i)=rest.find('%') {
        result.push_str(&rest[..i]);
        let token=rest[i..].strip_prefix("%{env:")?;
        let end=token.find('}')?;
        let name=&token[..end];
        let allowed=["ProgramW6432","ProgramFiles","ProgramFiles(x86)","ProgramData","LocalAppData","AppData","HomeDrive"];
        let key=allowed.iter().find(|k|k.eq_ignore_ascii_case(name))?;
        let value=std::env::var(key).ok()?;
        if value.contains('%') {return None;}
        result.push_str(&value);
        rest=&token[end+1..];
        if result.len()>4096 {return None;}
    }
    result.push_str(rest);
    if result.len()>4096 {return None;}
    Some(result)
}
#[cfg(windows)]
fn local_executable(raw:&str)->Option<PathBuf>{
    use std::path::{Component,Prefix};
    let expanded=expand_env(raw)?;
    let path=Path::new(&expanded);
    // Relative paths need a verified vendor base; registry macros are deferred.
    if !path.is_absolute() || !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_))) {return None;}
    if path.components().any(|c|matches!(c,Component::ParentDir)) {return None;}
    if !path.extension().and_then(|x|x.to_str()).is_some_and(|x|x.eq_ignore_ascii_case("exe")) {return None;}
    for ancestor in path.ancestors().filter(|p|!p.as_os_str().is_empty()){
        discovery::safe_metadata(ancestor)?;
    }
    if !discovery::safe_metadata(path)?.is_file(){return None;}
    path.canonicalize().ok()
}
#[cfg(not(windows))]
fn local_executable(_: &str)->Option<PathBuf>{None}
fn wrapper(raw:&str)->bool{
    let name=raw.rsplit(['\\','/']).next().unwrap_or("").to_ascii_lowercase();
    name.ends_with(".bat")||name.ends_with(".cmd")||name=="transferto3dprinter.exe"
}
fn inspect_xml(bytes:&[u8],source:Source,report:&mut Report)->Result<(),effective_settings::Error>{
    let text=effective_settings::decode(bytes)?;
    let doc=effective_settings::parse(&text)?;
    let root=doc.root_element();
    if root.tag_name().name()!="ApplicationSettingsDB"||root.tag_name().namespace().is_some(){return Err(effective_settings::Error::UnexpectedRoot);}
    let mut lists=root.children().filter(|n|n.is_element()&&n.tag_name().name()=="StartButtonList"&&n.tag_name().namespace().is_none());
    let Some(list)=lists.next() else{return Ok(());};
    if lists.next().is_some(){return Err(effective_settings::Error::Duplicate);}
    for button in list.children().filter(|n|n.is_element()&&n.tag_name().name()=="StartButton"&&n.tag_name().namespace().is_none()){
        if report.entries.len()>=MAX_ACTIONS {report.incomplete=true;break;}
        let Some(caption)=one(button,"Caption").and_then(|n|n.text()).map(str::trim).filter(|s|!s.is_empty()&&s.len()<=256&&!s.chars().any(char::is_control)) else{report.incomplete=true;continue;};
        let Some(raw)=one(button,"ExecPath").and_then(|n|n.attribute("value")) else{report.incomplete=true;continue;};
        // Never evaluate Params, run wrappers or resolve arbitrary registry references.
        let (executable,status)=if wrapper(raw){(None,Status::WrapperOnly)}
            else if let Some(p)=local_executable(raw){(Some(p),Status::ExecutableFound)}
            else if raw.contains('%')||!Path::new(raw).is_absolute(){(None,Status::UnresolvedPath)}
            else{(None,Status::DefinitionOnly)};
        report.entries.push(Entry{caption:caption.to_owned(),source,executable,status});
    }
    Ok(())
}
/// Inspect both lists independently; no assumption about vendor merge semantics.
/// A found executable is a path candidate only. No launch or configuration authorization.
pub fn discover(app:&DetectedApplication)->Report{
    let mut report=Report::default();
    if app.candidate.product!=Product::DentalDb{return report;}
    let inventory=configuration::inspect(app);
    for (kind,source) in [(ConfigKind::VendorDefaults,Source::Defaults),(ConfigKind::UserOverride,Source::Override)]{
        match inventory.files.iter().find(|f|f.kind==kind).map(|f|&f.state){
            Some(FileState::Present{bytes})=>{
                if inspect_xml(bytes,source,&mut report).is_err(){report.incomplete=true;}
            }
            Some(FileState::Missing) if kind==ConfigKind::UserOverride=>{},
            _=>report.incomplete=true,
        }
    }
    report
}
/// Opt-in on-demand discovery for all detected DentalDB installations.
pub fn discover_all(apps:&[DetectedApplication])->Vec<Report>{
    apps.iter().filter(|a|a.candidate.product==Product::DentalDb).take(16).map(discover).collect()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn reads_actions_not_comments_or_arguments(){
        let xml=br#"<ApplicationSettingsDB><StartButtonList><!-- <StartButton/> --><StartButton><Caption>Example Scanner</Caption><ExecPath value="scanner.exe"><Params value="ignored"/></ExecPath></StartButton><StartButton><Caption>Printer</Caption><ExecPath value="bridge.cmd"/></StartButton><Separator/></StartButtonList></ApplicationSettingsDB>"#;
        let mut r=Report::default();
        inspect_xml(xml,Source::Defaults,&mut r).unwrap();
        assert_eq!(r.entries.len(),2);
        assert_eq!(r.entries[0].status,Status::UnresolvedPath);
        assert_eq!(r.entries[1].status,Status::WrapperOnly);
    }
    #[test]fn unsafe_macros_rejected(){
        assert!(expand_env("%{wreg:arbitrary}").is_none());
        assert!(expand_env("%{env:SECRET_TOKEN}").is_none());
        assert!(expand_env("%p").is_none());
    }
    #[test]fn rejects_duplicate_lists_and_dtd(){
        let mut r=Report::default();
        assert!(inspect_xml(b"<ApplicationSettingsDB><StartButtonList/><StartButtonList/></ApplicationSettingsDB>",Source::Defaults,&mut r).is_err());
        assert!(inspect_xml(b"<!DOCTYPE x SYSTEM 'file:///secret'><ApplicationSettingsDB/>",Source::Defaults,&mut r).is_err());
    }
}
