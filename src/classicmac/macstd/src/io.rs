//! std::io: the traits, errors and buffering the game uses.
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    NotFound,
    PermissionDenied,
    AlreadyExists,
    InvalidInput,
    InvalidData,
    UnexpectedEof,
    WriteZero,
    Unsupported,
    Other,
}

#[derive(Debug)]
pub struct Error {
    kind: ErrorKind,
    msg: String,
    os: Option<i16>,
}

impl Error {
    pub fn new<M: fmt::Display>(kind: ErrorKind, msg: M) -> Error {
        Error { kind, msg: alloc::format!("{msg}"), os: None }
    }
    pub fn other<M: fmt::Display>(msg: M) -> Error {
        Error::new(ErrorKind::Other, msg)
    }
    /// From a Mac OS result code.
    pub fn from_oserr(e: i16) -> Error {
        let kind = match e {
            -43 | -35 | -120 => ErrorKind::NotFound, // fnfErr, nsvErr, dirNFErr
            -44 | -45 | -46 | -54 | -61 => ErrorKind::PermissionDenied, // locked, write-protected
            -48 => ErrorKind::AlreadyExists, // dupFNErr
            -39 => ErrorKind::UnexpectedEof, // eofErr
            -37 | -50 => ErrorKind::InvalidInput, // bdNamErr, paramErr
            _ => ErrorKind::Other,
        };
        Error { kind, msg: String::new(), os: Some(e) }
    }
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
    pub fn raw_os_error(&self) -> Option<i32> {
        self.os.map(|e| e as i32)
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Error {
        Error { kind, msg: String::new(), os: None }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.os {
            Some(e) => write!(f, "Mac OS error {e} ({:?})", self.kind),
            None if self.msg.is_empty() => write!(f, "{:?}", self.kind),
            None => f.write_str(&self.msg),
        }
    }
}

impl core::error::Error for Error {}

pub type Result<T> = core::result::Result<T, Error>;

pub trait Read {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;
    fn read_exact(&mut self, mut buf: &mut [u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.read(buf)? {
                0 => return Err(ErrorKind::UnexpectedEof.into()),
                n => buf = &mut buf[n..],
            }
        }
        Ok(())
    }
    fn read_to_end(&mut self, out: &mut Vec<u8>) -> Result<usize> {
        let start = out.len();
        let mut chunk = [0u8; 4096];
        loop {
            match self.read(&mut chunk)? {
                0 => return Ok(out.len() - start),
                n => out.extend_from_slice(&chunk[..n]),
            }
        }
    }
    fn read_to_string(&mut self, out: &mut String) -> Result<usize> {
        let mut v = Vec::new();
        let n = self.read_to_end(&mut v)?;
        out.push_str(&String::from_utf8_lossy(&v));
        Ok(n)
    }
    fn bytes(self) -> Bytes<Self>
    where
        Self: Sized,
    {
        Bytes(self)
    }
}

pub struct Bytes<R>(R);
impl<R: Read> Iterator for Bytes<R> {
    type Item = Result<u8>;
    fn next(&mut self) -> Option<Result<u8>> {
        let mut b = [0u8];
        match self.0.read(&mut b) {
            Ok(0) => None,
            Ok(_) => Some(Ok(b[0])),
            Err(e) => Some(Err(e)),
        }
    }
}

pub trait Write {
    fn write(&mut self, buf: &[u8]) -> Result<usize>;
    fn flush(&mut self) -> Result<()>;
    fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.write(buf)? {
                0 => return Err(ErrorKind::WriteZero.into()),
                n => buf = &buf[n..],
            }
        }
        Ok(())
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
        struct A<'a, W: ?Sized>(&'a mut W, Result<()>);
        impl<W: Write + ?Sized> fmt::Write for A<'_, W> {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                self.0.write_all(s.as_bytes()).map_err(|e| {
                    self.1 = Err(e);
                    fmt::Error
                })
            }
        }
        let mut a = A(self, Ok(()));
        let _ = fmt::write(&mut a, args);
        a.1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekFrom {
    Start(u64),
    End(i64),
    Current(i64),
}

pub trait Seek {
    fn seek(&mut self, pos: SeekFrom) -> Result<u64>;
    fn stream_position(&mut self) -> Result<u64> {
        self.seek(SeekFrom::Current(0))
    }
    fn rewind(&mut self) -> Result<()> {
        self.seek(SeekFrom::Start(0)).map(|_| ())
    }
}

pub trait BufRead: Read {
    fn read_line(&mut self, out: &mut String) -> Result<usize>;
}

impl<R: Read + ?Sized> Read for &mut R {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        (**self).read(buf)
    }
}

impl<W: Write + ?Sized> Write for &mut W {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        (**self).write(buf)
    }
    fn flush(&mut self) -> Result<()> {
        (**self).flush()
    }
}

impl<W: Write + ?Sized> Write for Box<W> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        (**self).write(buf)
    }
    fn flush(&mut self) -> Result<()> {
        (**self).flush()
    }
}

impl Write for Vec<u8> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        self.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Read for &[u8] {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = buf.len().min(self.len());
        buf[..n].copy_from_slice(&self[..n]);
        *self = &self[n..];
        Ok(n)
    }
}

