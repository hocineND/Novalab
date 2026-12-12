//! Read-only, bounded executable discovery. Independent of database and UI.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Product { DentalDb, DentalCad, SmartOpticsActivity, SmartOpticsDentalScan, Blender, ThreeShapeViewer, B4d, CeramillMatch, CeramillMotion, PhotonWorkshop }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate { pub product: Product, pub executable: PathBuf }

impl Product {
    pub fn label(self)->&'static str{match self{Self::DentalDb=>"exocad DentalDB",Self::DentalCad=>"exocad DentalCAD",Self::SmartOpticsActivity=>"smart optics Activity",Self::SmartOpticsDentalScan=>"smart optics dental Scan",Self::Blender=>"Blender",Self::ThreeShapeViewer=>"3Shape 3D Viewer",Self::B4d=>"B4D",Self::CeramillMatch=>"Ceramill Match 2",Self::CeramillMotion=>"Ceramill Motion",Self::PhotonWorkshop=>"Anycubic Photon Workshop"}}
    pub fn pilot_only(self)->bool{matches!(self,Self::ThreeShapeViewer|Self::B4d|Self::CeramillMatch|Self::CeramillMotion|Self::PhotonWorkshop)}
    // Candidate names only; discovery is not a compatibility guarantee.
    pub fn from_executable(path: &Path) -> Option<Self> {
        match path.file_name()?.to_str()?.to_ascii_lowercase().as_str() {
            "dentaldb.exe" => Some(Self::DentalDb),
            "dentalcadapp.exe" => Some(Self::DentalCad),
            "activity.exe" => Some(Self::SmartOpticsActivity),
            "dentalscan.exe" => Some(Self::SmartOpticsDentalScan),
            "blender.exe" => Some(Self::Blender),
            name if name.ends_with(".exe") => match pilot_software_hint(name) {
                Some("3Shape 3D Viewer")=>Some(Self::ThreeShapeViewer),
                Some("B4D")=>Some(Self::B4d),
                Some("Ceramill Match 2")=>Some(Self::CeramillMatch),
                Some("Ceramill Motion")=>Some(Self::CeramillMotion),
                Some("Anycubic Photon Workshop")=>Some(Self::PhotonWorkshop),
                _=>None,
            },
            _ => None,
        }
    }
}

const MAX_ROOTS: usize = 64;
const MAX_ENTRIES: usize = 12000;
const MAX_DEPTH: usize = 4;
const MAX_CANDIDATES: usize = 128;

pub(crate) fn safe_metadata(path: &Path) -> Option<std::fs::Metadata> {
    let m = std::fs::symlink_metadata(path).ok()?;
    if m.file_type().is_symlink() { return None; }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        // Reject junctions and other reparse points as well.
        if m.file_attributes() & 0x400 != 0 { return None; }
    }
    Some(m)
}

/// Advisory local path checks; not a race-free authorization boundary.
pub(crate) fn safe_ancestors(path:&Path)->bool{
    if !path.is_absolute() || path.components().any(|c|matches!(c,std::path::Component::ParentDir)){return false;}
    #[cfg(windows)] {
        use std::path::{Component,Prefix};
        if !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_))){return false;}
        // Skip bare drive prefix (C:), which is drive-relative, not a directory.
    }
    path.ancestors().filter(|p|p.has_root()).all(|p|safe_metadata(p).is_some())
}

/// Explicit executable hints (registry/shortcut/manual picker later).
/// Does not launch, modify, or certify any candidate.
pub fn inspect_executable(path: &Path) -> Option<Candidate> {
    let product = Product::from_executable(path)?;
    if !safe_ancestors(path) || !safe_metadata(path)?.is_file() { return None; }
    let executable = path.canonicalize().ok()?;
    Some(Candidate { product, executable })
}

#[derive(Debug, Default)]
pub struct Report {
    pub candidates: Vec<Candidate>,
    pub examined: usize,
    pub truncated: bool,
    pub inaccessible: usize,
}

