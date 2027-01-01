//! Files through the File Manager (FSSpec calls: System 7 and Carbon).
//! Only data forks. New files get type TEXT (creator ttxt) when their
//! name looks like text, else BINA.
use crate::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write};
use crate::path::{Path, PathBuf, to_mac};
use alloc::string::String;
use alloc::vec::Vec;
use macos_sys as mac;

const FNF_ERR: i16 = -43;
const DUP_FN_ERR: i16 = -48;

/// FSSpec: vRefNum (2 bytes), parID (4), name (Str63). macos-sys has it
/// as 70 opaque bytes.
#[derive(Clone, Copy)]
#[repr(C, align(2))]
struct Spec([u8; 70]);

impl Spec {
    fn vref(&self) -> i16 {
        i16::from_be_bytes([self.0[0], self.0[1]])
    }
    fn parid(&self) -> i32 {
        i32::from_be_bytes([self.0[2], self.0[3], self.0[4], self.0[5]])
    }
    fn name_ptr(&mut self) -> *mut u8 {
        self.0[6..].as_mut_ptr()
    }
    fn ptr(&mut self) -> mac::FSSpecPtr {
        self as *mut Spec as mac::FSSpecPtr
    }
}

fn pstring(s: &str) -> io::Result<[u8; 256]> {
    let b = s.as_bytes();
    if b.len() > 255 {
        return Err(Error::new(ErrorKind::InvalidInput, "path too long"));
    }
    let mut p = [0u8; 256];
    p[0] = b.len() as u8;
    p[1..=b.len()].copy_from_slice(b);
    Ok(p)
}

fn check(e: i16) -> io::Result<()> {
    if e == 0 { Ok(()) } else { Err(Error::from_oserr(e)) }
}

/// The FSSpec for a path, and whether the file or folder exists.
fn spec(p: &Path) -> io::Result<(Spec, bool)> {
    let name = pstring(&to_mac(p))?;
    let mut s = Spec([0; 70]);
    let e = unsafe { mac::FSMakeFSSpec(0, 0, name.as_ptr() as mac::ConstStringPtr, s.ptr()) };
    match e {
        0 => Ok((s, true)),
        FNF_ERR => Ok((s, false)),
        e => Err(Error::from_oserr(e)),
    }
}

/// Catalog information for an existing item.
fn catinfo(s: &mut Spec) -> io::Result<mac::CInfoPBRec> {
    let mut pb: mac::CInfoPBRec = unsafe { core::mem::zeroed() };
    unsafe {
        pb.hFileInfo.ioNamePtr = s.name_ptr() as mac::StringPtr;
        pb.hFileInfo.ioVRefNum = s.vref();
        pb.hFileInfo.ioDirID = s.parid();
        pb.hFileInfo.ioFDirIndex = 0;
        check(mac::PBGetCatInfoSync(&mut pb))?;
    }
    Ok(pb)
}

fn is_dir_attrib(pb: &mac::CInfoPBRec) -> bool {
    unsafe { pb.hFileInfo.ioFlAttrib as u8 & 0x10 != 0 }
}

fn text_name(p: &Path) -> bool {
    let n = p.file_name().unwrap_or("").to_ascii_lowercase();
    ["txt", "cfg", "ini", "log", "md", "csv", "rhai", "lh"].iter().any(|e| n.ends_with(&alloc::format!(".{e}"))) || n.ends_with(" log")
}

fn create(p: &Path, s: &mut Spec) -> io::Result<()> {
    let (t, c) = if text_name(p) { (b"TEXT", b"ttxt") } else { (b"BINA", b"????") };
    let e = unsafe { mac::FSpCreate(s.ptr(), mac::ostype(c), mac::ostype(t), -1) };
    if e == DUP_FN_ERR { Ok(()) } else { check(e) }
}

pub struct File {
    refnum: i16,
}

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }
    pub fn read(&mut self, v: bool) -> &mut Self {
        self.read = v;
        self
    }
    pub fn write(&mut self, v: bool) -> &mut Self {
        self.write = v;
        self
    }
    pub fn append(&mut self, v: bool) -> &mut Self {
        self.append = v;
        self
    }
    pub fn truncate(&mut self, v: bool) -> &mut Self {
        self.truncate = v;
        self
    }
    pub fn create(&mut self, v: bool) -> &mut Self {
        self.create = v;
        self
    }
    pub fn create_new(&mut self, v: bool) -> &mut Self {
        self.create_new = v;
        self
    }
    pub fn open<P: AsRef<Path>>(&self, p: P) -> io::Result<File> {
        let p = p.as_ref();
        let (mut s, exists) = spec(p)?;
        let writing = self.write || self.append;
        if exists && self.create_new {
            return Err(ErrorKind::AlreadyExists.into());
        }
        if !exists {
            if writing && (self.create || self.create_new) {
                create(p, &mut s)?;
            } else {
                return Err(Error::from_oserr(FNF_ERR));
            }
        }
        // fsRdPerm 1, fsWrPerm 2, fsRdWrPerm 3
        let perm: i8 = match (self.read, writing) {
            (_, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        };
        let mut refnum: i16 = 0;
        check(unsafe { mac::FSpOpenDF(s.ptr(), perm, &mut refnum) })?;
        let f = File { refnum };
        if self.truncate && writing {
            check(unsafe { mac::SetEOF(refnum, 0) })?;
        }
        if self.append {
            check(unsafe { mac::SetFPos(refnum, 2, 0) })?; // fsFromLEOF
        }
        Ok(f)
    }
}

