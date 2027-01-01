//! The Mac front end: a colour window with the game's 320x200 picture
//! (2x when the screen has room), keys from the keyboard map, events,
//! and pacing to the Microseconds clock. Sound: see sound.rs.
use crate::sound::Sound;
use baseline::machine::Machine;
use core::ptr::null_mut;
use macos_sys::*;
use std::time::{Duration, Instant};

/// log key changes and speed (game vs wall time) to "jazz log"
const TRACE: bool = false;

/// TRACE, or test mode
fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| TRACE || crate::boot::test_mode())
}

const W: i16 = 320;
const H: i16 = 200;

pub struct Front {
    win: WindowPtr,
    gw: GWorldPtr,
    scale: i16,
    pal: [u32; 256],
    keys: [u8; 16],
    /// keys seen in keyDown events since the last keyboard map
    pressed: [u8; 16],
    last_frame: u64,
    last_draw: Instant,
    last_events: Instant,
    last_keys: Instant,
    last_flush: Instant,
    pumps: u32,
    /// test mode: frame hash lines, and the frame count last saved
    frames: Vec<(u64, u64)>,
    frames_saved: u64,
    draws: u32,
    t_draw: u64,
    t_events: u64,
    looks: u32,
    trace_frame: u64,
    wall0: Instant,
    virt0: u64,
    blank: bool,
    /// the picture size last drawn
    size: (usize, usize),
    pub quit: bool,
}

/// Mac virtual key code -> PC scan code (set 1); 0x80 marks an E0
/// (extended) key. US layout; other layouts keep their key positions.
fn pc_scancode(k: u8) -> u8 {
    const T: [u8; 128] = {
        let mut t = [0u8; 128];
        let pairs: &[(usize, u8)] = &[
            (0x00, 0x1E), (0x01, 0x1F), (0x02, 0x20), (0x03, 0x21), (0x04, 0x23), (0x05, 0x22), (0x06, 0x2C),
            (0x07, 0x2D), (0x08, 0x2E), (0x09, 0x2F), (0x0B, 0x30), (0x0C, 0x10), (0x0D, 0x11), (0x0E, 0x12),
            (0x0F, 0x13), (0x10, 0x15), (0x11, 0x14), (0x12, 0x02), (0x13, 0x03), (0x14, 0x04), (0x15, 0x05),
            (0x16, 0x07), (0x17, 0x06), (0x18, 0x0D), (0x19, 0x0A), (0x1A, 0x08), (0x1B, 0x0C), (0x1C, 0x09),
            (0x1D, 0x0B), (0x1E, 0x1B), (0x1F, 0x18), (0x20, 0x16), (0x21, 0x1A), (0x22, 0x17), (0x23, 0x19),
            (0x24, 0x1C), (0x25, 0x26), (0x26, 0x24), (0x27, 0x28), (0x28, 0x25), (0x29, 0x27), (0x2A, 0x2B),
            (0x2B, 0x33), (0x2C, 0x35), (0x2D, 0x31), (0x2E, 0x32), (0x2F, 0x34), (0x30, 0x0F), (0x31, 0x39),
            (0x32, 0x29), (0x33, 0x0E), (0x34, 0x9C), (0x35, 0x01), (0x37, 0x38), (0x38, 0x2A), (0x39, 0x3A),
            (0x3A, 0x38), (0x3B, 0x1D), (0x3C, 0x36), (0x3D, 0xB8), (0x3E, 0x9D), (0x41, 0x53), (0x43, 0x37),
            (0x45, 0x4E), (0x47, 0x45), (0x4B, 0xB5), (0x4C, 0x9C), (0x4E, 0x4A), (0x52, 0x52), (0x53, 0x4F),
            (0x54, 0x50), (0x55, 0x51), (0x56, 0x4B), (0x57, 0x4C), (0x58, 0x4D), (0x59, 0x47), (0x5B, 0x48),
            (0x5C, 0x49), (0x60, 0x3F), (0x61, 0x40), (0x62, 0x41), (0x63, 0x3D), (0x64, 0x42), (0x65, 0x43),
            (0x67, 0x57), (0x6D, 0x44), (0x6F, 0x58), (0x72, 0xD2), (0x73, 0xC7), (0x74, 0xC9), (0x75, 0xD3),
            (0x76, 0x3E), (0x77, 0xCF), (0x78, 0x3C), (0x79, 0xD1), (0x7A, 0x3B), (0x7B, 0xCB), (0x7C, 0xCD),
            (0x7D, 0xD0), (0x7E, 0xC8),
        ];
        let mut i = 0;
        while i < pairs.len() {
            t[pairs[i].0] = pairs[i].1;
            i += 1;
        }
        t
    };
    T[k as usize & 127]
}

