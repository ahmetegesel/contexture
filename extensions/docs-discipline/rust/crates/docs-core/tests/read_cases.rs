//! The read engines' behavior cases: the answer bytes, rcs and stderr the shell engines gave,
//! captured under `tests/fixtures/oracle`. The awk engines retired with the shell; the capture
//! is data.
#![cfg(test)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use docs_core::corpus::Item;
use docs_core::edit;
use docs_core::entity::{self, Answer, Entities};
use docs_core::glob;
use docs_core::grammar::Grammar;
use docs_core::query::{self, Spec};
use docs_core::wire;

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

/// The shell engines' captured answer for one label: rc, stdout and stderr, base64 in the
/// fixture's columns.
fn golden(label: &str) -> (Vec<u8>, Vec<u8>, i32) {
    let text = fs::read_to_string(PathBuf::from(TESTS).join("fixtures/oracle/read-cases.tsv"))
        .expect("the read oracle");
    let key = label.replace(['/', ' '], "_");
    let mut rows = HashMap::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let Some(name) = cols.next() else { continue };
        let Some(rc) = cols.next() else { continue };
        let Some(out) = cols.next() else { continue };
        let Some(err) = cols.next() else { continue };
        rows.insert(
            name.to_string(),
            (
                wire::b64_decode(out.as_bytes()).expect("oracle stdout"),
                wire::b64_decode(err.as_bytes()).expect("oracle stderr"),
                rc.parse::<i32>().expect("oracle rc"),
            ),
        );
    }
    rows.remove(&key)
        .unwrap_or_else(|| panic!("no oracle row for {key}"))
}

fn same(label: &str, actual: &(Vec<u8>, Vec<u8>, i32)) {
    let expected = golden(label);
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
    for (label, dir, spec, _repo) in cases {
        let actual = rust_query(dir, &spec);
        same(label, &actual);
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
        let actual = rust_query(&owners, &spec);
        same(label, &actual);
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
        let label = if json {
            format!("search {query} json")
        } else {
            format!("search {query}")
        };
        same(&label, &actual);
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
fn the_entity_engine_answers_get() {
    let _sample = PathBuf::from(TESTS).join("sample");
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
        let bytes = fs::read(&path).expect("doc");
        let entities = Entities::parse(&bytes, &grammar);
        let actual = get_answer(&entities, key);
        same(&format!("get {repo}/{slug}/{key}"), &actual);
    }
}

/// `query --entry` reads the same raw lines the shell edit engine read.
#[test]
fn the_entry_reader_answers_the_show_cases() {
    let _sample = PathBuf::from(TESTS).join("sample");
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
        let bytes = fs::read(&path).expect("doc");
        let actual = match edit::show(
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
        same(&format!("show {repo}/{slug}/{block}/{key}"), &actual);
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
        let actual = rust_query(&dir, &spec);
        same(label, &actual);
    }
}

/// The glob rule matches the shell rule's captured table of patterns and paths.
#[test]
fn the_glob_rule_answers_the_table() {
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
    let expected = fs::read_to_string(PathBuf::from(TESTS).join("fixtures/oracle/glob-table.txt"))
        .expect("the glob oracle");
    let mut lines = expected.lines();
    for pattern in patterns {
        for path in paths {
            let want = lines.next().unwrap_or_default();
            let got = glob::source_matches(path.as_bytes(), pattern.as_bytes());
            assert_eq!(if got { "1" } else { "0" }, want, "{pattern} vs {path}");
        }
    }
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
    let _ = &doc_path;
    for key in keys {
        let entities = Entities::parse(doc.as_bytes(), &grammar);
        let actual = get_answer(&entities, key);
        same(&format!("get {key}"), &actual);
    }
}
