//! The started shell's arm hook: delegates to the one process registry that installs the shell's
//! signal handler once and drains every hold under its guard before the process exits. The
//! library arms nothing for itself.

/// The started shell's arm hook, called once at store_data.
pub(crate) fn arm_hook() {
    crate::registry::arm_shell_handler();
}
