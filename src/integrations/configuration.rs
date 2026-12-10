//! Read-only configuration inventory. No mutation, elevation or XML interpretation.
use super::{discovery::{self, Product}, DetectedApplication};
use std::{io::Read, path::{Path, PathBuf}};
const MAX_CONFIG: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigKind { VendorDefaults, UserOverride, MaterialCatalogue }

#[derive(Clone, PartialEq, Eq)]
pub enum FileState {
    Missing,
    Unreadable,
    Unsafe,
    TooLarge,
    Present { bytes: Vec<u8> },
}
impl std::fmt::Debug for FileState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => f.write_str("Missing"),
            Self::Unreadable => f.write_str("Unreadable"),
            Self::Unsafe => f.write_str("Unsafe"),
            Self::TooLarge => f.write_str("TooLarge"),
            Self::Present { bytes } => f.debug_struct("Present").field("byte_count", &bytes.len()).finish(),
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub struct ConfigFile {
    pub kind: ConfigKind,
    pub path: PathBuf,
    pub state: FileState,
}
impl std::fmt::Debug for ConfigFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigFile").field("kind", &self.kind).field("state", &self.state).finish()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocker { UnsupportedProduct, UnrecognizedLayout, UnsafeDirectory, MissingDefaults, UnreadableDefaults, UnreadableOverride, UnverifiedBuild }
pub struct Inspection {
    pub directory: Option<PathBuf>,
    pub files: Vec<ConfigFile>,
    pub blockers: Vec<Blocker>,
}
impl Inspection {
    /// A candidate inventory is not a validated change plan.
    pub fn configuration_allowed(&self) -> bool { false }
}

fn filenames(product: Product) -> Option<(&'static str, &'static str)> {
    match product {
        Product::DentalDb => Some(("defaultsettings-db.xml", "settings-db.xml")),
        Product::DentalCad => Some(("defaultsettings.xml", "settings.xml")),
        _ => None,
    }
}
fn read_bounded(path: &Path) -> FileState {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileState::Missing,
        Err(_) => return FileState::Unreadable,
    };
    if !meta.is_file() || discovery::safe_metadata(path).is_none() { return FileState::Unsafe; }
    if meta.len() > MAX_CONFIG { return FileState::TooLarge; }
    let mut bytes = Vec::new();
    if std::fs::File::open(path).and_then(|f| f.take(MAX_CONFIG+1).read_to_end(&mut bytes)).is_err() {
        return FileState::Unreadable;
    }
    if bytes.len() as u64 > MAX_CONFIG { return FileState::TooLarge; }
    FileState::Present { bytes }
}

fn inventory(product: Product, exe: &Path) -> Inspection {
    let mut out = Inspection { directory:None, files:Vec::new(), blockers:vec![Blocker::UnverifiedBuild] };
    let Some((defaults, overrides)) = filenames(product) else {
        out.blockers.push(Blocker::UnsupportedProduct); return out;
    };
    // Only the expected sibling config layout is considered. No recursive search or guessed paths.
    let Some(bin) = exe.parent().filter(|p| p.file_name().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("bin"))) else {
        out.blockers.push(Blocker::UnrecognizedLayout); return out;
    };
    let Some(module) = bin.parent() else { out.blockers.push(Blocker::UnrecognizedLayout); return out; };
    let expected_module = if product == Product::DentalDb { "DentalDB" } else { "DentalCADApp" };
    if !module.file_name().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case(expected_module)) {
        out.blockers.push(Blocker::UnrecognizedLayout); return out;
    }
    let dir = module.join("config");
    // All ancestors must be real directories, not reparse points.
    if !discovery::safe_ancestors(&dir) || !discovery::safe_metadata(&dir).is_some_and(|m|m.is_dir()) {
        out.blockers.push(Blocker::UnsafeDirectory); return out;
    }
    out.directory=Some(dir.clone());
    let mut names=vec![(ConfigKind::VendorDefaults,defaults),(ConfigKind::UserOverride,overrides)];
    if product == Product::DentalDb { names.push((ConfigKind::MaterialCatalogue,"WorkParamsDB.xml")); }
    for (kind,name) in names {
        let path=dir.join(name);
        let state=read_bounded(&path);
        match (&kind,&state) {
            (ConfigKind::VendorDefaults,FileState::Missing) => out.blockers.push(Blocker::MissingDefaults),
            (ConfigKind::VendorDefaults,FileState::Present{..}) => {},
            (ConfigKind::VendorDefaults,_) => out.blockers.push(Blocker::UnreadableDefaults),
            (ConfigKind::UserOverride,FileState::Missing | FileState::Present{..}) => {},
            (ConfigKind::UserOverride,_) => out.blockers.push(Blocker::UnreadableOverride),
            _ => {}
        }
        out.files.push(ConfigFile{kind,path,state});
    }
    out
}
pub fn inspect(app: &DetectedApplication) -> Inspection {
    inventory(app.candidate.product, &app.candidate.executable)
}

/// Compare byte snapshots immediately before any future staging; missing != empty.
/// The result is advisory only, not a race-free transaction or write authorization.
pub fn unchanged(file: &ConfigFile) -> bool {
    match &file.state {
        FileState::Missing | FileState::Present{..} => file.path.parent().is_some_and(discovery::safe_ancestors) && read_bounded(&file.path)==file.state,
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn unsupported_layout_is_blocked() {
        let result=inventory(Product::DentalDb,Path::new("DentalDB.exe"));
        assert!(result.blockers.contains(&Blocker::UnrecognizedLayout));
        assert!(!result.configuration_allowed());
    }
    #[test] fn inventory_is_read_only_and_detects_edits() {
        let root=std::env::temp_dir().join(format!("novalab-config-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("DentalDB/bin")).unwrap();
        std::fs::create_dir_all(root.join("DentalDB/config")).unwrap();
        let root=root.canonicalize().unwrap();
        let config=root.join("DentalDB/config");
        let defaults=config.join("defaultsettings-db.xml");
        std::fs::write(&defaults,b"<fixture/>").unwrap();
        let result=inventory(Product::DentalDb,&root.join("DentalDB/bin/DentalDB.exe"));
        assert_eq!(result.files.len(),3);
        assert!(result.blockers.contains(&Blocker::UnverifiedBuild));
        assert!(!result.configuration_allowed());
        assert!(unchanged(&result.files[0]));
        assert!(unchanged(&result.files[1]));
        assert!(!config.join("settings-db.xml").exists());
        std::fs::write(&defaults,b"<changed/>").unwrap();
        assert!(!unchanged(&result.files[0]));
        std::fs::write(config.join("settings-db.xml"),b"").unwrap();
        assert!(!unchanged(&result.files[1]));
        std::fs::remove_dir_all(root).unwrap();
    }
}
