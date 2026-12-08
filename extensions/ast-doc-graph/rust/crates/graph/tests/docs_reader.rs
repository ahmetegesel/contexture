//! The docs reading path: the read verb's hash and bytes forms, the mount the
//! extractor reads, the docs module's discovery, and the walk fallback with the
//! shell index's exclusion folders pruned.
//!
//! The read-mode cases run a stub `ctx` in the lane's scratch, never the live
//! drawer, so no case touches the workspace's corpus or needs its modules.

use std::fs;
use std::path::{Path, PathBuf};

use graph::walk_corpus;
#[cfg(unix)]
use graph::{discover_docs_module, docs_module_candidates, DocsReadError, DocsReader};

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-2/rust-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

#[cfg(unix)]
fn write_stub(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("stub-ctx");
    fs::write(&path, body).expect("write the stub ctx");
    let mut permissions = fs::metadata(&path)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("make the stub executable");
    path
}

#[cfg(unix)]
#[test]
fn read_hashes_parses_the_verb_list() {
    let dir = scratch("reader-hashes");
    let stub = write_stub(
        &dir,
        "#!/bin/sh\ncase \"$3\" in\n  --hash) printf 'docs/alpha/one.md\\th1\\ndocs/beta/two.md\\th2\\n'; exit 0 ;;\nesac\nexit 1\n",
    );
    let reader = DocsReader::new(&stub, "docs", &dir);
    let hashes = reader.hashes().expect("the hash list");
    assert_eq!(hashes.len(), 2);
    assert_eq!(hashes[0].address, "docs/alpha/one.md");
    assert_eq!(hashes[0].sha256, "h1");
    assert_eq!(hashes[1].address, "docs/beta/two.md");
    assert_eq!(reader.module(), "docs");
}

#[cfg(unix)]
#[test]
fn read_hashes_treats_rc_1_as_an_empty_corpus() {
    let dir = scratch("reader-empty");
    let stub = write_stub(&dir, "#!/bin/sh\nexit 1\n");
    let reader = DocsReader::new(&stub, "docs", &dir);
    assert!(reader.hashes().expect("an empty corpus").is_empty());
}

#[cfg(unix)]
#[test]
fn read_hashes_names_a_storage_failure() {
    let dir = scratch("reader-failure");
    let stub = write_stub(&dir, "#!/bin/sh\necho 'storage unavailable' >&2\nexit 2\n");
    let reader = DocsReader::new(&stub, "docs", &dir);
    let error = reader.hashes().expect_err("a storage failure refuses");
    let message = error.to_string();
    assert!(message.contains("rc 2"), "{message}");
    assert!(message.contains("storage unavailable"), "{message}");
    assert!(matches!(error, DocsReadError::Verb { .. }));
}

#[cfg(unix)]
#[test]
fn read_hashes_refuses_a_line_without_an_address_and_a_hash() {
    let dir = scratch("reader-protocol");
    let stub = write_stub(
        &dir,
        "#!/bin/sh\ncase \"$3\" in\n  --hash) printf 'docs/alpha/one.md h1\\n'; exit 0 ;;\nesac\nexit 1\n",
    );
    let reader = DocsReader::new(&stub, "docs", &dir);
    let error = reader.hashes().expect_err("a malformed line refuses");
    assert!(matches!(error, DocsReadError::Protocol { .. }));
    assert!(error.to_string().contains("docs/alpha/one.md h1"));
}

#[cfg(unix)]
#[test]
fn a_missing_ctx_names_the_spawn_failure() {
    let dir = scratch("reader-spawn");
    let reader = DocsReader::new(dir.join("no-such-ctx"), "docs", &dir);
    let error = reader.hashes().expect_err("a missing program refuses");
    assert!(matches!(error, DocsReadError::Spawn { .. }));
    assert!(error.to_string().contains("no-such-ctx"));
}

#[cfg(unix)]
#[test]
fn bytes_return_exactly_the_stored_bytes() {
    let dir = scratch("reader-bytes");
    let content = "@doc structural one\r\n  repo: r\r\n  description: \"d\"\n";
    fs::write(dir.join("one.md"), content).expect("write the doc bytes");
    let stub = write_stub(
        &dir,
        "#!/bin/sh\nhere=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\ncase \"$3\" in\n  docs/alpha/one.md) cat \"$here/one.md\"; exit 0 ;;\nesac\nexit 1\n",
    );
    let reader = DocsReader::new(&stub, "docs", &dir);
    assert_eq!(
        reader.bytes("docs/alpha/one.md").expect("the doc bytes"),
        content.as_bytes()
    );
    let error = reader
        .bytes("docs/alpha/missing.md")
        .expect_err("a missing doc refuses");
    assert!(error.to_string().contains("docs/alpha/missing.md"));
}

