//! Start the game: the part of baseline's app::run that a player's
//! start needs (no test options, no setup screen). The game files are
//! in the application's folder; settings and saves go in "Saves".
use baseline::{cpu, drivers, gus, hle, machine};
use machine::Machine;
use shared::config::Config;
use std::path::PathBuf;

pub const GAME_DIR: &str = ".";
/// If this file is in the folder: test mode, for comparing with the
/// desktop build. The DOS clock starts where the desktop's headless
/// runs start it, and every frame's hash goes to "jazz frames" (the
/// format of --frame-hashes).
pub const TEST_FILE: &str = "jazz test";
pub const FRAMES_FILE: &str = "jazz frames";

pub fn test_mode() -> bool {
    std::path::Path::new(TEST_FILE).exists()
}
pub const SAVE_DIR: &str = "Saves";

/// The game's settings: jazz.cfg in Saves, with what the Mac needs.
pub fn config() -> Config {
    let save = PathBuf::from(SAVE_DIR);
    let _ = std::fs::create_dir_all(&save);
    let mut cfg = Config::load(&save);
    cfg.preload = false; // would read every game file into memory
    if cfg.card != "none" {
        cfg.card = "sb16".into(); // the Sound Manager plays the SB output
    }
    cfg
}

pub fn boot(cfg: &Config) -> Result<Box<Machine>, String> {
    let game = PathBuf::from(GAME_DIR);
    let save = PathBuf::from(SAVE_DIR);
    let exe = game.join("JAZZ.EXE");
    if !exe.exists() {
        return Err("JAZZ.EXE is not in this folder. Put this program in your Jazz Jackrabbit folder (Holiday Hare v1.3).".into());
    }
    let _ = cfg.write_sound_setup(&game, &save);
    let mut m = Box::new(Machine {
        cpu: cpu::Cpu::new(),
        hw: machine::Hw::new(),
        hle: hle::Hle::new(game.clone(), save.clone()),
        exited: None,
        slices: 0,
        skipped: 0,
        last_clean: false,
        irqs: 0,
        noskip: false,
        probe_hits: 0,
        last_probe_t: 0,
        probe_stop: false,
        deadline: u64::MAX,
        on_probe: None,
        pump: None,
        next_pump: 0,
        pump_frame: 0,
        pump_ns: 4_000_000,
        feeder: None,
        next_input: u64::MAX,
        quit: false,
        port: None,
        trap: None,
        watch: None,
        exts: Vec::new(),
        evlog: None,
        profile: None,
    });
    if cfg.card == "gus" {
        m.hw.gus = Some(gus::Gus::new());
        m.hw.sb.base = 0x2F0;
    }
    m.hw.sb.dsp_version = (4, 5);
    jazz_game::configure(&mut m, cfg);
    m.hle.start_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if test_mode() {
        m.hle.start_unix = 811_000_000; // as baseline's headless runs
        m.hw.vga.frame_log = Some(Vec::new());
        println!("test mode");
    }
    let args = cfg.start_args().unwrap_or_default();
    if !args.is_empty() {
        println!("start: {args}");
    }
    hle::setup(&mut m, &exe, &args).map_err(|e| format!("setup failed: {e}"))?;
    let fits = m.hle.build.map_or(true, |b| b.ported());
    if !fits {
        return Err("This JAZZ.EXE is not v1.3 (Holiday Hare); the Mac build runs v1.3 only.".into());
    }
    if m.hle.seg_bases.len() > 10 {
        for f in [drivers::MLPR, drivers::card_file(&cfg.card)] {
            if let Some(img) = drivers::image(f, &cfg.card) {
                m.hle.vfiles.insert(f.to_string(), img);
            }
        }
    }
    if m.hle.seg_bases.len() > 3 {
        m.cpu.probe = m.hle.seg_bases[3] + 0x329d;
        m.cpu.probe_armed = true;
    }
    m.each_ext(|e, m| e.on_start(m));
    // make the picture only for the frames the window shows
    m.hw.vga.lazy = true;
    m.trap = Some(jazz_game::port::trap);
    jazz_game::port::install(&mut m);
    Ok(m)
}
