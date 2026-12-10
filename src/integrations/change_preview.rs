//! Semantic review plan only: no generated XML, arbitrary edits or writes.
use super::{configuration::{self, ConfigKind, FileState, Inspection, Blocker}, effective_settings, discovery::Product, profiles::Profile, DetectedApplication};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action { AddNovalabProjectHandoff }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate { UnsupportedApplication, UnknownProfile, InvalidInventory, InvalidXml, UnverifiedBuild, UnverifiedListSemantics, UnverifiedLaunchContract, OperatorApprovalRequired }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent { CreateUserOverride, AmendUserOverride, PreserveVendorDefaults, PreserveExistingActions, PreserveMaterialCatalogue }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotFingerprint { Missing, Present([u8;32]) }

fn fingerprint(state: &FileState) -> Option<SnapshotFingerprint> {
    match state {
        FileState::Missing => Some(SnapshotFingerprint::Missing),
        FileState::Present { bytes } => Some(SnapshotFingerprint::Present(Sha256::digest(bytes).into())),
        _ => None,
    }
}

/// No credentials, full XML contents, installation paths or case data are exposed
/// in this preview. It is intentionally not an executable transaction.
pub struct Preview {
    pub action: Action,
    pub intents: Vec<Intent>,
    pub gates: Vec<Gate>,
    pub existing_action_count: Option<usize>,
    defaults: SnapshotFingerprint,
    overrides: SnapshotFingerprint,
}
impl Preview {
    pub fn can_apply(&self) -> bool { false }
    pub fn matches_inventory(&self, inspection: &Inspection) -> bool {
        let Some((defaults, overrides)) = fingerprints(inspection) else { return false; };
        self.defaults == defaults && self.overrides == overrides
    }
    pub fn files_unchanged(&self, inspection: &Inspection) -> bool {
        self.matches_inventory(inspection) && inspection.files.iter()
            .filter(|f| matches!(f.kind, ConfigKind::VendorDefaults | ConfigKind::UserOverride))
            .all(configuration::unchanged)
    }
}
fn fingerprints(inspection: &Inspection) -> Option<(SnapshotFingerprint, SnapshotFingerprint)> {
    let get = |kind| {
        let mut files=inspection.files.iter().filter(|f| f.kind==kind);
        let first=files.next()?;
        if files.next().is_some() { return None; }
        fingerprint(&first.state)
    };
    let defaults=get(ConfigKind::VendorDefaults)?;
    if defaults==SnapshotFingerprint::Missing { return None; }
    Some((defaults,get(ConfigKind::UserOverride)?))
}
pub fn prepare(app: &DetectedApplication, inspection: &Inspection, action: Action) -> Result<Preview,Gate> {
    if app.candidate.product != Product::DentalDb { return Err(Gate::UnsupportedApplication); }
    if !matches!(app.profile, Profile::GalwayCandidate | Profile::ElefsinaCandidate) { return Err(Gate::UnknownProfile); }
    if inspection.blockers.iter().any(|b| *b!=Blocker::UnverifiedBuild) { return Err(Gate::InvalidInventory); }
    let (defaults,overrides)=fingerprints(inspection).ok_or(Gate::InvalidInventory)?;
    // Historical XML layout is a candidate, not a confirmed build-specific contract.
    let settings=effective_settings::resolve_inspection(inspection,"ApplicationSettingsDB").map_err(|_|Gate::InvalidXml)?;
    let count=settings.child_count("StartButtonList").map_err(|_|Gate::InvalidXml)?;
    let intents=vec![
        if overrides==SnapshotFingerprint::Missing {Intent::CreateUserOverride} else {Intent::AmendUserOverride},
        Intent::PreserveVendorDefaults, Intent::PreserveExistingActions, Intent::PreserveMaterialCatalogue,
    ];
    Ok(Preview{action,intents,gates:vec![Gate::UnverifiedBuild,Gate::UnverifiedListSemantics,Gate::UnverifiedLaunchContract,Gate::OperatorApprovalRequired],existing_action_count:count,defaults,overrides})
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{configuration::ConfigFile,discovery::Candidate,version::FileVersion};
    fn app()->DetectedApplication {
        DetectedApplication{candidate:Candidate{product:Product::DentalDb,executable:"synthetic".into()},version:Some(FileVersion(3,2,0,0)),profile:Profile::ElefsinaCandidate}
    }
    fn inspection()->Inspection {
        Inspection{directory:None,blockers:vec![Blocker::UnverifiedBuild],files:vec![
            ConfigFile{kind:ConfigKind::VendorDefaults,path:"default.xml".into(),state:FileState::Present{bytes:b"<ApplicationSettingsDB><StartButtonList><Fixture/></StartButtonList></ApplicationSettingsDB>".to_vec()}},
            ConfigFile{kind:ConfigKind::UserOverride,path:"override.xml".into(),state:FileState::Missing},
        ]}
    }
    #[test] fn preview_is_never_write_authorization() {
        let mut i=inspection();
        let p=prepare(&app(),&i,Action::AddNovalabProjectHandoff).ok().unwrap();
        assert_eq!(p.existing_action_count,Some(1));
        assert!(p.intents.contains(&Intent::CreateUserOverride));
        assert!(p.matches_inventory(&i));
        assert!(!p.can_apply());
        i.files[1].state=FileState::Present{bytes:b"<ApplicationSettingsDB/>".to_vec()};
        assert!(!p.matches_inventory(&i));
        let p=prepare(&app(),&i,Action::AddNovalabProjectHandoff).ok().unwrap();
        assert!(p.intents.contains(&Intent::AmendUserOverride));
    }
    #[test] fn reject_invalid_inventory_and_unknown_profile() {
        let mut i=inspection();
        let mut a=app();
        a.profile=Profile::Unknown;
        assert!(matches!(prepare(&a,&i,Action::AddNovalabProjectHandoff),Err(Gate::UnknownProfile)));
        i.files[1].state=FileState::Unreadable;
        assert!(matches!(prepare(&app(),&i,Action::AddNovalabProjectHandoff),Err(Gate::InvalidInventory)));
    }
    #[test] fn file_debug_never_contains_raw_contents() {
        let state=FileState::Present{bytes:b"secret-password".to_vec()};
        assert!(!format!("{state:?}").contains("secret-password"));
    }
}
