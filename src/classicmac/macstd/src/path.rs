//! Paths, written with '/' as on Unix. fs turns them into Mac paths:
//! "a/b" is ":a:b" (from the program's folder), "/Disk/a" is "Disk:a".
use alloc::borrow::{Cow, ToOwned};
use alloc::string::String;
use core::borrow::Borrow;
use core::fmt;
use core::ops::Deref;

pub const MAIN_SEPARATOR: char = '/';

#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Path {
    inner: str,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PathBuf {
    inner: String,
}

impl Path {
    pub fn new<S: AsRef<str> + ?Sized>(s: &S) -> &Path {
        // SAFETY: Path is a transparent wrapper around str.
        unsafe { &*(s.as_ref() as *const str as *const Path) }
    }
    pub fn as_str(&self) -> &str {
        &self.inner
    }
    pub fn as_os_str(&self) -> &str {
        &self.inner
    }
    pub fn to_str(&self) -> Option<&str> {
        Some(&self.inner)
    }
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.inner)
    }
    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf { inner: self.inner.to_owned() }
    }
    pub fn display(&self) -> Display<'_> {
        Display(self)
    }
    pub fn is_absolute(&self) -> bool {
        self.inner.starts_with('/')
    }
    pub fn is_relative(&self) -> bool {
        !self.is_absolute()
    }
    fn trimmed(&self) -> &str {
        let t = self.inner.trim_end_matches('/');
        if t.is_empty() && self.inner.starts_with('/') { "/" } else { t }
    }
    pub fn parent(&self) -> Option<&Path> {
        let t = self.trimmed();
        if t.is_empty() || t == "/" {
            return None;
        }
        match t.rfind('/') {
            Some(0) => Some(Path::new("/")),
            Some(i) => Some(Path::new(&t[..i])),
            None => Some(Path::new("")),
        }
    }
    pub fn file_name(&self) -> Option<&str> {
        let t = self.trimmed();
        let n = match t.rfind('/') {
            Some(i) => &t[i + 1..],
            None => t,
        };
        if n.is_empty() || n == "." || n == ".." { None } else { Some(n) }
    }
    pub fn extension(&self) -> Option<&str> {
        let n = self.file_name()?;
        match n.rfind('.') {
            Some(0) | None => None,
            Some(i) => Some(&n[i + 1..]),
        }
    }
    pub fn file_stem(&self) -> Option<&str> {
        let n = self.file_name()?;
        match n.rfind('.') {
            Some(0) | None => Some(n),
            Some(i) => Some(&n[..i]),
        }
    }
    pub fn join<P: AsRef<Path>>(&self, p: P) -> PathBuf {
        let mut b = self.to_path_buf();
        b.push(p);
        b
    }
    pub fn with_extension<S: AsRef<str>>(&self, ext: S) -> PathBuf {
        let mut b = self.to_path_buf();
        b.set_extension(ext);
        b
    }
    pub fn with_file_name<S: AsRef<str>>(&self, name: S) -> PathBuf {
        match self.parent() {
            Some(p) => p.join(name.as_ref()),
            None => PathBuf::from(name.as_ref()),
        }
    }
    pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
        self.strip_prefix(base).is_ok()
    }
    pub fn ends_with<P: AsRef<Path>>(&self, child: P) -> bool {
        let c = child.as_ref().trimmed();
        let t = self.trimmed();
        t == c || (t.ends_with(c) && t[..t.len() - c.len()].ends_with('/'))
    }
    pub fn strip_prefix<P: AsRef<Path>>(&self, base: P) -> Result<&Path, StripPrefixError> {
        let b = base.as_ref().trimmed();
        let t = self.trimmed();
        if b.is_empty() {
            return Ok(self);
        }
        match t.strip_prefix(b) {
            Some("") => Ok(Path::new("")),
            Some(r) if r.starts_with('/') => Ok(Path::new(&r[1..])),
            _ => Err(StripPrefixError(())),
        }
    }
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.inner.split('/').filter(|c| !c.is_empty() && *c != ".")
    }
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.components()
    }
    pub fn exists(&self) -> bool {
        crate::fs::metadata(self).is_ok()
    }
    pub fn is_file(&self) -> bool {
        crate::fs::metadata(self).is_ok_and(|m| m.is_file())
    }
    pub fn is_dir(&self) -> bool {
        crate::fs::metadata(self).is_ok_and(|m| m.is_dir())
    }
    pub fn metadata(&self) -> crate::io::Result<crate::fs::Metadata> {
        crate::fs::metadata(self)
    }
    pub fn read_dir(&self) -> crate::io::Result<crate::fs::ReadDir> {
        crate::fs::read_dir(self)
    }
    pub fn canonicalize(&self) -> crate::io::Result<PathBuf> {
        Ok(self.to_path_buf())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripPrefixError(());

impl PathBuf {
    pub fn new() -> PathBuf {
        PathBuf::default()
    }
    pub fn as_path(&self) -> &Path {
        Path::new(&self.inner)
    }
    pub fn push<P: AsRef<Path>>(&mut self, p: P) {
        let p = p.as_ref().as_str();
        if p.starts_with('/') {
            self.inner = p.into();
            return;
        }
        if !self.inner.is_empty() && !self.inner.ends_with('/') {
            self.inner.push('/');
        }
        self.inner.push_str(p);
    }
    pub fn pop(&mut self) -> bool {
        match self.as_path().parent().map(|p| p.as_str().len()) {
            Some(n) => {
                self.inner.truncate(n);
                true
            }
            None => false,
        }
    }
    pub fn set_extension<S: AsRef<str>>(&mut self, ext: S) -> bool {
        let Some(stem) = self.as_path().file_stem().map(|s| s.len()) else { return false };
        let name_at = self.as_path().trimmed().len() - self.as_path().file_name().unwrap().len();
        self.inner.truncate(name_at + stem);
        let e = ext.as_ref();
        if !e.is_empty() {
            self.inner.push('.');
            self.inner.push_str(e);
        }
        true
    }
    pub fn set_file_name<S: AsRef<str>>(&mut self, name: S) {
        if self.as_path().file_name().is_some() {
            self.pop();
        }
        self.push(name.as_ref());
    }
    pub fn into_os_string(self) -> String {
        self.inner
    }
    pub fn into_boxed_path(self) -> alloc::boxed::Box<Path> {
        let b: alloc::boxed::Box<str> = self.inner.into_boxed_str();
        // SAFETY: Path is a transparent wrapper around str.
        unsafe { alloc::boxed::Box::from_raw(alloc::boxed::Box::into_raw(b) as *mut Path) }
    }
}

impl Deref for PathBuf {
    type Target = Path;
    fn deref(&self) -> &Path {
        self.as_path()
    }
}

impl Borrow<Path> for PathBuf {
    fn borrow(&self) -> &Path {
        self.as_path()
    }
}

impl ToOwned for Path {
    type Owned = PathBuf;
    fn to_owned(&self) -> PathBuf {
        self.to_path_buf()
    }
}

impl AsRef<Path> for Path {
    fn as_ref(&self) -> &Path {
        self
    }
}
impl AsRef<Path> for PathBuf {
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}
impl AsRef<Path> for str {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}
impl AsRef<Path> for String {
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}
impl AsRef<Path> for Cow<'_, str> {
    fn as_ref(&self) -> &Path {
        let s: &str = self;
        Path::new(s)
    }
}
impl AsRef<str> for Path {
    fn as_ref(&self) -> &str {
        &self.inner
    }
}
impl AsRef<str> for PathBuf {
    fn as_ref(&self) -> &str {
        &self.inner
    }
}

