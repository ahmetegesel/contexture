//! The phase 3 loader: the oracle's globs, the derived GOVERNS, WARNS, COVERS
//! and doc DEFINES, the last-id and dedupe rules, the docs mode choice through
//! the drawer, the indexed files, and the mini-repository parity against the
//! shell loader's frozen reference.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use graph::{
    build_graph, derive_edges, discover_sources, file_matches_globs, last_by_id, load_docs,
    load_docs_reference, load_reference, plan_mode, resolve_drawer, sha256_hex,
    stamp_indexed_files, Doc, DocPitfall, DocRule, DocsMode, Edge, Graph, IndexedFile, Symbol,
};

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-3/rust-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/loader-mini")
}

fn mini_fixture() -> PathBuf {
    repository_root().join("extensions/ast-doc-graph/tests/fixtures/mini-repo")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create the copied folder");
    for entry in fs::read_dir(from).expect("read the source tree") {
        let entry = entry.expect("a source entry");
        let path = entry.path();
        let destination = to.join(entry.file_name());
        if path.is_dir() {
            copy_tree(&path, &destination);
        } else {
            fs::copy(&path, &destination).expect("copy a file");
        }
    }
}

fn symbol(id: &str, name: &str, qname: &str, file: &str) -> Symbol {
    Symbol {
        id: id.to_string(),
        name: name.to_string(),
        qname: qname.to_string(),
        kind: "function".to_string(),
        file: file.to_string(),
        line_start: 1,
        line_end: 2,
        signature: None,
        docstring: None,
    }
}

fn doc(id: &str, sources: &[&str], file: &str) -> Doc {
    Doc {
        id: id.to_string(),
        repo: "demo".to_string(),
        kind: "capability".to_string(),
        summary: "s".to_string(),
        sources: sources.iter().map(|source| source.to_string()).collect(),
        keywords: Vec::new(),
        file: file.to_string(),
    }
}

fn rule(id: &str, doc_id: &str, evidence: &[&str]) -> DocRule {
    DocRule {
        id: id.to_string(),
        doc_id: doc_id.to_string(),
        statement: "s".to_string(),
        evidence_symbols: evidence.iter().map(|token| token.to_string()).collect(),
        evidence_raw: None,
        detail: None,
        anti: None,
        good: None,
    }
}

fn pitfall(id: &str, doc_id: &str, evidence: &[&str]) -> DocPitfall {
    DocPitfall {
        id: id.to_string(),
        doc_id: doc_id.to_string(),
        severity: "high".to_string(),
        pitfall_type: "bug".to_string(),
        statement: "s".to_string(),
        trigger: None,
        evidence_symbols: evidence.iter().map(|token| token.to_string()).collect(),
        evidence_raw: None,
        detail: None,
    }
}

fn edge(source: &str, target: &str, kind: &str) -> Edge {
    Edge {
        source: source.to_string(),
        target: target.to_string(),
        kind: kind.to_string(),
    }
}

/// The shell loader's glob cases: the same table its in-process test asserts.
#[test]
fn the_oracle_globs_match_like_the_shell_loader() {
    let cases: [(&str, &[&str], bool); 11] = [
        ("src/order/validate.ts", &["src/order/**"], true),
        ("src/order/deep/validate.ts", &["src/**/validate.ts"], true),
        ("src/order/validate.ts", &["src/*.ts"], false),
        ("./src/a.ts", &["src/a.ts"], true),
        ("src/cart/a.ts", &["src/cart/"], true),
        ("src/cart/a.ts", &["src/order/**"], false),
        ("src/a/b/c.ts", &["src/**/*.ts"], true),
        ("a.ts", &["**/*.ts"], true),
        ("a.ts", &["**"], true),
        ("dir/a.ts", &["*.ts"], false),
        ("src/a.ts", &["src/*/*.ts"], false),
    ];
    for (file, sources, want) in cases {
        let sources = sources
            .iter()
            .map(|source| source.to_string())
            .collect::<Vec<_>>();
        assert_eq!(
            file_matches_globs(file, &sources),
            want,
            "{file} against {sources:?}"
        );
    }
    // the null check: the same file reads false under a folder it is not in
    assert!(!file_matches_globs(
        "src/order/validate.ts",
        &["src/other/**".to_string()]
    ));
}

