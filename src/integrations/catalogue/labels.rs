//! Presentation-only terminology. Never use translated labels as external identifiers.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Domain{Work,Material,Parameter,Property}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Language{French,English,Original}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Origin{NovalabGlossary,SourceCode}
pub struct Label<'a>{pub code:&'a str,pub text:&'a str,pub origin:Origin}
type Term=(&'static str,&'static str,&'static str);
const WORK:&[Term]=&[
("Coping","Chape","Coping"),
("BarPillar","Pilier de barre","Bar pillar"),
("AnatomicCrown","Couronne anatomique","Anatomic crown"),
("OffsetCoping","Chape avec décalage","Offset coping"),
("OverpressCrown","Couronne surpressée","Overpress crown"),
("ReducedPontic","Intermédiaire réduit","Reduced pontic"),
("BarSegment","Segment de barre","Bar segment"),
("AnatomicPontic","Intermédiaire anatomique","Anatomic pontic"),
("Attachment","Attachement","Attachment"),
("OverpressPontic","Intermédiaire surpressé","Overpress pontic"),
("OverlayCrown","Couronne de recouvrement (overlay)","Overlay crown"),
("AnatomicInlay","Inlay anatomique","Anatomic inlay"),
("Veneer","Facette","Veneer"),
("OffsetInlay","Inlay avec décalage","Offset inlay"),
("PrimaryTelescope","Couronne télescopique primaire","Primary telescope"),
("AnatomicWaxup","Wax-up anatomique","Anatomic wax-up"),
("ReducedWaxup","Wax-up réduit","Reduced wax-up"),
("MissingTooth","Dent absente","Missing tooth"),
("HealthyTooth","Dent saine","Healthy tooth"),
("Antagonist","Antagoniste","Antagonist"),
("BiteSplint","Gouttière occlusale","Bite splint"),
("WaxupPontic","Intermédiaire de wax-up","Wax-up pontic"),
("ProvisionalCrown","Couronne provisoire","Provisional crown"),
("ProvisionalPontic","Intermédiaire provisoire","Provisional pontic"),
("ProstheticTooth","Dent prothétique","Prosthetic tooth"),
("PartialFramework","Armature de prothèse partielle","Partial denture framework"),
("OffsetSubstructure","Infrastructure avec décalage","Offset substructure"),
("MockupTooth","Dent de mock-up","Mock-up tooth"),
("SecondaryTelescope","Couronne télescopique secondaire","Secondary telescope"),
];
const MATERIAL:&[Term]=&[
("None","Aucun matériau","No material"),
("Healthy","Dent saine (référence)","Healthy tooth (reference)"),
("PMMA","PMMA","PMMA"),
("PEEK","PEEK","PEEK"),
("WAX","Cire","Wax"),
("COMP","Composite","Composite"),
("ZI","Zircone","Zirconia"),
("TI","Titane","Titanium"),
];
const PARAMETER:&[Term]=&[
("MinThickness","Épaisseur minimale","Minimum thickness"),
("CementGapThickness","Épaisseur de l’espace de ciment","Cement gap thickness"),
("ConnectorArea","Section du connecteur","Connector cross-sectional area"),
("MillingDiameter","Diamètre de fraisage","Milling diameter"),
("ImplantType","Type d’implant","Implant type"),
("PreparationType","Type de préparation","Preparation type"),
];
const PROPERTY:&[Term]=&[("Color","Teinte","Shade")];
pub fn label(domain:Domain,language:Language,code:&str)->Label<'_>{
    let terms=match domain{Domain::Work=>WORK,Domain::Material=>MATERIAL,Domain::Parameter=>PARAMETER,Domain::Property=>PROPERTY};
    if language!=Language::Original{
        if let Some(&(_,fr,en))=terms.iter().find(|t|t.0==code){
            return Label{code,text:if language==Language::French{fr}else{en},origin:Origin::NovalabGlossary};
        }
    }
    Label{code,text:code,origin:Origin::SourceCode}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn stable_code_and_domain_fallback(){
        let l=label(Domain::Work,Language::French,"AnatomicCrown");
        assert_eq!(l.code,"AnatomicCrown");assert_eq!(l.text,"Couronne anatomique");
        assert_eq!(l.origin,Origin::NovalabGlossary);
        assert_eq!(label(Domain::Material,Language::French,"AnatomicCrown").origin,Origin::SourceCode);
        assert_eq!(label(Domain::Work,Language::French,"FutureWork").text,"FutureWork");
        assert_eq!(label(Domain::Work,Language::Original,"AnatomicCrown").text,"AnatomicCrown");
    }
    #[test]fn no_duplicate_terms(){
        for table in [WORK,MATERIAL,PARAMETER,PROPERTY]{
            let mut seen=std::collections::BTreeSet::new();
            for &(code,fr,en) in table{assert!(seen.insert(code));assert!(!fr.is_empty()&&!en.is_empty());}
        }
    }
}
