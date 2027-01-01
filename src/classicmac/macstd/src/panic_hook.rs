//! Panic hooks: kept only so the game's set_hook calls build. macos-rt
//! shows the panic message in a window.
use alloc::boxed::Box;
pub type Hook = Box<dyn Fn(&core::panic::PanicInfo<'_>) + 'static>;
pub fn take_hook() -> Hook {
    Box::new(|_| {})
}
pub fn set_hook(_h: Hook) {}
