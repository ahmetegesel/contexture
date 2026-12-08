//! The read engines' behavior cases from the shell suite, re-bound to the Rust engines and
//! checked against `docs-glob.awk`, `docs-query.awk`, `docs-entity.awk` and `docs-edit.awk`
//! byte for byte. The awk engines stay the oracle here only; the product path never starts them.
#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use docs_core::corpus::Item;
use docs_core::entity::{self, Answer, Entities};
use docs_core::glob;
use docs_core::grammar::Grammar;
use docs_core::query::{self, Spec};
use docs_core::show;

const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests");
const SCRIPTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../.contexture/extensions/modules/docs/scripts"
);

fn grammar() -> Grammar {
    Grammar::parse(&fs::read_to_string(format!("{SCRIPTS}/doc.grammar")).expect("grammar"))
        .expect("schema")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn path(value: &str) -> String {
    value.to_string()
}

fn run(cmd: &mut Command) -> (Vec<u8>, Vec<u8>, i32) {
    let out = cmd.output().expect("run");
    (out.stdout, out.stderr, out.status.code().unwrap_or(1))
}

fn awk(args: &[String], cwd: &Path, env: &[(String, String)]) -> (Vec<u8>, Vec<u8>, i32) {
    let mut cmd = Command::new("awk");
    for arg in args {
        cmd.arg(arg);
    }
    cmd.current_dir(cwd).env("LC_ALL", "C");
    for (key, value) in env {
        cmd.env(key, value);
    }
    run(&mut cmd)
}

fn same(label: &str, expected: &(Vec<u8>, Vec<u8>, i32), actual: &(Vec<u8>, Vec<u8>, i32)) {
    assert_eq!(
        text(&actual.0),
        text(&expected.0),
        "{label}: stdout differs"
    );
    assert_eq!(
        text(&actual.1),
        text(&expected.1),
        "{label}: stderr differs"
    );
    assert_eq!(actual.2, expected.2, "{label}: rc differs");
}

fn doc_files(dir: &Path, repo: Option<&str>) -> Vec<PathBuf> {
    let docs = dir.join("docs");
    let mut repos: Vec<PathBuf> = fs::read_dir(&docs)
        .expect("docs")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_dir())
        .collect();
    repos.sort();
    let mut out = Vec::new();
    for repo_dir in repos {
        if repo.is_some_and(|r| repo_dir.file_name().is_some_and(|n| n != r)) {
            continue;
        }
        let mut files: Vec<PathBuf> = fs::read_dir(&repo_dir)
            .expect("repo")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

fn items(dir: &Path) -> Vec<Item> {
    let docs = dir.join("docs");
    let mut repos: Vec<PathBuf> = fs::read_dir(&docs)
        .expect("docs")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_dir())
        .collect();
    repos.sort();
    let mut out = Vec::new();
    for repo_dir in repos {
        let repo = repo_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut files: Vec<PathBuf> = fs::read_dir(&repo_dir)
            .expect("repo")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        files.sort();
        for entry in files {
            let slug = entry
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(Item {
                key: format!("{repo}/{slug}").into_bytes(),
                bytes: fs::read(&entry).expect("doc"),
            });
        }
    }
    out
}

fn query_files(script: &str, dir: &Path, repo: Option<&str>) -> Vec<String> {
    let mut args = vec![
        "-f".to_string(),
        format!("{SCRIPTS}/docs-glob.awk"),
        "-f".to_string(),
        format!("{SCRIPTS}/{script}"),
    ];
    for file in doc_files(dir, repo) {
        if let Ok(rel) = file.strip_prefix(dir) {
            args.push(rel.to_string_lossy().into_owned());
        }
    }
    args
}

fn spec_env(spec: &Spec) -> Vec<(String, String)> {
    vec![
        ("DOCS_Q_SLUG".to_string(), text(&spec.slug)),
        ("DOCS_Q_SECTION".to_string(), text(&spec.section)),
        ("DOCS_Q_FILE".to_string(), text(&spec.file)),
        ("DOCS_Q_CATEGORY".to_string(), text(&spec.category)),
        ("DOCS_Q_SEVERITY".to_string(), text(&spec.severity)),
        ("DOCS_Q_CHANNEL".to_string(), text(&spec.channel)),
    ]
}

/// The query engine's committed answers and owner fixtures, against the awk engine.
#[test]
fn the_query_engine_agrees_with_awk_on_every_committed_answer() {
    let sample = PathBuf::from(TESTS).join("sample");
    let engine = PathBuf::from(TESTS).join("fixtures/engine");
    let cases: Vec<(&str, &Path, Spec, &str)> = vec![
        (
            "index",
            &sample,
            Spec {
                mode: b"index".to_vec(),
                ..Spec::default()
            },
            "",
        ),
        (
            "projection",
            &sample,
            Spec {
                repo: b"demo-orders".to_vec(),
                slug: b"order-flow".to_vec(),
                ..Spec::default()
            },
            "demo-orders",
        ),
        (
            "section",
            &sample,
            Spec {
                repo: b"demo-orders".to_vec(),
                slug: b"order-flow".to_vec(),
                section: b"pitfalls".to_vec(),
                ..Spec::default()
            },
            "demo-orders",
        ),
        (
            "owner-claimed",
            &sample,
            Spec {
                mode: b"file".to_vec(),
                repo: b"demo-orders".to_vec(),
                file: b"projects/demo-orders/src/order/validate.ts".to_vec(),
                ..Spec::default()
            },
            "demo-orders",
        ),
        (
            "owner-root-file",
            &sample,
            Spec {
                mode: b"file".to_vec(),
                repo: b"workspace".to_vec(),
                file: b"AGENTS.workspace.md".to_vec(),
                ..Spec::default()
            },
            "workspace",
        ),
        (
            "rules-repo",
            &sample,
            Spec {
                mode: b"rules".to_vec(),
                repo: b"workspace".to_vec(),
                ..Spec::default()
            },
            "workspace",
        ),
        (
            "rules-category",
            &sample,
            Spec {
                mode: b"rules".to_vec(),
                repo: b"workspace".to_vec(),
                category: b"docs".to_vec(),
                ..Spec::default()
            },
            "workspace",
        ),
        (
            "pitfalls",
            &sample,
            Spec {
                mode: b"pitfalls".to_vec(),
                ..Spec::default()
            },
            "",
        ),
        (
            "pitfalls-high",
            &sample,
            Spec {
                mode: b"pitfalls".to_vec(),
                severity: b"high".to_vec(),
                ..Spec::default()
            },
            "",
        ),
        (
            "edges-http",
            &sample,
            Spec {
                mode: b"edge".to_vec(),
                channel: b"http".to_vec(),
                ..Spec::default()
            },
            "",
        ),
        (
            "etest-pitfalls",
            &engine,
            Spec {
                mode: b"pitfalls".to_vec(),
                repo: b"etest".to_vec(),
                ..Spec::default()
            },
            "etest",
        ),
    ];
    for (label, dir, spec, repo) in cases {
        let mut args = vec![
            "-v".to_string(),
            format!("mode={}", text(&spec.mode)),
            "-v".to_string(),
            format!("repo={repo}"),
        ];
        args.extend(query_files(
            "docs-query.awk",
            dir,
            if repo.is_empty() { None } else { Some(repo) },
        ));
        let expected = awk(&args, dir, &spec_env(&spec));
        let actual = rust_query(dir, &spec);
        same(label, &expected, &actual);
    }
}

/// The owner fixtures: the most specific source wins, the stripped prefix counts as literal.
#[test]
fn the_owner_lookup_agrees_with_awk_on_the_owner_fixtures() {
    let owners = PathBuf::from(TESTS).join("fixtures/owner");
    let cases: Vec<(&str, &str, Option<&str>, &str)> = vec![
        (
            "gate",
            ".contexture/extensions/modules/docs/scripts/gate",
            Some("eown"),
            "ops",
        ),
        (
            "narrow",
            "extensions/docs-discipline/README.md",
            Some("eown"),
            "pb-narrow",
        ),
        ("wildcard", "lib/x/run.sh", Some("eown"), "w2"),
        ("tie", "src/x.ts", Some("eown"), "t-b"),
        ("prefixed", "eown/lib/x/run.sh", Some("eown"), "w2"),
        ("child", "projects/demo/src/x.ts", None, "da"),
        ("workspace", "projects/demo/lib/y.ts", None, "wa"),
        ("no-owner", "nowhere/unclaimed.ts", Some("eown"), ""),
    ];
    for (label, file, repo, want) in cases {
        let spec = Spec {
            mode: b"file".to_vec(),
            repo: repo.unwrap_or_default().as_bytes().to_vec(),
            file: file.as_bytes().to_vec(),
            ..Spec::default()
        };
        let mut args = vec![
            "-v".to_string(),
            "mode=file".to_string(),
            "-v".to_string(),
            format!("repo={}", repo.unwrap_or_default()),
        ];
        args.extend(query_files("docs-query.awk", &owners, repo));
        let expected = awk(&args, &owners, &spec_env(&spec));
        let actual = rust_query(&owners, &spec);
        same(label, &expected, &actual);
        if !want.is_empty() {
            let stdout = text(&actual.0);
            assert!(
                stdout.contains(&format!("OWNER: {want} ")),
                "{label}: {stdout}"
            );
        }
    }
}

/// The entity engine's search over the sample and the engine fixtures.
#[test]
fn the_entity_engine_agrees_with_awk_on_search() {
    let sample = PathBuf::from(TESTS).join("sample");
    let engine = PathBuf::from(TESTS).join("fixtures/engine");
    let grammar = grammar();
    for (dir, query, ty, limit, json, repo) in [
        (&sample, "checkout", "", 20, false, ""),
        (&sample, "checkout handoff", "", 50, false, ""),
        (&sample, "validateCart", "", 50, false, ""),
        (&sample, "checkout", "", 2, true, ""),
        (&sample, "zzqqxx", "", 20, true, ""),
        (&engine, "değil", "", 50, false, ""),
        (&engine, "zz\\tqq", "", 20, false, "etest"),
    ] {
        let files = doc_files(dir, if repo.is_empty() { None } else { Some(repo) });
        let mut args = vec![
            "-f".to_string(),
            format!("{SCRIPTS}/docs-entity.awk"),
            "part=1".to_string(),
            format!("{SCRIPTS}/doc.grammar"),
            "part=2".to_string(),
        ];
        for file in &files {
            args.push(file.to_string_lossy().into_owned());
        }
        let expected = awk(
            &args,
            dir,
            &[
                ("DE_MODE".to_string(), "search".to_string()),
                ("DE_KEY".to_string(), String::new()),
                ("DE_QUERY".to_string(), query.to_string()),
                ("DE_TYPE".to_string(), ty.to_string()),
                ("DE_LIMIT".to_string(), limit.to_string()),
                (
                    "DE_JSON".to_string(),
                    if json { "1" } else { "" }.to_string(),
                ),
                ("DE_MODULE".to_string(), "docs".to_string()),
            ],
        );
        let docs: Vec<(Vec<u8>, Vec<u8>)> = files
            .iter()
            .map(|p| (Vec::new(), fs::read(p).expect("doc")))
            .collect();
        let found = entity::search(
            &docs,
            &grammar,
            query.as_bytes(),
            ty.as_bytes(),
            limit,
            b"docs",
        );
        let actual = if json {
            (entity::render_json(&found, query.as_bytes()), Vec::new(), 0)
        } else {
            (
                entity::render_text(&found, query.as_bytes(), b"docs"),
                Vec::new(),
                0,
            )
        };
        same(&format!("search {query}"), &expected, &actual);
    }
}

fn get_answer(entities: &Entities, key: &str) -> (Vec<u8>, Vec<u8>, i32) {
    match entities.get(key.as_bytes()) {
        Answer::Header(lines) => {
            let mut out = Vec::new();
            for at in lines {
                out.extend_from_slice(&entities.lines[at]);
                out.push(b'\n');
            }
            (out, Vec::new(), 0)
        }
        Answer::Span(start, end) => {
            let mut out = Vec::new();
            for at in start..=end {
                out.extend_from_slice(&entities.lines[at]);
                out.push(b'\n');
            }
            (out, Vec::new(), 0)
        }
        Answer::None => (Vec::new(), Vec::new(), 3),
    }
}

/// The entity engine's get over the sample's keys, the header and the misses.
#[test]
fn the_entity_engine_agrees_with_awk_on_get() {
    let sample = PathBuf::from(TESTS).join("sample");
    let grammar = grammar();
    let cases = [
        ("demo-orders", "order-flow", "order-flow-p2"),
        ("demo-orders", "order-flow", "see_also/operational"),
        (
            "demo-orders",
            "order-flow",
            "edges/consumes:orders.accepted",
        ),
        ("demo-orders", "operational", "run/Install%20dependencies"),
        ("demo-orders", "order-flow", "header"),
        ("workspace", "system-map", "header"),
        ("workspace", "conventions", "rule/git/conventional-commits"),
        ("demo-orders", "order-flow", "run/Install dependencies"),
        ("demo-orders", "order-flow", "nosuch"),
    ];
    for (repo, slug, key) in cases {
        let path = format!("{TESTS}/sample/docs/{repo}/{slug}.md");
        let expected = awk(
            &[
                "-f".to_string(),
                format!("{SCRIPTS}/docs-entity.awk"),
                "part=1".to_string(),
                format!("{SCRIPTS}/doc.grammar"),
                "part=2".to_string(),
                path.clone(),
            ],
            &sample,
            &[
                ("DE_MODE".to_string(), "get".to_string()),
                ("DE_KEY".to_string(), key.to_string()),
                ("DE_QUERY".to_string(), String::new()),
                ("DE_TYPE".to_string(), String::new()),
                ("DE_LIMIT".to_string(), "20".to_string()),
                ("DE_JSON".to_string(), String::new()),
                ("DE_MODULE".to_string(), "docs".to_string()),
            ],
        );
        let bytes = fs::read(&path).expect("doc");
        let entities = Entities::parse(&bytes, &grammar);
        let actual = get_answer(&entities, key);
        same(&format!("get {repo}/{slug}/{key}"), &expected, &actual);
    }
}

/// `query --entry` reads the same raw lines as the shell edit engine.
#[test]
fn the_entry_reader_agrees_with_the_edit_engine() {
    let sample = PathBuf::from(TESTS).join("sample");
    let grammar = grammar();
    let cases = [
        ("demo-orders", "order-flow", "pitfalls", "order-flow-p1"),
        ("demo-orders", "order-flow", "see_also", "operational"),
        (
            "demo-orders",
            "order-flow",
            "edges",
            "consumes:orders.accepted",
        ),
        (
            "demo-orders",
            "operational",
            "run",
            "Install%20dependencies",
        ),
        ("demo-orders", "order-flow", "header", "header"),
        ("workspace", "conventions", "rule", "docs/docs-are-code"),
        ("demo-orders", "order-flow", "contract", "#1"),
        ("demo-orders", "order-flow", "pitfalls", "nosuch"),
        ("demo-orders", "order-flow", "nosuch", "x"),
    ];
    for (repo, slug, block, key) in cases {
        let path = format!("{TESTS}/sample/docs/{repo}/{slug}.md");
        let expected = awk(
            &[
                "-f".to_string(),
                format!("{SCRIPTS}/docs-edit.awk"),
                "part=1".to_string(),
                format!("{SCRIPTS}/doc.grammar"),
                "part=2".to_string(),
                path.clone(),
            ],
            &sample,
            &[
                ("EDIT_VERB".to_string(), "ctx docs query".to_string()),
                ("EDIT_OP".to_string(), "show".to_string()),
                ("EDIT_REPO".to_string(), repo.to_string()),
                ("EDIT_SLUG".to_string(), slug.to_string()),
                ("EDIT_BLOCK".to_string(), block.to_string()),
                ("EDIT_KEY".to_string(), key.to_string()),
            ],
        );
        let bytes = fs::read(&path).expect("doc");
        let actual = match show::show(
            repo,
            slug,
            &bytes,
            &grammar,
            block.as_bytes(),
            key.as_bytes(),
        ) {
            Ok(out) => (out, Vec::new(), 0),
            Err(e) => (
                Vec::new(),
                format!("ctx docs query: {}\n", e.message).into_bytes(),
                e.rc,
            ),
        };
        same(
            &format!("show {repo}/{slug}/{block}/{key}"),
            &expected,
            &actual,
        );
    }
}

/// The query engine's field edges: a value's trailing space inside its quotes, and an
/// un-bracketed `sources:` line, read as the shell read them.
#[test]
fn the_query_engine_agrees_with_awk_on_the_field_edges() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("query-edges");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs/qedge")).expect("dirs");
    let doc = b"@doc capability edges\n  repo: qedge\n  description: \"trailing space \"\n  sources: src/**\n\n@pitfalls\n  - id: edges-p1\n    summary: \"summary space \"\n    class: bug\n    severity: low\n    trigger: \"t\"\n    consequence: \"c\"\n    evidence: \"e\"\n";
    fs::write(dir.join("docs/qedge/edges.md"), doc).expect("doc");
    let cases = vec![
        (
            "edge-description-trailing-space",
            Spec {
                repo: b"qedge".to_vec(),
                slug: b"edges".to_vec(),
                ..Spec::default()
            },
        ),
        (
            "edge-pitfall-trailing-space",
            Spec {
                mode: b"pitfalls".to_vec(),
                repo: b"qedge".to_vec(),
                ..Spec::default()
            },
        ),
        (
            "edge-unbracketed-sources",
            Spec {
                mode: b"file".to_vec(),
                repo: b"qedge".to_vec(),
                file: b"qedge/src/x.ts".to_vec(),
                ..Spec::default()
            },
        ),
    ];
    for (label, spec) in cases {
        let mut args = vec![
            "-v".to_string(),
            format!("mode={}", text(&spec.mode)),
            "-v".to_string(),
            "repo=qedge".to_string(),
        ];
        args.extend(query_files("docs-query.awk", &dir, Some("qedge")));
        let expected = awk(&args, &dir, &spec_env(&spec));
        let actual = rust_query(&dir, &spec);
        same(label, &expected, &actual);
    }
}

