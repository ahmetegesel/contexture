//! The check engine against the twelve committed capture deltas: the same corpus, the same
//! delta, the same bytes the shell engine's goldens hold. The fixture is the sample corpus in a
//! folder git does not track its docs under, so every claimant reads untracked, as in the
//! engine-level capture the goldens came from.
#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};

use docs_core::check::{self, Spec};
use docs_core::corpus::Item;
use docs_core::delta;

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests")
}

fn doc_items(root: &Path) -> Vec<Item> {
    let mut repos: Vec<String> = fs::read_dir(root)
        .expect("the sample docs")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .file_type()
                .ok()?
                .is_dir()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect();
    repos.sort();
    let mut items = Vec::new();
    for repo in repos {
        let dir = root.join(&repo);
        let mut files: Vec<String> = fs::read_dir(&dir)
            .expect("a sample repo")
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().to_string_lossy().into_owned();
                name.ends_with(".md").then_some(name)
            })
            .collect();
        files.sort();
        for file in files {
            let slug = file.strip_suffix(".md").unwrap_or(&file).to_string();
            items.push(Item {
                key: format!("{repo}/{slug}").into_bytes(),
                bytes: fs::read(dir.join(&file)).expect("a sample doc"),
            });
        }
    }
    items
}

/// The sample corpus copied out of the repository, so the claimant trackedness probe reads
/// every claimant untracked as the engine-level capture did.
fn corpus_root() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("check-corpus-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let source = tests_dir().join("sample/docs");
    for repo in fs::read_dir(&source).expect("the sample docs") {
        let repo = repo.expect("a repo");
        let target = root.join(repo.file_name());
        fs::create_dir_all(&target).expect("the corpus root");
        for file in fs::read_dir(repo.path()).expect("a sample repo") {
            let file = file.expect("a doc");
            fs::copy(file.path(), target.join(file.file_name())).expect("a doc copy");
        }
    }
    // seal the claimant trackedness probe in the fixture: the target folder sits inside this
    // repository, so without its own repository the probe would read the enclosing one
    assert!(delta::git(&root, &[b"init", b"-q"]).is_some());
    root
}

fn golden(name: &str) -> (i32, String, String) {
    let path = tests_dir()
        .join("unit/expected/check")
        .join(format!("{name}.txt"));
    let text = fs::read_to_string(path).expect("a golden");
    let (rc_line, rest) = text.split_once('\n').expect("rc line");
    let rc: i32 = rc_line
        .strip_prefix("rc=")
        .expect("rc=")
        .trim()
        .parse()
        .expect("a number");
    let (stdout, stderr) = rest.split_once("--- stderr\n").expect("the stderr marker");
    let stdout = stdout
        .strip_prefix("--- stdout\n")
        .expect("the stdout marker");
    (rc, stdout.to_string(), stderr.to_string())
}

const CASES: &[(&str, &str)] = &[
    (
        "01-widget-with-doc",
        "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/widgets.md\n",
    ),
    ("02-uncovered-cs", "A\tprojects/demo/src/loose/Unknown.cs\n"),
    (
        "03-widget-alone",
        "M\tprojects/demo/src/widgets/Widget.cs\n",
    ),
    (
        "04-widget-with-platform",
        "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/platform.md\n",
    ),
    (
        "05-deleted-with-doc",
        "D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n",
    ),
    (
        "06-deleted-alone",
        "D\tprojects/demo/src/widgets/Widget.cs\n",
    ),
    ("07-uncovered-py", "A\tprojects/demo/src/tools/report.py\n"),
    (
        "08-claimant-rides",
        "M\tprojects/demo-orders/src/order/validate.ts\ndocs/demo-orders/order-flow.md\n",
    ),
    (
        "09-claimant-alone",
        "M\tprojects/demo-orders/src/order/validate.ts\n",
    ),
    (
        "10-uncovered-ts",
        "A\tprojects/demo-orders/src/tools/report.ts\n",
    ),
    (
        "11-workspace-doc-rides",
        "M\tprojects/demo-orders/src/order/validate.ts\ndocs/workspace/system-map.md\n",
    ),
    ("12-test-script", "M\ttests/run.sh\n"),
];

#[test]
fn the_twelve_capture_deltas_read_the_goldens_bytes() {
    let root = corpus_root();
    let items = doc_items(&root);
    for (name, delta_text) in CASES {
        let delta = delta::decode(delta_text.as_bytes(), b"");
        let report = check::run(&Spec {
            docs: &items,
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b"docs",
            logical_rides: true,
            root: &root,
            notice_label: "[CHECK NOTICE]",
        });
        let (rc, stdout, stderr) = golden(name);
        assert_eq!(report.rc, rc, "{name}: rc");
        assert_eq!(
            String::from_utf8_lossy(&report.stdout),
            stdout,
            "{name}: stdout"
        );
        assert_eq!(
            String::from_utf8_lossy(&report.stderr),
            stderr,
            "{name}: stderr"
        );
    }
}

#[test]
fn the_matrix_reads_the_eight_scenario_verdicts() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dir = root.join(format!("check-matrix-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("docs/demo")).expect("fixture");
    fs::write(
        dir.join("docs/demo/widgets.md"),
        "@doc capability widgets\n  repo: demo\n  description: \"Widget catalog and rendering.\"\n  sources: [src/widgets/*.cs]\n",
    )
    .expect("widgets");
    fs::write(
        dir.join("docs/demo/platform.md"),
        "@doc structural platform\n  repo: demo\n  description: \"Shared platform services.\"\n  sources: [src/widgets/Widget.cs]\n",
    )
    .expect("platform");
    // the matrix plants its own repository and tracks the two docs, as the gate's matrix does
    assert!(delta::git(&dir, &[b"init", b"-q"]).is_some());
    assert!(delta::git(
        &dir,
        &[b"add", b"docs/demo/widgets.md", b"docs/demo/platform.md"]
    )
    .is_some());
    let items = vec![
        Item {
            key: b"demo/platform".to_vec(),
            bytes: fs::read(dir.join("docs/demo/platform.md")).expect("platform"),
        },
        Item {
            key: b"demo/widgets".to_vec(),
            bytes: fs::read(dir.join("docs/demo/widgets.md")).expect("widgets"),
        },
    ];
    let cases = [
        ("1", 0, ""),
        (
            "2",
            0,
            "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/widgets.md\n",
        ),
        ("3", 1, "A\tprojects/demo/src/loose/Unknown.cs\n"),
        ("4", 1, "M\tprojects/demo/src/widgets/Widget.cs\n"),
        (
            "5",
            0,
            "M\tprojects/demo/src/widgets/Widget.cs\ndocs/demo/platform.md\n",
        ),
        (
            "6",
            0,
            "D\tprojects/demo/src/widgets/OldWidget.cs\ndocs/demo/widgets.md\n",
        ),
        ("7", 1, "D\tprojects/demo/src/widgets/Widget.cs\n"),
        ("8", 1, "A\tprojects/demo/src/tools/report.py\n"),
    ];
    for (name, expected, text) in cases {
        let delta = delta::decode(text.as_bytes(), b"");
        let report = check::run(&Spec {
            docs: &items,
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b"docs",
            logical_rides: false,
            root: &dir,
            notice_label: "[CHECK NOTICE]",
        });
        assert_eq!(report.rc, expected, "scenario {name}");
    }
    let _ = fs::remove_dir_all(&dir);
}
