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
pub const TRANSLUCENCY:&[&str]=&["Non précisée","Opaque","Faible","Moyenne","Élevée","Autre"];
pub fn shades(system:&str)->&'static [&'static str]{match system{"VITA Classical"=>CLASSICAL,"VITA 3D-Master"=>MASTER,_=>&[]}}
pub fn shade_valid(system:&str,shade:&str)->bool{shade.trim().is_empty()||shades(system).is_empty()||shades(system).contains(&shade.trim())}
pub fn color(code:&str)->[u8;3]{match code{"A1"=>[238,226,201],"A2"=>[228,211,174],"A3"=>[217,195,155],"A3.5"=>[205,182,140],"A4"=>[188,162,123],"B1"=>[240,229,206],"B2"=>[230,217,182],"B3"=>[214,196,156],"B4"=>[203,182,139],"C1"=>[224,216,198],"C2"=>[212,203,180],"C3"=>[191,180,158],"C4"=>[175,164,142],"D2"=>[222,211,189],"D3"=>[205,189,168],"D4"=>[196,180,152],_=>[225,216,196]}}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct Details{pub units:std::collections::BTreeMap<u8,ToothUnit>,pub shade_system:String,pub brand:String,pub manufacturer:String,#[serde(default)] pub line:String,#[serde(default)] pub series:String,#[serde(default)] pub structure:String,pub translucency:String,pub method:String,pub instructions:String}
impl Details{pub fn valid(&self,shade:&str)->bool{shade_valid(&self.shade_system,shade)&&[&self.shade_system,&self.line,&self.series,&self.structure,&self.brand,&self.manufacturer,&self.translucency,&self.method].iter().all(|s|s.chars().count()<=250&&!s.chars().any(char::is_control))&&[&self.line,&self.series,&self.structure].iter().all(|s|!s.trim().eq_ignore_ascii_case("Autre"))&&self.instructions.chars().count()<=4000}}
#[cfg(test)]mod tests{#[test]fn shade_systems(){assert!(super::shade_valid("VITA Classical","A2"));assert!(!super::shade_valid("VITA Classical","2M2"));assert!(super::shade_valid("VITA 3D-Master","2M2"));assert!(super::shade_valid("Autre","Custom"));}}

#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct ToothUnit{pub role:String,pub shade:String,pub notes:String}
pub const UNIT_ROLES:&[&str]=&["Non précisé","Couronne","Pilier de bridge","Intermédiaire (pontic)","Pilier implantaire","Facette","Inlay / Onlay","Autre"];
pub fn selected_teeth(teeth:&str)->std::collections::BTreeSet<u8>{teeth.split_whitespace().filter_map(|s|s.parse::<u8>().ok()).filter(|n|(1..=4).contains(&(n/10))&&(1..=8).contains(&(n%10))).collect()}
impl Details{
    pub fn technical_fields(&self) -> [(&'static str, &str); 7] {
        [("Fabricant", &self.manufacturer), ("Marque", &self.brand),
         ("Gamme", &self.line), ("Série / variante", &self.series),
         ("Structure", &self.structure), ("Translucidité", &self.translucency),
         ("Méthode", &self.method)]
    }
    pub fn units_valid(&self,teeth:&str)->bool{
        let selected=selected_teeth(teeth);
        self.units.iter().all(|(n,u)|selected.contains(n)&&UNIT_ROLES.contains(&u.role.as_str())&&shade_valid(&self.shade_system,&u.shade)&&u.shade.chars().count()<=40&&u.notes.chars().count()<=500&&!u.notes.chars().any(char::is_control))
    }
    pub fn retain_teeth(&mut self,teeth:&str){let selected=selected_teeth(teeth);self.units.retain(|n,_|selected.contains(n));}
}
#[cfg(test)]mod unit_tests{use super::*;#[test]fn tooth_details(){let mut d=Details::default();d.shade_system="VITA Classical".into();d.units.insert(12,ToothUnit{role:"Intermédiaire (pontic)".into(),shade:"A2".into(),notes:String::new()});assert!(d.units_valid("11 12 13"));assert!(!d.units_valid("11 13"));d.retain_teeth("11 13");assert!(d.units.is_empty());}}

/// Geometry of the selected FDI positions, not a diagnosis or a tariff rule.
/// Count consecutive runs independently on each arch, including across the midline.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct ToothConfiguration{pub count:usize,pub upper:usize,pub lower:usize,pub upper_bilateral:bool,pub lower_bilateral:bool,pub groups:usize}
pub fn tooth_configuration(teeth:&str)->Option<ToothConfiguration>{
    if !crate::database::fdi_valid(teeth){return None;}
    let selected=selected_teeth(teeth);
    if selected.is_empty(){return None;}
    let upper=selected.iter().filter(|n|**n<30).count();
    let lower=selected.len()-upper;
    let has=|q:u8|selected.iter().any(|n|*n/10==q);
    let mut groups=0;
    for arch in [[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28],[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38]]{
        let mut previous=false;
        for n in arch{let current=selected.contains(&n);if current&&!previous{groups+=1;}previous=current;}
    }
    Some(ToothConfiguration{count:selected.len(),upper,lower,upper_bilateral:has(1)&&has(2),lower_bilateral:has(3)&&has(4),groups})
}
impl ToothConfiguration{
    pub fn arch(&self)->&'static str{match (self.upper>0,self.lower>0){(true,true)=>"Haut + bas",(true,false)=>"Haut",(false,true)=>"Bas",_=>"Non précisée"}}
    pub fn summary(&self)->String{
        let sides=if self.upper>0&&self.lower>0{format!("Haut : {} / Bas : {}",if self.upper_bilateral{"bilatéral"}else{"unilatéral"},if self.lower_bilateral{"bilatéral"}else{"unilatéral"})}
        else if self.upper_bilateral||self.lower_bilateral{"Bilatéral".into()}else{"Unilatéral".into()};
        format!("{} dent(s) · {} · {} · {} groupe(s) contigu(s)",self.count,self.arch(),sides,self.groups)
    }
}
#[cfg(test)]mod configuration_tests{
    use super::*;
    #[test]fn sides_are_not_adjacency(){
        let a=tooth_configuration("14 16").unwrap();assert!(!a.upper_bilateral);assert_eq!(a.groups,2);
        let b=tooth_configuration("11 21").unwrap();assert!(b.upper_bilateral);assert_eq!(b.groups,1);
        let c=tooth_configuration("14 24 35 46").unwrap();assert!(c.upper_bilateral&&c.lower_bilateral);assert_eq!(c.groups,4);
        assert!(tooth_configuration("11 11").is_none());
    }
}

