//! Isolated 1.3 integration components; application wiring deferred.
pub mod discovery;
pub mod registry;

pub fn discover_installed() -> discovery::Report {
    let mut report = discovery::discover(&discovery::windows_vendor_roots());
    let registry = registry::discover_app_paths();
    report.inaccessible += registry.unavailable;
    for candidate in registry.candidates {
        if !report.candidates.iter().any(|c| c == &candidate) {
            if report.candidates.len() >= 128 { report.truncated = true; break; }
            report.candidates.push(candidate);
        }
    }
    report.candidates.sort_by(|a,b| (a.product,&a.executable).cmp(&(b.product,&b.executable)));
    report
}
