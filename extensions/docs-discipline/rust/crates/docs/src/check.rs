//! `ctx docs check <repo>...`: the coverage, freshness and dead-sources check over a
//! status-prefixed delta on stdin. The wrapper decodes the delta, names the control-character
//! paths it left out, reads the shebang list and the dead-glob universe, and runs the engine.

use std::ffi::OsString;
use std::io::Read;

use docs_core::check::{self, Spec};
use docs_core::delta;
use docs_core::wire;

use crate::env;
use crate::select;

const USAGE: &[&str] = &[
    "Usage: git diff --name-status | ctx docs check <repo>...",
    "help: ctx docs help check",
];

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("check");
    if argv.is_empty() {
        for line in USAGE {
            raw(line);
        }
        return 1;
    }
    let args = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let required = match env::require("check") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    let items = match select::select(&verb_name, &state, false, &args) {
        Ok(items) => items,
        Err(rc) => return rc,
    };
    let corpus_root = match corpus_root(&verb_name, &state) {
        Ok(root) => root,
        Err(rc) => return rc,
    };
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        return env::refuse_line(
            &verb_name,
            2,
            "cannot read the delta on stdin (ERR_STORAGE_READ)",
        );
    }
    let delta = delta::decode(&input, b"");
    if !delta.unread.is_empty() {
        unread_notice("[CHECK NOTICE]", &delta.unread);
    }
    let shebangs = delta::shebangs(state.doorway.root(), &delta);
    let universe = delta::universe(state.doorway.root(), &delta);
    let report = check::run(&Spec {
        docs: &items,
        delta: &delta,
        shebangs: &shebangs,
        universe: universe.as_ref(),
        corpus_root: &corpus_root,
        logical_rides: true,
        root: state.doorway.root(),
        notice_label: "[CHECK NOTICE]",
    });
    env::out(&report.stdout);
    if !report.stderr.is_empty() {
        write_err(&report.stderr);
    }
    report.rc
}

/// The declared corpus root through the private doorway's `root` answer (the driver's place, a
/// folder or none); an empty answer is the absolute sentinel no workspace path matches.
fn corpus_root(verb_name: &str, state: &env::Env) -> Result<Vec<u8>, i32> {
    let answer = match state.doorway.call(&[b"root"], b"") {
        Ok(answer) => answer,
        Err(refusal) => return Err(env::refuse(verb_name, &refusal)),
    };
    let root = wire::json_field(&answer, "root").unwrap_or_default();
    Ok(delta::corpus_root_or_sentinel(Some(&root)))
}

/// The shell's `docs_delta_unread` line.
pub fn unread_notice(label: &str, unread: &[Vec<u8>]) {
    let mut line = Vec::new();
    line.extend_from_slice(label.as_bytes());
    line.extend_from_slice(
        format!(
            " {} delta path(s) hold a control character (a tab, a newline) that a status line cannot carry; the check does not read them: ",
            unread.len()
        )
        .as_bytes(),
    );
    for (i, path) in unread.iter().enumerate() {
        if i > 0 {
            line.extend_from_slice(b", ");
        }
        line.extend_from_slice(path);
    }
    line.push(b'\n');
    write_err(&line);
}

fn raw(line: &str) {
    write_err(format!("{line}\n").as_bytes());
}

fn write_err(bytes: &[u8]) {
    use std::io::Write;
    let _ = std::io::stderr().write_all(bytes);
}
