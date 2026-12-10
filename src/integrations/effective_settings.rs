//! Bounded XML inspection and conservative top-level override resolution.
//! This is an advisory view, not a certified simulation of vendor behavior.
use super::configuration::{ConfigKind, FileState, Inspection};
use roxmltree::{Document, Node, ParsingOptions};
use std::collections::BTreeMap;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_NODES: u32 = 100_000;
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { TooLarge, Encoding, Malformed, UnexpectedRoot, UnsupportedNamespace, Depth, Duplicate, MissingDefaults, UnreadableOverride, Ambiguous }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin { Vendor, Override }

/// Do not derive Debug for raw setting values: configuration may contain credentials.
pub struct Setting { pub origin: Origin, xml: String }
pub struct EffectiveSettings { entries: BTreeMap<String, Setting> }

pub(super) fn decode(bytes: &[u8]) -> Result<String, Error> {
    if bytes.len() > MAX_BYTES { return Err(Error::TooLarge); }
    if bytes.starts_with(&[0xff,0xfe]) || bytes.starts_with(&[0xfe,0xff]) {
        let le=bytes[0]==0xff;
        let rest=&bytes[2..];
        if rest.len()%2 != 0 { return Err(Error::Encoding); }
        let units:Vec<u16>=rest.chunks_exact(2).map(|p|if le {u16::from_le_bytes([p[0],p[1]])} else {u16::from_be_bytes([p[0],p[1]])}).collect();
        return String::from_utf16(&units).map_err(|_|Error::Encoding);
    }
    let bytes=bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(bytes);
    std::str::from_utf8(bytes).map(str::to_owned).map_err(|_|Error::Encoding)
}
pub(super) fn parse(text: &str) -> Result<Document<'_>, Error> {
    let doc=Document::parse_with_options(text, ParsingOptions { allow_dtd:false, nodes_limit:MAX_NODES, ..Default::default() }).map_err(|_|Error::Malformed)?;
    for node in doc.descendants().filter(|n|n.is_element()) {
        if node.ancestors().take(MAX_DEPTH+2).count()>MAX_DEPTH+1 { return Err(Error::Depth); }
    }
    Ok(doc)
}
fn root_entries(text:&str, expected:&str, origin:Origin) -> Result<BTreeMap<String,Setting>,Error> {
    let doc=parse(text)?;
    let root=doc.root_element();
    if root.tag_name().name()!=expected { return Err(Error::UnexpectedRoot); }
    if root.tag_name().namespace().is_some() { return Err(Error::UnsupportedNamespace); }
    if root.children().any(|n|n.is_text() && !n.text().unwrap_or("").trim().is_empty()) {return Err(Error::Ambiguous);}
    let mut map=BTreeMap::new();
    for child in root.children().filter(|n|n.is_element()) {
        if child.tag_name().namespace().is_some() {return Err(Error::UnsupportedNamespace);}
        let key=child.tag_name().name().to_owned();
        if map.insert(key,Setting{origin,xml:text[child.range()].to_owned()}).is_some(){return Err(Error::Duplicate);}
    }
    Ok(map)
}
pub fn resolve(defaults:&[u8], overrides:Option<&[u8]>, expected:&str) -> Result<EffectiveSettings,Error> {
    let mut entries=root_entries(&decode(defaults)?,expected,Origin::Vendor)?;
    if let Some(bytes)=overrides {
        for (key,value) in root_entries(&decode(bytes)?,expected,Origin::Override)? {entries.insert(key,value);}
    }
    Ok(EffectiveSettings{entries})
}
fn snapshot(inspection:&Inspection,kind:ConfigKind)->Option<&FileState>{
    inspection.files.iter().find(|f|f.kind==kind).map(|f|&f.state)
}
pub fn resolve_inspection(inspection:&Inspection, expected:&str)->Result<EffectiveSettings,Error>{
    let Some(FileState::Present{bytes})=snapshot(inspection,ConfigKind::VendorDefaults) else{return Err(Error::MissingDefaults);};
    let overrides=match snapshot(inspection,ConfigKind::UserOverride){
        Some(FileState::Missing)=>None,
        Some(FileState::Present{bytes})=>Some(bytes.as_slice()),
        _=>return Err(Error::UnreadableOverride),
    };
    resolve(bytes,overrides,expected)
}
fn scalar(node:Node<'_, '_>)->Result<String,Error>{
    if node.attributes().len()!=0 || node.children().any(|n|n.is_element()) {return Err(Error::Ambiguous);}
    Ok(node.children().filter(|n|n.is_text()).filter_map(|n|n.text()).collect::<String>().trim().to_owned())
}
impl EffectiveSettings {
    pub fn origin(&self,key:&str)->Option<Origin>{self.entries.get(key).map(|s|s.origin)}
    pub fn keys(&self)->impl Iterator<Item=&str>{self.entries.keys().map(String::as_str)}
    pub fn scalar(&self,key:&str)->Result<Option<String>,Error>{
        let Some(s)=self.entries.get(key) else{return Ok(None);};
        let doc=parse(&s.xml)?;
        scalar(doc.root_element()).map(Some)
    }
    /// Lists and nested settings are never merged implicitly; this returns only a
    /// count for inspection, not proof of actual vendor override semantics.
    pub fn child_count(&self,key:&str)->Result<Option<usize>,Error>{
        let Some(s)=self.entries.get(key) else{return Ok(None);};
        let doc=parse(&s.xml)?;
        Ok(Some(doc.root_element().children().filter(|n|n.is_element()).count()))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn override_wins_and_defaults_preserved(){
        let x=resolve(b"<Fixture><Path>old</Path><Other>yes</Other></Fixture>",Some(b"<Fixture><Path>new &amp; safe</Path></Fixture>"),"Fixture").unwrap();
        assert_eq!(x.scalar("Path").unwrap().as_deref(),Some("new & safe"));
        assert_eq!(x.origin("Path"),Some(Origin::Override));
        assert_eq!(x.origin("Other"),Some(Origin::Vendor));
    }
    #[test]fn rejects_ambiguous_and_dtd(){
        assert!(resolve(b"<Fixture><A/><A/></Fixture>",None,"Fixture").is_err());
        assert!(resolve(b"<!DOCTYPE Fixture [<!ENTITY x SYSTEM 'file:///secret'>]><Fixture>&x;</Fixture>",None,"Fixture").is_err());
        assert!(resolve(b"<Fixture/>",Some(b""),"Fixture").is_err());
        assert!(resolve(b"<Wrong/>",None,"Fixture").is_err());
    }
    #[test]fn utf16_and_lists(){
        let mut b=vec![0xff,0xfe];
        for u in "<Fixture><A>é</A><List><Item/></List></Fixture>".encode_utf16(){b.extend(u.to_le_bytes());}
        let x=resolve(&b,None,"Fixture").unwrap();
        assert_eq!(x.scalar("A").unwrap().as_deref(),Some("é"));
        assert_eq!(x.child_count("List").unwrap(),Some(1));
        assert!(x.scalar("List").is_err());
    }
}
