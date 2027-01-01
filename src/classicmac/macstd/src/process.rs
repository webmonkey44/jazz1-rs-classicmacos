//! exit ends the program; there are no other processes.
use alloc::string::String;

pub fn exit(code: i32) -> ! {
    crate::log::flush();
    unsafe extern "C" {
        fn exit(code: i32) -> !;
    }
    unsafe { exit(code) }
}

pub fn abort() -> ! {
    exit(134)
}

pub fn id() -> u32 {
    1
}

pub struct Stdio;
impl Stdio {
    pub fn null() -> Stdio { Stdio }
    pub fn piped() -> Stdio { Stdio }
    pub fn inherit() -> Stdio { Stdio }
}

pub struct ExitStatus;
impl ExitStatus {
    pub fn success(&self) -> bool { false }
    pub fn code(&self) -> Option<i32> { None }
}

pub struct Output {
    pub status: ExitStatus,
    pub stdout: alloc::vec::Vec<u8>,
    pub stderr: alloc::vec::Vec<u8>,
}

pub struct ChildStdin;
impl crate::io::Write for ChildStdin {
    fn write(&mut self, b: &[u8]) -> crate::io::Result<usize> { Ok(b.len()) }
    fn flush(&mut self) -> crate::io::Result<()> { Ok(()) }
}
pub struct ChildStdout;
impl crate::io::Read for ChildStdout {
    fn read(&mut self, _b: &mut [u8]) -> crate::io::Result<usize> { Ok(0) }
}

/// Never made: Command::spawn always fails.
pub struct Child {
    pub stdin: Option<ChildStdin>,
    pub stdout: Option<ChildStdout>,
    pub stderr: Option<ChildStdout>,
}
impl Child {
    pub fn wait(&mut self) -> crate::io::Result<ExitStatus> { Err(unsupported()) }
    pub fn try_wait(&mut self) -> crate::io::Result<Option<ExitStatus>> { Err(unsupported()) }
    pub fn wait_with_output(self) -> crate::io::Result<Output> { Err(unsupported()) }
    pub fn kill(&mut self) -> crate::io::Result<()> { Err(unsupported()) }
    pub fn id(&self) -> u32 { 0 }
}
impl From<crate::fs::File> for Stdio {
    fn from(_f: crate::fs::File) -> Stdio { Stdio }
}

/// Starting programs is not possible; every call fails.
pub struct Command;
impl Command {
    pub fn new<S: AsRef<str>>(_p: S) -> Command { Command }
    pub fn arg<S: AsRef<str>>(&mut self, _a: S) -> &mut Command { self }
    pub fn args<I: IntoIterator<Item = S>, S: AsRef<str>>(&mut self, _a: I) -> &mut Command { self }
    pub fn env<K: AsRef<str>, V: AsRef<str>>(&mut self, _k: K, _v: V) -> &mut Command { self }
    pub fn current_dir<P: AsRef<crate::path::Path>>(&mut self, _d: P) -> &mut Command { self }
    pub fn stdin(&mut self, _s: Stdio) -> &mut Command { self }
    pub fn stdout(&mut self, _s: Stdio) -> &mut Command { self }
    pub fn stderr(&mut self, _s: Stdio) -> &mut Command { self }
    pub fn status(&mut self) -> crate::io::Result<ExitStatus> { Err(unsupported()) }
    pub fn output(&mut self) -> crate::io::Result<Output> { Err(unsupported()) }
    pub fn spawn(&mut self) -> crate::io::Result<Child> { Err(unsupported()) }
}

fn unsupported() -> crate::io::Error {
    crate::io::Error::new(crate::io::ErrorKind::Unsupported, String::from("no processes on Classic Mac OS"))
}
