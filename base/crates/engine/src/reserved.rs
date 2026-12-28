//! The engine's reserved names: the static verb words and the unit module's verb table, carried
//! in the binary rather than read from the drawer's unit scripts. The unit verb list is the
//! builtin table's (pinned by the test in `builtin`), and this leaf carries no module under it,
//! so discovery can ask it without reaching the builtin tables.

/// The unit module's verbs, the builtin table's names in table order.
pub const UNIT_VERBS: &[&[u8]] = &[
    b"audit",
    b"begin",
    b"board",
    b"bootstrap",
    b"check",
    b"close",
    b"diagnose",
    b"entry",
    b"events",
    b"finding",
    b"get",
    b"history",
    b"lane",
    b"list",
    b"load",
    b"migrate",
    b"note",
    b"objective",
    b"plan",
    b"record",
    b"refers",
    b"refresh",
    b"refs",
    b"refs-to",
    b"reopen",
    b"scope",
    b"search",
    b"stamp",
    b"task",
    b"transfer",
    b"update",
    b"wait",
];

/// The static verb words reserved beside the unit module's verbs.
const STATIC: &[&[u8]] = &[
    b"refresh",
    b"run",
    b"hooks",
    b"compose",
    b"extension",
    b"package",
    b"search",
    b"config",
    b"append",
    b"amend",
    b"query",
    b"flip",
    b"drop",
    b"next",
    b"resolve",
    b"help",
];

pub struct Reserved;

impl Reserved {
    pub fn load() -> Reserved {
        Reserved
    }

    /// is_reserved
    pub fn has(&self, name: &[u8]) -> bool {
        STATIC.contains(&name) || self.has_unit_verb(name)
    }

    /// One of the unit module's verbs.
    pub fn has_unit_verb(&self, name: &[u8]) -> bool {
        UNIT_VERBS.contains(&name)
    }

    /// The set's names, each once, the static words then the unit verbs: what the configuration
    /// edge hands the core as the binary's reserved names.
    pub fn names(&self) -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = Vec::with_capacity(STATIC.len() + UNIT_VERBS.len());
        for n in STATIC.iter().chain(UNIT_VERBS) {
            if !v.iter().any(|x| x == n) {
                v.push(n.to_vec());
            }
        }
        v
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
