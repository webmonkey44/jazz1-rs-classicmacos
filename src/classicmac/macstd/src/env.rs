//! No environment on the Mac: every variable is unset.
use crate::path::PathBuf;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarError {
    NotPresent,
}

impl core::fmt::Display for VarError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("environment variable not found")
    }
}

pub fn var<K: AsRef<str>>(_k: K) -> Result<String, VarError> {
    Err(VarError::NotPresent)
}

pub fn var_os<K: AsRef<str>>(_k: K) -> Option<String> {
    None
}

/// # Safety
/// Always safe here; unsafe as in std.
pub unsafe fn set_var<K: AsRef<str>, V: AsRef<str>>(_k: K, _v: V) {}

/// # Safety
/// Always safe here; unsafe as in std.
pub unsafe fn remove_var<K: AsRef<str>>(_k: K) {}

pub fn args() -> alloc::vec::IntoIter<String> {
    let mut v = Vec::new();
    v.push(String::from("jazz"));
    v.into_iter()
}

pub fn current_dir() -> crate::io::Result<PathBuf> {
    Ok(PathBuf::from("."))
}

pub fn current_exe() -> crate::io::Result<PathBuf> {
    Ok(PathBuf::from("jazz"))
}

pub mod consts {
    pub const OS: &str = "macos-classic";
    pub const FAMILY: &str = "macos-classic";
    #[cfg(target_arch = "m68k")]
    pub const ARCH: &str = "m68k";
    #[cfg(target_arch = "powerpc")]
    pub const ARCH: &str = "powerpc";
}