/// The oracle's in-process case: a unique bare name links, an ambiguous one is
/// disambiguated by the parent doc's sources, a qname links exactly, and COVERS
/// names every symbol and file the doc's sources hold.
#[test]
fn the_derived_edges_follow_the_oracle_rules() {
    let symbols = vec![
        symbol(
            "sym:1",
            "validateCart",
            "validateCart",
            "src/order/validate.ts",
        ),
        symbol("sym:2", "save", "OrderStore.save", "src/order/store.ts"),
        symbol("sym:3", "save", "CartStore.save", "src/cart/store.ts"),
    ];
    let docs = vec![doc(
        "doc:order-flow",
        &["src/order/**"],
        "docs/order-flow.md",
    )];
    let rules = vec![rule("rule:r1", "doc:order-flow", &["validateCart", "save"])];
    let pitfalls = vec![pitfall("pitfall:p1", "doc:order-flow", &["CartStore.save"])];
    let derived = derive_edges(&symbols, &docs, &rules, &pitfalls, &[]);
    assert_eq!(
        derived,
        vec![
            edge("rule:r1", "sym:1", "GOVERNS"),
            edge("rule:r1", "sym:2", "GOVERNS"),
            edge("pitfall:p1", "sym:3", "WARNS"),
            edge("doc:order-flow", "sym:1", "COVERS"),
            edge("doc:order-flow", "sym:2", "COVERS"),
            edge("doc:order-flow", "src/order/validate.ts", "COVERS"),
            edge("doc:order-flow", "src/order/store.ts", "COVERS"),
        ]
    );
    // the null check: the out-of-scope symbol is absent
    assert!(!derived.contains(&edge("rule:r1", "sym:3", "GOVERNS")));
}

/// A qname match wins over the bare name: no bare fallback runs, and a symbol
/// whose name is the evidence text but whose qname is not never links.
#[test]
fn a_qname_match_wins_over_the_bare_name() {
    let symbols = vec![
        symbol("sym:1", "save", "OrderStore.save", "src/order/store.ts"),
        symbol(
            "sym:2",
            "OrderStore.save",
            "SomeType.member",
            "src/order/other.ts",
        ),
    ];
    let docs = vec![doc("doc:one", &[], "docs/one.md")];
    let rules = vec![rule("rule:r1", "doc:one", &["OrderStore.save"])];
    let derived = derive_edges(&symbols, &docs, &rules, &[], &[]);
    assert_eq!(derived, vec![edge("rule:r1", "sym:1", "GOVERNS")]);
}

/// A doc with no sources covers nothing, and an ambiguous bare name with no
/// in-scope match links nothing.
#[test]
fn an_empty_scope_links_nothing() {
    let symbols = vec![
        symbol("sym:1", "save", "OrderStore.save", "src/order/store.ts"),
        symbol("sym:2", "save", "CartStore.save", "src/cart/store.ts"),
    ];
    let docs = vec![doc("doc:one", &[], "docs/one.md")];
    let rules = vec![rule("rule:r1", "doc:one", &["save"])];
    let derived = derive_edges(&symbols, &docs, &rules, &[], &[]);
    assert!(derived.is_empty(), "{derived:?}");
}

/// The last incoming row per id wins, in first-appearance order.
#[test]
fn last_id_keeps_the_last_row_per_id() {
    let rows = vec![
        symbol("a", "first", "first", "src/a.ts"),
        symbol("b", "only", "only", "src/b.ts"),
        symbol("a", "second", "second", "src/a.ts"),
    ];
    let kept = last_by_id(rows, |symbol| symbol.id.as_str());
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].id, "a");
    assert_eq!(kept[0].name, "second");
    assert_eq!(kept[1].id, "b");
}