impl File {
    pub fn open<P: AsRef<Path>>(p: P) -> io::Result<File> {
        OpenOptions::new().read(true).open(p)
    }
    pub fn create<P: AsRef<Path>>(p: P) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(p)
    }
    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }
    pub fn metadata(&self) -> io::Result<Metadata> {
        let mut eof: i32 = 0;
        check(unsafe { mac::GetEOF(self.refnum, &mut eof) })?;
        Ok(Metadata { len: eof as u64, dir: false })
    }
    pub fn set_len(&self, n: u64) -> io::Result<()> {
        check(unsafe { mac::SetEOF(self.refnum, n as i32) })
    }
    /// Write the volume's caches to disk, so the data lives through a
    /// crash or a power cut.
    pub fn sync_all(&self) -> io::Result<()> {
        let mut v: i16 = 0;
        unsafe {
            check(mac::GetVRefNum(self.refnum, &mut v))?;
            check(mac::FlushVol(core::ptr::null(), v))
        }
    }
    pub fn sync_data(&self) -> io::Result<()> {
        self.sync_all()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe {
            mac::FSClose(self.refnum);
        }
    }
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n: i32 = buf.len() as i32;
        let e = unsafe { mac::FSRead(self.refnum, &mut n, buf.as_mut_ptr() as *mut _) };
        match e {
            0 | -39 => Ok(n as usize), // eofErr: a short read
            e => Err(Error::from_oserr(e)),
        }
    }
}

impl Read for &File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut n: i32 = buf.len() as i32;
        let e = unsafe { mac::FSRead(self.refnum, &mut n, buf.as_mut_ptr() as *mut _) };
        match e {
            0 | -39 => Ok(n as usize),
            e => Err(Error::from_oserr(e)),
        }
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut n: i32 = buf.len() as i32;
        check(unsafe { mac::FSWrite(self.refnum, &mut n, buf.as_ptr() as *const _) })?;
        Ok(n as usize)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        // fsFromStart 1, fsFromLEOF 2, fsFromMark 3
        let (mode, off) = match pos {
            SeekFrom::Start(o) => (1, o as i32),
            SeekFrom::End(o) => (2, o as i32),
            SeekFrom::Current(o) => (3, o as i32),
        };
        // Past the end: grow the file first, as on other systems.
        if mode == 1 {
            let mut eof: i32 = 0;
            check(unsafe { mac::GetEOF(self.refnum, &mut eof) })?;
            if off > eof {
                check(unsafe { mac::SetEOF(self.refnum, off) })?;
            }
        }
        check(unsafe { mac::SetFPos(self.refnum, mode, off) })?;
        let mut at: i32 = 0;
        check(unsafe { mac::GetFPos(self.refnum, &mut at) })?;
        Ok(at as u64)
    }
}

#[derive(Clone, Debug)]
pub struct Metadata {
    len: u64,
    dir: bool,
}

