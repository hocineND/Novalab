//! Read-only discovery diagnostics and explicit executable selection.
use super::{discovery::{self, Product}, profiles, version, DetectedApplication};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionError { NotAbsolute, UnsupportedName, WrongProduct, Unavailable, UnsafePath, InvalidExecutable }

impl SelectionError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotAbsolute => "Sélectionnez un chemin absolu.",
            Self::UnsupportedName => "Nom d’application non reconnu.",
            Self::WrongProduct => "Ce fichier ne correspond pas au logiciel sélectionné.",
            Self::Unavailable => "Fichier absent ou inaccessible.",
            Self::UnsafePath => "Lien ou emplacement non autorisé.",
            Self::InvalidExecutable => "Fichier exécutable Windows non reconnu.",
        }
    }
}

fn describe(candidate: discovery::Candidate) -> DetectedApplication {
    let version = version::executable_version(&candidate.executable);
    let profile = profiles::classify(candidate.product, version);
    DetectedApplication { candidate, version, profile }
}

// A minimal PE signature check is a format check, not publisher authentication.
pub(super) fn has_pe_signature(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return false; };
    let mut header = [0u8;64];
    if f.read_exact(&mut header).is_err() || &header[..2] != b"MZ" { return false; }
    let off = u32::from_le_bytes([header[60],header[61],header[62],header[63]]) as u64;
    if !(64..=16*1024*1024).contains(&off) { return false; }
    let mut sig = [0u8;4];
    f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(&mut sig).is_ok() && &sig == b"PE\0\0"
}

pub fn select_executable(expected: Product, path: &Path) -> Result<DetectedApplication, SelectionError> {
    if !path.is_absolute() { return Err(SelectionError::NotAbsolute); }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))) {
            return Err(SelectionError::UnsafePath);
        }
    }
    if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return Err(SelectionError::UnsafePath); }
    let actual = Product::from_executable(path).ok_or(SelectionError::UnsupportedName)?;
    if actual != expected { return Err(SelectionError::WrongProduct); }
    // Reject reparse/symlink ancestors rather than following an alias to another installation.
    for ancestor in path.ancestors() {
        if !ancestor.has_root() { continue; }
        let m = std::fs::symlink_metadata(ancestor).map_err(|_| SelectionError::Unavailable)?;
        if m.file_type().is_symlink() || discovery::safe_metadata(ancestor).is_none() {
            return Err(SelectionError::UnsafePath);
        }
    }
    let candidate = discovery::inspect_executable(path).ok_or(SelectionError::Unavailable)?;
    if !has_pe_signature(&candidate.executable) { return Err(SelectionError::InvalidExecutable); }
    Ok(describe(candidate))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability { Detected, VersionUnknown, CandidateProfile, ConfigurationBlocked }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationStatus {
    pub product: Product,
    pub capabilities: Vec<Capability>,
    pub multiple_installations: bool,
}
pub fn application_status(app: &DetectedApplication, all: &[DetectedApplication]) -> ApplicationStatus {
    let mut capabilities = vec![Capability::Detected];
    if app.version.is_none() { capabilities.push(Capability::VersionUnknown); }
    if app.profile != profiles::Profile::Unknown { capabilities.push(Capability::CandidateProfile); }
    if !app.profile.configuration_allowed() { capabilities.push(Capability::ConfigurationBlocked); }
    ApplicationStatus {
        product: app.candidate.product,
        capabilities,
        multiple_installations: all.iter().any(|other| other.candidate.product == app.candidate.product && other.candidate.executable != app.candidate.executable),
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverySummary {
    pub candidates: usize,
    pub examined: usize,
    pub incomplete: bool,
    pub inaccessible: usize,
    pub missing_products: Vec<Product>,
}
pub fn summarize(report: &discovery::Report) -> DiscoverySummary {
    let missing_products = [Product::DentalDb, Product::DentalCad, Product::SmartOpticsActivity, Product::SmartOpticsDentalScan, Product::Blender, Product::ThreeShapeViewer, Product::B4d, Product::CeramillMatch, Product::CeramillMotion, Product::PhotonWorkshop]
        .into_iter().filter(|p| !report.candidates.iter().any(|c| c.product == *p)).collect();
    DiscoverySummary { candidates: report.candidates.len(), examined: report.examined,
        incomplete: report.truncated || report.inaccessible != 0, inaccessible: report.inaccessible, missing_products }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn missing_products_are_not_proof_of_absence() {
        let r = discovery::Report { truncated:true, ..Default::default() };
        let s = summarize(&r);
        assert!(s.incomplete);
        assert_eq!(s.missing_products.len(),10);
    }
    #[test] fn rejects_relative_selection() {
        assert_eq!(select_executable(Product::DentalDb,Path::new("DentalDB.exe")).unwrap_err(),SelectionError::NotAbsolute);
    }
    #[test] fn never_enables_configuration_for_candidate() {
        let app = DetectedApplication { candidate: discovery::Candidate { product:Product::DentalCad, executable:"a".into() }, version:Some(version::FileVersion(3,2,0,0)), profile:profiles::Profile::ElefsinaCandidate };
        assert!(application_status(&app,&[]).capabilities.contains(&Capability::ConfigurationBlocked));
    }
}