/// The derived edges dedupe against the raw rows and against each other.
#[test]
fn derived_edges_dedupe_against_the_raw_rows() {
    let symbols = vec![
        symbol(
            "sym:1",
            "validateCart",
            "validateCart",
            "src/order/validate.ts",
        ),
        symbol("sym:2", "priceCart", "priceCart", "src/order/price.ts"),
    ];
    let docs = vec![doc("doc:one", &["src/order/**"], "docs/one.md")];
    let rules = vec![
        rule("rule:r1", "doc:one", &["validateCart"]),
        rule("rule:r2", "doc:one", &["validateCart"]),
    ];
    let raw = vec![
        edge("rule:r1", "sym:1", "GOVERNS"),
        edge("doc:one", "sym:1", "COVERS"),
        edge("doc:one", "src/order/validate.ts", "COVERS"),
    ];
    let graph = build_graph(Vec::new(), symbols, raw.clone(), docs, rules, Vec::new());
    let governs = graph
        .edges
        .iter()
        .filter(|edge| edge.kind == "GOVERNS")
        .count();
    let covers = graph
        .edges
        .iter()
        .filter(|edge| edge.kind == "COVERS")
        .count();
    assert_eq!(
        governs, 2,
        "one raw and one new rule edge: {:?}",
        graph.edges
    );
    assert_eq!(covers, 4, "two raw and two new COVERS: {:?}", graph.edges);
    assert_eq!(
        graph
            .edges
            .iter()
            .filter(|candidate| *candidate == &edge("doc:one", "sym:1", "COVERS"))
            .count(),
        1
    );
}

