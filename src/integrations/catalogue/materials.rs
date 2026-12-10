//! Material identity and declared compatibility group evidence.
//! Group identifiers are not necessarily material IDs; no substitution inference.
use super::{Error,named,child,scalar};
use roxmltree::Node;
use std::collections::{BTreeMap,BTreeSet};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum MaterialRole { ReferenceOnly, TechnicalCandidate }
pub struct MaterialDefinition{
    pub code:String,
    pub shades:Option<super::ShadeDefinition>,
    pub role:MaterialRole,
    pub declared_groups:Vec<String>,
    pub groups_declared:bool,
    pub unrecognized_group_elements:usize,
}
#[derive(Debug,PartialEq,Eq)]
pub enum GroupMatch{SameCode,SharedDeclaredGroups(Vec<String>),NoSharedEvidence,UnknownMaterial}
pub struct MaterialIndex{
    definitions:BTreeMap<String,MaterialDefinition>,
    pub display_order:Vec<String>,
    pub unresolved_order_codes:Vec<String>,
}
impl MaterialIndex{
    pub fn get(&self,code:&str)->Option<&MaterialDefinition>{self.definitions.get(code)}
    pub fn compare(&self,a:&str,b:&str)->GroupMatch{
        let (Some(a),Some(b))=(self.get(a),self.get(b)) else{return GroupMatch::UnknownMaterial;};
        if a.code==b.code{return GroupMatch::SameCode;}
        let shared=a.declared_groups.iter().filter(|g|b.declared_groups.contains(g)).cloned().collect::<Vec<_>>();
        if shared.is_empty(){GroupMatch::NoSharedEvidence}else{GroupMatch::SharedDeclaredGroups(shared)}
    }
}
pub(super) fn optional<'a,'i>(node:Node<'a,'i>,name:&str)->Result<Option<Node<'a,'i>>,Error>{
    let mut entries=node.children().filter(|n|named(*n,name));
    let first=entries.next();
    if entries.next().is_some(){return Err(Error::Duplicate);}
    Ok(first)
}
pub(super) fn extract(root:Node<'_,'_>)->Result<MaterialIndex,Error>{
    let mut definitions=BTreeMap::new();let mut file_order=Vec::new();
    for n in child(root,"MaterialList")?.children().filter(|n|named(*n,"Material")){
        if definitions.len()>=4096{return Err(Error::Limit);}
        let code=scalar(child(n,"ShortName")?)?;
        let role=if matches!(code.as_str(),"None"|"Healthy"){MaterialRole::ReferenceOnly}else{MaterialRole::TechnicalCandidate};
        let group_node=optional(n,"CompatibleMaterialNames")?;
        let mut groups=Vec::new();let mut seen=BTreeSet::new();let mut unknown=0;
        if let Some(group_node)=group_node{
            for g in group_node.children().filter(|n|n.is_element()){
                if !named(g,"MaterialId"){unknown+=1;continue;}
                let value=scalar(g)?;
                if seen.insert(value.clone()){groups.push(value);}
                if groups.len()>1024{return Err(Error::Limit);}
            }
        }
        let shades=super::shades::extract(n)?;
        let definition=MaterialDefinition{code:code.clone(),shades,role,declared_groups:groups,groups_declared:group_node.is_some(),unrecognized_group_elements:unknown};
        if definitions.insert(code.clone(),definition).is_some(){return Err(Error::Duplicate);}
        file_order.push(code);
    }
    let mut display_order=Vec::new();let mut unresolved_order_codes=Vec::new();let mut seen=BTreeSet::new();
    if let Some(order)=optional(root,"MaterialSortOrderRaw")?{
        if order.children().any(|n|n.is_element()){return Err(Error::Layout);}
        for token in order.children().filter(|n|n.is_text()).filter_map(|n|n.text()).flat_map(str::split_whitespace){
            if token.len()>256||token.chars().any(|c|c.is_control()){return Err(Error::InvalidText);}
            if !seen.insert(token.to_owned()){continue;}
            if seen.len()>4096{return Err(Error::Limit);}
            if definitions.contains_key(token){display_order.push(token.to_owned());}else{unresolved_order_codes.push(token.to_owned());}
        }
    }
    for code in file_order{if seen.insert(code.clone()){display_order.push(code);}}
    Ok(MaterialIndex{definitions,display_order,unresolved_order_codes})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn groups_are_evidence_not_substitution_rules(){
        let doc=roxmltree::Document::parse(r#"<Materials><MaterialSortOrderRaw>M2 M1 Unknown</MaterialSortOrderRaw><MaterialList><Material><ShortName>M1</ShortName><CompatibleMaterialNames><MaterialId>GroupX</MaterialId></CompatibleMaterialNames></Material><Material><ShortName>M2</ShortName><CompatibleMaterialNames><MaterialId>GroupX</MaterialId></CompatibleMaterialNames></Material><Material><ShortName>Healthy</ShortName></Material></MaterialList></Materials>"#).unwrap();
        let m=extract(doc.root_element()).unwrap();
        assert_eq!(m.display_order,vec!["M2","M1","Healthy"]);
        assert_eq!(m.unresolved_order_codes,vec!["Unknown"]);
        assert_eq!(m.compare("M1","M2"),GroupMatch::SharedDeclaredGroups(vec!["GroupX".into()]));
        assert_eq!(m.compare("M1","GroupX"),GroupMatch::UnknownMaterial);
        assert_eq!(m.compare("M1","Healthy"),GroupMatch::NoSharedEvidence);
        assert_eq!(m.get("Healthy").unwrap().role,MaterialRole::ReferenceOnly);
        assert!(!m.get("Healthy").unwrap().groups_declared);
    }
}
