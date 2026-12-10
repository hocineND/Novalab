//! In-memory backup and rollback state machine. No filesystem mutation.
//! Durable storage and authorization must be implemented before live use.
use super::{configuration::{ConfigFile, ConfigKind, FileState}, change_preview::SnapshotFingerprint};
use sha2::{Digest,Sha256};
const LIMIT: usize = 8 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq)]
enum Original { Missing, Present(Vec<u8>) }
fn digest(bytes: &[u8]) -> SnapshotFingerprint {
    SnapshotFingerprint::Present(Sha256::digest(bytes).into())
}
impl Original {
    fn fingerprint(&self) -> SnapshotFingerprint {
        match self { Self::Missing => SnapshotFingerprint::Missing, Self::Present(b) => digest(b) }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error { NotOverride, Unavailable, TooLarge, NoChange, Conflict }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStatus { NotAppliedOrRestored, Applied, Conflict, Unavailable }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackIntent { None, RestoreOriginal, RemoveCreatedOverride, ReviewConflict, Unavailable }

/// Keeps original bytes private. Never log, export or persist without protected storage.
/// This record cannot authorize a change. It is not bound to a verified installation yet.
pub struct Backup {
    original: Original,
    proposed: SnapshotFingerprint,
}

fn observed(state: &FileState) -> Option<SnapshotFingerprint> {
    match state {
        FileState::Missing => Some(SnapshotFingerprint::Missing),
        FileState::Present { bytes } if bytes.len() <= LIMIT => Some(digest(bytes)),
        _ => None,
    }
}

impl Backup {
    /// Capture only the user override, never vendor defaults or material catalogues.
    /// Proposed bytes are supplied by a future validated patch generator.
    pub fn capture(file: &ConfigFile, proposed: &[u8]) -> Result<Self, Error> {
        if file.kind != ConfigKind::UserOverride { return Err(Error::NotOverride); }
        if proposed.len() > LIMIT { return Err(Error::TooLarge); }
        let original = match &file.state {
            FileState::Missing => Original::Missing,
            FileState::Present { bytes } if bytes.len() <= LIMIT => Original::Present(bytes.clone()),
            FileState::Present { .. } => return Err(Error::TooLarge),
            _ => return Err(Error::Unavailable),
        };
        let proposed = digest(proposed);
        if original.fingerprint() == proposed { return Err(Error::NoChange); }
        Ok(Self { original, proposed })
    }

    pub(super) fn original_bytes(&self) -> Option<&[u8]> {
        match &self.original { Original::Missing => None, Original::Present(b) => Some(b) }
    }
    pub fn original_fingerprint(&self) -> SnapshotFingerprint { self.original.fingerprint() }
    pub fn proposed_fingerprint(&self) -> SnapshotFingerprint { self.proposed }

    pub fn status(&self, current: &FileState) -> RecoveryStatus {
        match observed(current) {
            None => RecoveryStatus::Unavailable,
            Some(value) if value == self.original.fingerprint() => RecoveryStatus::NotAppliedOrRestored,
            Some(value) if value == self.proposed => RecoveryStatus::Applied,
            Some(_) => RecoveryStatus::Conflict,
        }
    }

    pub fn rollback_intent(&self, current: &FileState) -> RollbackIntent {
        match self.status(current) {
            RecoveryStatus::NotAppliedOrRestored => RollbackIntent::None,
            RecoveryStatus::Applied => match &self.original {
                Original::Missing => RollbackIntent::RemoveCreatedOverride,
                Original::Present(_) => RollbackIntent::RestoreOriginal,
            },
            RecoveryStatus::Conflict => RollbackIntent::ReviewConflict,
            RecoveryStatus::Unavailable => RollbackIntent::Unavailable,
        }
    }

    /// The original payload can only be obtained when the observed state matches
    /// the proposed bytes. None means the original override did not exist.
    /// Advisory snapshot comparison, NOT atomic concurrency protection.
    pub(super) fn restore_payload(&self, current: &FileState) -> Result<Option<&[u8]>, Error> {
        if self.status(current) != RecoveryStatus::Applied { return Err(Error::Conflict); }
        Ok(match &self.original { Original::Missing => None, Original::Present(bytes) => Some(bytes.as_slice()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(kind: ConfigKind, state: FileState) -> ConfigFile {
        ConfigFile { kind, state, path: "synthetic.xml".into() }
    }
    fn present(bytes: &[u8]) -> FileState { FileState::Present { bytes: bytes.to_vec() } }

    #[test] fn created_override_is_distinct_from_empty_original() {
        let missing = Backup::capture(&file(ConfigKind::UserOverride, FileState::Missing), b"new").unwrap();
        let empty = Backup::capture(&file(ConfigKind::UserOverride, present(b"")), b"new").unwrap();
        assert_eq!(missing.rollback_intent(&present(b"new")), RollbackIntent::RemoveCreatedOverride);
        assert_eq!(empty.rollback_intent(&present(b"new")), RollbackIntent::RestoreOriginal);
        assert_eq!(missing.restore_payload(&present(b"new")).unwrap(), None);
        assert_eq!(empty.restore_payload(&present(b"new")).unwrap(), Some(&b""[..]));
    }
    #[test] fn preserves_exact_original_and_blocks_concurrent_edits() {
        let original = b"\xef\xbb\xbf<fixture/>\r\n";
        let backup = Backup::capture(&file(ConfigKind::UserOverride, present(original)), b"new").unwrap();
        assert_eq!(backup.restore_payload(&present(b"new")).unwrap(), Some(original.as_slice()));
        assert_eq!(backup.status(&present(original)), RecoveryStatus::NotAppliedOrRestored);
        assert_eq!(backup.rollback_intent(&present(b"external edit")), RollbackIntent::ReviewConflict);
        assert!(backup.restore_payload(&present(b"external edit")).is_err());
        assert_eq!(backup.status(&FileState::Unreadable), RecoveryStatus::Unavailable);
        assert_eq!(backup.status(&FileState::Missing), RecoveryStatus::Conflict);
    }
    #[test] fn refuses_vendor_files_and_noop() {
        assert!(matches!(Backup::capture(&file(ConfigKind::VendorDefaults, present(b"old")),b"new"),Err(Error::NotOverride)));
        assert!(matches!(Backup::capture(&file(ConfigKind::MaterialCatalogue, present(b"old")),b"new"),Err(Error::NotOverride)));
        assert!(matches!(Backup::capture(&file(ConfigKind::UserOverride, present(b"same")),b"same"),Err(Error::NoChange)));
    }
}
