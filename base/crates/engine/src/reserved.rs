//! The engine's reserved names: the static verb words and the unit module's verb table, carried
//! in the binary rather than read from the drawer's unit scripts. The unit verb list is the
//! builtin table's (pinned by the test in `builtin`), and this leaf carries no module under it,
//! so discovery can ask it without reaching the builtin tables.

/// The unit module's verbs, the builtin table's names in table order.
pub const UNIT_VERBS: &[&[u8]] = &[
    b"audit",
    b"board",
    b"bootstrap",
    b"close",
    b"diagnose",
    b"entry",
    b"finding",
    b"get",
    b"list",
    b"load",
    b"migrate",
    b"objective",
    b"record",
    b"refresh",
    b"refs",
    b"refs-to",
    b"reopen",
    b"search",
    b"stamp",
    b"task",
    b"transfer",
];

pub struct Reserved;

impl Reserved {
    pub fn load() -> Reserved {
        Reserved
    }

    /// is_reserved
    pub fn has(&self, name: &[u8]) -> bool {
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
        STATIC.contains(&name) || self.has_unit_verb(name)
    }

    /// One of the unit module's verbs.
    pub fn has_unit_verb(&self, name: &[u8]) -> bool {
        UNIT_VERBS.contains(&name)
    }
}