/// Writes in 8 KB pieces: the File Manager is slow per call.
pub struct BufWriter<W: Write> {
    inner: Option<W>,
    buf: Vec<u8>,
}

impl<W: Write> BufWriter<W> {
    pub fn new(inner: W) -> BufWriter<W> {
        BufWriter::with_capacity(8192, inner)
    }
    pub fn with_capacity(n: usize, inner: W) -> BufWriter<W> {
        BufWriter { inner: Some(inner), buf: Vec::with_capacity(n) }
    }
    pub fn get_ref(&self) -> &W {
        self.inner.as_ref().unwrap()
    }
    pub fn get_mut(&mut self) -> &mut W {
        self.inner.as_mut().unwrap()
    }
    fn flush_buf(&mut self) -> Result<()> {
        if !self.buf.is_empty() {
            self.inner.as_mut().unwrap().write_all(&self.buf)?;
            self.buf.clear();
        }
        Ok(())
    }
    pub fn into_inner(mut self) -> core::result::Result<W, Error> {
        self.flush_buf()?;
        Ok(self.inner.take().unwrap())
    }
}

impl<W: Write> Write for BufWriter<W> {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        if self.buf.len() + buf.len() > self.buf.capacity() {
            self.flush_buf()?;
        }
        if buf.len() >= self.buf.capacity() {
            self.inner.as_mut().unwrap().write(buf)
        } else {
            self.buf.extend_from_slice(buf);
            Ok(buf.len())
        }
    }
    fn flush(&mut self) -> Result<()> {
        self.flush_buf()?;
        self.inner.as_mut().unwrap().flush()
    }
}

impl<W: Write> Drop for BufWriter<W> {
    fn drop(&mut self) {
        if self.inner.is_some() {
            let _ = self.flush_buf();
        }
    }
}

pub struct BufReader<R: Read> {
    inner: R,
    buf: Vec<u8>,
    pos: usize,
}

impl<R: Read> BufReader<R> {
    pub fn new(inner: R) -> BufReader<R> {
        BufReader { inner, buf: Vec::new(), pos: 0 }
    }
    fn fill(&mut self) -> Result<()> {
        if self.pos >= self.buf.len() {
            self.buf.resize(8192, 0);
            let n = self.inner.read(&mut self.buf)?;
            self.buf.truncate(n);
            self.pos = 0;
        }
        Ok(())
    }
    pub fn lines(self) -> Lines<Self> {
        Lines(self)
    }
}

impl<R: Read> Read for BufReader<R> {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        self.fill()?;
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl<R: Read> BufRead for BufReader<R> {
    fn read_line(&mut self, out: &mut String) -> Result<usize> {
        let mut line = Vec::new();
        loop {
            self.fill()?;
            if self.pos >= self.buf.len() {
                break;
            }
            let b = self.buf[self.pos];
            self.pos += 1;
            line.push(b);
            if b == b'\n' {
                break;
            }
        }
        out.push_str(&String::from_utf8_lossy(&line));
        Ok(line.len())
    }
}

pub struct Lines<B>(B);
impl<B: BufRead> Iterator for Lines<B> {
    type Item = Result<String>;
    fn next(&mut self) -> Option<Result<String>> {
        let mut s = String::new();
        match self.0.read_line(&mut s) {
            Ok(0) => None,
            Ok(_) => {
                while s.ends_with('\n') || s.ends_with('\r') {
                    s.pop();
                }
                Some(Ok(s))
            }
            Err(e) => Some(Err(e)),
        }
    }
}

/// stdout and stderr both go to the log file.
pub struct Stdout;
pub type Stderr = Stdout;

pub fn stdout() -> Stdout {
    Stdout
}
pub fn stderr() -> Stdout {
    Stdout
}

impl Stdout {
    pub fn lock(&self) -> Stdout {
        Stdout
    }
}

impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        crate::log::write_bytes(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> Result<()> {
        crate::log::flush();
        Ok(())
    }
}

/// No console input: reads see end of file.
pub struct Stdin;
pub fn stdin() -> Stdin {
    Stdin
}
impl Stdin {
    pub fn read_line(&self, _out: &mut String) -> Result<usize> {
        Ok(0)
    }
    pub fn lock(&self) -> Stdin {
        Stdin
    }
}
impl Read for Stdin {
    fn read(&mut self, _buf: &mut [u8]) -> Result<usize> {
        Ok(0)
    }
}

pub struct Cursor<T> {
    inner: T,
    pos: u64,
}
impl<T> Cursor<T> {
    pub fn new(inner: T) -> Cursor<T> {
        Cursor { inner, pos: 0 }
    }
    pub fn into_inner(self) -> T {
        self.inner
    }
    pub fn position(&self) -> u64 {
        self.pos
    }
}
impl<T: AsRef<[u8]>> Read for Cursor<T> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let d = self.inner.as_ref();
        let p = (self.pos as usize).min(d.len());
        let n = buf.len().min(d.len() - p);
        buf[..n].copy_from_slice(&d[p..p + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

pub fn empty() -> &'static [u8] {
    &[]
}

pub struct Sink;
pub fn sink() -> Sink {
    Sink
}
impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        Ok(buf.len())
    }
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
