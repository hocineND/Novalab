//! Laboratory-specific suggestions, independent of priced services and historical records.
use std::path::Path;
use rusqlite::{params,Result as SqlResult};
use super::open;
#[derive(Debug,Clone)]
pub struct ReferenceEntry{pub id:i64,pub category:String,pub label:String,pub active:bool}
pub const STAFF_FUNCTION_CATEGORY:&str="Fonction professionnelle";
pub const STAFF_FUNCTIONS:&[&str]=&["Prothésiste dentaire","Céramiste","Technicien CFAO / CAD-CAM","Technicien polyvalent","Responsable de laboratoire","Secrétaire","Assistant de laboratoire"];
pub const DEFAULT_ZIRCONIA_CATEGORY:&str="Zircone par défaut (clé catalogue)";
pub const CATEGORIES:&[&str]=&[DEFAULT_ZIRCONIA_CATEGORY,STAFF_FUNCTION_CATEGORY,"Type de restauration","Matériau","Marque","Fabricant","Translucidité","Méthode","Qualité · Général","Qualité · Fixe","Qualité · Amovible","Qualité · Gouttière","Qualité · Implant","Retouche · Général","Retouche · Fixe","Retouche · Amovible","Retouche · Gouttière","Retouche · Implant"];
fn validate(category:&str,label:&str)->bool{
    (category!=DEFAULT_ZIRCONIA_CATEGORY||crate::product_templates::get(label.trim()).is_some_and(|t|t.identity().material=="Zircone"))&&CATEGORIES.contains(&category)&&!label.trim().is_empty()&&label.chars().count()<=120&&!label.chars().any(char::is_control)
}
pub fn reference_entries(path:&Path)->SqlResult<Vec<ReferenceEntry>>{
    let c=open(path)?;
    let mut s=c.prepare("SELECT id,category,label,active FROM dental_reference ORDER BY category,label COLLATE NOCASE,id")?;
    let rows=s.query_map([],|r|Ok(ReferenceEntry{id:r.get(0)?,category:r.get(1)?,label:r.get(2)?,active:r.get(3)?}))?;
    rows.collect()
}
pub fn save_reference(path:&Path,id:Option<i64>,category:&str,label:&str)->SqlResult<()>{
    if !validate(category,label){return Err(rusqlite::Error::InvalidQuery);}
    let c=open(path)?;
    if let Some(id)=id{
        if c.execute("UPDATE dental_reference SET category=?1,label=?2 WHERE id=?3",params![category,label.trim(),id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    }else{c.execute("INSERT INTO dental_reference(category,label) VALUES(?1,?2)",params![category,label.trim()])?;}
    Ok(())
}
pub fn set_reference_active(path:&Path,id:i64,active:bool)->SqlResult<()>{
    if open(path)?.execute("UPDATE dental_reference SET active=?1 WHERE id=?2",params![active,id])?!=1{return Err(rusqlite::Error::QueryReturnedNoRows);}
    Ok(())
}
pub fn merge_reference(entries:&[ReferenceEntry],category:&str,builtins:&[&str])->Vec<String>{
    let mut values:Vec<String>=builtins.iter().filter(|v|!entries.iter().any(|e|e.category==category&&!e.active&&e.label.eq_ignore_ascii_case(v))).map(|v|v.to_string()).collect();
    for e in entries.iter().filter(|e|e.category==category&&e.active){if !values.iter().any(|v|v.eq_ignore_ascii_case(&e.label)){values.push(e.label.clone());}}
    values
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn merge_respects_archived_and_custom_values(){
        let entries=vec![ReferenceEntry{id:1,category:"Matériau".into(),label:"PMMA".into(),active:false},ReferenceEntry{id:2,category:"Matériau".into(),label:"Résine X".into(),active:true}];
        assert_eq!(merge_reference(&entries,"Matériau",&["PMMA","Zircone"]),vec!["Zircone","Résine X"]);
        assert!(validate(STAFF_FUNCTION_CATEGORY,"Responsable qualité"));assert!(!validate("unknown","test"));assert!(!validate("Matériau"," "));
    }
}

// Seed real reference rows once, so archiving or renaming a default persists.
pub(super) fn seed_staff_functions(tx:&rusqlite::Transaction<'_>)->SqlResult<()>{
    let seeded:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM preferences WHERE key='staff_functions_seeded')",[],|r|r.get(0))?;
    if seeded{return Ok(());}
    for label in STAFF_FUNCTIONS{tx.execute("INSERT OR IGNORE INTO dental_reference(category,label) VALUES(?1,?2)",params![STAFF_FUNCTION_CATEGORY,label])?;}
    tx.execute("INSERT INTO preferences(key,value) VALUES('staff_functions_seeded','1')",[])?;
    Ok(())
}
pub const INSPECTION_CATEGORIES:&[&str]=&["Qualité · Général","Qualité · Fixe","Qualité · Amovible","Qualité · Gouttière","Qualité · Implant","Retouche · Général","Retouche · Fixe","Retouche · Amovible","Retouche · Gouttière","Retouche · Implant"];
pub(super) fn seed_inspection_templates(tx:&rusqlite::Transaction<'_>)->SqlResult<()> {
    let seeded:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM preferences WHERE key='inspection_templates_seeded')",[],|r|r.get(0))?;
    if seeded{return Ok(());}
    for (category,labels) in [("Qualité · Général",&["Conformité à la prescription","Adaptation sur modèle ou support disponible","Finition et état de surface"][..]),
        ("Qualité · Fixe",&["Contacts proximaux sur modèle","Occlusion sur articulateur ou modèle","Teinte conforme à la prescription"][..]),
        ("Qualité · Amovible",&["Stabilité sur modèle","Rétention sur modèle si évaluable","Extension et finition de la base"][..]),
        ("Qualité · Gouttière",&["Épaisseur conforme","Bords réguliers et polis"][..]),
        ("Qualité · Implant",&["Conformité des composants prescrits","Adaptation des interfaces sur modèle","Axe d’insertion vérifié sur modèle"][..]),
        ("Retouche · Général",&["Défaut d’ajustage","Morphologie à corriger","Polissage insuffisant","État de surface irrégulier","Fissure ou porosité","Défaut de fabrication"][..]),
        ("Retouche · Fixe",&["Contact proximal trop serré","Contact proximal insuffisant","Contact occlusal prématuré sur modèle","Teinte non conforme"][..]),
        ("Retouche · Amovible",&["Base à ajuster","Extension à corriger","Stabilité insuffisante sur modèle"][..]),
        ("Retouche · Gouttière",&["Épaisseur à corriger","Bords à reprendre"][..]),
        ("Retouche · Implant",&["Composant non conforme","Interface à reprendre"][..])]{
        for label in labels{tx.execute("INSERT OR IGNORE INTO dental_reference(category,label) VALUES(?1,?2)",params![category,label])?;}
    }
    tx.execute("INSERT INTO preferences(key,value) VALUES('inspection_templates_seeded','1')",[])?;
    Ok(())
}
pub fn inspection_category_applies(category:&str,kind:&str,quality:bool)->bool{
    let prefix=if quality{"Qualité · "}else{"Retouche · "};
    let Some(scope)=category.strip_prefix(prefix) else{return false;};
    let k=kind.to_lowercase();
    let implant=k.contains("implant");
    let fixed=["couronne","bridge","facette","inlay","onlay","overlay","provisoire"].iter().any(|s|k.contains(s));
    match scope{"Général"=>true,"Fixe"=>fixed,"Amovible"=>k.contains("amovible"),"Gouttière"=>k.contains("gouttière")||k.contains("gouttiere"),"Implant"=>implant,_=>false}
}
pub fn inspection_options<'a>(entries:&'a [ReferenceEntry],kind:&str,quality:bool)->Vec<&'a ReferenceEntry>{
    entries.iter().filter(|e|e.active&&inspection_category_applies(&e.category,kind,quality)).collect()
}

