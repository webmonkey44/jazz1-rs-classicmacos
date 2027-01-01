//! jazz: Jazz Jackrabbit 1 (v1.3) in Rust, the game as a library: the
//! desktop program (main.rs) and the Classic Mac OS application
//! (src/classicmac) both run it.
//!
//! The game routines in `port` replace the original's one by one. Until the
//! port no longer needs any original code, it runs inside the emulator
//! (`baseline`) and is shadow-verified against the original there.
#![cfg_attr(feature = "classicmac", no_std, feature(prelude_import))]
// Classic Mac OS: macstd stands in for std (see src/classicmac).
#[cfg(feature = "classicmac")]
#[prelude_import]
#[allow(unused_imports)]
use std::prelude::rust_2024::*;
#[cfg(feature = "classicmac")]
#[macro_use]
extern crate std;

pub use baseline::{alloc, cpu, debug, dlog, gus, hle, machine, ne, pc, sb};
#[cfg(feature = "sdl")]
pub use baseline::{app, frontend, frontend_term, lockstep};
pub use shared::{config, font, logic, png, setup, term, vga, wide};

pub mod extract;
#[cfg(feature = "mods")]
mod mods;
pub mod port;

use baseline::machine::{Extension, Machine};
use std::path::PathBuf;

#[cfg(feature = "mods")]
impl Extension for mods::Mods {
    fn on_start(&mut self, m: &mut Machine) {
        mods::Mods::on_start(self, m)
    }
    fn on_frame(&mut self, m: &mut Machine) {
        mods::Mods::on_frame(self, m)
    }
    fn on_level(&mut self, m: &mut Machine, world: i64, level: i64) {
        mods::Mods::on_level(self, m, world, level)
    }
}

impl Extension for port::gameplay::Gameplay {
    fn on_frame(&mut self, m: &mut Machine) {
        self.tick(m)
    }
}

impl Extension for port::jj2moves::Moves {
    fn on_frame(&mut self, m: &mut Machine) {
        self.tick(m)
    }
}

/// Game options from the settings, before the game starts.
pub fn configure(m: &mut Machine, cfg: &config::Config) {
    m.watch = Some(port::watch);
    // in this order at every logic frame: mods, then the Jazz 2 moves
    #[cfg(feature = "mods")]
    if let Some(md) = mods::Mods::load(&cfg.mods_enabled) {
        m.exts.push(Box::new(md));
    }
    if let Some(j) = port::jj2moves::Moves::new(&cfg.special_moves) {
        eprintln!("Jazz 2 special moves: {}", cfg.special_moves);
        m.exts.push(Box::new(j));
    }
    port::game::KEEP_AMMO.store(cfg.keep_ammo, std::sync::atomic::Ordering::Relaxed);
    port::game::FIX_BUGS.store(cfg.fix_bugs, std::sync::atomic::Ordering::Relaxed);
    use std::sync::atomic::Ordering::Relaxed;
    let mode = match cfg.level_mode.as_str() { "flying" => 1, "underwater" => 2, _ => 0 };
    port::game::UNLIMITED_LIVES.store(cfg.unlimited_lives, Relaxed);
    port::game::JUMP_PCT.store(cfg.jump_height, Relaxed);
    port::game::LEVEL_MODE.store(mode, Relaxed);
    port::game::SHOOT_DOWN.store(cfg.projectile_combat, Relaxed);
    port::game::LAGUNICUS_LIGHT.store(cfg.lagunicus_light, Relaxed);
    port::cheatui::CHEAT_UI.store(match cfg.cheat_entry.as_str() { "menu" => 1, "box" => 2, _ => 0 }, Relaxed);
    let regen = match cfg.health_regen.as_str() { "slow" => 1, "fast" => 2, _ => 0 };
    if let Some(g) = port::gameplay::Gameplay::new(mode, cfg.projectile_combat, cfg.unlimited_ammo, cfg.game_key4, regen, cfg.kill_heal, cfg.fix_bugs) {
        m.exts.push(Box::new(g));
    }
    for (on, what) in [
        (cfg.unlimited_lives, "unlimited lives".to_string()),
        (cfg.unlimited_ammo, "unlimited ammo".to_string()),
        (regen != 0, format!("health regeneration: {}", cfg.health_regen)),
        (cfg.kill_heal, "kill heal".to_string()),
        (cfg.lagunicus_light, "Lagunicus light (no fade below the water)".to_string()),
        (cfg.jump_height != 100, format!("jump height {}%", cfg.jump_height)),
        (mode != 0, format!("level mode: {}", cfg.level_mode)),
        (cfg.projectile_combat, "projectile combat (shoot-down, dodge on game key 4)".to_string()),
    ] {
        if on {
            eprintln!("gameplay option: {what}");
        }
    }
    port::game::ACTIVE_MARGIN.store(cfg.active_margin(), std::sync::atomic::Ordering::Relaxed);
    if cfg.active_margin() > 0 {
        eprintln!("wider active area: {} tiles each side", cfg.active_margin());
    }
    let see = match cfg.see_through.as_str() { "behind" => 1, "always" => 2, _ => 0 };
    port::game::SEE_THROUGH.store(see, std::sync::atomic::Ordering::Relaxed);
    baseline::wide::SEE_THROUGH.store(see, std::sync::atomic::Ordering::Relaxed);
    for id in &cfg.mods_enabled {
        let d = PathBuf::from("mods").join(id).join("files");
        if d.is_dir() {
            eprintln!("mod enabled: {id}");
            m.hle.overlays.push(d);
        }
    }
}

/// JAZZ_PORT_LIST: the replaced routines.
pub fn list() {
    for h in port::hooks() {
        let u = if port::UNTESTED.contains(&h.name) { " untested" } else { "" };
        println!("seg{}_{:04x} {}{u}", h.seg, h.off, h.name);
    }
}