/// The doc DEFINES edges come from the doc file to the doc id, and a doc row
/// repeated under one id still emits each incoming row's DEFINES, as the shell's
/// raw insert does.
#[test]
fn doc_defines_edges_join_each_incoming_doc_row() {
    let docs = vec![
        doc("doc:one", &[], "docs/one.md"),
        doc("doc:one", &[], "docs/one.md"),
    ];
    let graph = build_graph(
        Vec::new(),
        Vec::new(),
        Vec::new(),
        docs,
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(graph.docs.len(), 1);
    assert_eq!(
        graph
            .edges
            .iter()
            .filter(|edge| edge.kind == "DEFINES")
            .count(),
        2
    );
}

/// The shell loader pushes a doc's DEFINES edge only when the row carries a
/// file; a doc row with no file keeps its row and adds no empty-source edge.
#[test]
fn a_doc_row_with_no_file_adds_no_defines_edge() {
    let graph = build_graph(
        Vec::new(),
        Vec::new(),
        Vec::new(),
        vec![doc("doc:orphan", &[], "")],
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(graph.docs.len(), 1);
    assert!(graph.edges.is_empty(), "{:?}", graph.edges);
}

/// The loader's indexed files: a disk file carries its mtime, sha256, and walk
/// mode; a read-verb hash carries mtime zero and the read mode; a logical docs
/// address missing from the hash list stamps empty under the read mode.
#[test]
fn indexed_files_stamp_the_disk_and_the_read_verb() {
    let dir = scratch("indexed");
    fs::create_dir_all(dir.join("src")).expect("create the source folder");
    fs::create_dir_all(dir.join("docs/r")).expect("create the docs folder");
    fs::write(dir.join("src/one.ts"), "one").expect("write the source");
    fs::write(dir.join("docs/r/one.md"), "doc").expect("write the doc");
    let graph = Graph::new(
        vec!["src/one.ts".to_string()],
        vec![symbol("sym:1", "one", "one", "src/one.ts")],
        Vec::new(),
    )
    .with_docs(
        vec![doc("doc:r:one", &["src/**"], "docs/r/one.md")],
        Vec::new(),
        Vec::new(),
    );
    let hashes = BTreeMap::from([("docs/r/one.md".to_string(), "h1".to_string())]);
    let read = stamp_indexed_files(&dir, &[], &graph, &hashes, DocsMode::Read);
    assert_eq!(
        read["docs/r/one.md"],
        IndexedFile {
            mtime: 0.0,
            hash: "h1".to_string(),
            mode: "read".to_string(),
        }
    );
    assert_eq!(read["src/one.ts"].hash, sha256_hex(b"one"));
    assert_eq!(read["src/one.ts"].mode, "walk");
    assert!(read["src/one.ts"].mtime > 0.0);

    let walk = stamp_indexed_files(&dir, &[], &graph, &BTreeMap::new(), DocsMode::Walk);
    assert_eq!(walk["docs/r/one.md"].hash, sha256_hex(b"doc"));
    assert_eq!(walk["docs/r/one.md"].mode, "walk");

    let read_without_hash =
        stamp_indexed_files(&dir, &[], &graph, &BTreeMap::new(), DocsMode::Read);
    assert_eq!(
        read_without_hash["docs/r/one.md"],
        IndexedFile {
            mtime: 0.0,
            hash: String::new(),
            mode: "read".to_string(),
        }
    );

    let missing = stamp_indexed_files(
        &dir,
        &["src/gone.ts".to_string()],
        &graph,
        &BTreeMap::new(),
        DocsMode::Walk,
    );
    assert_eq!(
        missing["src/gone.ts"],
        IndexedFile {
            mtime: 0.0,
            hash: String::new(),
            mode: "walk".to_string(),
        }
    );
}

/// The source discovery keeps the shell's files, prunes its 12 folders, and
/// sorts the result.
#[test]
fn source_discovery_prunes_and_sorts_like_the_shell() {
    let dir = scratch("discover");
    for relative in [
        "src/a.ts",
        "src/b.test.ts",
        "src/c.d.ts",
        "src/sub/d.tsx",
        "node_modules/e.ts",
        "tests/f.ts",
        "dist/g.ts",
    ] {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
        fs::write(&path, "").expect("write the file");
    }
    let found = discover_sources(&dir)
        .iter()
        .map(|file| {
            file.strip_prefix(&dir)
                .expect("under the scratch root")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect::<Vec<_>>();
    assert_eq!(found, vec!["src/a.ts", "src/sub/d.tsx"]);
}

/// The drawer resolution: a repository holding `.contexture` is a drawer, an
/// explicit drawer without one refuses, and a repository outside any refuses.
#[test]
fn the_drawer_resolves_like_the_shell() {
    let dir = scratch("drawer");
    let inside = dir.join("inside");
    fs::create_dir_all(inside.join(".contexture")).expect("create the drawer");
    assert_eq!(
        resolve_drawer(&inside, None).expect("the repository drawer"),
        inside
    );
    let outside = dir.join("outside");
    fs::create_dir_all(&outside).expect("create the plain folder");
    assert!(matches!(
        resolve_drawer(&outside, None),
        Err(graph::LoadError::NoDrawer { .. })
    ));
    assert!(matches!(
        resolve_drawer(&inside, Some(&outside)),
        Err(graph::LoadError::NoDrawer { .. })
    ));
}

#[cfg(unix)]
fn write_stub(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, body).expect("write the stub ctx");
    let mut permissions = fs::metadata(path).expect("the stub metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("make the stub executable");
}

/// The mode choice reads the install record through the drawer, runs the read
/// verb from the drawer, and materializes its bytes for the extractor. A stub
/// that refuses `help read` falls back to the walk, as the shell does.
#[cfg(unix)]
#[test]
fn read_mode_discovers_the_docs_module_through_the_drawer() {
    let dir = scratch("mode");
    let drawer = dir.join("drawer");
    let state = drawer.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the drawer state");
    fs::write(
        state.join("docs-discipline.files"),
        "package docs-discipline\nversion 1.6.5\nmodule docsx docs\n",
    )
    .expect("write the install record");
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).expect("create the repository");
    let doc_path = dir.join("one.md");
    fs::write(
        &doc_path,
        "@doc structural one\n  repo: r\n  description: \"d\"\n",
    )
    .expect("write the doc");
    let marker = dir.join("cwd.txt");
    let stub = dir.join("stub-ctx");
    write_stub(
        &stub,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$PWD\" > '{}'\ncase \"$1\" in\n  docsx)\n    case \"$2\" in\n      help) exit 0 ;;\n      read)\n        case \"$3\" in\n          --hash) printf 'docs/r/one.md\\th1\\n'; exit 0 ;;\n          docs/r/one.md) cat '{}'; exit 0 ;;\n        esac\n        ;;\n    esac\n    ;;\nesac\nexit 1\n",
            marker.display(),
            doc_path.display()
        ),
    );
    let plan = plan_mode(&drawer, &stub, None);
    assert_eq!(plan.mode, DocsMode::Read);
    assert_eq!(plan.module.as_deref(), Some("docsx"));
    let mount = dir.join("mount");
    let loaded = load_docs(&repo, &plan, &stub, "docs", &mount).expect("the read mode");
    assert_eq!(loaded.mode, Some(DocsMode::Read));
    assert_eq!(loaded.docs.len(), 1);
    assert_eq!(loaded.hashes.get("docs/r/one.md"), Some(&"h1".to_string()));
    assert!(mount.join("docs/r/one.md").exists());
    let recorded = fs::read_to_string(&marker).expect("the stub's working folder");
    assert_eq!(
        fs::canonicalize(recorded.trim()).expect("the recorded folder"),
        fs::canonicalize(&drawer).expect("the drawer")
    );

    let refusing = dir.join("refusing-ctx");
    write_stub(&refusing, "#!/bin/sh\nexit 1\n");
    assert_eq!(plan_mode(&drawer, &refusing, None).mode, DocsMode::Walk);
    assert_eq!(
        plan_mode(&drawer, &dir.join("no-such-ctx"), None).mode,
        DocsMode::Walk
    );
}

/// The read mode's docs order is the shell extractor's: it sorts the target
/// files, so a verb answering the hashes in another order still yields the
/// sorted docs, rules, pitfalls, and doc DEFINES order.
#[cfg(unix)]
#[test]
fn read_mode_sorts_the_materialized_files_like_the_shell_extractor() {
    let dir = scratch("read-order");
    let drawer = dir.join("drawer");
    let state = drawer.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the drawer state");
    fs::write(
        state.join("docs-discipline.files"),
        "package docs-discipline\nversion 1.6.5\nmodule docsx docs\n",
    )
    .expect("write the install record");
    let repo = dir.join("repo");
    fs::create_dir_all(repo.join("docs/r")).expect("create the repository docs");
    let zeta = repo.join("docs/r/z.md");
    let alpha = repo.join("docs/r/a.md");
    fs::write(
        &zeta,
        "@doc structural zeta\n  repo: r\n  description: \"z\"\n",
    )
    .expect("write the zeta doc");
    fs::write(
        &alpha,
        "@doc structural alpha\n  repo: r\n  description: \"a\"\n",
    )
    .expect("write the alpha doc");
    let stub = dir.join("stub-ctx");
    write_stub(
        &stub,
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n  docsx)\n    case \"$2\" in\n      help) exit 0 ;;\n      read)\n        case \"$3\" in\n          --hash) printf 'docs/r/z.md\\thz\\ndocs/r/a.md\\tha\\n'; exit 0 ;;\n          docs/r/z.md) cat '{}' ; exit 0 ;;\n          docs/r/a.md) cat '{}' ; exit 0 ;;\n        esac\n        ;;\n    esac\n    ;;\nesac\nexit 1\n",
            zeta.display(),
            alpha.display()
        ),
    );
    let plan = plan_mode(&drawer, &stub, None);
    assert_eq!(plan.mode, DocsMode::Read);
    let mount = dir.join("mount");
    let loaded = load_docs(&repo, &plan, &stub, "docs", &mount).expect("the read mode");
    assert_eq!(
        loaded
            .docs
            .iter()
            .map(|doc| doc.file.as_str())
            .collect::<Vec<_>>(),
        ["docs/r/a.md", "docs/r/z.md"]
    );
}

