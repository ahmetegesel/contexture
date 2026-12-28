//! `ctx docs gate [--since=<rev> | --drift | --stdin | --test-matrix]`: the close gate, the
//! corpus audit chained to the coverage and freshness check over a delta the verb builds (or
//! the caller hands in), with the drift warnings and the notices the shell gate printed.

use std::ffi::OsString;
use std::io::Read;

use docs_core::audit;
use docs_core::check::{self, Spec};
use docs_core::corpus::{self, Item};
use docs_core::delta::{self, Delta, DeltaLine};
use docs_core::wire;

use crate::env;

const USAGE: &str = "Usage: ctx docs gate [--since=<rev> | --drift | --stdin | --test-matrix]";

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("gate");
    let args = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let required = match env::require("gate") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    // the resolved commit drives the diff; the caller's spelling drives every notice, as the
    // shell kept GATE_SINCE and DOCS_SINCE_REV apart
    let mut since: Option<Vec<u8>> = None;
    let mut since_input: Option<Vec<u8>> = None;
    for arg in &args {
        if let Some(rev) = arg.strip_prefix("--since=") {
            if args.len() != 1 {
                return env::refuse_line(
                    &verb_name,
                    1,
                    "--since=<rev> takes no other argument (not --stdin, --drift, or --test-matrix)",
                );
            }
            if rev.is_empty() {
                return env::refuse_line(&verb_name, 1, "--since needs a revision (--since=<rev>)");
            }
            match delta::since(&required.root, rev.as_bytes()) {
                Ok(commit) => {
                    since = Some(commit);
                    since_input = Some(rev.as_bytes().to_vec());
                }
                Err(delta::SinceError::NoHead) => {
                    return env::refuse_line(
                        &verb_name,
                        1,
                        "--since needs the workspace to be a git repository with a commit",
                    )
                }
                Err(delta::SinceError::Unknown) => {
                    return env::refuse_line(&verb_name, 1, &format!("unknown revision: {rev}"));
                }
            }
        }
    }
    if args
        .first()
        .is_some_and(|a| a == "--test-matrix" || a == "--test-all")
    {
        return matrix(&verb_name, &required);
    }
    if args.first().is_some_and(|a| a == "-" || a == "--stdin") {
        if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            return env::refuse_line(
                &verb_name,
                1,
                "--stdin specified but standard input is a terminal (no piped input).",
            );
        }
        let (state, items, corpus_root) = match prepare(&verb_name, required) {
            Ok(parts) => parts,
            Err(rc) => return rc,
        };
        if let Err(rc) = audit_corpus(&verb_name, &state, &items) {
            return rc;
        }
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
            crate::check::unread_notice("[GATE NOTICE]", &delta.unread);
        }
        return run_check(
            &verb_name,
            &state,
            &items,
            &corpus_root,
            &delta,
            true,
            false,
        );
    }
    if args.first().is_some_and(|a| a == "--drift") {
        let (state, items, corpus_root) = match prepare(&verb_name, required) {
            Ok(parts) => parts,
            Err(rc) => return rc,
        };
        if let Err(rc) = audit_corpus(&verb_name, &state, &items) {
            return rc;
        }
        let remote = match remote_delta(state.doorway.root()) {
            Ok(delta) => delta,
            Err(rc) => return rc,
        };
        if !remote.unread.is_empty() {
            crate::check::unread_notice("[GATE NOTICE]", &remote.unread);
        }
        if remote.deletes() {
            write_err(
                b"[GATE NOTICE] --drift skips the dead glob test: the incoming tree is not listed, so a glob source that claimed a deleted path is not judged\n",
            );
        }
        return run_check(
            &verb_name,
            &state,
            &items,
            &corpus_root,
            &remote,
            false,
            true,
        );
    }
    if !args.is_empty() {
        let arg = &args[0];
        if arg.starts_with("--since=") {
            // reached only with one argument; the resolution above already returned on error
        } else {
            write_err(format!("ctx docs gate: unknown argument: {arg}\n").as_bytes());
            write_err(format!("{USAGE}\n").as_bytes());
            write_err(b"help: ctx docs help gate\n");
            return 1;
        }
    }
    let (state, items, corpus_root) = match prepare(&verb_name, required) {
        Ok(parts) => parts,
        Err(rc) => return rc,
    };
    if let Err(rc) = audit_corpus(&verb_name, &state, &items) {
        return rc;
    }
    drift_warnings(state.doorway.root());
    let delta = match aggregate(
        state.doorway.root(),
        &corpus_root,
        since.as_deref(),
        since_input.as_deref(),
    ) {
        Ok(delta) => delta,
        Err(rc) => return rc,
    };
    gate_notices(
        &verb_name,
        state.doorway.root(),
        &corpus_root,
        &items,
        since_input.as_deref(),
        &delta,
    );
    run_check(
        &verb_name,
        &state,
        &items,
        &corpus_root,
        &delta,
        false,
        false,
    )
}