/// The glob rule matches what the awk rule matches over a table of patterns and paths.
#[test]
fn the_glob_rule_agrees_with_the_awk_rule() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("glob-table");
    fs::create_dir_all(&dir).expect("scratch");
    let patterns = [
        "src/order/**",
        "src/**/b.ts",
        "**/*.ts",
        "lib/*.sh",
        "lib/*/run.sh",
        "extensions/**",
        "extensions/docs-discipline/**",
        "src/{a,b}.ts",
        "opt/ab?.sh",
        "bin/[a-c]",
        "a.b",
        "projects/**",
        "projects/demo-orders/src/**",
        "x/a+.sh",
    ];
    let paths = [
        "src/order/x.ts",
        "src/a/b.ts",
        "src/b.ts",
        "a.ts",
        "lib/a.sh",
        "lib/x/a.sh",
        "lib/x/run.sh",
        "extensions/x",
        "extensions/docs-discipline/README.md",
        "extensions/docs-discipline/.contexture/extensions/modules/docs/scripts/gate",
        "src/a.ts",
        "src/c.ts",
        "opt/ab.sh",
        "opt/a.sh",
        "opt/abb.sh",
        "bin/b",
        "bin/d",
        "a.b",
        "aXb",
        "projects/demo/src/x.ts",
        "projects/demo-orders/src/order/x.ts",
        "x/aa.sh",
        "x/a.sh",
        "a",
        "b",
    ];
    let table = dir.join("table.tsv");
    let mut text = String::new();
    for pattern in patterns {
        for path in paths {
            text.push_str(pattern);
            text.push('\t');
            text.push_str(path);
            text.push('\n');
        }
    }
    fs::write(&table, text).expect("table");
    let driver = dir.join("driver.awk");
    fs::write(
        &driver,
        "BEGIN { FS = \"\\t\" }\n{ g = $1; p = $2; print ((p == g || p ~ glob_to_regex(g)) ? 1 : 0) }\n",
    )
    .expect("driver");
    let out = Command::new("awk")
        .arg("-f")
        .arg(format!("{SCRIPTS}/docs-glob.awk"))
        .arg("-f")
        .arg(&driver)
        .arg(&table)
        .output()
        .expect("awk");
    let expected = text_of(&out.stdout);
    let mut lines = expected.lines();
    for pattern in patterns {
        for path in paths {
            let want = lines.next().unwrap_or_default();
            let got = glob::source_matches(path.as_bytes(), pattern.as_bytes());
            assert_eq!(if got { "1" } else { "0" }, want, "{pattern} vs {path}");
        }
    }
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The corpus as the query verb sees it: the wrapper limits it to the repo first.
fn rust_query(dir: &Path, spec: &Spec) -> (Vec<u8>, Vec<u8>, i32) {
    let all = items(dir);
    let selected: Vec<Item> = if spec.repo.is_empty() {
        all
    } else {
        all.into_iter()
            .filter(|item| docs_core::corpus::in_repo(&item.key, &spec.repo))
            .collect()
    };
    (query::run(&selected, spec), Vec::new(), 0)
}

