//! The plan's upkeep call, carried after its writes and before the answer: the storage's own
//! health probe, leftovers probe, or sweep over the loop's namespace, asked of the resolver
//! exactly as the store check verb asked it before the loop existed. The call's exit code and
//! bytes travel as values; nothing here prints or chooses an exit code.

use ctx_core::contract::Upkeep;

use crate::store::{Fail, Store};

/// Carry the plan's upkeep call out against the loop's own store and namespace.
///
/// # Errors
///
/// Returns [`Fail`] when the resolver is absent or the driver refuses the call, with the call's
/// own exit code and its line.
pub fn call(store: &Store, upkeep: &Upkeep) -> Result<Vec<u8>, Fail> {
    match upkeep {
        Upkeep::Health => store.health(),
        Upkeep::Leftovers => store.leftovers(),
        Upkeep::Sweep { args } => {
            let refs: Vec<&[u8]> = args.iter().map(Vec::as_slice).collect();
            store.sweep(&refs)
        }
    }
}
