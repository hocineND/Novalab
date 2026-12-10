//! Read fixed PE version resources without loading executable code.
use std::path::Path;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileVersion(pub u16, pub u16, pub u16, pub u16);
impl FileVersion {
    fn from_words(ms: u32, ls: u32) -> Self {
        Self((ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16)
    }
}
impl std::fmt::Display for FileVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.0, self.1, self.2, self.3)
    }
}
#[cfg(windows)]
pub fn executable_version(path: &Path) -> Option<FileVersion> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    #[link(name = "version")]
    extern "system" {
        fn GetFileVersionInfoSizeW(path: *const u16, handle: *mut u32) -> u32;
        fn GetFileVersionInfoW(path: *const u16, handle: u32, len: u32, data: *mut c_void) -> i32;
        fn VerQueryValueW(data: *const c_void, sub: *const u16, out: *mut *mut c_void, len: *mut u32) -> i32;
    }
    super::discovery::inspect_executable(path)?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut handle = 0;
    let size = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle) };
    if size < 52 || size > 4*1024*1024 { return None; }
    let mut data = vec![0u32; (size as usize + 3)/4];
    if unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 { return None; }
    let mut ptr = std::ptr::null_mut();
    let mut len = 0;
    let root = [92u16, 0];
    if unsafe { VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut ptr, &mut len) } == 0 || ptr.is_null() || len < 52 { return None; }
    let start = data.as_ptr() as usize;
    let offset = (ptr as usize).checked_sub(start)?;
    if offset.checked_add(52)? > size as usize { return None; }
    let words = ptr.cast::<u32>();
    let signature = unsafe { words.read_unaligned() };
    if signature != 0xFEEF04BD { return None; }
    let ms = unsafe { words.add(2).read_unaligned() };
    let ls = unsafe { words.add(3).read_unaligned() };
    Some(FileVersion::from_words(ms, ls))
}
#[cfg(not(windows))]
pub fn executable_version(_: &Path) -> Option<FileVersion> { None }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fixed_version_words() {
        assert_eq!(FileVersion::from_words(0x00030005, 0x0000002a).to_string(), "3.5.0.42");
    }
}