#[cfg(unix)]
#[test]
fn materialize_writes_each_doc_at_its_logical_address() {
    let dir = scratch("reader-materialize");
    fs::write(dir.join("one.md"), "one\n").expect("write doc one");
    fs::write(dir.join("two.md"), "two\n").expect("write doc two");
    let stub = write_stub(
        &dir,
        "#!/bin/sh\nhere=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\ncase \"$3\" in\n  docs/alpha/one.md) cat \"$here/one.md\"; exit 0 ;;\n  docs/beta/two.md) cat \"$here/two.md\"; exit 0 ;;\nesac\nexit 1\n",
    );
    let reader = DocsReader::new(&stub, "docs", &dir);
    let out = dir.join("mount");
    let addresses = [
        "notes/skipped.md".to_string(),
        "docs/alpha/one.md".to_string(),
        "docs/beta/two.md".to_string(),
    ];
    let written = reader.materialize(&addresses, &out).expect("materialize");
    assert_eq!(written, 2);
    assert_eq!(
        fs::read_to_string(out.join("docs/alpha/one.md")).expect("doc one"),
        "one\n"
    );
    assert_eq!(
        fs::read_to_string(out.join("docs/beta/two.md")).expect("doc two"),
        "two\n"
    );
    assert!(!out.join("notes/skipped.md").exists());
}

#[cfg(unix)]
#[test]
fn materialize_refuses_an_address_that_leaves_the_mount() {
    let dir = scratch("reader-unsafe");
    let stub = write_stub(&dir, "#!/bin/sh\nexit 1\n");
    let reader = DocsReader::new(&stub, "docs", &dir);
    let error = reader
        .materialize(&["docs/../escape.md".to_string()], &dir.join("mount"))
        .expect_err("an escaping address refuses");
    assert!(matches!(error, DocsReadError::UnsafeAddress { .. }));
}

#[cfg(unix)]
#[test]
fn discovery_finds_the_docs_module_by_its_original_name_and_read_probe() {
    let dir = scratch("reader-discovery");
    let state = dir.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the state folder");
    fs::write(
        state.join("other.files"),
        "package other\nversion 1.0.0\nmodule other other\n",
    )
    .expect("write the other record");
    fs::write(
        state.join("docs-discipline.files"),
        "package docs-discipline\nversion 1.0.0\nmodule docsx docs\n",
    )
    .expect("write the docs record");
    let stub = write_stub(
        &dir,
        "#!/bin/sh\nif [ \"$2\" = help ] && [ -f \"$(dirname -- \"$0\")/answers-help\" ]; then exit 0; fi\nexit 1\n",
    );
    assert_eq!(docs_module_candidates(&dir), ["docsx"]);
    assert_eq!(discover_docs_module(&stub, &dir), None);
    fs::write(dir.join("answers-help"), "").expect("mark the module answering");
    assert_eq!(discover_docs_module(&stub, &dir).as_deref(), Some("docsx"));
}

#[cfg(unix)]
#[test]
fn discovery_reads_only_the_original_name_docs() {
    let dir = scratch("reader-discovery-names");
    let state = dir.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the state folder");
    fs::write(
        state.join("notes.files"),
        "package notes\nversion 1.0.0\nmodule notes notes\n",
    )
    .expect("write the notes record");
    assert!(docs_module_candidates(&dir).is_empty());
}

#[test]
fn walk_reads_the_docs_folder_whole() {
    let dir = scratch("walk-docs");
    for relative in [
        "docs/a.md",
        "docs/sub/b.md",
        "docs/node_modules/c.md",
        "docs/tests/d.md",
        "docs/.contexture/e.md",
        "docs/notes.txt",
        "README.md",
    ] {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
        fs::write(&path, "").expect("write the file");
    }
    assert_eq!(
        walk_corpus(&dir),
        [
            dir.join("docs/.contexture/e.md"),
            dir.join("docs/a.md"),
            dir.join("docs/node_modules/c.md"),
            dir.join("docs/sub/b.md"),
            dir.join("docs/tests/d.md"),
        ]
    );
}

#[test]
fn walk_falls_back_to_the_root_and_prunes_the_excluded_folders() {
    let dir = scratch("walk-root");
    for relative in [
        "README.md",
        "guide/intro.md",
        "node_modules/x.md",
        "tests/y.md",
        ".worktrees/z.md",
    ] {
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
        fs::write(&path, "").expect("write the file");
    }
    assert_eq!(
        walk_corpus(&dir),
        [dir.join("README.md"), dir.join("guide/intro.md")]
    );
}
