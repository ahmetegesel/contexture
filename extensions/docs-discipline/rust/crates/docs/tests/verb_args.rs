//! The verb wrappers' argument grammar at the program's edge: the usage lines the shell
//! printed whole, a single-dash word read as a positional repo, and the shell's validation
//! order (the type and mode before the repo). None of these refusals needs a drawer.
#![cfg(test)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn module_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("verb-args/docs");
    fs::create_dir_all(&dir).expect("module folder");
    dir
}

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_docs"))
        .args(args)
        .env("CTX_MODULE", "docs")
        .env("CTX_MODULE_DIR", module_dir())
        .env_remove("CTX_BIN")
        .env_remove("CTX_ROOT")
        .env_remove("DOCS_WORKSPACE_ROOT")
        .env_remove("CTX_SEARCH_FANOUT")
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(1),
    )
}

#[test]
fn the_query_usage_lines_read_whole_with_no_label() {
    let (stdout, stderr, rc) = run(&["query"]);
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "Usage: ctx docs query <repo> <slug> | --file <path> | --rules | --pitfalls | --index\nhelp: ctx docs help query\n"
    );
    assert_eq!(rc, 1);

    let (_, stderr, rc) = run(&["query", "--entry", "x"]);
    assert_eq!(
        stderr,
        "Usage: ctx docs query <repo> <slug> --entry <block>/<key>\n"
    );
    assert_eq!(rc, 1);
}

#[test]
fn a_single_dash_word_is_a_positional_repo_not_an_option() {
    let (stdout, stderr, rc) = run(&["query", "-x"]);
    assert_eq!(stdout, "");
    assert_eq!(stderr, "ctx docs query: no such repo: -x\n");
    assert_eq!(rc, 1);
}

#[test]
fn a_double_dash_word_stays_an_unknown_option() {
    let (_, stderr, rc) = run(&["query", "--x"]);
    assert_eq!(stderr, "ctx docs query: unknown option: --x\n");
    assert_eq!(rc, 1);
}

#[test]
fn search_refuses_the_type_and_mode_before_the_repo() {
    let (_, stderr, rc) = run(&["search", "q", "--repo=bad repo", "--type=bogus"]);
    assert!(
        stderr.starts_with("ctx docs search: unknown type 'bogus' (rule, responsibility, contract, pitfall, caveat, entry, doc) (ERR_INVALID_ARGUMENT)\n"),
        "{stderr}"
    );
    assert_eq!(rc, 1);
}
