//! Locks and cells for one thread. Nothing here may be touched from
//! interrupt time (Sound Manager callbacks); those use atomics only.
pub use alloc::sync::{Arc, Weak};
/// core's atomics, plus 64-bit ones: the 68k and 32-bit PowerPC have
/// none. With one thread a cell does; never use them at interrupt time.
pub mod atomic {
    pub use core::sync::atomic::*;
    use core::cell::Cell;

    macro_rules! atomic64 {
        ($name:ident, $t:ty) => {
            #[derive(Default)]
            pub struct $name(Cell<$t>);
            unsafe impl Sync for $name {}
            impl $name {
                pub const fn new(v: $t) -> Self { $name(Cell::new(v)) }
                pub fn load(&self, _o: Ordering) -> $t { self.0.get() }
                pub fn store(&self, v: $t, _o: Ordering) { self.0.set(v) }
                pub fn swap(&self, v: $t, _o: Ordering) -> $t { self.0.replace(v) }
                pub fn fetch_add(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o.wrapping_add(v)); o }
                pub fn fetch_sub(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o.wrapping_sub(v)); o }
                pub fn fetch_max(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o.max(v)); o }
                pub fn fetch_min(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o.min(v)); o }
                pub fn fetch_or(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o | v); o }
                pub fn fetch_and(&self, v: $t, _o: Ordering) -> $t { let o = self.0.get(); self.0.set(o & v); o }
                pub fn compare_exchange(&self, cur: $t, new: $t, _s: Ordering, _f: Ordering) -> Result<$t, $t> {
                    let o = self.0.get();
                    if o == cur { self.0.set(new); Ok(o) } else { Err(o) }
                }
                pub fn get_mut(&mut self) -> &mut $t { self.0.get_mut() }
                pub fn into_inner(self) -> $t { self.0.into_inner() }
            }
            impl core::fmt::Debug for $name {
                fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { core::fmt::Debug::fmt(&self.0.get(), f) }
            }
        };
    }
    atomic64!(AtomicU64, u64);
    atomic64!(AtomicI64, i64);
}
use core::cell::{Cell, UnsafeCell};
use core::fmt;
use core::ops::{Deref, DerefMut};

pub type LockResult<T> = Result<T, PoisonError<T>>;
pub type TryLockResult<T> = Result<T, PoisonError<T>>;

pub struct PoisonError<T>(T);
impl<T> PoisonError<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}
impl<T> fmt::Debug for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PoisonError")
    }
}

pub struct Mutex<T: ?Sized> {
    locked: Cell<bool>,
    v: UnsafeCell<T>,
}

// One thread: sharing is safe as long as no interrupt handler uses it.
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}

impl<T> Mutex<T> {
    pub const fn new(v: T) -> Mutex<T> {
        Mutex { locked: Cell::new(false), v: UnsafeCell::new(v) }
    }
    pub fn into_inner(self) -> LockResult<T> {
        Ok(self.v.into_inner())
    }
}

impl<T: ?Sized> Mutex<T> {
    /// A second lock while one is held would deadlock in std; here it
    /// is a bug and panics.
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        if self.locked.replace(true) {
            panic!("Mutex locked twice");
        }
        Ok(MutexGuard { m: self })
    }
    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        self.lock()
    }
    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        Ok(self.v.get_mut())
    }
}

impl<T: Default> Default for Mutex<T> {
    fn default() -> Self {
        Mutex::new(T::default())
    }
}

pub struct MutexGuard<'a, T: ?Sized> {
    m: &'a Mutex<T>,
}

impl<T: ?Sized> Deref for MutexGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.m.v.get() }
    }
}
impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.m.v.get() }
    }
}
impl<T: ?Sized> Drop for MutexGuard<'_, T> {
    fn drop(&mut self) {
        self.m.locked.set(false);
    }
}

/// RwLock as a Mutex: one thread never needs shared readers at once.
pub struct RwLock<T>(Mutex<T>);
impl<T> RwLock<T> {
    pub const fn new(v: T) -> RwLock<T> {
        RwLock(Mutex::new(v))
    }
    pub fn read(&self) -> LockResult<MutexGuard<'_, T>> {
        self.0.lock()
    }
    pub fn write(&self) -> LockResult<MutexGuard<'_, T>> {
        self.0.lock()
    }
}

pub struct OnceLock<T> {
    v: UnsafeCell<Option<T>>,
}

unsafe impl<T: Send + Sync> Sync for OnceLock<T> {}
unsafe impl<T: Send> Send for OnceLock<T> {}