impl Metadata {
    pub fn len(&self) -> u64 {
        self.len
    }
    pub fn is_dir(&self) -> bool {
        self.dir
    }
    pub fn is_file(&self) -> bool {
        !self.dir
    }
    pub fn file_type(&self) -> FileType {
        FileType { dir: self.dir }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileType {
    dir: bool,
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        self.dir
    }
    pub fn is_file(&self) -> bool {
        !self.dir
    }
    pub fn is_symlink(&self) -> bool {
        false
    }
}

pub fn metadata<P: AsRef<Path>>(p: P) -> io::Result<Metadata> {
    let (mut s, exists) = spec(p.as_ref())?;
    if !exists {
        return Err(Error::from_oserr(FNF_ERR));
    }
    let pb = catinfo(&mut s)?;
    let dir = is_dir_attrib(&pb);
    let len = if dir { 0 } else { unsafe { pb.hFileInfo.ioFlLgLen as u32 as u64 } };
    Ok(Metadata { len, dir })
}

pub fn read<P: AsRef<Path>>(p: P) -> io::Result<Vec<u8>> {
    let mut f = File::open(p)?;
    let n = f.metadata()?.len() as usize;
    let mut v = alloc::vec![0u8; n];
    f.read_exact(&mut v)?;
    Ok(v)
}

pub fn read_to_string<P: AsRef<Path>>(p: P) -> io::Result<String> {
    let v = read(p)?;
    String::from_utf8(v).map_err(|_| Error::new(ErrorKind::InvalidData, "not UTF-8"))
}

pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(p: P, data: C) -> io::Result<()> {
    File::create(p)?.write_all(data.as_ref())
}

pub fn remove_file<P: AsRef<Path>>(p: P) -> io::Result<()> {
    let (mut s, exists) = spec(p.as_ref())?;
    if !exists {
        return Err(Error::from_oserr(FNF_ERR));
    }
    check(unsafe { mac::FSpDelete(s.ptr()) })
}

pub fn remove_dir<P: AsRef<Path>>(p: P) -> io::Result<()> {
    remove_file(p)
}

/// Rename within one folder (the game only renames a temporary file
/// next to its target). Moving between folders is not done.
pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    if from.parent() != to.parent() {
        return Err(Error::new(ErrorKind::Unsupported, "rename across folders"));
    }
    let (mut s, exists) = spec(from)?;
    if !exists {
        return Err(Error::from_oserr(FNF_ERR));
    }
    if to.exists() {
        remove_file(to)?;
    }
    let name = pstring(to.file_name().unwrap_or(""))?;
    check(unsafe { mac::FSpRename(s.ptr(), name.as_ptr() as mac::ConstStringPtr) })
}

pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
    let d = read(from)?;
    write(to, &d)?;
    Ok(d.len() as u64)
}

pub fn create_dir<P: AsRef<Path>>(p: P) -> io::Result<()> {
    let (mut s, exists) = spec(p.as_ref())?;
    if exists {
        return Err(ErrorKind::AlreadyExists.into());
    }
    let mut id: i32 = 0;
    check(unsafe { mac::FSpDirCreate(s.ptr(), -1, &mut id) })
}

pub fn create_dir_all<P: AsRef<Path>>(p: P) -> io::Result<()> {
    let p = p.as_ref();
    if p.as_str().is_empty() || p.is_dir() {
        return Ok(());
    }
    if let Some(parent) = p.parent() {
        create_dir_all(parent)?;
    }
    match create_dir(p) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        r => r,
    }
}

pub struct DirEntry {
    dir: PathBuf,
    name: String,
    is_dir: bool,
    len: u64,
}

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.dir.join(&self.name)
    }
    pub fn file_name(&self) -> String {
        self.name.clone()
    }
    pub fn metadata(&self) -> io::Result<Metadata> {
        Ok(Metadata { len: self.len, dir: self.is_dir })
    }
    pub fn file_type(&self) -> io::Result<FileType> {
        Ok(FileType { dir: self.is_dir })
    }
}

pub struct ReadDir {
    entries: alloc::vec::IntoIter<DirEntry>,
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;
    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        self.entries.next().map(Ok)
    }
}

/// All entries of a folder, read at once by index.
pub fn read_dir<P: AsRef<Path>>(p: P) -> io::Result<ReadDir> {
    let p = p.as_ref();
    let (mut s, exists) = spec(p)?;
    if !exists {
        return Err(Error::from_oserr(FNF_ERR));
    }
    let pb = catinfo(&mut s)?;
    if !is_dir_attrib(&pb) {
        return Err(Error::new(ErrorKind::InvalidInput, "not a folder"));
    }
    let dir_id = unsafe { pb.dirInfo.ioDrDirID };
    let mut out = Vec::new();
    let mut name = [0u8; 256];
    for i in 1..=i16::MAX {
        let mut q: mac::CInfoPBRec = unsafe { core::mem::zeroed() };
        let e = unsafe {
            q.hFileInfo.ioNamePtr = name.as_mut_ptr() as mac::StringPtr;
            q.hFileInfo.ioVRefNum = s.vref();
            q.hFileInfo.ioDirID = dir_id;
            q.hFileInfo.ioFDirIndex = i;
            mac::PBGetCatInfoSync(&mut q)
        };
        if e != 0 {
            break; // fnfErr after the last entry
        }
        let n = &name[1..=name[0] as usize];
        let is_dir = is_dir_attrib(&q);
        out.push(DirEntry {
            dir: p.to_path_buf(),
            name: String::from_utf8_lossy(n).into_owned(),
            is_dir,
            len: if is_dir { 0 } else { unsafe { q.hFileInfo.ioFlLgLen as u32 as u64 } },
        });
    }
    Ok(ReadDir { entries: out.into_iter() })
}
