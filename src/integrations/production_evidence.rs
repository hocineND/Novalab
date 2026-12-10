//! Advisory filename evidence only, never permission to advance production.
#[derive(Debug,Default,PartialEq,Eq)]
pub struct Evidence{pub design:usize,pub nesting:usize}
impl Evidence{
    pub fn observe(&mut self,name:&str,bytes:u64){
        if bytes==0{return;}
        let name=name.to_ascii_lowercase();
        if name.ends_with("_cad.stl"){self.design+=1;}
        if name.ends_with(".nested.png"){self.nesting+=1;}
    }
    pub fn has_hints(&self)->bool{self.design>0||self.nesting>0}
    pub fn description(&self)->String{
        if !self.has_hints(){return "Aucun indice de conception ou d’imbrication reconnu. Cela ne prouve pas une absence de travail.".into();}
        format!("Indices de noms de fichiers : {} conception(s), {} imbrication(s). Vérifiez la prothèse et son étape dans le circuit de production. Une imbrication ne prouve ni fabrication ni livraison. Aucun changement de statut automatique.",self.design,self.nesting)
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn hints_are_not_completion(){
        let mut e=Evidence::default();
        e.observe("fixture_CAD.STL",100);e.observe("fixture.nested.png",20);
        e.observe("fixture_cad.stl.exe",100);e.observe("empty_cad.stl",0);
        assert_eq!(e.design,1);assert_eq!(e.nesting,1);
        assert!(e.description().contains("Aucun changement"));
    }
}