/// Only scan explicitly supplied vendor roots, not arbitrary drive roots.
/// The caller must select narrowly scoped roots.
pub fn discover(roots: &[PathBuf]) -> Report {
    let mut report = Report::default();
    let mut seen = BTreeSet::new();
    let mut visited = BTreeSet::new();
    report.truncated = roots.len() > MAX_ROOTS;
    let mut stack: Vec<_> = roots.iter().take(MAX_ROOTS).rev().map(|p| (p.clone(), 0usize)).collect();
    while let Some((path, depth)) = stack.pop() {
        if report.examined >= MAX_ENTRIES || report.candidates.len() >= MAX_CANDIDATES {
            report.truncated = true; break;
        }
        report.examined += 1;
        if depth==0 && !safe_ancestors(&path){report.inaccessible+=1;continue;}
        let Some(m) = safe_metadata(&path) else { report.inaccessible += 1; continue; };
        if m.is_file() {
            if let Some(c) = inspect_executable(&path) {
                if seen.insert((c.product, c.executable.clone())) { report.candidates.push(c); }
            }
        } else if m.is_dir() {
            if depth >= MAX_DEPTH { report.truncated = true; continue; }
            let Ok(canonical) = path.canonicalize() else { report.inaccessible += 1; continue; };
            if !visited.insert(canonical) { continue; }
            match std::fs::read_dir(&path) {
                Ok(entries) => {
                    for entry in entries {
                        if stack.len() + report.examined >= MAX_ENTRIES { report.truncated = true; break; }
                        match entry {
                            Ok(e) => stack.push((e.path(), depth + 1)),
                            Err(_) => report.inaccessible += 1,
                        }
                    }
                }
                Err(_) => report.inaccessible += 1,
            }
        }
    }
    report.candidates.sort_by(|a,b| (a.product,&a.executable).cmp(&(b.product,&b.executable)));
    report
}

/// Initial candidate directories only; registry and version resources follow.
pub fn windows_vendor_roots() -> Vec<PathBuf> {
    let mut roots = BTreeSet::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(base) = std::env::var_os(var) {
            let base = PathBuf::from(base);
            for vendor in ["exocad", "smart optics", "Blender Foundation", "3Shape", "Amann Girrbach", "Anycubic", "Blender for Dental"] {
                roots.insert(base.join(vendor));
            }
        }
    }
    roots.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognizes_candidate_names_case_insensitively() {
        assert_eq!(Product::from_executable(Path::new("DentalDB.EXE")), Some(Product::DentalDb));
        assert_eq!(Product::from_executable(Path::new("dentalScan.exe")), Some(Product::SmartOpticsDentalScan));
        assert_eq!(Product::from_executable(Path::new("Activity.exe")), Some(Product::SmartOpticsActivity));
        assert_eq!(Product::from_executable(Path::new("setup_x64.exe")), None);
    }
    #[test]
    fn finds_nested_candidates_without_duplicates() {
        let root = std::env::temp_dir().join(format!("novalab-discovery-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let nested = root.join("version");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("DentalDB.exe"), b"synthetic fixture").unwrap();
        std::fs::write(root.join("unrelated.exe"), b"fixture").unwrap();
        let report = discover(&[root.clone(), nested.clone(), root.clone()]);
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].product, Product::DentalDb);
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Advisory pilot software identification, separate from verified launch profiles.
/// Shortcut labels are hints only and never authorize execution.
pub fn pilot_software_hint(label:&str)->Option<&'static str>{
    let normalized=label.trim().to_ascii_lowercase();
    let name=normalized.strip_suffix(".lnk").or_else(||normalized.strip_suffix(".exe")).unwrap_or(&normalized);
    match name {
        "3shape 3d viewer"|"3shape3dviewer"=>Some("3Shape 3D Viewer"),
        "b4d"|"blender for dental"=>Some("B4D"),
        "ceramill match 2"|"ceramillmatch2"=>Some("Ceramill Match 2"),
        "ceramill motion"|"ceramillmotion"=>Some("Ceramill Motion"),
        "anycubic photon workshop"|"photon workshop"|"photonworkshop"=>Some("Anycubic Photon Workshop"),
        _=>None,
    }
}
#[cfg(test)]
#[test]fn pilot_hints_are_exact_and_advisory(){
    assert_eq!(pilot_software_hint("3Shape 3D Viewer.lnk"),Some("3Shape 3D Viewer"));
    assert_eq!(pilot_software_hint("B4D"),Some("B4D"));
    assert_eq!(pilot_software_hint("Ceramill Match 2"),Some("Ceramill Match 2"));
    assert_eq!(pilot_software_hint("Ceramill Motion"),Some("Ceramill Motion"));
    assert_eq!(pilot_software_hint("PhotonWorkshop.exe"),Some("Anycubic Photon Workshop"));
    assert_eq!(pilot_software_hint("fake Ceramill Motion.exe"),None);
}
