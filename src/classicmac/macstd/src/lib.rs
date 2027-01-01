//! macstd: the part of std that the JJ1 game uses, for Classic Mac OS.
//!
//! Rust has no std for the Mac, only core and alloc. The game crates
//! name this crate `std` in the Mac build (Cargo.toml: `std = { package
//! = "macstd" }`), so their `std::` paths stay as they are.
//!
//! What differs from std:
//! - One thread. thread::spawn runs the closure at once.
//! - No environment: env::var is always unset, args is the program only.
//! - Paths are written with '/' and turned into Mac paths (':') at the
//!   File Manager. Relative paths start in the application's folder.
//! - stdout and stderr go to the file "jazz log" next to the program.
#![no_std]
#![feature(core_float_math)]

extern crate alloc;
// the heap and the panic handler
extern crate macos_rt;

pub use alloc::{borrow, boxed, fmt, format, rc, slice, str, string, vec};
pub use core::{
    any, array, cell, char, clone, cmp, convert, default, f32, f64, future, hash, hint, i8, i16, i32, i64, isize,
    iter, marker, mem, num, ops, option, pin, primitive, ptr, result, u8, u16, u32, u64, usize,
};
pub use core::{assert, assert_eq, assert_ne, debug_assert, debug_assert_eq, debug_assert_ne, matches, todo, unimplemented, unreachable, write, writeln};

pub mod collections;
pub mod env;
pub mod error;
pub mod ffi;
pub mod float;
pub mod fs;
pub mod io;
pub mod log;
pub mod panic_hook;
pub mod path;
pub mod process;
pub mod sync;
pub mod thread;
pub mod time;

pub mod panic {
    pub use crate::panic_hook::{set_hook, take_hook};
    pub use core::panic::*;
}

pub mod prelude {
    pub mod rust_2024 {
        pub use crate::ffi::OsStrExt;
        pub use crate::float::FloatMath;
        pub use alloc::borrow::ToOwned;
        pub use alloc::boxed::Box;
        pub use alloc::string::{String, ToString};
        pub use alloc::vec::Vec;
        pub use alloc::{format, vec};
        pub use core::prelude::rust_2024::*;
    }
    pub use rust_2024 as rust_2021;
}

#[macro_export]
macro_rules! print {
    ($($a:tt)*) => { $crate::log::write_fmt(format_args!($($a)*)) };
}

#[macro_export]
macro_rules! println {
    () => { $crate::log::write_str("\n") };
    ($($a:tt)*) => {{ $crate::log::write_fmt(format_args!($($a)*)); $crate::log::write_str("\n"); }};
}

#[macro_export]
macro_rules! eprint {
    ($($a:tt)*) => { $crate::print!($($a)*) };
}

#[macro_export]
macro_rules! eprintln {
    ($($a:tt)*) => { $crate::println!($($a)*) };
}

#[macro_export]
macro_rules! dbg {
    ($e:expr) => {{ let v = $e; $crate::eprintln!("[{}:{}] {:?}", file!(), line!(), &v); v }};
}

/// One thread, so a thread-local is a plain static. The value is made
/// on first use, as in std.
#[macro_export]
macro_rules! thread_local {
    () => {};
    ($(#[$m:meta])* $v:vis static $name:ident : $t:ty = const { $init:expr } ; $($rest:tt)*) => {
        $crate::thread_local!($(#[$m])* $v static $name: $t = $init; $($rest)*);
    };
    ($(#[$m:meta])* $v:vis static $name:ident : $t:ty = const $init:block ; $($rest:tt)*) => {
        $crate::thread_local!($(#[$m])* $v static $name: $t = $init; $($rest)*);
    };
    ($(#[$m:meta])* $v:vis static $name:ident : $t:ty = $init:expr ; $($rest:tt)*) => {
        $(#[$m])* $v static $name: $crate::thread::LocalKey<$t> = {
            fn __init() -> $t { $init }
            $crate::thread::LocalKey::new(__init)
        };
        $crate::thread_local!($($rest)*);
    };
    ($(#[$m:meta])* $v:vis static $name:ident : $t:ty = $init:expr) => {
        $crate::thread_local!($(#[$m])* $v static $name: $t = $init;);
    };
}
