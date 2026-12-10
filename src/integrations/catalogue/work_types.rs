//! Explicit catalogue work/material associations, not clinical or license approval.
use super::{Error,named,child,scalar,MaterialIndex};
use super::materials::optional;
use roxmltree::Node;
use std::collections::BTreeMap;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WorkRole{ReferenceOnly,RequiresReview}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum PairEvidence{Declared,ReferenceOnly,NotListed,Incomplete,UnknownWork,UnknownMaterial}
pub struct MaterialRule{
    pub code:String,
    pub known_material:bool,
    pub numeric_overrides:bool,
    pub textual_overrides:bool,
}
pub struct WorkDefinition{
    pub code:String,
    pub role:WorkRole,
    pub auto_connector:Option<bool>,
    pub connector_possible:Option<bool>,
    pub separate_gingiva_scan_possible:Option<bool>,
    pub exclude_in_multi_die_mode:Option<bool>,
    pub implant_possible:Option<bool>,
    pub requires_advanced_module:Option<bool>,
    pub materials_declared:bool,
    pub materials:Vec<MaterialRule>,
    pub unknown_list_elements:usize,
}
pub struct WorkIndex{definitions:BTreeMap<String,WorkDefinition>}
impl WorkIndex{
    pub fn get(&self,code:&str)->Option<&WorkDefinition>{self.definitions.get(code)}
    pub fn pair(&self,materials:&MaterialIndex,work:&str,material:&str)->PairEvidence{
        let Some(w)=self.get(work)else{return PairEvidence::UnknownWork;};
        let Some(m)=materials.get(material)else{return PairEvidence::UnknownMaterial;};
        if w.materials.iter().any(|r|r.code==material&&r.known_material){
            if w.role==WorkRole::ReferenceOnly||m.role==super::MaterialRole::ReferenceOnly{PairEvidence::ReferenceOnly}else{PairEvidence::Declared}
        }else if !w.materials_declared||w.unknown_list_elements>0{PairEvidence::Incomplete}else{PairEvidence::NotListed}
    }
}
fn flag(n:Node<'_,'_>,tag:&str)->Result<Option<bool>,Error>{
    optional(n,tag)?.map(|v|match scalar(v)?.as_str(){"true"|"1"=>Ok(true),"false"|"0"=>Ok(false),_=>Err(Error::InvalidText)}).transpose()
}
pub(super) fn extract(root:Node<'_,'_>,materials:&MaterialIndex)->Result<WorkIndex,Error>{
    let mut definitions=BTreeMap::new();
    for n in child(root,"WorkTypeList")?.children().filter(|n|named(*n,"WorkType")){
        if definitions.len()>=4096{return Err(Error::Limit);}
        let code=scalar(child(n,"ShortName")?)?;
        let role=if matches!(code.as_str(),"HealthyTooth"|"Antagonist"){WorkRole::ReferenceOnly}else{WorkRole::RequiresReview};
        let list=optional(n,"MaterialList")?;
        let mut rules=Vec::new();let mut unknown=0;
        if let Some(list)=list{
            for m in list.children().filter(|n|n.is_element()){
                if !named(m,"Material"){unknown+=1;continue;}
                let id=m.attribute("Id").ok_or(Error::Layout)?;
                if id.is_empty()||id.len()>256||id.trim()!=id||id.chars().any(|c|c.is_control()){return Err(Error::InvalidText);}
                if rules.len()>=4096{return Err(Error::Limit);}
                if rules.iter().any(|r:&MaterialRule|r.code==id){return Err(Error::Duplicate);}
                rules.push(MaterialRule{code:id.to_owned(),known_material:materials.get(id).is_some(),
                    numeric_overrides:optional(m,"MaterialNumericParameters")?.is_some(),
                    textual_overrides:optional(m,"MaterialTextualParameters")?.is_some()});
            }
        }
        let work=WorkDefinition{code:code.clone(),role,auto_connector:flag(n,"AutoConnector")?,connector_possible:flag(n,"ConnectorPossible")?,separate_gingiva_scan_possible:flag(n,"SeparateGingivaScanPossible")?,exclude_in_multi_die_mode:flag(n,"ExcludeInMultiDieMode")?,implant_possible:flag(n,"ImplantPossible")?,requires_advanced_module:flag(n,"RequiresAdvancedModule")?,materials_declared:list.is_some(),materials:rules,unknown_list_elements:unknown};
        if definitions.insert(code,work).is_some(){return Err(Error::Duplicate);}
    }
    Ok(WorkIndex{definitions})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn explicit_pairs_and_reference_roles(){
        let doc=roxmltree::Document::parse(r#"<Root><Materials><MaterialList><Material><ShortName>M1</ShortName></Material><Material><ShortName>M2</ShortName></Material><Material><ShortName>Healthy</ShortName></Material></MaterialList></Materials><WorkTypes><WorkTypeList><WorkType><ShortName>W1</ShortName><ConnectorPossible>true</ConnectorPossible><MaterialList><Material Id="M1"><MaterialNumericParameters/></Material><Material Id="Unknown"/></MaterialList></WorkType><WorkType><ShortName>HealthyTooth</ShortName><MaterialList><Material Id="Healthy"/></MaterialList></WorkType><WorkType><ShortName>W2</ShortName></WorkType></WorkTypeList></WorkTypes></Root>"#).unwrap();
        let root=doc.root_element();
        let m=super::super::materials::extract(child(root,"Materials").unwrap()).unwrap();
        let w=extract(child(root,"WorkTypes").unwrap(),&m).unwrap();
        assert_eq!(w.pair(&m,"W1","M1"),PairEvidence::Declared);
        assert_eq!(w.pair(&m,"W1","M2"),PairEvidence::NotListed);
        assert_eq!(w.pair(&m,"W1","Unknown"),PairEvidence::UnknownMaterial);
        assert_eq!(w.pair(&m,"W2","M1"),PairEvidence::Incomplete);
        assert_eq!(w.pair(&m,"HealthyTooth","Healthy"),PairEvidence::ReferenceOnly);
        assert_eq!(w.get("W1").unwrap().connector_possible,Some(true));
        assert!(w.get("W1").unwrap().materials[0].numeric_overrides);
        assert!(!w.get("W1").unwrap().materials[1].known_material);
    }
}
