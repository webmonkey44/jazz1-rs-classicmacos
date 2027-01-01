//! print! and eprint! output: kept in memory and written to "jazz log"
//! in the program's folder when 4 KB have collected, at flush, and at
//! exit.
use crate::sync::Mutex;
use alloc::vec::Vec;
use core::fmt;

static BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static STARTED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

pub const LOG_FILE: &str = "jazz log";

pub fn write_bytes(b: &[u8]) {
    let full = {
        let mut v = BUF.lock().unwrap();
        v.extend_from_slice(b);
        v.len() >= 4096
    };
    if full {
        flush();
    }
}

pub fn write_str(s: &str) {
    write_bytes(s.as_bytes());
}

pub fn write_fmt(a: fmt::Arguments<'_>) {
    write_str(&alloc::fmt::format(a));
}

pub fn flush() {
    let _ = try_flush();
}

/// flush, with the error if the log could not be written
pub fn try_flush() -> crate::io::Result<()> {
    use crate::io::Write;
    let data = core::mem::take(&mut *BUF.lock().unwrap());
    if data.is_empty() {
        return Ok(());
    }
    // a new log at each start, then appended
    let first = !STARTED.swap(true, core::sync::atomic::Ordering::Relaxed);
    let mut o = crate::fs::OpenOptions::new();
    o.write(true).create(true);
    if first { o.truncate(true) } else { o.append(true) };
    let mut f = o.open(LOG_FILE)?;
    f.write_all(&data)?;
    f.sync_all()
}
