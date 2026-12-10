//! Structural inspection only. File extensions are hints, not authenticated formats.
//! Never expose XML text values, attribute values, patient metadata or paths.
use super::effective_settings;
use roxmltree::Node;
use sha2::{Sha256,Digest};
use std::collections::BTreeMap;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum DocumentHint{DentalProject,ConstructionInfo}
impl DocumentHint{
    pub fn from_extension(extension:&str)->Option<Self>{
        if extension.eq_ignore_ascii_case("dentalProject"){Some(Self::DentalProject)}
        else if extension.eq_ignore_ascii_case("constructionInfo"){Some(Self::ConstructionInfo)}else{None}
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Xml(effective_settings::Error),Limit}
#[derive(Clone,PartialEq,Eq,PartialOrd,Ord)]
pub struct ExpandedName{pub namespace:Option<String>,pub local:String}
#[derive(Clone,PartialEq,Eq,PartialOrd,Ord)]
pub struct ShapeKey{pub path:Vec<ExpandedName>,pub attributes:Vec<ExpandedName>}
pub struct ShapeEntry{pub key:ShapeKey,pub occurrences:usize,pub with_text:usize}
pub struct Inspection{
    pub hint:DocumentHint,pub digest:[u8;32],pub root:ExpandedName,
    pub elements:usize,pub shapes:Vec<ShapeEntry>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum SchemaStatus{Unverified}
impl Inspection{
    pub fn status(&self)->SchemaStatus{SchemaStatus::Unverified}
    pub fn can_import(&self)->bool{false}
}
fn name(local:&str,namespace:Option<&str>)->Result<ExpandedName,Error>{
    if local.len()>256||namespace.is_some_and(|s|s.len()>512){return Err(Error::Limit);}
    Ok(ExpandedName{namespace:namespace.map(str::to_owned),local:local.to_owned()})
}
fn element(n:Node<'_,'_>)->Result<ExpandedName,Error>{
    name(n.tag_name().name(),n.tag_name().namespace())
}
/// Inspection is for local review only. Custom XML element/attribute names and
/// namespace URIs may themselves be identifying; do not log or upload them.
pub fn inspect(hint:DocumentHint,bytes:&[u8])->Result<Inspection,Error>{
    let xml=effective_settings::decode(bytes).map_err(Error::Xml)?;
    let doc=effective_settings::parse(&xml).map_err(Error::Xml)?;
    let root=element(doc.root_element())?;
    let mut shapes:BTreeMap<ShapeKey,(usize,usize)>=BTreeMap::new();
    let mut elements=0;
    let mut budget=0usize;
    for n in doc.descendants().filter(|n|n.is_element()){
        elements+=1;
        let mut path=n.ancestors().filter(|a|a.is_element()).map(element).collect::<Result<Vec<_>,_>>()?;
        path.reverse();
        if n.attributes().len()>64{return Err(Error::Limit);}
        let mut attributes=n.attributes().map(|a|name(a.name(),a.namespace())).collect::<Result<Vec<_>,_>>()?;
        attributes.sort();
        let size=path.iter().chain(attributes.iter()).map(|x|x.local.len()+x.namespace.as_ref().map_or(0,String::len)+32).sum::<usize>();
        budget=budget.checked_add(size).ok_or(Error::Limit)?;
        if budget>16*1024*1024{return Err(Error::Limit);}
        let key=ShapeKey{path,attributes};
        let entry=shapes.entry(key).or_default();
        entry.0+=1;
        if n.children().any(|c|c.is_text()&&!c.text().unwrap_or("").trim().is_empty()){entry.1+=1;}
        if shapes.len()>4096{return Err(Error::Limit);}
    }
    let shapes=shapes.into_iter().map(|(key,(occurrences,with_text))|ShapeEntry{key,occurrences,with_text}).collect();
    Ok(Inspection{hint,digest:Sha256::digest(bytes).into(),root,elements,shapes})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn structure_is_not_format_approval(){
        let a=inspect(DocumentHint::DentalProject,br#"<Fixture xmlns="urn:fixture"><Item id="secret">alpha</Item><Item id="other">beta</Item></Fixture>"#).unwrap();
        assert_eq!(a.elements,3);assert_eq!(a.shapes.len(),2);
        let item=a.shapes.iter().find(|e|e.key.path.len()==2).unwrap();
        assert_eq!(item.occurrences,2);assert_eq!(item.with_text,2);
        assert_eq!(item.key.attributes[0].local,"id");
        assert_eq!(a.status(),SchemaStatus::Unverified);assert!(!a.can_import());
        assert_eq!(DocumentHint::from_extension("DENTALPROJECT"),Some(DocumentHint::DentalProject));
        assert_eq!(DocumentHint::from_extension("xml"),None);
    }
    #[test]fn rejects_dtd_and_malformed(){
        assert!(inspect(DocumentHint::ConstructionInfo,b"<!DOCTYPE Fixture [<!ENTITY x SYSTEM 'file:///secret'>]><Fixture>&x;</Fixture>").is_err());
        assert!(inspect(DocumentHint::DentalProject,b"<Fixture>").is_err());
    }
}
