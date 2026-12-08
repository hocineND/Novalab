use std::path::{Path,PathBuf};
fn file(db:Option<&Path>)->Option<PathBuf>{db?.parent()?.parent().map(|p|p.join("appearance.txt"))}
pub fn load(db:Option<&Path>)->bool{file(db).and_then(|p|std::fs::read_to_string(p).ok()).is_some_and(|s|s.trim()=="dark")}
pub fn save(db:Option<&Path>,dark:bool)->Result<(),String>{
    let p=file(db).ok_or("Dossier de préférences indisponible")?;
    std::fs::write(p,if dark{"dark"}else{"light"}).map_err(|e|format!("Préférence non enregistrée : {e}"))
}
