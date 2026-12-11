use std::path::{Path,PathBuf};
fn file(db:Option<&Path>)->Option<PathBuf>{db?.parent()?.parent().map(|p|p.join("appearance.txt"))}
pub fn preferences(db:Option<&Path>)->(String,String){
    let raw=file(db).and_then(|p|std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut lines=raw.lines();let mode=lines.next().unwrap_or("auto").trim();let accent=lines.next().unwrap_or("teal").trim();
    (if ["light","dark","auto"].contains(&mode){mode}else{"auto"}.into(),if ["teal","blue","purple","green","slate"].contains(&accent){accent}else{"teal"}.into())
}
pub fn is_dark(mode:&str)->bool{
    if mode=="dark"{return true;}if mode=="light"{return false;}
    #[cfg(windows)] {
        use std::os::windows::process::CommandExt;
        if let Ok(out)=std::process::Command::new("reg.exe").args(["query",r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","/v","AppsUseLightTheme"]).creation_flags(0x08000000).output(){
            return out.status.success()&&String::from_utf8_lossy(&out.stdout).split_whitespace().last()==Some("0x0");
        }
    }
    false
}
pub fn save_preferences(db:Option<&Path>,mode:&str,accent:&str)->Result<(),String>{let p=file(db).ok_or("Dossier de préférences indisponible")?;std::fs::write(p,format!("{mode}\n{accent}")).map_err(|e|e.to_string())}

fn navigation_file(db:Option<&Path>)->Option<PathBuf>{db?.parent()?.parent().map(|p|p.join("navigation.txt"))}
pub(crate) fn navigation(db:Option<&Path>)->(bool,u8){
    let raw=navigation_file(db).and_then(|p|std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut lines=raw.lines();
    (lines.next()==Some("compact"),lines.next().and_then(|v|v.parse::<u8>().ok()).unwrap_or(0)&3)
}
pub(crate) fn save_navigation(db:Option<&Path>,compact:bool,expanded:u8)->Result<(),String>{
    let p=navigation_file(db).ok_or("Dossier indisponible")?;
    std::fs::write(p,format!("{}\n{}\n",if compact{"compact"}else{"full"},expanded&3)).map_err(|e|e.to_string())
}
