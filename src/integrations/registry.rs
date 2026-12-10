//! Native read-only Windows App Paths discovery. No subprocess or registry writes.
use super::discovery::{inspect_executable, Candidate};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf, Component};

const NAMES: &[&str] = &["DentalDB.exe", "DentalCADApp.exe", "Activity.exe", "dentalScan.exe", "blender.exe"];

fn candidate_path(value: &str) -> Option<PathBuf> {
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
}

#[cfg(windows)]
mod native {
    use std::ffi::c_void;
    type Hkey = isize;
    const HKCU: Hkey = 0x80000001u32 as i32 as isize;
    const HKLM: Hkey = 0x80000002u32 as i32 as isize;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(key: Hkey, subkey: *const u16, value: *const u16,
            flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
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
