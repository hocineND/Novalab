//! Native read-only Windows App Paths discovery. No subprocess or registry writes.
use super::discovery::{inspect_executable, Candidate};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf, Component};

const NAMES: &[&str] = &["DentalDB.exe", "DentalCADApp.exe", "Activity.exe", "dentalScan.exe", "blender.exe", "3Shape3DViewer.exe", "3Shape 3D Viewer.exe", "B4D.exe", "CeramillMatch2.exe", "CeramillMotion.exe", "PhotonWorkshop.exe"];

pub(crate) fn candidate_path(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    let value = if value.starts_with('"') { value.strip_prefix('"')?.strip_suffix('"')? } else { value };
    if value.contains('"') || value.contains('\0') { return None; }
    let path = Path::new(value);
    // Only local drive-absolute paths; no UNC, device paths or relative traversal.
    let bytes = value.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' { return None; }
    if value[2..].contains(':') || path.components().any(|c| matches!(c, Component::ParentDir)) { return None; }
    if value.split(['\\','/']).any(|s| s == "..") { return None; }
    Some(path.to_path_buf())
}

#[derive(Debug, Default)]
pub struct RegistryReport {
    pub candidates: Vec<Candidate>,
    pub unavailable: usize,
    pub truncated: bool,
    pub roots: Vec<PathBuf>,
}

