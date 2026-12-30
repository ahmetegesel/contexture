//! Direct data reader value proofs: the answer function, the --list and --retained listings, the
//! workspace walk from a passed working folder, malformed and undeclared refusals, the present
//! shell's closed-output line and exit code, and the compatibility call wrapper's equal bytes.

#![cfg(test)]

use std::cell::RefCell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_storage::posix::Answer;
use ctx_storage::store_data::{answer, call, list, present, retained};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "store-data-answers-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules")).expect("test setup");
    root
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn slash_bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().replace('\\', "/").into_bytes()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn data(root: &Path, ns: &str, text: &str) {
    let dir = root.join(".contexture/modules").join(ns);
    std::fs::create_dir_all(&dir).expect("test setup");
    std::fs::write(dir.join("data"), text).expect("test setup");
}

fn ext_data(root: &Path, ns: &str, text: &str) {
    let dir = root.join(".contexture/extensions/modules").join(ns);
    std::fs::create_dir_all(&dir).expect("test setup");
    std::fs::write(dir.join("data"), text).expect("test setup");
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn answer_answers_a_namespace_from_the_workspace_value_with_exact_lines() {
    let root = scratch("namespace");
    data(&root, "minimal", "key: <a>/<b>\n");
    let ws = bytes(&root);
    let got = answer(Some(&ws), b"", &[b"minimal"]);
    assert_eq!(got.rc, 0);
    assert!(got.stderr.is_empty());
    let file = append(&ws, b"/.contexture/modules/minimal/data");
    assert_eq!(
        s(&got.stdout),
        format!(
            "minimal\nminimal\n\n<a>/<b>\n{}\n\n\n\nkey\nline\n",
            s(&file)
        )
    );
    let by_list = call(&ws, &[b"minimal"]);
    assert_eq!(
        (by_list.0, by_list.1, by_list.2),
        (got.rc, got.stdout, got.stderr)
    );

    let root_again = scratch("namespace-fields");
    data(
        &root_again,
        "legacy",
        "root: new-root\nfallback_root: old-root\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    let ws2 = bytes(&root_again);
    let plain = answer(Some(&ws2), b"", &[b"legacy"]);
    assert_eq!(plain.rc, 0);
    assert!(plain.stderr.is_empty());
    let lines: Vec<String> = s(&plain.stdout).split('\n').map(str::to_string).collect();
    assert_eq!(&lines[..4], &["legacy", "new-root", ".md", "<u>/<path...>"]);
    let with_fallback = answer(Some(&ws2), b"", &[b"legacy", b"--with-fallback"]);
    assert_eq!(with_fallback.rc, 0);
    assert!(with_fallback.stderr.is_empty());
    let fallback_lines: Vec<String> = s(&with_fallback.stdout)
        .split('\n')
        .map(str::to_string)
        .collect();
    assert_eq!(fallback_lines[10], "old-root");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&root_again);
}

#[test]
fn list_answers_sorted_namespace_root_and_fallback_rows_and_call_matches_it() {
    let root = scratch("list");
    data(
        &root,
        "docs",
        "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n",
    );
    data(&root, "minimal", "key: <a>/<b>\n");
    data(
        &root,
        "legacy",
        "root: new-root\nfallback_root: old-root\nsuffix: .md\nkey: <u>/<path...>\n",
    );
    ext_data(&root, "alpha", "root: .contexture/alpha-root\nkey: <a>\n");
    let ws = bytes(&root);
    let got = list(&ws);
    assert_eq!(got.rc, 0, "{}", s(&got.stderr));
    assert!(got.stderr.is_empty());
    assert_eq!(
        s(&got.stdout),
        "alpha\t.contexture/alpha-root\ndocs\tdocs\nlegacy\tnew-root\told-root\nminimal\tminimal\n"
    );
    let direct = answer(Some(&ws), b"", &[b"--list"]);
    assert_eq!(
        (direct.rc, direct.stdout, direct.stderr),
        (got.rc, got.stdout.clone(), got.stderr.clone())
    );
    let by_call = call(&ws, &[b"--list"]);
    assert_eq!(
        (by_call.0, by_call.1, by_call.2),
        (got.rc, got.stdout, got.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn retained_answers_namespace_package_and_module_rows_and_warns_when_shadowed() {
    let root = scratch("retained");
    let state = root.join(".contexture/extensions/.state");
    let kept = state.join("retained/old");
    std::fs::create_dir_all(&kept).expect("test setup");
    std::fs::write(kept.join("data"), "key: <a>\n").expect("test setup");
    std::fs::write(
        kept.join("origin"),
        "package pkg\nversion 1.0.0\nmodule old orig\n",
    )
    .expect("test setup");
    let ws = bytes(&root);
    let got = retained(&ws);
    assert_eq!(got.rc, 0, "{}", s(&got.stderr));
    assert!(got.stderr.is_empty());
    assert_eq!(s(&got.stdout), "old\tpkg\torig\n");
    let direct = answer(Some(&ws), b"", &[b"--retained"]);
    assert_eq!(
        (direct.rc, direct.stdout, direct.stderr),
        (got.rc, got.stdout.clone(), got.stderr.clone())
    );
    let by_call = call(&ws, &[b"--retained"]);
    assert_eq!(
        (by_call.0, by_call.1, by_call.2),
        (got.rc, got.stdout, got.stderr)
    );

    data(&root, "old", "key: <a>\n");
    let shadowed = retained(&ws);
    assert_eq!(shadowed.rc, 1);
    assert!(shadowed.stdout.is_empty());
    assert_eq!(
        s(&shadowed.stderr),
        "store-data: the kept data of namespace 'old' is shadowed by a module of that name, so it is left out\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn malformed_undeclared_and_unreadable_refusals_keep_their_exact_bytes() {
    let root = scratch("refusals");
    data(&root, "bad", "namespace: bad\nkey: <a>\n");
    let ws = bytes(&root);
    let bad = answer(Some(&ws), b"", &[b"bad"]);
    assert_eq!(bad.rc, 1);
    assert!(bad.stdout.is_empty());
    assert_eq!(
        s(&bad.stderr),
        "store-data: unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line\n"
    );
    let listing = list(&ws);
    assert_eq!(listing.rc, 1);
    assert!(listing.stdout.is_empty());
    assert_eq!(
        s(&listing.stderr),
        "store-data: namespace 'bad': unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line\n"
    );
    let malformed_ns = answer(Some(&ws), b"", &[b"Bad!"]);
    assert_eq!(malformed_ns.rc, 1);
    assert!(malformed_ns.stdout.is_empty());
    assert_eq!(
        s(&malformed_ns.stderr),
        "store-data: malformed namespace 'Bad!'\n"
    );
    let undeclared = answer(Some(&ws), b"", &[b"nosuch"]);
    assert_eq!(undeclared.rc, 3);
    assert!(undeclared.stdout.is_empty());
    assert_eq!(
        s(&undeclared.stderr),
        "store-data: namespace 'nosuch' is declared by no module data file\n"
    );
    let unexpected = answer(Some(&ws), b"", &[b"bad", b"extra"]);
    assert_eq!(unexpected.rc, 1);
    assert!(unexpected.stdout.is_empty());
    assert_eq!(
        s(&unexpected.stderr),
        "store-data: unexpected argument 'extra' (store-data <namespace> [--with-fallback] [--with-fields] [--with-unsearched], store-data --list, or store-data --retained)\n"
    );

    let empty = scratch("no-drawer");
    std::fs::remove_dir_all(empty.join(".contexture")).expect("test setup");
    let no_drawer = answer(Some(&bytes(&empty)), b"", &[b"bad"]);
    assert_eq!(no_drawer.rc, 2);
    assert!(no_drawer.stdout.is_empty());
    assert_eq!(
        s(&no_drawer.stderr),
        "store-data: no module drawer at the workspace root\n"
    );

    let bad_folder_root = scratch("bad-folder");
    data(&bad_folder_root, "Bad!", "key: <a>\n");
    let bad_folder = list(&bytes(&bad_folder_root));
    assert_eq!(bad_folder.rc, 1);
    assert!(bad_folder.stdout.is_empty());
    assert_eq!(
        s(&bad_folder.stderr),
        "store-data: the module folder 'Bad!' names no namespace: a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit\n"
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&empty);
    let _ = std::fs::remove_dir_all(&bad_folder_root);
}

#[test]
fn workspace_walk_uses_the_passed_working_folder_when_no_workspace_is_given() {
    let root = scratch("walk");
    data(&root, "m", "key: <a>\n");
    let nested = root.join("a/b");
    std::fs::create_dir_all(&nested).expect("test setup");
    let ws = slash_bytes(&root);
    let explicit = answer(Some(&ws), b"", &[b"m"]);
    let walked = answer(None, &slash_bytes(&nested), &[b"m"]);
    assert_eq!(walked.rc, 0);
    assert!(walked.stderr.is_empty());
    assert_eq!(
        (walked.rc, walked.stdout, walked.stderr),
        (explicit.rc, explicit.stdout, explicit.stderr)
    );
    let _ = std::fs::remove_dir_all(&root);
}

struct SharedWriter(Rc<RefCell<Vec<u8>>>);

impl Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct RefusingWriter;

impl Write for RefusingWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("refused"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::Error::other("refused"))
    }
}

#[test]
fn present_refuses_a_closed_output_with_its_exact_line_and_keeps_streams_otherwise() {
    let out = Rc::new(RefCell::new(Vec::new()));
    let mut err = Vec::new();
    let rc = present(
        Answer {
            rc: 1,
            stdout: b"row\n".to_vec(),
            stderr: b"store-data: warning\n".to_vec(),
        },
        Ok(Box::new(SharedWriter(Rc::clone(&out)))),
        &mut err,
    );
    assert_eq!(rc, 1);
    assert_eq!(*out.borrow(), b"row\n");
    assert_eq!(err, b"store-data: warning\n");

    let mut err = Vec::new();
    let rc = present(
        Answer {
            rc: 0,
            stdout: b"row\n".to_vec(),
            stderr: Vec::new(),
        },
        Ok(Box::new(RefusingWriter)),
        &mut err,
    );
    assert_eq!(rc, 2);
    assert_eq!(err, b"store-data: the answer cannot be written\n");

    let mut err = Vec::new();
    let rc = present(
        Answer {
            rc: 0,
            stdout: b"row\n".to_vec(),
            stderr: b"store-data: warning\n".to_vec(),
        },
        Err(io::Error::other("closed")),
        &mut err,
    );
    assert_eq!(rc, 2);
    assert_eq!(
        err,
        b"store-data: warning\nstore-data: the answer cannot be written\n"
    );

    let mut err = Vec::new();
    let rc = present(
        Answer {
            rc: 3,
            stdout: Vec::new(),
            stderr: b"store-data: namespace 'nosuch' is declared by no module data file\n".to_vec(),
        },
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed")),
        &mut err,
    );
    assert_eq!(rc, 3);
    assert_eq!(
        err,
        b"store-data: namespace 'nosuch' is declared by no module data file\n"
    );
    let mut err = Vec::new();
    let rc = present(
        Answer {
            rc: 0,
            stdout: Vec::new(),
            stderr: Vec::new(),
        },
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed")),
        &mut err,
    );
    assert_eq!(rc, 0);
    assert!(err.is_empty());
}

const STORE_DATA: &str = include_str!("../src/store_data.rs");

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

#[test]
fn value_functions_read_no_environment_and_the_shell_holds_the_edge_reads() {
    let prod = production(STORE_DATA);
    let at_answer = prod.find("pub fn answer").expect("answer");
    let at_main = prod.find("pub fn main").expect("main");
    let value = &prod[at_answer..at_main];
    for forbidden in [
        "env_bytes",
        "std::env",
        "process::exit",
        "std::io::stdin",
        "shell_pwd",
        "stdout_writer",
    ] {
        assert!(!value.contains(forbidden), "value API names {forbidden}");
    }
    let shell = &prod[at_main..];
    assert!(shell.contains("env_bytes(\"CTX_STORE_WORKSPACE\")"));
    assert!(shell.contains("shell_pwd()"));
    assert!(shell.contains("present("));
}
