//! The load verb: the mode it chooses and prints, the drawer it reads the docs
//! module through, and the store it writes with graph_meta and indexed_files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-3/cli-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run the ast-doc-graph binary")
}

#[cfg(unix)]
fn option(path: &Path) -> String {
    path.to_str().expect("a utf8 path").to_string()
}

#[test]
fn load_prints_the_walk_mode_and_writes_meta_and_indexed_files() {
    let dir = scratch("load-walk");
    fs::create_dir_all(dir.join(".contexture")).expect("make the scratch a drawer");
    fs::create_dir_all(dir.join("src")).expect("create the source folder");
    fs::write(
        dir.join("src/one.ts"),
        "export function addOne(value: number): number {\n  return value + 1;\n}\n",
    )
    .expect("write the source");

    let load = run(&dir, &["load", "--root", "."]);
    assert!(
        load.status.success(),
        "load: {}",
        String::from_utf8_lossy(&load.stderr)
    );
    let out = String::from_utf8_lossy(&load.stdout);
    assert!(out.contains("MODE: walk"), "{out}");
    assert!(out.contains("SYMBOLS: 1"), "{out}");
    assert!(out.contains("EDGES: 1"), "{out}");
    assert!(out.contains("INDEXED_FILES: 1"), "{out}");

    let stats = run(&dir, &["stats"]);
    assert!(
        stats.status.success(),
        "stats: {}",
        String::from_utf8_lossy(&stats.stderr)
    );
    let stats_out = String::from_utf8_lossy(&stats.stdout);
    assert!(stats_out.contains("FORMAT: graph/1"), "{stats_out}");
    assert!(stats_out.contains("SYMBOLS: 1"), "{stats_out}");

    let store = dir.join(".contexture/cache/ast-doc-graph/graph.json");
    let text = fs::read_to_string(&store).expect("the loader store");
    assert!(text.contains("\"graph_meta\""), "{text}");
    assert!(text.contains("\"indexed_files\""), "{text}");
    assert!(text.contains("\"docs_mode\":\"walk\""), "{text}");
    assert!(text.contains("\"src/one.ts\""), "{text}");
}

#[test]
fn load_refuses_a_repository_outside_a_drawer() {
    let dir = scratch("load-no-drawer");
    fs::create_dir_all(dir.join("src")).expect("create the source folder");
    fs::write(
        dir.join("src/one.ts"),
        "export function addOne(): number {\n  return 1;\n}\n",
    )
    .expect("write the source");
    let load = run(&dir, &["load", "--root", "."]);
    assert_eq!(load.status.code(), Some(1), "{:?}", load.status);
    let stderr = String::from_utf8_lossy(&load.stderr);
    assert!(stderr.contains("holds no .contexture folder"), "{stderr}");
}

#[cfg(unix)]
#[test]
fn load_prints_the_read_mode_and_stamps_the_logical_address() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("load-read");
    let drawer = dir.join("drawer");
    let state = drawer.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the drawer state");
    fs::write(
        state.join("docs-discipline.files"),
        "package docs-discipline\nversion 1.6.5\nmodule docsx docs\n",
    )
    .expect("write the install record");
    let repo = dir.join("repo");
    fs::create_dir_all(repo.join("src")).expect("create the repository");
    fs::write(
        repo.join("src/one.ts"),
        "export function addOne(value: number): number {\n  return value + 1;\n}\n",
    )
    .expect("write the source");
    let doc = dir.join("one.md");
    fs::write(
        &doc,
        "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n\n@contract\n  - rule: \"One rule\"\n    evidence: \"addOne\"\n",
    )
    .expect("write the doc");
    let stub = dir.join("stub-ctx");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  docsx)\n    case \"$2\" in\n      help) exit 0 ;;\n      read)\n        case \"$3\" in\n          --hash) printf 'docs/r/one.md\\th1\\n'; exit 0 ;;\n          docs/r/one.md) cat '{}'; exit 0 ;;\n        esac\n        ;;\n    esac\n    ;;\nesac\nexit 1\n",
            doc.display()
        ),
    )
    .expect("write the stub ctx");
    let mut permissions = fs::metadata(&stub)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&stub, permissions).expect("make the stub executable");

    let mount = dir.join("mount");
    let load = run(
        &repo,
        &[
            "load",
            "--root",
            ".",
            "--drawer",
            &option(&drawer),
            "--ctx",
            &option(&stub),
            "--mount",
            &option(&mount),
        ],
    );
    assert!(
        load.status.success(),
        "load read: {}",
        String::from_utf8_lossy(&load.stderr)
    );
    let out = String::from_utf8_lossy(&load.stdout);
    assert!(out.contains("MODE: read"), "{out}");
    assert!(out.contains("MODULE: docsx"), "{out}");
    assert!(out.contains("DOCS: 1"), "{out}");
    assert!(out.contains("GOVERNS: 1"), "{out}");
    assert!(out.contains("COVERS: 2"), "{out}");
    assert!(out.contains("INDEXED_FILES: 2"), "{out}");
    assert!(mount.join("docs/r/one.md").exists());

    let text = fs::read_to_string(repo.join(".contexture/cache/ast-doc-graph/graph.json"))
        .expect("the loader store");
    assert!(text.contains("\"docs_mode\":\"read\""), "{text}");
    assert!(
        text.contains("\"docs/r/one.md\":{\"mtime\":0.0,\"hash\":\"h1\",\"mode\":\"read\"}"),
        "{text}"
    );
}