/// The mini repository through the walk mode matches the shell loader's frozen
/// reference exactly: the six symbols, the 21 edges in rowid order, the doc,
/// its two rules and one pitfall, and the four indexed files' hashes.
#[test]
fn the_mini_repository_matches_the_shell_loader() {
    let dir = scratch("mini");
    let root = dir.join("mini-repo");
    copy_tree(&mini_fixture(), &root);
    fs::create_dir_all(root.join(".contexture")).expect("make the scratch a drawer");
    let drawer = resolve_drawer(&root, None).expect("the scratch drawer");
    let plan = plan_mode(&drawer, &dir.join("no-such-ctx"), None);
    assert_eq!(plan.mode, DocsMode::Walk);
    let mount = dir.join("mount");
    let loaded =
        load_docs(&root, &plan, &dir.join("no-such-ctx"), "docs", &mount).expect("the walk mode");
    assert_eq!(loaded.docs.len(), 1);
    assert_eq!(loaded.rules.len(), 2);
    assert_eq!(loaded.pitfalls.len(), 1);

    let files = discover_sources(&root);
    assert_eq!(files.len(), 3);
    let extracted = graph::extract_files(&files, &root).expect("the mini sources extract");
    let sources = graph::sources_of(&root, &files);
    let mut graph = build_graph(
        sources.clone(),
        extracted.symbols,
        extracted.edges,
        loaded.docs,
        loaded.rules,
        loaded.pitfalls,
    );

    assert_eq!(graph.symbols.len(), 6);
    assert_eq!(graph.edges.len(), 21);
    let kinds = |kind: &str| graph.edges.iter().filter(|edge| edge.kind == kind).count();
    assert_eq!(kinds("CALLS"), 5);
    assert_eq!(kinds("DEFINES"), 7);
    assert_eq!(kinds("GOVERNS"), 2);
    assert_eq!(kinds("WARNS"), 1);
    assert_eq!(kinds("COVERS"), 6);

    let reference = load_reference(
        &fixture().join("symbols.jsonl"),
        &fixture().join("edges.jsonl"),
    )
    .expect("the frozen symbol and edge reference");
    assert_eq!(graph.symbols, reference.symbols);
    assert_eq!(graph.edges, reference.edges);
    let docs_reference = load_docs_reference(
        &fixture().join("docs.jsonl"),
        &fixture().join("rules.jsonl"),
        &fixture().join("pitfalls.jsonl"),
    )
    .expect("the frozen docs reference");
    assert_eq!(graph.docs, docs_reference.docs);
    assert_eq!(graph.rules, docs_reference.rules);
    assert_eq!(graph.pitfalls, docs_reference.pitfalls);

    let meta = graph::graph_meta(&root, &root, "docs", DocsMode::Walk);
    let indexed = stamp_indexed_files(&root, &sources, &graph, &loaded.hashes, DocsMode::Walk);
    graph = graph.with_meta(meta).with_indexed_files(indexed);
    assert_eq!(
        graph.graph_meta.as_ref().expect("the meta").docs_mode,
        "walk"
    );
    assert_eq!(graph.indexed_files.len(), 4);
    for (file, hash) in [
        (
            "docs/orders/order-flow.md",
            "35ff0a9b5669b2578e5c59369ed954319ce495e6d8fb0f7b4c11bd819c7e1abf",
        ),
        (
            "src/cart/store.ts",
            "42a4f2a087c07c20e219145d7a358f82e2044f080f12ac84b3423f18e5cbb0b4",
        ),
        (
            "src/orders/price.ts",
            "01505c18e6e697ae62ac9bdfec78d8a299053bd23270e5df860a4d257ef96848",
        ),
        (
            "src/orders/validate.ts",
            "f6eb7513f24b0511ee6f959e9654451c5e8c00d5bd8a95fa92c52c92b4ab1c39",
        ),
    ] {
        let file = graph.indexed_files.get(file).expect("an indexed file");
        assert_eq!(file.hash, hash);
        assert_eq!(file.mode, "walk");
        assert!(file.mtime > 0.0);
    }
}

/// The 61-file corpus artifacts through the loader keep the reference's 380
/// symbols and 1,309 edges exactly; no docs side means no derived edge.
#[test]
fn the_corpus_artifacts_keep_the_reference_rows() {
    let reference_fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reference");
    let reference = load_reference(
        &reference_fixture.join("symbols.jsonl"),
        &reference_fixture.join("edges.jsonl"),
    )
    .expect("the corpus reference");
    let graph = build_graph(
        Vec::new(),
        reference.symbols.clone(),
        reference.edges.clone(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(graph.symbols.len(), 380);
    assert_eq!(graph.edges.len(), 1_309);
    assert_eq!(graph.symbols, reference.symbols);
    assert_eq!(graph.edges, reference.edges);
}