/// The awkward-key doc: every address form get answers, the encoded keys the shell prints.
#[test]
fn the_entity_key_encoding_agrees_with_awk_on_every_awkward_byte() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("keys-doc");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs/ekeys")).expect("dirs");
    let names = [
        "store module",
        "plain-key",
        "x y",
        "x%20y",
        "café latte",
        "tab\tkey",
        "ctl\u{1}key",
        "100% \"sure\" $(touch pwned) ;|&<>*?[]{}!#~^=`'\\",
        "backslash",
        "back\\slash",
        "say \\\"hi\\\"",
    ];
    let mut doc = String::from(
        "@doc architecture keys\n  repo: ekeys\n  description: \"Entries keyed by every awkward byte\"\n  sources: [k/**]\n  keywords: [k]\n\n@components\n",
    );
    for name in names {
        doc.push_str(&format!(
            "  - name: \"{name}\"\n    responsibilities: \"zkz {} bytes or so\"\n",
            name.len()
        ));
    }
    doc.push_str("  - name: trail  \n    responsibilities: \"zkz trailing blanks\"\n");
    doc.push_str("  - name:\ttabbed\n    responsibilities: \"zkz a tab after the colon\"\n");
    doc.push_str("\n@dependency_rules\n  - rule: \"zkz a keyless rule stays on the header\"\n");
    doc.push_str("\n@data_flow\n  - from: \"web\"\n    to: \"orders\"\n    evidence: \"zkz\"\n");
    doc.push_str("\n@edges\n  - direction: consumes\n    via: streams\n    key: the change delta\n    detail: zkz an edge keyed by more than one token\n");
    doc.push_str("\n@run\n  - step: \"Run a plugin's tests\"\n    detail ::\n      zkz an apostrophe in a step\n");
    let doc_path = dir.join("docs/ekeys/keys.md");
    fs::write(&doc_path, &doc).expect("doc");
    let keys = [
        "components/store%20module",
        "components/plain-key",
        "components/x%20y",
        "components/x%2520y",
        "components/caf%C3%A9%20latte",
        "components/tab%09key",
        "components/ctl%01key",
        "components/backslash",
        "components/back%5Cslash",
        "components/say%20%5C%22hi%5C%22",
        "components/trail%20%20",
        "components/%09tabbed",
        "data_flow/web%3Eorders",
        "data_flow/web>orders",
        "edges/consumes:the change delta",
        "run/Run%20a%20plugin%27s%20tests",
        "components/nosuch",
        "header",
    ];
    let grammar = grammar();
    for key in keys {
        let expected = awk(
            &[
                "-f".to_string(),
                format!("{SCRIPTS}/docs-entity.awk"),
                "part=1".to_string(),
                format!("{SCRIPTS}/doc.grammar"),
                "part=2".to_string(),
                doc_path.to_string_lossy().into_owned(),
            ],
            &dir,
            &[
                ("DE_MODE".to_string(), "get".to_string()),
                ("DE_KEY".to_string(), key.to_string()),
                ("DE_QUERY".to_string(), String::new()),
                ("DE_TYPE".to_string(), String::new()),
                ("DE_LIMIT".to_string(), "20".to_string()),
                ("DE_JSON".to_string(), String::new()),
                ("DE_MODULE".to_string(), "docs".to_string()),
            ],
        );
        let entities = Entities::parse(doc.as_bytes(), &grammar);
        let actual = get_answer(&entities, key);
        same(&format!("get {key}"), &expected, &actual);
    }
    let _ = path("");
}
