//! The started shell's signal registry: the cells of the calls it has in flight, drained under
//! the registry's hold before the process exits on a hangup, interrupt, or termination. The
//! library arms nothing for itself.

use std::sync::{Arc, Mutex, Once};

use super::held::{self, HeldState};

static REGISTRY: Mutex<Vec<Arc<Mutex<HeldState>>>> = Mutex::new(Vec::new());
static ARMED: Once = Once::new();

/// One shell call's registration: the cell stands in the registry until this is dropped.
pub(crate) struct Registration {
    cell: Arc<Mutex<HeldState>>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        let mut registry = match REGISTRY.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        registry.retain(|cell| !Arc::ptr_eq(cell, &self.cell));
    }
}

/// Registers a call's guard cell for the shell's signal handler.
pub(crate) fn register(cell: Arc<Mutex<HeldState>>) -> Registration {
    let mut registry = match REGISTRY.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    registry.push(Arc::clone(&cell));
    Registration { cell }
}

/// The started shell's arm hook, called once at store_data.
pub(crate) fn arm_hook() {
    ARMED.call_once(|| crate::sys::on_signals(shell_on_signal));
}

/// Runs `f` while holding the registry's guard, handing it a drain closure that settles every
/// registered posix guard cell under that hold and answers whether one stood.
fn with_registry<T>(f: impl FnOnce(&mut dyn FnMut() -> bool) -> T) -> T {
    let registry = match REGISTRY.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let mut drain = || {
        let any = !registry.is_empty();
        for cell in registry.iter() {
            held::settle_cell(cell);
        }
        any
    };
    f(&mut drain)
}

impl super::call::Call<'_> {
    /// Runs `f` while holding the started shell's registry guard, handing it a drain closure that
    /// settles every registered posix guard cell under that hold and answers whether one stood.
    pub(crate) fn with_signal_registry<T>(f: impl FnOnce(&mut dyn FnMut() -> bool) -> T) -> T {
        with_registry(f)
    }
}

fn shell_on_signal(code: i32) -> ! {
    with_registry(|drain| {
        drain();
        crate::sys::exit_now(code)
    })
}

#[cfg(all(test, unix))]
impl super::call::Call<'_> {
    pub(crate) fn signal_registry_is_held() -> bool {
        REGISTRY.try_lock().is_err()
    }
}
