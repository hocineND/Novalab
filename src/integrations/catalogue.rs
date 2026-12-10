//! Read-only technical catalogue recognition, not a clinical rules engine.
use super::effective_settings;
use roxmltree::Node;
use sha2::{Digest,Sha256};
use std::collections::BTreeSet;
mod materials;
mod shades;
mod work_types;
mod parameters;
pub mod labels;
pub mod provenance;
pub mod inventory_mapping;
pub mod validation;
pub use parameters::{ParameterIndex,ParameterKind,ParameterEntry,ParameterScope,ParameterField,Dependency,DependencyGroup,OptionValue};
pub use work_types::{WorkIndex,WorkDefinition,MaterialRule,PairEvidence,WorkRole};
pub use shades::{ShadeGroup,ShadeDefinition,ShadeEvidence};
pub use materials::{MaterialDefinition,MaterialRole,MaterialIndex,GroupMatch};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Xml, Layout, Duplicate, InvalidText, Limit }
#[derive(Clone,Copy,PartialEq,Eq,Hash)]
pub struct Revision([u8;32]);
impl Revision {pub fn bytes(self)->[u8;32]{self.0}}
pub struct Catalogue {
    pub revision:Revision,
    pub name:String,
    pub materials:Vec<String>,
    pub material_index:MaterialIndex,
    pub work_types:Vec<String>,
    pub work_index:WorkIndex,
    pub parameter_index:ParameterIndex,
    pub material_properties:Vec<String>,
    pub numeric_parameters:Vec<String>,
    pub textual_parameters:Vec<String>,
    pub unknown_parameter_elements:usize,
}
fn named(node:Node<'_,'_>,name:&str)->bool{
    node.is_element()&&node.tag_name().namespace().is_none()&&node.tag_name().name()==name
}
fn child<'a,'i>(node:Node<'a,'i>,name:&str)->Result<Node<'a,'i>,Error>{
    let mut list=node.children().filter(|n|named(*n,name));
    let first=list.next().ok_or(Error::Layout)?;
    if list.next().is_some(){return Err(Error::Duplicate);}
    Ok(first)
}
fn scalar(node:Node<'_,'_>)->Result<String,Error>{
    if node.children().any(|n|n.is_element()){return Err(Error::Layout);}
    let s=node.children().filter(|n|n.is_text()).filter_map(|n|n.text()).collect::<String>();
    let s=s.trim();
    if s.is_empty()||s.len()>256||s.chars().any(|c|c.is_control()){return Err(Error::InvalidText);}
    Ok(s.to_owned())
}
fn codes(parent:Node<'_,'_>,allowed:&[&str])->Result<(Vec<String>,usize),Error>{
    let mut result=Vec::new();let mut seen=BTreeSet::new();let mut unknown=0;
    for n in parent.children().filter(|n|n.is_element()){
        if !allowed.iter().any(|tag|named(n,tag)){unknown+=1;continue;}
        if result.len()>=4096{return Err(Error::Limit);}
        let id=scalar(child(n,"ShortName")?)?;
        if !seen.insert(id.clone()){return Err(Error::Duplicate);}
        result.push(id);
    }
    Ok((result,unknown))
}
pub fn inspect(bytes:&[u8])->Result<Catalogue,Error>{
    let xml=effective_settings::decode(bytes).map_err(|_|Error::Xml)?;
    let doc=effective_settings::parse(&xml).map_err(|_|Error::Xml)?;
    let root=doc.root_element();
    if !named(root,"WorkParameterDB"){return Err(Error::Layout);}
    let name=scalar(child(root,"Name")?)?;
    let materials=child(root,"Materials")?;
    let work=child(root,"WorkTypes")?;
    let (materials_ids,m)=codes(child(materials,"MaterialList")?,&["Material"])?;
    let material_index=materials::extract(materials)?;
    let (properties,p)=codes(child(materials,"MaterialProperties")?,&["MaterialProperty"])?;
    let (work_types,w)=codes(child(work,"WorkTypeList")?,&["WorkType"])?;
    let work_index=work_types::extract(work,&material_index)?;
    let (numeric,n)=codes(child(work,"NumericParameters")?,&["NumericParameter","NumericParameterEnumerative"])?;
    let parameter_index=parameters::extract(work)?;
    let (textual,t)=codes(child(work,"TextualParameters")?,&["TextualParameter"])?;
    if materials_ids.is_empty()||work_types.is_empty(){return Err(Error::Layout);}
    // Images, links, paths, and executable or clinical settings are not consumed.
    Ok(Catalogue{revision:Revision(Sha256::digest(bytes).into()),name,materials:materials_ids,material_index,work_types,work_index,parameter_index,material_properties:properties,numeric_parameters:numeric,textual_parameters:textual,unknown_parameter_elements:m+p+w+n+t})
}
#[cfg(test)]
mod tests{
    use super::*;
    const FIXTURE:&str=r#"<WorkParameterDB><Name>Fixture</Name><Materials><MaterialProperties><MaterialProperty><ShortName>FixtureColor</ShortName></MaterialProperty></MaterialProperties><MaterialList><Material><ShortName>M1</ShortName></Material></MaterialList><MaterialImages><Image>ignored</Image></MaterialImages></Materials><WorkTypes><NumericParameters><NumericParameter><ShortName>N1</ShortName></NumericParameter><NumericParameterEnumerative><ShortName>N2</ShortName></NumericParameterEnumerative></NumericParameters><TextualParameters><TextualParameter><ShortName>T1</ShortName></TextualParameter></TextualParameters><WorkTypeList><WorkType><ShortName>W1</ShortName></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#;
    #[test]fn recognition_and_revision(){
        let c=inspect(FIXTURE.as_bytes()).unwrap();
        assert_eq!(c.materials,vec!["M1"]);assert_eq!(c.work_types,vec!["W1"]);
        assert_eq!(c.numeric_parameters.len(),2);assert_eq!(c.unknown_parameter_elements,0);
        let changed=FIXTURE.replace("M1","M2");
        assert!(c.revision!=inspect(changed.as_bytes()).unwrap().revision);
    }
    #[test]fn duplicates_and_dtd_rejected(){
        let duplicate=FIXTURE.replace("</MaterialList>","<Material><ShortName>M1</ShortName></Material></MaterialList>");
        assert!(matches!(inspect(duplicate.as_bytes()),Err(Error::Duplicate)));
        assert!(inspect(b"<!DOCTYPE WorkParameterDB [<!ENTITY x SYSTEM 'file:///secret'>]><WorkParameterDB>&x;</WorkParameterDB>").is_err());
    }
}