#[cfg(windows)]
mod native {
    use std::ffi::c_void;
    type Hkey = isize;
    const HKCU: Hkey = 0x80000001u32 as i32 as isize;
    const HKLM: Hkey = 0x80000002u32 as i32 as isize;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Hkey, subkey: *const u16, options: u32, access: u32, out: *mut Hkey) -> i32;
        fn RegCloseKey(key: Hkey) -> i32;
        fn RegEnumKeyExW(key: Hkey, index: u32, name: *mut u16, len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, last_write: *mut c_void) -> i32;
        fn RegGetValueW(key: Hkey, subkey: *const u16, value: *const u16,
            flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    }
    struct Key(Hkey);
    impl Drop for Key { fn drop(&mut self) { unsafe { RegCloseKey(self.0); } } }
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
    fn read(key: Hkey, sub: &[u16], name: &str) -> Option<String> {
        let name = wide(name);
        let mut buf = vec![0u16; 32768];
        let mut bytes = (buf.len()*2) as u32;
        let result = unsafe { RegGetValueW(key, sub.as_ptr(), name.as_ptr(), 0x6,
            std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
        if result != 0 || bytes < 2 || bytes % 2 != 0 || bytes as usize > buf.len()*2 { return None; }
        let s = buf[..bytes as usize/2].strip_suffix(&[0])?;
        if s.contains(&0) { return None; }
        String::from_utf16(s).ok()
    }
    pub(super) fn uninstall() -> super::RegistryReport {
        let mut report = super::RegistryReport::default();
        let base = wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall");
        let mut roots = std::collections::BTreeSet::new();
        for hive in [HKCU, HKLM] {
            for view in [0x100u32, 0x200u32] {
                let mut h = 0;
                let status = unsafe { RegOpenKeyExW(hive, base.as_ptr(), 0, 0x20019 | view, &mut h) };
                if status != 0 { if status != 2 && status != 3 { report.unavailable += 1; } continue; }
                let key = Key(h);
                for i in 0..4096 {
                    let mut buf = [0u16; 256];
                    let mut len = buf.len() as u32;
                    let status = unsafe { RegEnumKeyExW(key.0, i, buf.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
                    if status == 259 { break; }
                    if i == 4095 { report.truncated = true; }
                    if status != 0 || len as usize >= buf.len() { report.unavailable += 1; continue; }
                    let mut sub = buf[..len as usize].to_vec(); sub.push(0);
                    let Some(name) = read(key.0, &sub, "DisplayName") else { continue; };
                    let publisher = read(key.0, &sub, "Publisher").unwrap_or_default();
                    if !super::vendor_record(&name, &publisher) { continue; }
                    if let Some(path) = read(key.0, &sub, "InstallLocation").and_then(|v| super::candidate_path(&v)) {
                        if super::plausible_root(&path) && roots.len() < 64 { roots.insert(path); }
                        else { report.truncated = true; }
                    }
                }
            }
        }
        report.roots = roots.into_iter().collect();
        report
    }
    pub(super) fn values(name: &str) -> Vec<Result<Option<String>, i32>> {
        let subkey: Vec<u16> = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}").encode_utf16().chain(Some(0)).collect();
        let mut results = Vec::new();
        for key in [HKCU, HKLM] {
            for view in [0x00010000u32, 0x00020000u32] {
                // RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ; default expansion by Windows.
                let mut buf = vec![0u16; 32768];
                let mut size = (buf.len() * 2) as u32;
                let status = unsafe { RegGetValueW(key, subkey.as_ptr(), std::ptr::null(),
                    view | 0x6, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
                results.push(match status {
                    2 | 3 => Ok(None),
                    0 if size >= 2 && size as usize <= buf.len()*2 && size % 2 == 0 => {
                        let units = &buf[..size as usize/2];
                        match units.strip_suffix(&[0]) {
                            Some(s) if !s.contains(&0) => String::from_utf16(s).map(Some).map_err(|_| 13),
                            _ => Err(13),
                        }
                    }
                    0 => Err(13),
                    other => Err(other),
                });
            }
        }
        results
    }
}

pub fn discover_app_paths() -> RegistryReport {
    let mut report = RegistryReport::default();
    #[cfg(windows)] {
        let mut seen = BTreeSet::new();
        for name in NAMES {
            for value in native::values(name) {
                match value {
                    Ok(Some(value)) => {
                        if let Some(candidate) = candidate_path(&value).and_then(|p| inspect_executable(&p)) {
                            if !candidate.executable.file_name().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case(name)) { report.unavailable += 1; continue; }
                            if seen.insert((candidate.product, candidate.executable.clone())) { report.candidates.push(candidate); }
                        } else { report.unavailable += 1; }
                    }
                    Ok(None) => {}
                    Err(_) => report.unavailable += 1,
                }
            }
        }
        report.candidates.sort_by(|a,b| (a.product,&a.executable).cmp(&(b.product,&b.executable)));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_paths_are_not_commands() {
        assert!(candidate_path(r#" "C:\Program Files\Blender\blender.exe" "#).is_some());
        assert!(candidate_path(r"C:\Apps\DentalDB.exe").is_some());
        for v in [r#" "C:\Apps\DentalDB.exe" --run "#, r"\\server\app.exe", r"C:\Apps\..\app.exe", r"C:app.exe", r"C:\app.exe:stream", "app.exe"] {
            assert!(candidate_path(v).is_none(), "{v}");
        }
    }
}

fn vendor_record(name: &str, publisher: &str) -> bool {
    let n = name.to_ascii_lowercase();
    let p = publisher.to_ascii_lowercase();
    n.contains("exocad") || n.contains("smart optics") || n.contains("smartoptics")
        || n == "blender" || n.starts_with("blender ")
        || super::discovery::pilot_software_hint(name).is_some() || p.contains("3shape") || p.contains("amann girrbach") || p.contains("anycubic") || p.contains("blender for dental")
        || p.contains("exocad") || p.contains("smart optics") || p.contains("blender foundation")
}
fn plausible_root(path: &Path) -> bool {
    // Refuse drive roots and generic Windows installation directories.
    let s = path.to_string_lossy();
    let parts: Vec<_> = s.split(['\\','/']).filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 || parts.iter().any(|p| *p == "." || *p == "..") { return false; }
    let lower = s.trim_end_matches(['\\','/']).to_ascii_lowercase();
    if ["ProgramFiles","ProgramFiles(x86)","ProgramW6432","SystemRoot","USERPROFILE","LOCALAPPDATA","APPDATA","SystemDrive"].iter()
        .filter_map(|name|std::env::var_os(*name)).any(|p| p.to_string_lossy().trim_end_matches(['\\','/']).eq_ignore_ascii_case(&lower)) { return false; }
    let last = parts.last().unwrap().to_ascii_lowercase();
    !matches!(last.as_str(), "windows"|"program files"|"program files (x86)"|"users"|"programdata"|"appdata"|"local"|"roaming"|"system32"|"syswow64")
}
pub fn discover_uninstall_roots() -> RegistryReport {
    #[cfg(windows)] { native::uninstall() }
    #[cfg(not(windows))] { RegistryReport::default() }
}
#[cfg(test)]
mod uninstall_tests {
    use super::*;
    #[test] fn vendor_filter() {
        assert!(vendor_record("DentalCAD", "exocad GmbH"));
        assert!(vendor_record("Blender 3.5", ""));
        assert!(!vendor_record("Unrelated application", "Other"));
        assert!(!plausible_root(Path::new(r"C:\")));
        assert!(!plausible_root(Path::new(r"C:\Program Files")));
    }
}
