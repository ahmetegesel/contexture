//! The command line app's signal handling for the verbs the shared loop answers: a hangup, an
//! interrupt, or a termination removes the turn the loop holds (its lock folder) and ends the
//! process with 128 plus the signal, as the record engine's Work did for the old path.
//!
//! The loop registers a taken turn's path and forgets it when the turn gives it back, so this
//! handler removes exactly what a signal interrupts and nothing it does not own.

use std::sync::Once;

static TRAPS: Once = Once::new();

fn on_signal(code: i32) -> ! {
    ctx_loop::clean::clean_now();
    ctx_storage::sys::exit_now(code)
}

/// Arm the signal cleanup once for the process; a later call changes nothing.
pub fn arm() {
    TRAPS.call_once(|| {
        ctx_storage::registry::declare_app_handler();
        ctx_storage::sys::on_signals(on_signal);
    });
}
