//! Candidate compatibility families. No configuration write authorization.
use super::{discovery::Product, version::FileVersion};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile { GalwayCandidate, ElefsinaCandidate, ChemnitzCandidate, ActivityLegacyCandidate, DentalScanCandidate, Blender35Candidate, Unknown }
pub fn classify(product: Product, version: Option<FileVersion>) -> Profile {
    match (product, version) {
        (Product::DentalDb | Product::DentalCad, Some(FileVersion(3,0,_,_))) => Profile::GalwayCandidate,
        (Product::DentalDb | Product::DentalCad, Some(FileVersion(3,2,_,_))) => Profile::ElefsinaCandidate,
        (Product::DentalDb | Product::DentalCad, Some(FileVersion(3,3,_,_))) => Profile::ChemnitzCandidate,
        (Product::SmartOpticsActivity, _) => Profile::ActivityLegacyCandidate,
        (Product::SmartOpticsDentalScan, _) => Profile::DentalScanCandidate,
        (Product::Blender, Some(FileVersion(3,5,_,_))) => Profile::Blender35Candidate,
        _ => Profile::Unknown,
    }
}
impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::GalwayCandidate => "DentalCAD 3.0 Galway (à vérifier)",
            Self::ElefsinaCandidate => "DentalCAD 3.2 Elefsina (édition à vérifier)",
            Self::ChemnitzCandidate => "DentalCAD 3.3 Chemnitz (à vérifier)",
            Self::ActivityLegacyCandidate => "smart optics Activity (à vérifier)",
            Self::DentalScanCandidate => "smart optics dental Scan (à vérifier)",
            Self::Blender35Candidate => "Blender 3.5 (à vérifier)",
            Self::Unknown => "Version non reconnue",
        }
    }
    // Actual build and schema fixtures required; never infer FR or write permission
    // from the numeric file version alone.
    pub fn configuration_allowed(self) -> bool { false }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn target_families_are_not_certification() {
        for (v,p) in [(FileVersion(3,0,0,0),Profile::GalwayCandidate),(FileVersion(3,2,0,0),Profile::ElefsinaCandidate),(FileVersion(3,3,0,0),Profile::ChemnitzCandidate),(FileVersion(3,1,0,0),Profile::Unknown)] {
            assert_eq!(classify(Product::DentalCad,Some(v)),p);
            assert!(!p.configuration_allowed());
        }
        assert_eq!(classify(Product::DentalDb,None),Profile::Unknown);
    }
}
