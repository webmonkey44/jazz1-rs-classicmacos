//! One thread. spawn runs the closure at once and keeps its result for
//! join; sleep waits on Microseconds and gives time to other programs.
use crate::time::{Duration, Instant};
use alloc::boxed::Box;
use core::cell::{Cell, UnsafeCell};

unsafe extern "C" {
    /// One round of the event loop for other programs (macstd_glue.c).
    fn macstd_yield();
}

pub fn sleep(d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end {
        unsafe { macstd_yield() };
    }
}

pub fn yield_now() {
    unsafe { macstd_yield() };
}

pub struct JoinHandle<T> {
    v: Option<T>,
}

impl<T> JoinHandle<T> {
    pub fn join(mut self) -> Result<T, Box<dyn core::any::Any + Send>> {
        Ok(self.v.take().unwrap())
    }
    pub fn is_finished(&self) -> bool {
        true
    }
}

pub fn spawn<F: FnOnce() -> T, T>(f: F) -> JoinHandle<T> {
    JoinHandle { v: Some(f()) }
}

pub struct Builder;
impl Builder {
    pub fn new() -> Builder {
        Builder
    }
    pub fn name(self, _n: alloc::string::String) -> Builder {
        self
    }
    pub fn stack_size(self, _n: usize) -> Builder {
        self
    }
    pub fn spawn<F: FnOnce() -> T, T>(self, f: F) -> crate::io::Result<JoinHandle<T>> {
        Ok(spawn(f))
    }
}

pub fn available_parallelism() -> crate::io::Result<core::num::NonZeroUsize> {
    Ok(core::num::NonZeroUsize::new(1).unwrap())
}

/// thread_local! values: made on first use.
pub struct LocalKey<T: 'static> {
    init: fn() -> T,
    v: UnsafeCell<Option<T>>,
    busy: Cell<bool>,
}

unsafe impl<T> Sync for LocalKey<T> {}

impl<T: 'static> LocalKey<T> {
    #[doc(hidden)]
    pub const fn new(init: fn() -> T) -> LocalKey<T> {
        LocalKey { init, v: UnsafeCell::new(None), busy: Cell::new(false) }
    }
    pub fn with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R {
        unsafe {
            if (*self.v.get()).is_none() {
                if self.busy.replace(true) {
                    panic!("thread_local initialised from itself");
                }
                let v = (self.init)();
                *self.v.get() = Some(v);
            }
            f((*self.v.get()).as_ref().unwrap())
        }
    }
    pub fn try_with<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> Result<R, AccessError> {
        Ok(self.with(f))
    }
}

impl<T: 'static> LocalKey<core::cell::Cell<T>> {
    pub fn get(&'static self) -> T
    where
        T: Copy,
    {
        self.with(|c| c.get())
    }
    pub fn set(&'static self, v: T) {
        self.with(|c| c.set(v))
    }
}

impl<T: 'static> LocalKey<core::cell::RefCell<T>> {
    pub fn with_borrow<F: FnOnce(&T) -> R, R>(&'static self, f: F) -> R {
        self.with(|c| f(&c.borrow()))
    }
    pub fn with_borrow_mut<F: FnOnce(&mut T) -> R, R>(&'static self, f: F) -> R {
        self.with(|c| f(&mut c.borrow_mut()))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AccessError;
