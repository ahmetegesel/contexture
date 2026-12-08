//! The one recovery for a poisoned process lock. The guarded state is process scratch that dies
//! with the process, so a panic that poisoned it left no contract bytes half written, and
//! recovering the state is not a panic. This is the standard's recorded departure from the
//! lock-poison advice (STANDARD R2.5), kept in one helper rather than open coded at each static.

use std::sync::{Mutex, MutexGuard};

/// A process lock's guard, a poisoned lock's state recovered.
pub(crate) fn held<T: ?Sized>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
