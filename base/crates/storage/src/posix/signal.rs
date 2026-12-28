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

fn shell_on_signal(code: i32) -> ! {
    let registry = match REGISTRY.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    for cell in registry.iter() {
        held::settle_cell(cell);
    }
    crate::sys::exit_now(code)
}
