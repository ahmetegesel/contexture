//! The five builtin modules as the binary carries them: each module's manifest, its public verb
//! table with the verb's leading header block byte for byte, and its private programs. Help,
//! listing, the reserved set, and dispatch read this table, so a builtin answers with no scripts
//! in the drawer. A verb whose implementation is native runs in process; every other verb runs
//! its script, as the shell engine did.

use std::ffi::OsString;

use crate::discovery::{parse_manifest, Manifest};
use crate::stream::Output;

/// A native verb implementation: what the command's edge handed in, and the verb's arguments
/// after its name.
pub type Run = fn(&crate::inputs::Inputs, &[Vec<u8>], &mut Output) -> i32;

/// A native private program: the entry's own name and its arguments.
pub type ProgramRun = fn(&OsString, &[OsString]) -> i32;

pub struct Verb {
    pub name: &'static [u8],
    /// The script's leading header block, exactly the bytes help reads: shebang, blank lines,
    /// and comment lines before the first code line.
    pub head: &'static [u8],
}

pub struct Program {
    pub name: &'static [u8],
    /// The in-process implementation, when one exists; a script reached by path has none.
    pub native: Option<ProgramRun>,
}

pub struct Module {
    pub name: &'static [u8],
    manifest: &'static [u8],
    pub verbs: &'static [Verb],
    pub programs: &'static [Program],
}

impl Module {
    pub fn manifest(&self) -> Option<Manifest> {
        parse_manifest(self.manifest).ok()
    }

    pub fn summary(&self) -> Vec<u8> {
        self.manifest().map(|m| m.summary).unwrap_or_default()
    }

    pub fn verb(&self, name: &[u8]) -> Option<&'static Verb> {
        self.verbs.iter().find(|v| v.name == name)
    }

    pub fn program(&self, name: &[u8]) -> Option<&'static Program> {
        self.programs.iter().find(|p| p.name == name)
    }
}

macro_rules! v {
    ($m:literal, $n:literal) => {
        Verb {
            name: $n.as_bytes(),
            head: include_bytes!(concat!("builtin_data/", $m, "/", $n)),
        }
    };
}

const UNIT: Module = Module {
    name: b"unit",
    manifest: include_bytes!("builtin_data/unit/module"),
    verbs: &[
        v!("unit", "audit"),
        v!("unit", "begin"),
        v!("unit", "board"),
        v!("unit", "bootstrap"),
        v!("unit", "check"),
        v!("unit", "close"),
        v!("unit", "diagnose"),
        v!("unit", "entry"),
        v!("unit", "events"),
        v!("unit", "finding"),
        v!("unit", "get"),
        v!("unit", "history"),
        v!("unit", "lane"),
        v!("unit", "list"),
        v!("unit", "load"),
        v!("unit", "migrate"),
        v!("unit", "note"),
        v!("unit", "objective"),
        v!("unit", "plan"),
        v!("unit", "record"),
        v!("unit", "refers"),
        v!("unit", "refresh"),
        v!("unit", "refs"),
        v!("unit", "refs-to"),
        v!("unit", "reopen"),
        v!("unit", "scope"),
        v!("unit", "search"),
        v!("unit", "stamp"),
        v!("unit", "task"),
        v!("unit", "transfer"),
        v!("unit", "update"),
        v!("unit", "wait"),
    ],
    programs: &[Program {
        name: b"data",
        native: Some(ctx_record::main),
    }],
};

const LANE: Module = Module {
    name: b"lane",
    manifest: include_bytes!("builtin_data/lane/module"),
    verbs: &[
        v!("lane", "create"),
        v!("lane", "record"),
        v!("lane", "report"),
        v!("lane", "show"),
    ],
    programs: &[],
};

const RHYTHM: Module = Module {
    name: b"rhythm",
    manifest: include_bytes!("builtin_data/rhythm/module"),
    verbs: &[
        v!("rhythm", "current"),
        v!("rhythm", "list"),
        v!("rhythm", "remove"),
        v!("rhythm", "show"),
        v!("rhythm", "write"),
    ],
    programs: &[],
};

const STORE: Module = Module {
    name: b"store",
    manifest: include_bytes!("builtin_data/store/module"),
    verbs: &[
        v!("store", "check"),
        v!("store", "config"),
        v!("store", "delete"),
        v!("store", "get"),
        v!("store", "list"),
        v!("store", "put"),
        v!("store", "search"),
        v!("store", "set"),
    ],
    programs: &[],
};

/// The builtin module tables the binary carries; the run module has filters, never verbs.
static MODULES: &[Module] = &[UNIT, LANE, RHYTHM, STORE];

pub fn modules() -> &'static [Module] {
    MODULES
}

pub fn module(name: &[u8]) -> Option<&'static Module> {
    MODULES.iter().find(|m| m.name == name)
}

/// one of the unit module's verbs, the reserved set's source.
pub fn unit_verb(name: &[u8]) -> bool {
    crate::reserved::UNIT_VERBS.contains(&name)
}

/// A private program by name, whichever module carries it.
pub fn program(name: &[u8]) -> Option<&'static Program> {
    MODULES.iter().find_map(|m| m.program(name))
}

#[cfg(test)]
mod tests {
    use super::{Module, Program, Verb};

    static PLANT: Module = Module {
        name: b"plant",
        manifest: b"# summary: a planted module\n",
        verbs: &[Verb {
            name: b"native",
            head: b"#!/bin/sh\n# summary: runs in process\n",
        }],
        programs: &[Program {
            name: b"data",
            native: None,
        }],
    };

    #[test]
    fn every_builtin_table_reads_and_a_planted_verb_carries_its_head() {
        assert_eq!(super::modules().len(), 4);
        assert!(super::module(b"unit")
            .is_some_and(|m| m.verb(b"get").is_some() && m.verb(b"nosuch").is_none()));
        assert!(super::unit_verb(b"get") && !super::unit_verb(b"data"));
        let names: Vec<&[u8]> = super::UNIT.verbs.iter().map(|v| v.name).collect();
        assert_eq!(names, crate::reserved::UNIT_VERBS.to_vec());
        assert_eq!(
            PLANT
                .verb(b"native")
                .map(|v| crate::discovery::field(v.head, b"summary")),
            Some(b"runs in process".to_vec())
        );
        assert!(PLANT.manifest().is_some());
        assert_eq!(
            PLANT.program(b"data").map(|p| p.name),
            Some(b"data".as_slice())
        );
    }

    #[test]
    fn every_builtin_verb_has_its_native_function() {
        for m in super::modules() {
            for v in m.verbs {
                assert!(
                    crate::native::verb(m.name, v.name).is_some(),
                    "no native function for {} {}",
                    String::from_utf8_lossy(m.name),
                    String::from_utf8_lossy(v.name)
                );
            }
        }
    }
}