/// Explicit lab default selection, replacing earlier active choices atomically.
/// Archived choices remain available; no existing prescription is updated.
pub(crate) fn set_zirconia_preference(path:&Path,key:&str,actor:&crate::auth::Account)->SqlResult<()>{
    if actor.role!=crate::auth::Role::Admin||!validate(DEFAULT_ZIRCONIA_CATEGORY,key){return Err(rusqlite::Error::InvalidQuery);}
    let mut c=open(path)?;
    let tx=c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let allowed:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM accounts WHERE id=?1 AND active=1 AND role='admin' AND session_version=?2)",params![actor.id,actor.session_version],|r|r.get(0))?;
    if !allowed{return Err(rusqlite::Error::InvalidQuery);}
    tx.execute("UPDATE dental_reference SET active=0 WHERE category=?1", [DEFAULT_ZIRCONIA_CATEGORY])?;
    tx.execute("INSERT INTO dental_reference(category,label,active) VALUES(?1,?2,1) ON CONFLICT(category,label) DO UPDATE SET active=1",params![DEFAULT_ZIRCONIA_CATEGORY,key])?;
    tx.execute("INSERT INTO audit_log(actor,action,target) VALUES(?1,'Zircone par défaut modifiée',?2)",params![actor.username,key])?;
    tx.commit()
}
/// Exactly one active preference is required; ambiguity never selects a product.
pub fn preferred_zirconia(entries:&[ReferenceEntry])->Option<&'static crate::product_templates::Template>{
    let mut active=entries.iter().filter(|e|e.active&&e.category==DEFAULT_ZIRCONIA_CATEGORY);
    let entry=active.next()?;
    if active.next().is_some(){return None;}
    crate::product_templates::get(&entry.label).filter(|t|t.identity().material=="Zircone")
}
#[cfg(test)]
#[test]fn zirconia_preference_is_explicit_and_unambiguous(){
    let mut entries=vec![ReferenceEntry{id:1,category:DEFAULT_ZIRCONIA_CATEGORY.into(),label:"seed-195".into(),active:true}];
    assert_eq!(preferred_zirconia(&entries).unwrap().identity().series,"Bion");
    entries.push(ReferenceEntry{id:2,category:DEFAULT_ZIRCONIA_CATEGORY.into(),label:"katana-yml".into(),active:true});
    assert!(preferred_zirconia(&entries).is_none());
    entries[1].active=false;assert!(preferred_zirconia(&entries).is_some());
    entries[0].active=false;assert!(preferred_zirconia(&entries).is_none());
}
