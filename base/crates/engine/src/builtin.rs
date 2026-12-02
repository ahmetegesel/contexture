//! The five builtin modules as the binary carries them: each module's manifest, its public verb
//! table with the verb's leading header block byte for byte, and its private programs. Help,
//! listing, the reserved set, and dispatch read this table, so a builtin answers with no scripts
//! in the drawer. A verb whose implementation is native runs in process; every other verb runs
//! its script, as the shell engine did.

use std::ffi::OsString;

use crate::discovery::{parse_manifest, Manifest};

/// A native verb implementation: the workspace root and the verb's arguments after its name.
pub type Run = fn(&[u8], &[Vec<u8>]) -> i32;

/// A native private program: the entry's own name and its arguments.
pub type ProgramRun = fn(&OsString, &[OsString]) -> i32;

pub struct Verb {
    pub name: &'static [u8],
    /// The script's leading header block, exactly the bytes help reads: shebang, blank lines,
    /// and comment lines before the first code line.
    pub head: &'static [u8],
    /// The in-process implementation, when one exists.
    pub native: Option<Run>,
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

macro_rules! vnat {
    ($m:literal, $n:literal, $f:path) => {
        Verb {
            name: $n.as_bytes(),
            head: include_bytes!(concat!("builtin_data/", $m, "/", $n)),
            native: Some($f),
        }
    };
}

const UNIT: Module = Module {
    name: b"unit",
    manifest: include_bytes!("builtin_data/unit/module"),
    verbs: &[
        vnat!("unit", "audit", crate::unit_verbs::audit::run),
        vnat!("unit", "board", crate::unit_verbs::board::run),
        vnat!("unit", "bootstrap", crate::unit_verbs::bootstrap::run),
        vnat!("unit", "close", crate::unit_verbs::close::run),
        vnat!("unit", "diagnose", crate::unit_verbs::diagnose::run),
        vnat!("unit", "entry", crate::unit_verbs::entry::run),
        vnat!("unit", "finding", crate::unit_verbs::finding::run),
        vnat!("unit", "get", crate::unit_verbs::get::run),
        vnat!("unit", "list", crate::unit_verbs::list::run),
        vnat!("unit", "load", crate::unit_verbs::load::run),
        vnat!("unit", "migrate", crate::unit_verbs::migrate::run),
        vnat!("unit", "objective", crate::unit_verbs::objective::run),
        vnat!("unit", "record", crate::unit_verbs::record::run),
        vnat!("unit", "refresh", crate::unit_verbs::refresh::run),
        vnat!("unit", "refs", crate::unit_verbs::refs::run),
        vnat!("unit", "refs-to", crate::unit_verbs::refs_to::run),
        vnat!("unit", "reopen", crate::unit_verbs::reopen::run),
        vnat!("unit", "search", crate::unit_verbs::search::run),
        vnat!("unit", "stamp", crate::unit_verbs::stamp::run),
        vnat!("unit", "task", crate::unit_verbs::task::run),
        vnat!("unit", "transfer", crate::unit_verbs::transfer::run),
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
        vnat!("lane", "create", crate::lane_verbs::create::run),
        vnat!("lane", "record", crate::lane_verbs::record::run),
        vnat!("lane", "report", crate::lane_verbs::report::run),
        vnat!("lane", "show", crate::lane_verbs::show::run),
    ],
    programs: &[],
};

const RHYTHM: Module = Module {
    name: b"rhythm",
    manifest: include_bytes!("builtin_data/rhythm/module"),
    verbs: &[
        vnat!("rhythm", "current", crate::rhythm_verbs::current::run),
        vnat!("rhythm", "list", crate::rhythm_verbs::list::run),
        vnat!("rhythm", "show", crate::rhythm_verbs::show::run),
    ],
    programs: &[],
};

const STORE: Module = Module {
    name: b"store",
    manifest: include_bytes!("builtin_data/store/module"),
    verbs: &[
        vnat!("store", "check", crate::store_verbs::check::run),
        vnat!("store", "config", crate::store_verbs::config::run),
        vnat!("store", "delete", crate::store_verbs::records::delete),
        vnat!("store", "get", crate::store_verbs::records::get),
        vnat!("store", "list", crate::store_verbs::records::list),
        vnat!("store", "put", crate::store_verbs::records::put),
        vnat!("store", "search", crate::store_verbs::search::run),
        vnat!("store", "set", crate::store_verbs::records::set),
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
    UNIT.verb(name).is_some()
}

/// A private program by name, whichever module carries it.
pub fn program(name: &[u8]) -> Option<&'static Program> {
    MODULES.iter().find_map(|m| m.program(name))
}

#[cfg(test)]
mod tests {
    use super::{Module, Program, Verb};

    fn planted(_root: &[u8], _args: &[Vec<u8>]) -> i32 {
        7
    }

    static PLANT: Module = Module {
        name: b"plant",
        manifest: b"# summary: a planted module\n",
        verbs: &[Verb {
            name: b"native",
            head: b"#!/bin/sh\n# summary: runs in process\n",
            native: Some(planted),
        }],
        programs: &[Program {
            name: b"data",
            native: None,
        }],
    };

    #[test]
    fn a_native_verb_runs_in_process_and_every_builtin_table_reads() {
        assert_eq!(super::modules().len(), 4);
        assert!(super::module(b"unit")
            .is_some_and(|m| m.verb(b"get").is_some() && m.verb(b"nosuch").is_none()));
        assert!(super::unit_verb(b"get") && !super::unit_verb(b"data"));
        assert_eq!(
            (PLANT.verb(b"native").and_then(|v| v.native)).map(|f| f(b"/root", &[])),
            Some(7)
        );
        assert_eq!(
            PLANT
                .verb(b"native")
                .map(|v| crate::discovery::field(v.head, b"summary")),
            Some(b"runs in process".to_vec())
        );
        assert!(PLANT.manifest().is_some());
    }
}
