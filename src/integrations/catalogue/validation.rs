//! Structural acceptance diagnostics only; never authorize manufacturing.
use super::{Catalogue,ParameterScope,ParameterKind,ShadeEvidence};
use std::collections::BTreeSet;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum IssueKind{UnknownMaterial,MissingMaterialList,UnknownOrderCode,MissingParameterDefinition,DuplicateParameter,UnknownDependencyTarget,UnresolvedShadeDefault,UninterpretedContent}
pub struct Issue{pub kind:IssueKind,pub context:String}
pub struct Report{pub materials:usize,pub work_types:usize,pub material_pairs:usize,pub parameters:usize,pub issues:Vec<Issue>,pub omitted_issues:usize}
impl Report{
    fn add(&mut self,kind:IssueKind,context:String){
        if self.issues.len()<1024{self.issues.push(Issue{kind,context});}else{self.omitted_issues+=1;}
    }
    pub fn requires_review(&self)->bool{!self.issues.is_empty()||self.omitted_issues>0}
}
pub fn assess(c:&Catalogue)->Report{
    let mut r=Report{materials:c.materials.len(),work_types:c.work_types.len(),material_pairs:0,parameters:c.parameter_index.entries.len(),issues:Vec::new(),omitted_issues:0};
    for code in &c.material_index.unresolved_order_codes{r.add(IssueKind::UnknownOrderCode,code.clone());}
    for code in &c.materials{
        if let Some(m)=c.material_index.get(code){
            if m.unrecognized_group_elements>0{r.add(IssueKind::UninterpretedContent,code.clone());}
            if let Some(s)=&m.shades{
                if s.unrecognized_elements>0{r.add(IssueKind::UninterpretedContent,code.clone());}
                if matches!(s.default_evidence(),Some(ShadeEvidence::NotDeclared|ShadeEvidence::Incomplete)){r.add(IssueKind::UnresolvedShadeDefault,code.clone());}
            }
        }
    }
    for code in &c.work_types{
        if let Some(w)=c.work_index.get(code){
            r.material_pairs+=w.materials.len();
            if !w.materials_declared{r.add(IssueKind::MissingMaterialList,code.clone());}
            if w.unknown_list_elements>0{r.add(IssueKind::UninterpretedContent,code.clone());}
            for m in &w.materials{if !m.known_material{r.add(IssueKind::UnknownMaterial,format!("{code}/{}",m.code));}}
        }
    }
    let global=c.parameter_index.entries.iter().filter(|e|e.scope==ParameterScope::Global&&e.kind==ParameterKind::Textual).map(|e|e.code.as_str()).collect::<BTreeSet<_>>();
    let mut seen=BTreeSet::new();
    for e in &c.parameter_index.entries{
        let ctx=format!("{:?}/{:?}/{}",e.scope,e.kind,e.code);
        if !seen.insert((&e.scope,e.kind,&e.code)){r.add(IssueKind::DuplicateParameter,ctx.clone());}
        if !e.global_definition_found{r.add(IssueKind::MissingParameterDefinition,ctx.clone());}
        if e.unknown_elements>0{r.add(IssueKind::UninterpretedContent,ctx.clone());}
        for d in &e.dependencies{
            if !global.contains(d.target.as_str()){r.add(IssueKind::UnknownDependencyTarget,format!("{ctx}/{}",d.target));}
            if d.unknown_elements>0{r.add(IssueKind::UninterpretedContent,ctx.clone());}
        }
    }
    if c.unknown_parameter_elements>0||c.parameter_index.unknown_container_elements>0{r.add(IssueKind::UninterpretedContent,"Catalogue containers".into());}
    r
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn unresolved_association_and_parameter_are_reported(){
        let c=super::super::inspect(br#"<WorkParameterDB><Name>Fixture</Name><Materials><MaterialProperties/><MaterialList><Material><ShortName>M</ShortName></Material></MaterialList></Materials><WorkTypes><NumericParameters/><TextualParameters/><WorkTypeList><WorkType><ShortName>W</ShortName><MaterialList><Material Id="Other"/></MaterialList><WorkTypeNumericParameters><WorkTypeNumericParameter ParamId="N"/></WorkTypeNumericParameters></WorkType></WorkTypeList></WorkTypes></WorkParameterDB>"#).unwrap();
        let r=assess(&c);assert_eq!(r.material_pairs,1);assert!(r.requires_review());
        assert!(r.issues.iter().any(|i|i.kind==IssueKind::UnknownMaterial));
        assert!(r.issues.iter().any(|i|i.kind==IssueKind::MissingParameterDefinition));
    }
}
