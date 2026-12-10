//! Material-specific shade evidence; never infer optical colors, brands or substitutions.
use super::{Error,named,child,scalar};
use super::materials::optional;
use roxmltree::Node;
#[derive(Debug,PartialEq,Eq)]
pub struct ShadeGroup{
    /// None denotes an ungrouped list; Some("") is an explicit unnamed category.
    pub category:Option<String>,
    pub values:Vec<String>,
}
pub struct ShadeDefinition{
    pub groups:Vec<ShadeGroup>,
    pub default:Option<String>,
    pub unrecognized_elements:usize,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ShadeEvidence{Declared,Placeholder,NotDeclared,Incomplete}
impl ShadeDefinition{
    pub fn evidence(&self,code:&str)->ShadeEvidence{
        if self.groups.iter().any(|g|g.values.iter().any(|v|v==code)){
            if code=="---"{ShadeEvidence::Placeholder}else{ShadeEvidence::Declared}
        }else if self.unrecognized_elements>0{ShadeEvidence::Incomplete}else{ShadeEvidence::NotDeclared}
    }
    pub fn default_evidence(&self)->Option<ShadeEvidence>{self.default.as_deref().map(|v|self.evidence(v))}
}
fn category(node:Node<'_,'_>)->Result<String,Error>{
    if node.children().any(|n|n.is_element()){return Err(Error::Layout);}
    let s=node.children().filter(|n|n.is_text()).filter_map(|n|n.text()).collect::<String>();
    if s.trim().is_empty(){Ok(String::new())}else{scalar(node)}
}
fn values(node:Node<'_,'_>,unknown:&mut usize,total:&mut usize)->Result<Vec<String>,Error>{
    let mut result=Vec::new();
    for n in node.children().filter(|n|n.is_element()){
        if !named(n,"Value"){*unknown+=1;continue;}
        *total+=1;
        if *total>4096{return Err(Error::Limit);}
        result.push(scalar(n)?);
    }
    Ok(result)
}
pub(super) fn extract(material:Node<'_,'_>)->Result<Option<ShadeDefinition>,Error>{
    let Some(params)=optional(material,"MaterialParameters")? else{return Ok(None);};
    let mut colors=params.children().filter(|n|named(*n,"MaterialParameter")&&n.attribute("MatPropId")==Some("Color"));
    let Some(color)=colors.next() else{return Ok(None);};
    if colors.next().is_some(){return Err(Error::Duplicate);}
    let container=child(color,"MaterialParameterValues")?;
    let mut groups=Vec::new();
    let mut unknown=color.children().filter(|n|n.is_element()&&!named(*n,"MaterialParameterValues")&&!named(*n,"DefaultValue")).count();
    let mut total=0;
    for node in container.children().filter(|n|n.is_element()){
        if groups.len()>=1024{return Err(Error::Limit);}
        if named(node,"Values"){
            groups.push(ShadeGroup{category:None,values:values(node,&mut unknown,&mut total)?});
        }else if named(node,"MaterialParameterCategory"){
            let name=category(child(node,"ShortName")?)?;
            unknown+=node.children().filter(|n|n.is_element()&&!named(*n,"ShortName")&&!named(*n,"Values")).count();
            groups.push(ShadeGroup{category:Some(name),values:values(child(node,"Values")?,&mut unknown,&mut total)?});
        }else{unknown+=1;}
    }
    let default=optional(color,"DefaultValue")?.map(scalar).transpose()?;
    Ok(Some(ShadeDefinition{groups,default,unrecognized_elements:unknown}))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn groups_defaults_and_exact_codes(){
        let doc=roxmltree::Document::parse(r#"<Material><MaterialParameters><MaterialParameter MatPropId="Color"><MaterialParameterValues><Values><Value>A</Value></Values><MaterialParameterCategory><ShortName>A</ShortName><Values><Value>A2</Value><Value>A3.5</Value></Values></MaterialParameterCategory><MaterialParameterCategory><ShortName/><Values><Value>---</Value></Values></MaterialParameterCategory></MaterialParameterValues><DefaultValue>---</DefaultValue></MaterialParameter></MaterialParameters></Material>"#).unwrap();
        let s=extract(doc.root_element()).unwrap().unwrap();
        assert_eq!(s.groups[0].category,None);
        assert_eq!(s.groups[2].category,Some(String::new()));
        assert_eq!(s.default_evidence(),Some(ShadeEvidence::Placeholder));
        assert_eq!(s.evidence("A3.5"),ShadeEvidence::Declared);
        assert_eq!(s.evidence("a3.5"),ShadeEvidence::NotDeclared);
    }
    #[test]fn missing_and_unknown_are_distinct(){
        let d=roxmltree::Document::parse("<Material/>").unwrap();
        assert!(extract(d.root_element()).unwrap().is_none());
        let d=roxmltree::Document::parse(r#"<Material><MaterialParameters><MaterialParameter MatPropId="Color"><MaterialParameterValues><FutureFormat/></MaterialParameterValues></MaterialParameter></MaterialParameters></Material>"#).unwrap();
        assert_eq!(extract(d.root_element()).unwrap().unwrap().evidence("A2"),ShadeEvidence::Incomplete);
    }
}