/// Human-readable FDI notation, in patient-right to patient-left anatomical order.
/// Never infer ranges or bridge connections; retain unrecognized legacy text.
pub(crate) const FDI_ARCHES:[[u8;16];2]=[[18,17,16,15,14,13,12,11,21,22,23,24,25,26,27,28],[48,47,46,45,44,43,42,41,31,32,33,34,35,36,37,38]];
pub(crate) fn format_fdi(raw:&str)->String{
    let selected=selected_teeth(raw);
    if raw.trim().is_empty(){return "—".into();}
    if raw.split_whitespace().any(|s|s.parse::<u8>().ok().is_none_or(|n|!selected.contains(&n))){return raw.to_owned();}
    let upper=FDI_ARCHES[0].iter().all(|n|selected.contains(n));
    let lower=FDI_ARCHES[1].iter().all(|n|selected.contains(n));
    if upper&&lower{return "Dentition complète (32 dents)".into();}
    let mut groups=Vec::new();
    for (i,arch) in FDI_ARCHES.iter().enumerate(){
        if (i==0&&upper)||(i==1&&lower){groups.push(if i==0{"Maxillaire complet (16 dents)".into()}else{"Mandibule complète (16 dents)".into()});}
        else{let list=arch.iter().filter(|n|selected.contains(n)).map(u8::to_string).collect::<Vec<_>>().join(", ");if !list.is_empty(){groups.push(list);}}
    }
    groups.join(if upper||lower{"; "}else{", "})
}
#[cfg(test)]mod fdi_display_tests{
    use super::*;
    #[test]fn anatomical_lists_and_complete_arches(){
        assert_eq!(format_fdi("11 21 36"),"11, 21, 36");
        assert_eq!(format_fdi("14 15 16"),"16, 15, 14");
        assert_eq!(format_fdi("11 12 13 21 22 23"),"13, 12, 11, 21, 22, 23");
        let arch=|i:usize|FDI_ARCHES[i].iter().map(u8::to_string).collect::<Vec<_>>().join(" ");
        assert_eq!(format_fdi(&arch(0)),"Maxillaire complet (16 dents)");
        assert_eq!(format_fdi(&arch(1)),"Mandibule complète (16 dents)");
        assert_eq!(format_fdi(&format!("{} {}",arch(0),arch(1))),"Dentition complète (32 dents)");
        assert_eq!(format_fdi("11 99"),"11 99");
    }
}
