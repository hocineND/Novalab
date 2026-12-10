//! Explicit local Blender handoff; no embedded runtime or vendor configuration writes.
use std::path::Path;
use super::{diagnostics,discovery::{self,Product},version::FileVersion};

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Format{Blend,Stl,Ply,Obj}
pub fn format(name:&str)->Option<Format>{
    match Path::new(name).extension()?.to_str()?.to_ascii_lowercase().as_str(){
        "blend"=>Some(Format::Blend),"stl"=>Some(Format::Stl),"ply"=>Some(Format::Ply),"obj"=>Some(Format::Obj),_=>None
    }
}
/// Fixed scripts only; user paths are separate arguments after --, never Python source.
/// OBJ is initially restricted to geometry-only use; external dependencies are not copied.
fn script(format:Format)->Option<&'static str>{
    match format{
        Format::Blend=>None,
        Format::Stl=>Some("import bpy,sys\np=sys.argv[sys.argv.index('--')+1]\nbpy.ops.wm.read_factory_settings(use_empty=True)\nif hasattr(bpy.ops.wm.stl_import,'get_rna_type'):\n    try:\n        bpy.ops.wm.stl_import.get_rna_type()\n    except (RuntimeError,KeyError,AttributeError):\n        bpy.ops.import_mesh.stl(filepath=p)\n    else:\n        bpy.ops.wm.stl_import(filepath=p)\nelse:\n    bpy.ops.import_mesh.stl(filepath=p)"),
        Format::Ply=>Some("import bpy,sys\np=sys.argv[sys.argv.index('--')+1]\nbpy.ops.wm.read_factory_settings(use_empty=True)\ntry:\n    bpy.ops.wm.ply_import.get_rna_type()\nexcept (RuntimeError,KeyError,AttributeError):\n    bpy.ops.import_mesh.ply(filepath=p)\nelse:\n    bpy.ops.wm.ply_import(filepath=p)"),
        Format::Obj=>Some("import bpy,sys\np=sys.argv[sys.argv.index('--')+1]\nbpy.ops.wm.read_factory_settings(use_empty=True)\nbpy.ops.wm.obj_import(filepath=p)")
    }
}
pub fn validate_executable(path:&Path)->Result<super::DetectedApplication,String>{
    let app=diagnostics::select_executable(Product::Blender,path).map_err(|e|e.message().to_owned())?;
    // Documented CLI/import API family. Unknown PE versions remain blocked.
    if !matches!(app.version,Some(FileVersion(3,5..=6,_,_)|FileVersion(4,_,_,_)|FileVersion(5,_,_,_))){
        return Err("Version Blender non reconnue pour le transfert (3.5–3.6, 4.x ou 5.x).".into());
    }
    Ok(app)
}
#[cfg(windows)]
pub fn launch_copy(app:&super::DetectedApplication,copy:&Path,kind:Format)->Result<(),String>{
    let now=validate_executable(&app.candidate.executable)?;
    if now.candidate!=app.candidate||now.version!=app.version{return Err("Installation Blender modifiée.".into());}
    if !discovery::safe_ancestors(copy)||!discovery::safe_metadata(copy).is_some_and(|m|m.is_file())||copy.file_name().and_then(|n|n.to_str()).and_then(format)!=Some(kind){return Err("Copie de travail indisponible.".into());}
    let mut cmd=std::process::Command::new(&now.candidate.executable);
    cmd.current_dir(now.candidate.executable.parent().ok_or("Installation indisponible.")?);
    cmd.arg("--factory-startup").arg("--disable-autoexec");
    // Register the bundled panel only in this Blender session, after loading/importing.
    // No installation, preference modification or automatic execution of project scripts.
    const PANEL:&str=include_str!("../../integrations/blender/novalab_return.py");
    let panel=format!("{}\nregister()",PANEL);
    cmd.arg("--python-exit-code").arg("1");
    if let Some(code)=script(kind){
        let expression=format!("{code}\n{panel}");
        cmd.arg("--python-expr").arg(expression).arg("--").arg(copy);
    }else{
        cmd.arg(copy).arg("--python-expr").arg(panel);
    }
    cmd.spawn().map_err(|_|"Impossible de démarrer Blender.".to_owned())?;
    Ok(())
}
#[cfg(not(windows))]
pub fn launch_copy(_: &super::DetectedApplication,_:&Path,_:Format)->Result<(),String>{Err("Transfert disponible uniquement sous Windows.".into())}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn allowlist_and_fixed_scripts(){
        assert_eq!(format("Model.STL"),Some(Format::Stl));
        assert_eq!(format("case.blend"),Some(Format::Blend));
        assert_eq!(format("case.blend1"),None);
        assert_eq!(format("run.py"),None);
        assert_eq!(format("model.stl.exe"),None);
        assert!(script(Format::Blend).is_none());
        for kind in [Format::Stl,Format::Ply,Format::Obj]{assert!(script(kind).unwrap().contains("sys.argv"));}
    }
}
