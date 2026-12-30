//! The engine's reserved names: the static verb words and the unit module's verb table, carried
//! in the binary rather than read from the drawer's unit scripts. The lists live in the pure core
//! (ctx_core::owners), shared with the reference walk's core owner table, and this leaf carries no
//! module under it, so discovery can ask it without reaching the builtin tables.

pub use ctx_core::owners::UNIT_VERBS;

use ctx_core::owners::{is_reserved, is_unit_verb, reserved_names};

pub struct Reserved;

impl Reserved {
    pub fn load() -> Reserved {
        Reserved
    }

    /// is_reserved
    pub fn has(&self, name: &[u8]) -> bool {
        is_reserved(name)
    }

    /// One of the unit module's verbs.
    pub fn has_unit_verb(&self, name: &[u8]) -> bool {
        is_unit_verb(name)
    }

    /// The set's names, each once, the static words then the unit verbs: what the configuration
    /// edge hands the core as the binary's reserved names.
    pub fn names(&self) -> Vec<Vec<u8>> {
        reserved_names()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_names_are_the_set_each_once() {
        let r = super::Reserved::load();
        let names = r.names();
        assert_eq!(
            names.len(),
            names.iter().collect::<std::collections::HashSet<_>>().len()
        );
        for n in &names {
            assert!(r.has(n));
        }
        assert_eq!(names.iter().filter(|n| *n == b"refresh").count(), 1);
        assert!(names.iter().any(|n| n == b"run") && names.iter().any(|n| n == b"get"));
    }
}