fn rgb(c: u32) -> RGBColor {
    let x = |v: u32| ((v & 0xFF) * 0x101) as u16;
    RGBColor { red: x(c >> 16), green: x(c >> 8), blue: x(c) }
}

impl Front {
    pub unsafe fn new() -> Result<Front, &'static str> {
        let mut screen: BitMap = core::mem::zeroed();
        GetQDGlobalsScreenBits(&mut screen);
        let sb = screen.bounds;
        let (sw, sh) = (sb.right - sb.left, sb.bottom - sb.top);
        let scale = if sw >= 2 * W + 16 && sh >= 2 * H + 60 { 2 } else { 1 };
        let (ww, wh) = (W * scale, H * scale);
        let mut r: Rect = core::mem::zeroed();
        let left = sb.left + (sw - ww) / 2;
        let top = (sb.top + 40).max(sb.top + (sh - wh) / 2);
        SetRect(&mut r, left, top, left + ww, top + wh);
        let win = NewCWindow(null_mut(), &r, pstr!(b"Jazz Jackrabbit").as_ptr(), 1, noGrowDocProc as i16, -1isize as WindowPtr, 1, 0);
        if win.is_null() {
            return Err("no window");
        }
        SetPortWindowPort(win);
        let mut gr: Rect = core::mem::zeroed();
        SetRect(&mut gr, 0, 0, W, H);
        let ctab = GetCTable(8);
        let mut gw: GWorldPtr = null_mut();
        if NewGWorld(&mut gw, 8, &gr, ctab, null_mut(), 0) != 0 || gw.is_null() {
            return Err("not enough memory for the picture (GWorld)");
        }
        LockPixels(GetGWorldPixMap(gw));
        let now = Instant::now();
        Ok(Front {
            win,
            gw,
            scale,
            pal: [0xFFFF_FFFF; 256],
            keys: [0; 16],
            pressed: [0; 16],
            last_frame: 0,
            last_draw: now - Duration::from_secs(1),
            last_events: now,
            last_keys: now,
            last_flush: now,
            pumps: 0,
            frames: Vec::new(),
            frames_saved: 0,
            draws: 0,
            t_draw: 0,
            t_events: 0,
            looks: 0,
            trace_frame: 0,
            wall0: now,
            virt0: 0,
            blank: true,
            size: (0, 0),
            quit: false,
        })
    }

    /// One front-end step; called by the machine as its pump.
    pub unsafe fn pump(&mut self, m: &mut Machine, sound: &mut Sound) -> bool {
        // the keyboard map is cheap; WaitNextEvent is not (it lets the
        // other programs run), so it is called less often. keyDown
        // events keep short presses in between.
        if self.last_keys.elapsed() >= Duration::from_millis(15) {
            self.last_keys = Instant::now();
            self.looks += 1;
            let t = Instant::now();
            if self.last_events.elapsed() >= Duration::from_millis(100) {
                self.last_events = Instant::now();
                self.events();
            }
            self.keyboard(m);
            self.t_events += t.elapsed().as_micros() as u64;
        }
        self.pumps += 1;
        if let Some(l) = m.hw.vga.frame_log.as_mut() {
            for (n, h) in core::mem::take(l) {
                // a frame rendered again replaces its hash (as on the desktop)
                match self.frames.last_mut() {
                    Some(last) if last.0 == n => last.1 = h,
                    _ => self.frames.push((n, h)),
                }
            }
            if m.hw.vga.frame_count >= self.frames_saved + 350 {
                self.frames_saved = m.hw.vga.frame_count;
                self.save_frames();
            }
        }
        if tracing() && m.hw.vga.frame_count >= self.trace_frame + 210 {
            self.trace_frame = m.hw.vga.frame_count;
            println!("wall {} ms, game {} ms, frames {}, pumps {}, looks {}, draws {}: draw {} ms, events {} ms",
                self.wall0.elapsed().as_millis(), m.hw.now / 1_000_000, m.hw.vga.frame_count, self.pumps, self.looks,
                self.draws, self.t_draw / 1000, self.t_events / 1000);
            std::log::flush();
            if self.trace_frame % 210 == 0 {
                unsafe extern "C" {
                    fn prof_dump();
                }
                prof_dump();
            }
        }
        if self.last_flush.elapsed() >= Duration::from_secs(3) {
            self.last_flush = Instant::now();
            std::log::flush();
        }
        // real-time pacing (slip when far behind)
        let wall = self.wall0.elapsed().as_nanos() as u64;
        if m.hw.now > self.virt0 + wall {
            let ahead = (m.hw.now - (self.virt0 + wall)).min(20_000_000);
            sound.push(m);
            std::thread::sleep(Duration::from_nanos(ahead));
        } else if self.virt0 + wall > m.hw.now + 100_000_000 {
            self.virt0 = (m.hw.now + 100_000_000).saturating_sub(wall);
        }
        sound.push(m);
        if m.hw.vga.frame_count != self.last_frame && self.last_draw.elapsed() >= Duration::from_millis(28) {
            self.last_frame = m.hw.vga.frame_count;
            self.last_draw = Instant::now();
            let t = Instant::now();
            self.draw(m);
            self.t_draw += t.elapsed().as_micros() as u64;
            self.draws += 1;
        }
        self.quit
    }

    /// Test mode: write the frame hashes so far.
    pub fn save_frames(&self) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::File::create(crate::boot::FRAMES_FILE) {
            let mut t = String::with_capacity(self.frames.len() * 24);
            for (n, h) in &self.frames {
                use core::fmt::Write;
                let _ = writeln!(t, "{} {:016x}", n, h);
            }
            let _ = f.write_all(t.as_bytes());
            let _ = f.sync_all();
        }
    }

    unsafe fn events(&mut self) {
        let mut ev: EventRecord = core::mem::zeroed();
        while WaitNextEvent(everyEvent as i16, &mut ev, 0, null_mut()) != 0 {
            match ev.what as i32 {
                x if x == mouseDown as i32 => {
                    let mut w: WindowPtr = null_mut();
                    let part = FindWindow(ev.where_, &mut w);
                    if w == self.win && part as i32 == inDrag as i32 {
                        let mut screen: BitMap = core::mem::zeroed();
                        GetQDGlobalsScreenBits(&mut screen);
                        DragWindow(w, ev.where_, &screen.bounds);
                    } else if w == self.win && part as i32 == inGoAway as i32 {
                        if TrackGoAway(w, ev.where_) != 0 {
                            self.quit = true;
                        }
                    } else if w == self.win {
                        SelectWindow(w);
                    }
                }
                x if x == keyDown as i32 => {
                    let c = (ev.message & 0xFF) as u8;
                    if ev.modifiers as i32 & cmdKey as i32 != 0 && (c == b'q' || c == b'Q') {
                        self.quit = true;
                    }
                    // a press that was over before the keyboard map was
                    // read: keep it as pressed, so the game sees it
                    let k = ((ev.message >> 8) & 0x7F) as u8;
                    self.pressed[k as usize >> 3] |= 1 << (k & 7);
                }
                x if x == updateEvt as i32 => {
                    let w = ev.message as usize as WindowPtr;
                    BeginUpdate(w);
                    if w == self.win {
                        self.blit();
                    }
                    EndUpdate(w);
                }
                _ => {}
            }
        }
    }

    /// Key changes since the last look, as PC make and break codes.
    unsafe fn keyboard(&mut self, m: &mut Machine) {
        let mut k = [0u8; 16];
        GetKeys(k.as_mut_ptr());
        // a short press: make now, break at the next look
        for i in 0..16 {
            let short = self.pressed[i] & !k[i] & !self.keys[i];
            k[i] |= short;
            self.pressed[i] = 0;
        }
        for i in 0..128u8 {
            let bit = 1u8 << (i & 7);
            let (now, was) = (k[i as usize >> 3] & bit != 0, self.keys[i as usize >> 3] & bit != 0);
            if now == was {
                continue;
            }
            let sc = pc_scancode(i);
            if sc == 0 {
                continue;
            }
            if sc & 0x80 != 0 {
                m.hw.kbd.push(0xE0);
            }
            m.hw.kbd.push(if now { sc & 0x7F } else { sc | 0x80 });
            if tracing() {
                println!("{:.2} key {i:02x} -> {sc:02x} {}", m.hw.now as f64 / 1e9, if now { "down" } else { "up" });
            }
        }
        self.keys = k;
    }

    unsafe fn draw(&mut self, m: &mut Machine) {
        // lazy VGA (boot.rs): the picture is made only for frames shown
        m.hw.vga.render_if_stale();
        let f = &m.hw.vga.front;
        let pm = GetGWorldPixMap(self.gw);
        let base = GetPixBaseAddr(pm) as *mut u8;
        let row = ((**pm).rowBytes & 0x3FFF) as usize;
        // any graphics picture that fits (gameplay is 320x199); text
        // mode (only at the very end) is not shown
        if f.text_mode || f.width > W as usize || f.height > H as usize {
            if !self.blank {
                for y in 0..H as usize {
                    core::ptr::write_bytes(base.add(y * row), 0, W as usize);
                }
                self.pal = [0xFFFF_FFFF; 256];
                self.set_palette(&[0; 256]);
                self.blank = true;
                self.size = (0, 0);
                self.blit();
            }
            return;
        }
        if (f.width, f.height) != self.size {
            // a new size: clear what the picture does not cover
            self.size = (f.width, f.height);
            for y in 0..H as usize {
                core::ptr::write_bytes(base.add(y * row), 0, W as usize);
            }
        }
        self.blank = false;
        if f.palette != self.pal {
            let p = f.palette;
            self.set_palette(&p);
        }
        for y in 0..f.height {
            core::ptr::copy_nonoverlapping(f.pixels.as_ptr().add(y * f.width), base.add(y * row), f.width);
        }
        self.blit();
    }

    unsafe fn set_palette(&mut self, p: &[u32; 256]) {
        let pm = GetGWorldPixMap(self.gw);
        let ct = (**pm).pmTable;
        let t = &mut **ct;
        let specs = core::slice::from_raw_parts_mut(t.ctTable.as_mut_ptr(), 256);
        for (i, s) in specs.iter_mut().enumerate() {
            s.value = i as i16;
            s.rgb = rgb(p[i]);
        }
        CTabChanged(ct);
        self.pal = *p;
    }

    unsafe fn blit(&mut self) {
        let mut src: Rect = core::mem::zeroed();
        SetRect(&mut src, 0, 0, W, H);
        let mut dst: Rect = core::mem::zeroed();
        SetRect(&mut dst, 0, 0, W * self.scale, H * self.scale);
        let port = GetWindowPort(self.win);
        SetPortWindowPort(self.win);
        let mut black = RGBColor { red: 0, green: 0, blue: 0 };
        let mut white = RGBColor { red: 0xFFFF, green: 0xFFFF, blue: 0xFFFF };
        RGBForeColor(&mut black);
        RGBBackColor(&mut white);
        CopyBits(
            GetPortBitMapForCopyBits(self.gw as CGrafPtr),
            GetPortBitMapForCopyBits(port),
            &src,
            &dst,
            srcCopy as i16,
            null_mut(),
        );
        QDFlushPortBuffer(port, null_mut());
    }
}
