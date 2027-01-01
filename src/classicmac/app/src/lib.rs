//! Jazz Jackrabbit for Classic Mac OS: the Rust game (jazz_game) with a
//! Toolbox front end in place of SDL2. main.c calls rust_main.
#![no_std]
#![feature(prelude_import)]
#[prelude_import]
#[allow(unused_imports)]
use std::prelude::rust_2024::*;
#[macro_use]
extern crate std;

mod boot;
mod front;
mod sound;

unsafe extern "C" {
    /// prof.c: the sampling profiler (no-ops unless JAZZ_MAC_PROFILE)
    fn prof_start();
    fn prof_stop();
    fn prof_dump();
}

use macos_sys::*;

/// Show a message and wait for a click or key.
unsafe fn alert(text: &str) {
    println!("{text}");
    std::log::flush();
    let mut r: Rect = core::mem::zeroed();
    SetRect(&mut r, 60, 80, 460, 200);
    let w = NewWindow(core::ptr::null_mut(), &r, pstr!(b"Jazz Jackrabbit").as_ptr(), 1, dBoxProc as i16, -1isize as WindowPtr, 0, 0);
    SetPortWindowPort(w);
    let mut line = [0u8; 256];
    let mut y = 20;
    for chunk in text.as_bytes().chunks(60) {
        line[0] = chunk.len() as u8;
        line[1..=chunk.len()].copy_from_slice(chunk);
        MoveTo(10, y);
        DrawString(line.as_ptr());
        y += 14;
    }
    let mut ev: EventRecord = core::mem::zeroed();
    loop {
        if WaitNextEvent(everyEvent as i16, &mut ev, 10, core::ptr::null_mut()) != 0
            && (ev.what as i32 == mouseDown as i32 || ev.what as i32 == keyDown as i32)
        {
            break;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_main() -> i32 {
    unsafe {
        let cfg = boot::config();
        let mut m = match boot::boot(&cfg) {
            Ok(m) => m,
            Err(e) => {
                alert(&e);
                return 1;
            }
        };
        let mut front = match front::Front::new() {
            Ok(f) => f,
            Err(e) => {
                alert(e);
                return 1;
            }
        };
        println!("Jazz Jackrabbit started");
        if let Err(e) = std::log::try_flush() {
            alert(&format!("Cannot write the log: {e:?}"));
        }
        let mut sound = sound::Sound::new();
        prof_start();
        HideCursor();
        let fp: *mut front::Front = &mut front;
        let sp: *mut sound::Sound = &mut sound;
        m.pump = Some(Box::new(move |m| (*fp).pump(m, &mut *sp)));
        let r = loop {
            if m.quit || m.exited.is_some() || (*fp).quit {
                break Ok(());
            }
            let t = m.hw.now + 2_000_000;
            if let Err(e) = m.run_until(t) {
                break if m.quit || (*fp).quit { Ok(()) } else { Err(e) };
            }
        };
        m.pump = None;
        prof_stop();
        prof_dump();
        ShowCursor();
        println!("game ended at {:.1} s: exited {:?}, quit {}, front quit {}, result {:?}",
            m.hw.now as f64 / 1e9, m.exited, m.quit, (*fp).quit, r);
        if let Err(e) = r {
            alert(&format!("The game stopped: {e}"));
        } else if let Some(code) = m.exited {
            if code != 0 {
                alert(&format!("The game ended with code {code} at {:.1} s.", m.hw.now as f64 / 1e9));
            }
        }
        std::log::flush();
    }
    0
}
