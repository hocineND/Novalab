//! Bounded Start menu discovery. Parse only local shell-link paths, never Resolve or execute.
use super::discovery::{inspect_executable, Report};
use std::path::{Path, PathBuf};

const MAX_LINK: u64 = 256 * 1024;
fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}
fn utf16z(b: &[u8], off: usize) -> Option<String> {
    if off >= b.len() { return None; }
    let mut units = Vec::new();
    for c in b[off..].chunks_exact(2).take(32768) {
        let u = u16::from_le_bytes([c[0],c[1]]);
        if u == 0 { return String::from_utf16(&units).ok(); }
        units.push(u);
    }
    None
}
fn ascii_z(b: &[u8], off: usize) -> Option<String> {
    let tail = b.get(off..)?;
    let end = tail.iter().position(|v| *v == 0)?;
    let s = tail.get(..end)?;
    if !s.is_ascii() { return None; }
    Some(std::str::from_utf8(s).ok()?.to_owned())
}
/// Conservative MS-SHLLINK subset: local LinkInfo, no network/IDList resolution.
fn local_target(b: &[u8]) -> Option<PathBuf> {
    if u32_at(b,0)? != 0x4c || b.get(4..20)? != [1,20,2,0,0,0,0,0,192,0,0,0,0,0,0,70] { return None; }
    let flags = u32_at(b,20)?;
    if flags & 2 == 0 || flags & 0x100 != 0 { return None; }
    let mut off = 76usize;
    if flags & 1 != 0 { off = off.checked_add(2)?.checked_add(u16_at(b,off)? as usize)?; }
    let size = u32_at(b,off)? as usize;
    let info = b.get(off..off.checked_add(size)?)?;
    let header = u32_at(info,4)? as usize;
    if header < 28 || header > size || u32_at(info,8)? != 1 { return None; }
    let ansi_base = u32_at(info,16)? as usize;
    let ansi_suffix = u32_at(info,24)? as usize;
    let base_u = if header >= 36 { u32_at(info,28)? as usize } else { 0 };
    let suffix_u = if header >= 36 { u32_at(info,32)? as usize } else { 0 };
    let read = |u:usize,a:usize| {
        if u >= header { utf16z(info,u) } else if a >= header { ascii_z(info,a) } else { None }
    };
    let base = read(base_u,ansi_base)?;
    let suffix = read(suffix_u,ansi_suffix)?;
    // LinkInfo suffix is appended if needed; ambiguous combinations are skipped.
    let combined = if suffix.is_empty() || base.to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()) { base }
        else { format!("{}\\{}",base.trim_end_matches('\\'),suffix.trim_start_matches('\\')) };
    let path = super::registry::candidate_path(&combined)?;
    super::discovery::Product::from_executable(&path)?;
    Some(path)
}
#[cfg(windows)]
fn scan(roots: Vec<PathBuf>) -> Report {
    use std::{io::Read, os::windows::fs::MetadataExt};
    let mut report = Report::default();
    let mut stack: Vec<_> = roots.into_iter().map(|p|(p,0usize)).collect();
    while let Some((path,depth)) = stack.pop() {
        if report.examined >= 4096 || report.candidates.len() >= 128 { report.truncated=true; break; }
        report.examined+=1;
        let Ok(meta)=std::fs::symlink_metadata(&path) else { report.inaccessible+=1; continue; };
        if meta.file_attributes() & 0x400 != 0 { continue; }
        if meta.is_dir() {
            if depth >= 6 { report.truncated=true; continue; }
            if let Ok(entries)=std::fs::read_dir(&path) {
                for e in entries {
                    if stack.len()+report.examined >= 4096 { report.truncated=true; break; }
                    match e { Ok(e)=>stack.push((e.path(),depth+1)), Err(_)=>report.inaccessible+=1 }
                }
            } else { report.inaccessible+=1; }
        } else if meta.is_file() && meta.len() <= MAX_LINK && path.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("lnk")) {
            let mut bytes=Vec::new();
            if std::fs::File::open(&path).and_then(|f| f.take(MAX_LINK+1).read_to_end(&mut bytes)).is_err() { report.inaccessible+=1; continue; }
            if bytes.len() as u64 > MAX_LINK { continue; }
            if let Some(c)=local_target(&bytes).and_then(|p|inspect_executable(&p)) {
                if !report.candidates.contains(&c) { report.candidates.push(c); }
            }
        }
    }
    report
}
pub fn discover_shortcuts() -> Report {
    #[cfg(windows)] {
        let roots=["APPDATA","ProgramData"].iter().filter_map(|name|std::env::var_os(*name))
            .map(|p|PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")).collect();
        scan(roots)
    }
    #[cfg(not(windows))] { Report::default() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn malformed_links_rejected() {
        assert!(local_target(&[]).is_none());
        assert!(local_target(&[0;76]).is_none());
        for len in 0..76 { assert!(local_target(&vec![255;len]).is_none()); }
    }
    #[test] fn local_link_fixture() {
        let mut b=vec![0u8;76];
        b[0..4].copy_from_slice(&76u32.to_le_bytes());
        b[4..20].copy_from_slice(&[1,20,2,0,0,0,0,0,192,0,0,0,0,0,0,70]);
        b[20..24].copy_from_slice(&2u32.to_le_bytes());
        let target=b"C:\\Apps\\DentalDB.exe\0";
        let size=28+target.len()+1;
        let mut info=vec![0u8;size];
        for (off,v) in [(0,size as u32),(4,28),(8,1),(16,28),(24,(28+target.len()) as u32)] {
            info[off..off+4].copy_from_slice(&v.to_le_bytes());
        }
        info[28..28+target.len()].copy_from_slice(target);
        b.extend(info);
        #[cfg(windows)] assert_eq!(local_target(&b),Some(PathBuf::from(r"C:\Apps\DentalDB.exe")));
        #[cfg(not(windows))] assert!(local_target(&b).is_none());
    }
}
