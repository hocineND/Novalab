//! Preserve scoped parameter evidence; do not calculate effective machining settings.
use super::{Error,named,child,scalar};
use super::materials::optional;
use roxmltree::Node;
use std::collections::BTreeSet;
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub enum ParameterKind{Numeric,Enumerative,Textual}
#[derive(Debug,Clone,PartialEq,Eq,PartialOrd,Ord)]
pub enum ParameterScope{Global,Work(String),Material{work:String,material:String}}
pub struct ParameterField{pub name:String,pub value:String}
pub struct OptionValue{pub value:String,pub keyword:Option<String>}
pub struct DependencyGroup{pub trigger:String,pub values:Vec<String>}
pub struct Dependency{pub target:String,pub groups:Vec<DependencyGroup>,pub unknown_elements:usize}
pub struct ParameterEntry{
    pub scope:ParameterScope,pub kind:ParameterKind,pub code:String,
    pub fields:Vec<ParameterField>,pub options:Vec<OptionValue>,
    pub dependencies:Vec<Dependency>,pub unknown_elements:usize,
    pub global_definition_found:bool,
}
pub struct ParameterIndex{pub entries:Vec<ParameterEntry>,pub unknown_container_elements:usize}
impl ParameterIndex{
    /// Source records in global / work / material order, not resolved values.
    pub fn layers<'a>(&'a self,work:&str,material:&str,code:&str)->Vec<&'a ParameterEntry>{
        self.entries.iter().filter(|e|e.code==code&&match &e.scope{
            ParameterScope::Global=>true,ParameterScope::Work(w)=>w==work,
            ParameterScope::Material{work:w,material:m}=>w==work&&m==material
        }).collect()
    }
}
fn attr(n:Node<'_,'_>,name:&str)->Result<String,Error>{
    let s=n.attribute(name).ok_or(Error::Layout)?;
    if s.is_empty()||s.len()>256||s.trim()!=s||s.chars().any(|c|c.is_control()){return Err(Error::InvalidText);}
    Ok(s.to_owned())
}
fn kind(n:Node<'_,'_>,prefix:&str)->Option<ParameterKind>{
    if named(n,&format!("{prefix}NumericParameter")){Some(ParameterKind::Numeric)}
    else if named(n,&format!("{prefix}NumericParameterEnumerative")){Some(ParameterKind::Enumerative)}
    else if named(n,&format!("{prefix}TextualParameter")){Some(ParameterKind::Textual)}else{None}
}
fn entry(n:Node<'_,'_>,scope:ParameterScope,k:ParameterKind)->Result<ParameterEntry,Error>{
    let code=if scope==ParameterScope::Global{scalar(child(n,"ShortName")?)?}else{attr(n,"ParamId")?};
    let mut e=ParameterEntry{scope,kind:k,code,fields:Vec::new(),options:Vec::new(),dependencies:Vec::new(),unknown_elements:0,global_definition_found:false};
    for f in n.children().filter(|n|n.is_element()){
        if named(f,"ShortName"){continue;}
        if ["DefaultValue","Value","MinValue","MaxValue","StepSize","Unit","HiddenFromUser","AdvancedParameter","ExcludeInMultiDieMode"].iter().any(|tag|named(f,tag)){
            // Empty or structured fields remain unresolved, not silently coerced.
            match scalar(f){Ok(value)=>e.fields.push(ParameterField{name:f.tag_name().name().to_owned(),value}),Err(_)=>e.unknown_elements+=1}
        }else if named(f,"PossibleValues"){
            for v in f.children().filter(|n|n.is_element()){
                if !named(v,"Value"){e.unknown_elements+=1;continue;}
                let keyword=if v.attribute("Keyword").is_some(){Some(attr(v,"Keyword")?)}else{None};
                e.options.push(OptionValue{value:scalar(v)?,keyword});
            }
        }else if named(f,"DependentParameterList"){
            for d in f.children().filter(|n|n.is_element()){
                if !named(d,"DependentTextualParameter"){e.unknown_elements+=1;continue;}
                let mut dep=Dependency{target:scalar(child(d,"ShortName")?)?,groups:Vec::new(),unknown_elements:0};
                for g in d.children().filter(|n|n.is_element()){
                    if named(g,"ShortName"){continue;}
                    if !named(g,"ValueGroup"){dep.unknown_elements+=1;continue;}
                    let mut group=DependencyGroup{trigger:attr(g,"valueId")?,values:Vec::new()};
                    for v in g.children().filter(|n|n.is_element()){
                        if named(v,"Value"){group.values.push(scalar(v)?);}else{dep.unknown_elements+=1;}
                    }
                    dep.groups.push(group);
                }
                e.dependencies.push(dep);
            }
        }else{e.unknown_elements+=1;}
    }
    Ok(e)
}
fn collect(index:&mut ParameterIndex,root:Node<'_,'_>,tag:&str,prefix:&str,scope:ParameterScope)->Result<(),Error>{
    let Some(list)=optional(root,tag)? else{return Ok(());};
    for n in list.children().filter(|n|n.is_element()){
        let Some(k)=kind(n,prefix)else{index.unknown_container_elements+=1;continue;};
        if index.entries.len()>=20000{return Err(Error::Limit);}
        index.entries.push(entry(n,scope.clone(),k)?);
    }
    Ok(())
}
pub(super) fn extract(root:Node<'_,'_>)->Result<ParameterIndex,Error>{
    let mut i=ParameterIndex{entries:Vec::new(),unknown_container_elements:0};
    collect(&mut i,root,"NumericParameters","",ParameterScope::Global)?;
    collect(&mut i,root,"TextualParameters","",ParameterScope::Global)?;
    let global=i.entries.iter().map(|e|(e.kind,e.code.clone())).collect::<BTreeSet<_>>();
    for w in child(root,"WorkTypeList")?.children().filter(|n|named(*n,"WorkType")){
        let work=scalar(child(w,"ShortName")?)?;
        let scope=ParameterScope::Work(work.clone());
        collect(&mut i,w,"WorkTypeNumericParameters","WorkType",scope.clone())?;
        collect(&mut i,w,"WorkTypeTextualParameters","WorkType",scope)?;
        if let Some(list)=optional(w,"MaterialList")?{
            for m in list.children().filter(|n|named(*n,"Material")){
                let scope=ParameterScope::Material{work:work.clone(),material:attr(m,"Id")?};
                collect(&mut i,m,"MaterialNumericParameters","Material",scope.clone())?;
                collect(&mut i,m,"MaterialTextualParameters","Material",scope)?;
            }
        }
    }
    for e in &mut i.entries{e.global_definition_found=global.contains(&(e.kind,e.code.clone()));}
    Ok(i)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn layers_preserve_scope_and_dependencies(){
        let d=roxmltree::Document::parse(r#"<WorkTypes><NumericParameters><NumericParameter><ShortName>N</ShortName><DefaultValue>0.3</DefaultValue><Unit>mm</Unit></NumericParameter></NumericParameters><TextualParameters><TextualParameter><ShortName>T</ShortName><DependentParameterList><DependentTextualParameter><ShortName>U</ShortName><ValueGroup valueId="X"><Value>Y</Value></ValueGroup></DependentTextualParameter></DependentParameterList></TextualParameter></TextualParameters><WorkTypeList><WorkType><ShortName>W</ShortName><WorkTypeNumericParameters><WorkTypeNumericParameter ParamId="N"/></WorkTypeNumericParameters><MaterialList><Material Id="M"><MaterialNumericParameters><MaterialNumericParameter ParamId="N"><Value>0.5</Value></MaterialNumericParameter></MaterialNumericParameters></Material></MaterialList></WorkType></WorkTypeList></WorkTypes>"#).unwrap();
        let i=extract(d.root_element()).unwrap();
        let l=i.layers("W","M","N");
        assert_eq!(l.len(),3);assert!(l[1].fields.is_empty());assert_eq!(l[2].fields[0].value,"0.5");
        assert!(l.iter().all(|e|e.global_definition_found));
        assert_eq!(i.layers("W","Other","N").len(),2);
        assert_eq!(i.layers("W","M","T")[0].dependencies[0].groups[0].trigger,"X");
    }
}
