//! Local integration adapters, with explicit application authorization.
pub mod discovery;
pub mod registry;
pub mod version;
pub mod profiles;
pub mod shortcuts;
pub mod diagnostics;
pub mod configuration;
pub mod effective_settings;
pub mod change_preview;
pub mod rollback;
pub mod ecosystem;
pub mod journal;
pub mod protected_backup;
pub mod transaction;
pub mod elevation;
pub mod dentaldb;
pub mod external_identity;
pub mod catalogue;
pub mod project_exchange;
pub mod project_schema;
pub mod project_inbound;
pub mod project_prescription;
pub mod file_recognition;
pub mod file_art;
pub mod file_presentation;
pub mod photo_metadata;
pub mod file_preview;
pub mod file_routing;
pub mod import_policy;
pub mod project_assets;
pub mod import_request;
pub mod import_review;
pub mod handoff_session;
pub mod clinical_gallery;
pub mod outbound_capability;
pub mod technical_export;
pub mod configuration_report;
pub mod launcher;
pub mod blender;

pub fn discover_installed() -> discovery::Report {
    let installed = registry::discover_uninstall_roots();
    let mut roots = discovery::windows_vendor_roots();
    roots.extend(installed.roots);
    let mut report = discovery::discover(&roots);
    report.inaccessible += installed.unavailable;
    report.truncated |= installed.truncated;
    let registry = registry::discover_app_paths();
    report.inaccessible += registry.unavailable;
    for candidate in registry.candidates {
        if !report.candidates.iter().any(|c| c == &candidate) {
            if report.candidates.len() >= 128 { report.truncated = true; break; }
            report.candidates.push(candidate);
        }
    }
    let links = shortcuts::discover_shortcuts();
    report.inaccessible += links.inaccessible;
    report.truncated |= links.truncated;
    for candidate in links.candidates {
        if !report.candidates.contains(&candidate) {
            if report.candidates.len() >= 128 { report.truncated = true; break; }
            report.candidates.push(candidate);
        }
    }
    // A filename alone is insufficient even for an advisory installed-app result.
    let before=report.candidates.len();
    report.candidates.retain(|c| !c.product.pilot_only() || diagnostics::has_pe_signature(&c.executable));
    report.inaccessible+=before-report.candidates.len();
    report.candidates.sort_by(|a,b| (a.product,&a.executable).cmp(&(b.product,&b.executable)));
    report
}

#[derive(Debug,Clone)]
pub struct DetectedApplication { pub candidate: discovery::Candidate, pub version: Option<version::FileVersion>, pub profile: profiles::Profile }
pub fn describe_candidates(report: &discovery::Report) -> Vec<DetectedApplication> {
    report.candidates.iter().map(|candidate| {
        let version = version::executable_version(&candidate.executable);
        let profile = profiles::classify(candidate.product, version);
        DetectedApplication { candidate: candidate.clone(), version, profile }
    }).collect()
}

pub mod production_evidence;

#[cfg(test)]
mod acceptance_tests;
