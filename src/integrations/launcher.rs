//! Explicit standalone launch. No shell, elevation, project arguments or vendor scripts.
use super::{diagnostics,DetectedApplication,discovery::Product};
pub fn validate(app:&DetectedApplication)->Result<DetectedApplication,String>{
    let current=diagnostics::select_executable(app.candidate.product,&app.candidate.executable).map_err(|e|e.message().to_owned())?;
    if current.candidate!=app.candidate||current.version!=app.version{return Err("Installation modifiée : relancez la détection.".into());}
    if current.candidate.product.pilot_only(){return Err("Compatibilité du logiciel à vérifier avant lancement.".into());}
    if current.candidate.product==Product::DentalCad{return Err("DentalCAD nécessite un projet compatible. Ouvrez-le depuis DentalDB.".into());}
    Ok(current)
}
#[cfg(windows)]
pub fn launch(app:&DetectedApplication)->Result<(),String>{
    let current=validate(app)?;
    let parent=current.candidate.executable.parent().ok_or("Dossier d’application indisponible.")?;
    // Explicit absolute executable; no command interpreter, inherited case path or arguments.
    std::process::Command::new(&current.candidate.executable).current_dir(parent).spawn().map_err(|_|"Impossible de démarrer le logiciel.".to_owned())?;
    Ok(())
}
#[cfg(not(windows))]
pub fn launch(_: &DetectedApplication)->Result<(),String>{Err("Lancement disponible uniquement sous Windows.".into())}
