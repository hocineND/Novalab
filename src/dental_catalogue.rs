//! Editable free text plus built-in suggestions, not clinical compatibility rules.
pub const TYPES:&[&str]=&["Couronne","Bridge","Facette","Inlay / Onlay","Overlay","Couronne sur implant","Bridge sur implants","Pilier implantaire","Prothèse amovible partielle","Prothèse amovible complète","Prothèse provisoire","Gouttière","Autre"];
pub const MATERIALS:&[&str]=&["Zircone","Disilicate de lithium","Céramique feldspathique","Céramo-métallique","Cobalt-chrome","Titane","Métal","Composite","PMMA","Résine acrylique","Résine photopolymérisable","Polyamide","PEEK","Autre"];
pub fn suggestions(kind:&str)->&'static [&'static str]{match kind{
    "Couronne"|"Couronne sur implant"=>&["Zircone","Disilicate de lithium","Céramo-métallique","Métal","PMMA"],
    "Bridge"|"Bridge sur implants"=>&["Zircone","Céramo-métallique","Métal","PMMA"],
    "Facette"=>&["Disilicate de lithium","Céramique feldspathique","Composite"],
    "Inlay / Onlay"|"Overlay"=>&["Disilicate de lithium","Composite","Céramique feldspathique"],
    "Prothèse amovible partielle"|"Prothèse amovible complète"=>&["Résine acrylique","Polyamide","Cobalt-chrome"],
    "Pilier implantaire"=>&["Titane","Zircone"],
    "Prothèse provisoire"=>&["PMMA","Résine acrylique","Composite"],
    "Gouttière"=>&["Résine photopolymérisable","PMMA"],
    _=>MATERIALS
}}
pub const CLASSICAL:&[&str]=&["A1","A2","A3","A3.5","A4","B1","B2","B3","B4","C1","C2","C3","C4","D2","D3","D4"];
pub const MASTER:&[&str]=&["0M1","0M2","0M3","1M1","1M2","2L1.5","2L2.5","2M1","2M2","2M3","2R1.5","2R2.5","3L1.5","3L2.5","3M1","3M2","3M3","3R1.5","3R2.5","4L1.5","4L2.5","4M1","4M2","4M3","4R1.5","4R2.5","5M1","5M2","5M3"];
pub const METHODS:&[&str]=&["CAO/FAO","Usinage","Impression 3D","Stratification","Pressée","Coulée","Conventionnelle","Autre"];
pub const TRANSLUCENCY:&[&str]=&["Non précisée","Opaque","Faible","Moyenne","Élevée","Multicouche","Autre"];
pub fn shades(system:&str)->&'static [&'static str]{match system{"VITA Classical"=>CLASSICAL,"VITA 3D-Master"=>MASTER,_=>&[]}}
pub fn shade_valid(system:&str,shade:&str)->bool{shade.trim().is_empty()||shades(system).is_empty()||shades(system).contains(&shade.trim())}
pub fn color(code:&str)->[u8;3]{match code{"A1"=>[238,226,201],"A2"=>[228,211,174],"A3"=>[217,195,155],"A3.5"=>[205,182,140],"A4"=>[188,162,123],"B1"=>[240,229,206],"B2"=>[230,217,182],"B3"=>[214,196,156],"B4"=>[203,182,139],"C1"=>[224,216,198],"C2"=>[212,203,180],"C3"=>[191,180,158],"C4"=>[175,164,142],"D2"=>[222,211,189],"D3"=>[205,189,168],"D4"=>[196,180,152],_=>[225,216,196]}}
#[derive(Debug,Clone,Default)]
pub struct Details{pub shade_system:String,pub brand:String,pub manufacturer:String,pub translucency:String,pub method:String,pub instructions:String}
impl Details{pub fn valid(&self,shade:&str)->bool{shade_valid(&self.shade_system,shade)&&[&self.shade_system,&self.brand,&self.manufacturer,&self.translucency,&self.method].iter().all(|s|s.chars().count()<=250&&!s.chars().any(char::is_control))&&self.instructions.chars().count()<=4000}}
#[cfg(test)]mod tests{#[test]fn shade_systems(){assert!(super::shade_valid("VITA Classical","A2"));assert!(!super::shade_valid("VITA Classical","2M2"));assert!(super::shade_valid("VITA 3D-Master","2M2"));assert!(super::shade_valid("Autre","Custom"));}}