/// The gate's corpus read: the whole corpus, its declared root, and the staged docs the audit
/// reads.
fn prepare(
    verb_name: &str,
    required: env::Required,
) -> Result<(env::Env, Vec<Item>, Vec<u8>), i32> {
    let state = required.open()?;
    let grammar = env::grammar(verb_name, &state.module)?;
    let items = match corpus::scan(&state.doorway, &grammar) {
        Ok(items) => items,
        Err(e) => return Err(env::load_error(verb_name, &e)),
    };
    if items.is_empty() {
        return Err(env::refuse_line(verb_name, 1, "the corpus is empty"));
    }
    let corpus_root = corpus_root(verb_name, &state)?;
    Ok((state, items, corpus_root))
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

/// Audit every corpus doc in its store order with its logical label; a defect stops the gate
/// with the audit's exit code before any check.
fn audit_corpus(verb_name: &str, state: &env::Env, items: &[Item]) -> Result<(), i32> {
    let grammar = env::grammar(verb_name, &state.module)?;
    let keys: Vec<Vec<u8>> = items.iter().map(|item| item.key.clone()).collect();
    let root = match corpus::stage(&state.scratch, items, &keys) {
        Ok(root) => root,
        Err(_) => {
            return Err(env::refuse_line(
                verb_name,
                2,
                "cannot stage the corpus (ERR_STORAGE_WRITE)",
            ))
        }
    };
    let files: Vec<(std::path::PathBuf, String)> = items
        .iter()
        .map(|item| {
            (
                corpus::staged_path(&root, &item.key),
                corpus::address(&item.key),
            )
        })
        .collect();
    let report = audit::audit_named(&files, &grammar);
    if !report.stderr.is_empty() {
        write_err(&report.stderr);
    }
    if report.rc != 0 {
        return Err(report.rc);
    }
    Ok(())
}

/// The check engine over the whole corpus with the gate's logical rule.
fn run_check(
    verb_name: &str,
    state: &env::Env,
    items: &[Item],
    corpus_root: &[u8],
    delta: &Delta,
    logical_rides: bool,
    drift: bool,
) -> i32 {
    let _ = verb_name;
    let shebangs = delta::shebangs(state.doorway.root(), delta);
    let universe = if drift {
        None
    } else {
        delta::universe(state.doorway.root(), delta)
    };
    let report = check::run(&Spec {
        docs: items,
        delta,
        shebangs: &shebangs,
        universe: universe.as_ref(),
        corpus_root,
        logical_rides,
        root: state.doorway.root(),
        notice_label: "[GATE NOTICE]",
    });
    env::out(&report.stdout);
    if !report.stderr.is_empty() {
        write_err(&report.stderr);
    }
    report.rc
}

/// The workspace's and each child repository's working delta, sorted and unique (`aggregate_git_changes`).
fn aggregate(
    root: &std::path::Path,
    corpus_root: &[u8],
    since: Option<&[u8]>,
    since_input: Option<&[u8]>,
) -> Result<Delta, i32> {
    let mut lines: Vec<DeltaLine> = Vec::new();
    let mut unread: Vec<Vec<u8>> = Vec::new();
    let mut raw = Vec::new();
    if let Some(rev) = since {
        raw.extend_from_slice(&delta::diff(root, &[rev]));
    } else {
        raw.extend_from_slice(&delta::diff(root, &[]));
        raw.extend_from_slice(&delta::diff(root, &[b"--cached"]));
    }
    for path in delta::untracked_half(corpus_root, &delta::untracked(root)) {
        let mut line = b"A\t".to_vec();
        line.extend_from_slice(&path);
        line.push(b'\n');
        raw.extend_from_slice(&line);
    }
    let root_decoded = delta::decode(&raw, b"");
    unread.extend(root_decoded.unread);
    lines.extend(root_decoded.lines);
    let children = delta::children(root, false);
    for child in &children {
        let dir = delta::child_dir(root, child);
        let mut crawl = Vec::new();
        crawl.extend_from_slice(&delta::diff(&dir, &[]));
        crawl.extend_from_slice(&delta::diff(&dir, &[b"--cached"]));
        for path in delta::raw_paths(&delta::untracked(&dir)) {
            crawl.extend_from_slice(b"A\t");
            crawl.extend_from_slice(&path);
            crawl.push(b'\n');
        }
        let mut prefix = child.clone();
        prefix.push(b'/');
        let child_decoded = delta::decode(&crawl, &prefix);
        unread.extend(child_decoded.unread);
        for line in child_decoded.lines {
            let mut paths = Vec::new();
            for path in &line.paths {
                let mut full = prefix.clone();
                full.extend_from_slice(path);
                paths.push(full);
            }
            lines.push(DeltaLine {
                status: line.status.or(Some(b'M')),
                paths,
            });
        }
    }
    if since.is_some() && !children.is_empty() {
        let rev = String::from_utf8_lossy(since_input.unwrap_or_default());
        let names = children
            .iter()
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        write_err(
            format!(
                "[GATE NOTICE] --since={rev} reaches the workspace root's repository only; the child repositories ({names}) keep their working delta\n"
            )
            .as_bytes(),
        );
    }
    Ok(sorted(lines, unread))
}

/// `sort -u` over the rendered delta lines, read back into the engine's shape.
fn sorted(lines: Vec<DeltaLine>, unread: Vec<Vec<u8>>) -> Delta {
    let mut rendered: Vec<Vec<u8>> = lines.iter().map(DeltaLine::render).collect();
    rendered.sort();
    rendered.dedup();
    let mut delta = Delta {
        lines: Vec::new(),
        unread,
    };
    for line in rendered {
        let (status, rest) = split_rendered(&line);
        if status == Some(b'R') {
            if let Some(at) = rest.iter().position(|&b| b == b'\t') {
                delta.lines.push(DeltaLine {
                    status,
                    paths: vec![rest[..at].to_vec(), rest[at + 1..].to_vec()],
                });
                continue;
            }
        }
        delta.lines.push(DeltaLine {
            status,
            paths: vec![rest],
        });
    }
    delta
}

fn split_rendered(line: &[u8]) -> (Option<u8>, Vec<u8>) {
    if line.len() >= 2
        && line[1] == b'\t'
        && matches!(
            line[0],
            b'M' | b'A' | b'D' | b'R' | b'C' | b'U' | b'?' | b'!'
        )
    {
        (Some(line[0]), line[2..].to_vec())
    } else {
        (None, line.to_vec())
    }
}

/// The drift warnings on stderr (`check_drift_warnings`).
fn drift_warnings(root: &std::path::Path) {
    let mut found = false;
    for child in delta::children(root, true) {
        let dir = delta::child_dir(root, &child);
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let state = delta::drift(&dir);
        if !state.branch.is_empty() && state.branch != b"main" && state.branch != b"master" {
            let mut line = Vec::new();
            line.extend_from_slice(b"[DRIFT WARNING] ");
            line.extend_from_slice(name.as_bytes());
            line.extend_from_slice(b" is on branch '");
            line.extend_from_slice(&state.branch);
            line.extend_from_slice(b"' (not main)\n");
            write_err(&line);
            found = true;
        }
        if state.behind > 0 {
            let mut line = Vec::new();
            line.extend_from_slice(b"[DRIFT WARNING] ");
            line.extend_from_slice(name.as_bytes());
            line.extend_from_slice(format!(" is {} commit(s) behind ", state.behind).as_bytes());
            line.extend_from_slice(&state.remote);
            line.push(b'\n');
            write_err(&line);
            found = true;
        }
    }
    if found {
        write_err(b"[DRIFT NOTICE] Run 'ctx docs gate --drift' to evaluate remote incoming changes against docs.\n\n");
    }
}

/// The notices that name the delta's limits (`gate_notices`).
fn gate_notices(
    verb_name: &str,
    root: &std::path::Path,
    corpus_root: &[u8],
    items: &[Item],
    since: Option<&[u8]>,
    delta: &Delta,
) {
    let _ = verb_name;
    if delta.empty() {
        match since {
            Some(rev) => {
                write_err(
                    format!(
                        "[GATE NOTICE] the delta since {} is empty: the check has nothing to prove\n",
                        String::from_utf8_lossy(rev)
                    )
                    .as_bytes(),
                );
            }
            None => {
                write_err(
                    b"[GATE NOTICE] the delta is empty (a clean tree): the check proves nothing about coverage or freshness; prove a committed range with ctx docs gate --since=<rev>\n",
                );
            }
        }
    }
    if since.is_some() {
        let (untracked, total) = delta::corpus_untracked(root, corpus_root, items);
        if untracked > 0 {
            write_err(
                format!(
                    "[GATE NOTICE] the corpus is untracked here ({untracked} of {total} docs not tracked by git): no corpus line rides the delta, so a changed file whose claimants are all untracked reads UNTRACKED CLAIMANT, its freshness process-owned through the docs-drift flow\n"
                )
                .as_bytes(),
            );
        }
    }
    if !delta.unread.is_empty() {
        crate::check::unread_notice("[GATE NOTICE]", &delta.unread);
    }
}

/// The `--drift` incoming delta (`aggregate_remote_drift_changes`).
fn remote_delta(root: &std::path::Path) -> Result<Delta, i32> {
    let mut lines: Vec<DeltaLine> = Vec::new();
    let mut unread: Vec<Vec<u8>> = Vec::new();
    for child in delta::children(root, true) {
        let dir = delta::child_dir(root, &child);
        let remote = match delta::git(&dir, &[b"rev-parse", b"--verify", b"origin/main"]) {
            Some(_) => b"origin/main".to_vec(),
            None => match delta::git(&dir, &[b"rev-parse", b"--verify", b"origin/master"]) {
                Some(_) => b"origin/master".to_vec(),
                None => continue,
            },
        };
        let mut range = b"HEAD...".to_vec();
        range.extend_from_slice(&remote);
        let raw = delta::diff(&dir, &[range.as_slice()]);
        let prefix = if child == b"." {
            Vec::new()
        } else {
            let mut prefix = child.clone();
            prefix.push(b'/');
            prefix
        };
        let decoded = delta::decode(&raw, &prefix);
        unread.extend(decoded.unread);
        for line in decoded.lines {
            let mut paths = Vec::new();
            for path in &line.paths {
                let mut full = prefix.clone();
                full.extend_from_slice(path);
                paths.push(full);
            }
            lines.push(DeltaLine {
                status: line.status.or(Some(b'M')),
                paths,
            });
        }
    }
    Ok(sorted(lines, unread))
}

/// The self-planted matrix (`run_test_matrix`): eight scenarios over a fixture corpus and its
/// own repository, the shebang and universe lists cleared.
fn matrix(verb_name: &str, required: &env::Required) -> i32 {
    let scratch = match docs_core::scratch::Scratch::create(&required.root) {
        Ok(scratch) => scratch,
        Err(_) => {
            return env::refuse_line(
                verb_name,
                2,
                "cannot make its scratch folder (ERR_STORAGE_WRITE)",
            )
        }
    };
    let fixture = scratch.path().join("matrix");
    let docs = fixture.join("docs").join("demo");
    if std::fs::create_dir_all(&docs).is_err() {
        return env::refuse_line(
            verb_name,
            2,
            "cannot make its scratch folder (ERR_STORAGE_WRITE)",
        );
    }
    let widgets = b"@doc capability widgets\n  repo: demo\n  description: \"Widget catalog and rendering.\"\n  sources: [src/widgets/*.cs]\n";
    let platform = b"@doc structural platform\n  repo: demo\n  description: \"Shared platform services.\"\n  sources: [src/widgets/Widget.cs]\n";
    if std::fs::write(docs.join("widgets.md"), widgets).is_err()
        || std::fs::write(docs.join("platform.md"), platform).is_err()
    {
        return env::refuse_line(
            verb_name,
            2,
            "cannot make its scratch folder (ERR_STORAGE_WRITE)",
        );
    }
    if delta::git(&fixture, &[b"init", b"-q"]).is_none() {
        return env::refuse_line(
            verb_name,
            1,
            "the matrix needs git for the claimant trackedness probe",
        );
    }
    let _ = delta::git(
        &fixture,
        &[b"add", b"docs/demo/widgets.md", b"docs/demo/platform.md"],
    );
    let items = vec![
        Item {
            key: b"demo/platform".to_vec(),
            bytes: platform.to_vec(),
        },
        Item {
            key: b"demo/widgets".to_vec(),
            bytes: widgets.to_vec(),
        },
    ];
    let cases: Vec<(&str, i32, &str)> = vec![
        ("SCENARIO 1: Clean tree / no changes", 0, ""),
        (
            "SCENARIO 2: Valid edit (code changed and its doc updated)",
            0,
            "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/widgets.md\n",
        ),
        (
            "SCENARIO 3: Completeness violation (uncovered code file created)",
            1,
            "A\tprojects/demo/src/loose/Unknown.cs\n",
        ),
        (
            "SCENARIO 4: Freshness violation (code modified without doc update)",
            1,
            "M\tprojects/demo/src/widgets/Widget.cs\n",
        ),
        (
            "SCENARIO 5: Multi-claimant doc update (claimed by 2 docs, one updated)",
            0,
            "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/platform.md\n",
        ),
        (
            "SCENARIO 6: Deleted code file with doc update (cleaned sources)",
            0,
            "D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n",
        ),
        (
            "SCENARIO 7: Deleted code file without doc update",
            1,
            "D\tprojects/demo/src/widgets/Widget.cs\n",
        ),
        (
            "SCENARIO 8: Newly counted extension (an uncovered Python file)",
            1,
            "A\tprojects/demo/src/tools/report.py\n",
        ),
    ];
    let mut out = Vec::new();
    out.extend_from_slice(
        b"=================================================================\n  CLOSE GATE TEST MATRIX: 8 SCENARIOS (self-planted fixtures)\n=================================================================\n",
    );
    let mut all = true;
    for (name, expected, input) in cases {
        let delta = delta::decode(input.as_bytes(), b"");
        let report = check::run(&Spec {
            docs: &items,
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b"docs",
            logical_rides: false,
            root: &fixture,
            notice_label: "[CHECK NOTICE]",
        });
        out.push(b'\n');
        out.extend_from_slice(format!("[{name}]\n").as_bytes());
        out.extend_from_slice(&report.stdout);
        out.extend_from_slice(&report.stderr);
        let passed = report.rc == expected;
        if passed {
            out.extend_from_slice(
                format!(
                    "--> RESULT: PASS (exit code {}, matches expected {expected})\n",
                    report.rc
                )
                .as_bytes(),
            );
        } else {
            out.extend_from_slice(
                format!(
                    "--> RESULT: FAIL (exit code {}, expected {expected})\n",
                    report.rc
                )
                .as_bytes(),
            );
            all = false;
        }
    }
    out.extend_from_slice(b"\n=================================================================\n");
    if all {
        out.extend_from_slice(
            b"  TEST MATRIX VERDICT: ALL 8 SCENARIOS PASSED\n=================================================================\n",
        );
    } else {
        out.extend_from_slice(
            b"  TEST MATRIX VERDICT: SOME SCENARIOS FAILED\n=================================================================\n",
        );
    }
    env::out(&out);
    i32::from(!all)
}

fn write_err(bytes: &[u8]) {
    use std::io::Write;
    let _ = std::io::stderr().write_all(bytes);
}