impl From<&str> for PathBuf {
    fn from(s: &str) -> PathBuf {
        PathBuf { inner: s.into() }
    }
}
impl From<String> for PathBuf {
    fn from(s: String) -> PathBuf {
        PathBuf { inner: s }
    }
}
impl From<&String> for PathBuf {
    fn from(s: &String) -> PathBuf {
        PathBuf { inner: s.clone() }
    }
}
impl From<&Path> for PathBuf {
    fn from(p: &Path) -> PathBuf {
        p.to_path_buf()
    }
}
impl<'a> From<&'a Path> for Cow<'a, Path> {
    fn from(p: &'a Path) -> Cow<'a, Path> {
        Cow::Borrowed(p)
    }
}
impl core::str::FromStr for PathBuf {
    type Err = core::convert::Infallible;
    fn from_str(s: &str) -> Result<PathBuf, Self::Err> {
        Ok(PathBuf::from(s))
    }
}

impl<P: AsRef<Path>> FromIterator<P> for PathBuf {
    fn from_iter<I: IntoIterator<Item = P>>(it: I) -> PathBuf {
        let mut b = PathBuf::new();
        for p in it {
            b.push(p);
        }
        b
    }
}

impl PartialEq<Path> for PathBuf {
    fn eq(&self, o: &Path) -> bool {
        self.as_path() == o
    }
}
impl PartialEq<PathBuf> for Path {
    fn eq(&self, o: &PathBuf) -> bool {
        self == o.as_path()
    }
}
impl PartialEq<&Path> for PathBuf {
    fn eq(&self, o: &&Path) -> bool {
        self.as_path() == *o
    }
}

impl fmt::Debug for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}
impl fmt::Debug for PathBuf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

pub struct Display<'a>(&'a Path);
impl fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.inner)
    }
}

/// The Mac path for a '/' path: relative paths get a leading ':',
/// ".." becomes an extra ':'.
pub fn to_mac(p: &Path) -> String {
    let s = p.as_str();
    let mut out = String::new();
    let abs = s.starts_with('/');
    if !abs {
        out.push(':');
    }
    let mut first = true;
    for c in s.split('/').filter(|c| !c.is_empty() && *c != ".") {
        if c == ".." {
            out.push(':');
            continue;
        }
        if !first || (!abs && !out.ends_with(':')) {
            out.push(':');
        }
        out.push_str(c);
        first = false;
    }
    if abs && !out.contains(':') {
        out.push(':'); // a volume name alone: "Disk:"
    }
    out
}
