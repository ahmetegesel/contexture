//! The core's own reference owners: the names whose address check the loop answers in process,
//! with the reserved and builtin name lists the engine shares. Pure: no storage, file,
//! environment, clock, process, or program.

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
pub const STATIC: &[&[u8]] = &[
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

/// The shipped builtin modules, the run module among them: its filters are the binary's, though
/// it carries no verb.
pub const BUILTINS: &[&[u8]] = &[b"unit", b"run", b"lane", b"rhythm", b"store"];

/// The builtin modules that answer a get verb.
const BUILTINS_WITH_GET: &[&[u8]] = &[b"unit", b"store"];

/// What a core owner name answers as a reference's owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOwnerClass {
    /// The owner is a builtin with a get verb: unit and store, its existence read in process.
    HasGet,
    /// The owner is installed with no get verb: lane, rhythm, and run.
    NoGetVerb,
    /// The name is reserved and is no builtin owner: a static word or a unit verb.
    NoSuchOwner,
}

/// A shipped builtin module's name.
pub fn is_builtin(name: &[u8]) -> bool {
    BUILTINS.contains(&name)
}

/// One of the unit module's verbs.
pub fn is_unit_verb(name: &[u8]) -> bool {
    UNIT_VERBS.contains(&name)
}

/// A name of the engine's reserved set: the static words and the unit module's verbs.
pub fn is_reserved(name: &[u8]) -> bool {
    STATIC.contains(&name) || is_unit_verb(name)
}

/// The reserved set's names, each once, the static words then the unit verbs.
pub fn reserved_names() -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = Vec::with_capacity(STATIC.len() + UNIT_VERBS.len());
    for n in STATIC.iter().chain(UNIT_VERBS) {
        if !v.iter().any(|x| x == n) {
            v.push(n.to_vec());
        }
    }
    v
}

/// The core's own reference owner class for a name, or `None` when the name is no core owner and
/// its owner walk starts the handed ctx binary: a builtin with a get verb has one, another builtin
/// has none, and any other reserved name is no installed owner.
pub fn core_owner(owner: &[u8]) -> Option<CoreOwnerClass> {
    if is_builtin(owner) {
        return Some(if BUILTINS_WITH_GET.contains(&owner) {
            CoreOwnerClass::HasGet
        } else {
            CoreOwnerClass::NoGetVerb
        });
    }
    if is_reserved(owner) {
        return Some(CoreOwnerClass::NoSuchOwner);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        core_owner, is_builtin, is_reserved, reserved_names, CoreOwnerClass, BUILTINS, STATIC,
        UNIT_VERBS,
    };

    #[test]
    fn the_core_owner_table_pins_builtin_and_reserved_names() {
        for name in [b"unit".as_slice(), b"store"] {
            assert_eq!(core_owner(name), Some(CoreOwnerClass::HasGet), "{name:?}");
        }
        for name in [b"lane".as_slice(), b"rhythm", b"run"] {
            assert_eq!(
                core_owner(name),
                Some(CoreOwnerClass::NoGetVerb),
                "{name:?}"
            );
        }
        for name in [
            b"audit".as_slice(),
            b"begin",
            b"board",
            b"bootstrap",
            b"close",
            b"get",
            b"compose",
            b"extension",
            b"package",
            b"search",
            b"config",
            b"query",
            b"drop",
            b"help",
        ] {
            assert_eq!(
                core_owner(name),
                Some(CoreOwnerClass::NoSuchOwner),
                "{name:?}"
            );
        }
        for name in STATIC.iter().chain(UNIT_VERBS) {
            if BUILTINS.contains(name) {
                assert!(is_builtin(name));
                assert!(matches!(
                    core_owner(name),
                    Some(CoreOwnerClass::HasGet | CoreOwnerClass::NoGetVerb)
                ));
            } else {
                assert!(is_reserved(name));
                assert_eq!(core_owner(name), Some(CoreOwnerClass::NoSuchOwner));
            }
        }
        let names = reserved_names();
        assert_eq!(
            names.len(),
            names.iter().collect::<std::collections::HashSet<_>>().len()
        );
        assert_eq!(names.iter().filter(|n| *n == b"refresh").count(), 1);
        assert!(is_reserved(b"task") && !is_reserved(b"docs") && !is_reserved(b"unit"));
    }

    #[test]
    fn non_core_owners_are_left_to_the_extension_path() {
        for name in [
            b"docs".as_slice(),
            b"ast-doc-graph",
            b"ideas",
            b"file",
            b"memos",
            b"unknown",
        ] {
            assert_eq!(core_owner(name), None, "{name:?}");
        }
    }
}