impl<T> OnceLock<T> {
    pub const fn new() -> OnceLock<T> {
        OnceLock { v: UnsafeCell::new(None) }
    }
    pub fn get(&self) -> Option<&T> {
        unsafe { (*self.v.get()).as_ref() }
    }
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.v.get_mut().as_mut()
    }
    pub fn set(&self, v: T) -> Result<(), T> {
        if self.get().is_some() {
            return Err(v);
        }
        unsafe { *self.v.get() = Some(v) };
        Ok(())
    }
    pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
        if self.get().is_none() {
            let v = f();
            unsafe { *self.v.get() = Some(v) };
        }
        self.get().unwrap()
    }
    pub fn into_inner(self) -> Option<T> {
        self.v.into_inner()
    }
    pub fn take(&mut self) -> Option<T> {
        self.v.get_mut().take()
    }
}

impl<T> Default for OnceLock<T> {
    fn default() -> Self {
        OnceLock::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for OnceLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.get(), f)
    }
}

pub struct LazyLock<T, F = fn() -> T> {
    cell: OnceLock<T>,
    init: Cell<Option<F>>,
}

unsafe impl<T: Send + Sync, F: Send> Sync for LazyLock<T, F> {}

impl<T, F: FnOnce() -> T> LazyLock<T, F> {
    pub const fn new(f: F) -> LazyLock<T, F> {
        LazyLock { cell: OnceLock::new(), init: Cell::new(Some(f)) }
    }
    pub fn force(this: &LazyLock<T, F>) -> &T {
        this.cell.get_or_init(|| (this.init.take().expect("LazyLock init ran twice"))())
    }
}

impl<T, F: FnOnce() -> T> Deref for LazyLock<T, F> {
    type Target = T;
    fn deref(&self) -> &T {
        LazyLock::force(self)
    }
}

pub struct Once {
    done: Cell<bool>,
}
unsafe impl Sync for Once {}
impl Once {
    pub const fn new() -> Once {
        Once { done: Cell::new(false) }
    }
    pub fn call_once<F: FnOnce()>(&self, f: F) {
        if !self.done.replace(true) {
            f();
        }
    }
    pub fn is_completed(&self) -> bool {
        self.done.get()
    }
}

/// Channels over a shared queue. With one thread, recv on an empty
/// queue cannot wait for a sender: it returns an error.
pub mod mpsc {
    use super::{Arc, Mutex};
    use alloc::collections::VecDeque;
    use core::fmt;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RecvError;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TryRecvError {
        Empty,
        Disconnected,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RecvTimeoutError {
        Timeout,
        Disconnected,
    }
    pub struct SendError<T>(pub T);
    impl<T> fmt::Debug for SendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("SendError")
        }
    }

    struct Shared<T> {
        q: Mutex<VecDeque<T>>,
    }

    pub struct Sender<T>(Arc<Shared<T>>);
    pub struct Receiver<T>(Arc<Shared<T>>);
    pub type SyncSender<T> = Sender<T>;

    impl<T> Clone for Sender<T> {
        fn clone(&self) -> Self {
            Sender(self.0.clone())
        }
    }

    pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
        let s = Arc::new(Shared { q: Mutex::new(VecDeque::new()) });
        (Sender(s.clone()), Receiver(s))
    }

    pub fn sync_channel<T>(_bound: usize) -> (Sender<T>, Receiver<T>) {
        channel()
    }

    impl<T> Sender<T> {
        pub fn send(&self, v: T) -> Result<(), SendError<T>> {
            self.0.q.lock().unwrap().push_back(v);
            Ok(())
        }
        pub fn try_send(&self, v: T) -> Result<(), SendError<T>> {
            self.send(v)
        }
    }

    impl<T> Receiver<T> {
        pub fn try_recv(&self) -> Result<T, TryRecvError> {
            self.0.q.lock().unwrap().pop_front().ok_or(TryRecvError::Empty)
        }
        pub fn recv(&self) -> Result<T, RecvError> {
            self.try_recv().map_err(|_| RecvError)
        }
        pub fn recv_timeout(&self, _d: core::time::Duration) -> Result<T, RecvTimeoutError> {
            self.try_recv().map_err(|_| RecvTimeoutError::Timeout)
        }
        pub fn try_iter(&self) -> TryIter<'_, T> {
            TryIter(self)
        }
    }

    /// Iterating takes what is queued now, then ends (no waiting).
    impl<T> IntoIterator for Receiver<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter(self)
        }
    }
    pub struct IntoIter<T>(Receiver<T>);
    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.0.try_recv().ok()
        }
    }
    impl<'a, T> IntoIterator for &'a Receiver<T> {
        type Item = T;
        type IntoIter = TryIter<'a, T>;
        fn into_iter(self) -> TryIter<'a, T> {
            TryIter(self)
        }
    }

    pub struct TryIter<'a, T>(&'a Receiver<T>);
    impl<T> Iterator for TryIter<'_, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.0.try_recv().ok()
        }
    }
}
