//! OsString and OsStr are plain strings here.
pub use alloc::ffi::{CString};
pub use core::ffi::*;
pub type OsString = alloc::string::String;
pub type OsStr = str;

/// OsStr methods on str (OsString is a String here).
pub trait OsStrExt {
    fn to_string_lossy(&self) -> alloc::borrow::Cow<'_, str>;
    fn to_str(&self) -> Option<&str>;
}
impl OsStrExt for str {
    fn to_string_lossy(&self) -> alloc::borrow::Cow<'_, str> {
        alloc::borrow::Cow::Borrowed(self)
    }
    fn to_str(&self) -> Option<&str> {
        Some(self)
    }
}
impl OsStrExt for alloc::string::String {
    fn to_string_lossy(&self) -> alloc::borrow::Cow<'_, str> {
        alloc::borrow::Cow::Borrowed(self.as_str())
    }
    fn to_str(&self) -> Option<&str> {
        Some(self.as_str())
    }
}
