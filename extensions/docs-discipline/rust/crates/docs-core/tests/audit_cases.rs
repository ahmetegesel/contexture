//! The audit engine's behavior cases from the shell suite, re-bound to the Rust engine and
//! checked against `docs-audit.awk` byte for byte: the same rc, the same stderr, the same
//! silence. The awk engine stays the oracle here only; the product path never starts it.
#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use docs_core::audit::{self, Report};
use docs_core::grammar::Grammar;

const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tests");
const GRAMMAR_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../.contexture/extensions/modules/docs/scripts/doc.grammar"
);
const AWK_ENGINE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../.contexture/extensions/modules/docs/scripts/docs-audit.awk"
);

fn grammar() -> Grammar {
    Grammar::parse(&fs::read_to_string(GRAMMAR_PATH).expect("grammar")).expect("schema")
}

fn scratch(label: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("audit-cases");
    let dir = base.join(format!("{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(TESTS).join(rel)
}

fn files(dir: &Path, repo: Option<&str>) -> Vec<PathBuf> {
    let docs = dir.join("docs");
    let mut out = Vec::new();
    let mut repos: Vec<PathBuf> = fs::read_dir(&docs)
        .expect("docs")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.is_dir())
        .collect();
    repos.sort();
    for repo_dir in repos {
        if repo.is_some_and(|r| repo_dir.file_name().is_some_and(|n| n != r)) {
            continue;
        }
        let mut docs_in: Vec<PathBuf> = fs::read_dir(&repo_dir)
            .expect("repo")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .collect();
        docs_in.sort();
        out.extend(docs_in);
    }
    out
}

fn awk(dir: &Path, paths: &[PathBuf]) -> Report {
    let mut cmd = Command::new("awk");
    cmd.arg("-f").arg(AWK_ENGINE);
    for p in paths {
        cmd.arg(p);
    }
    cmd.current_dir(dir)
        .env("DOCS_TEMPLATE", GRAMMAR_PATH)
        .env("LC_ALL", "C");
    let out = cmd.output().expect("awk");
    Report {
        stderr: out.stderr,
        rc: out.status.code().unwrap_or(1),
    }
}

fn rust(paths: &[PathBuf]) -> Report {
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    audit::audit_files(&refs, &grammar())
}

/// The engine and the oracle agree on the bytes, or the case names the difference.
fn same(dir: &Path, paths: &[PathBuf]) -> Report {
    let expected = awk(dir, paths);
    let actual = rust(paths);
    assert!(
        actual.stderr == expected.stderr,
        "stderr differs:\nrust: {}\nawk:  {}",
        String::from_utf8_lossy(&actual.stderr),
        String::from_utf8_lossy(&expected.stderr)
    );
    assert_eq!(actual.rc, expected.rc, "rc differs");
    actual
}

#[test]
fn the_sample_reads_clean_silent_and_rc_zero() {
    let dir = PathBuf::from(TESTS).join("sample");
    let paths = files(&dir, None);
    assert!(paths.len() >= 5);
    let report = same(&dir, &paths);
    assert_eq!(
        report,
        Report {
            stderr: Vec::new(),
            rc: 0
        }
    );
}

#[test]
fn ec1_one_id_namespace_per_repo_across_kinds() {
    let dir = PathBuf::from(TESTS).join("fixtures/engine");
    let paths = files(&dir, Some("etest"));
    let report = same(&dir, &paths);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1);
    assert!(
        text.contains(":8: error: duplicate id 'idone-r1' in repo 'etest' (first seen at ")
            && text.contains("idtwo.md:8")
            && text.contains("idone.md:9"),
        "{text}"
    );
}

#[test]
fn ec1_null_the_same_ids_in_two_repos_read_clean() {
    let dir = scratch("two-repos");
    let idone = dir.join("docs/etest/idone.md");
    fs::create_dir_all(idone.parent().expect("parent")).expect("dirs");
    fs::copy(fixture("fixtures/engine/docs/etest/idone.md"), &idone).expect("copy");
    let idtwo = fs::read_to_string(fixture("fixtures/engine/docs/etest/idtwo.md")).expect("read");
    let to = dir.join("docs/eother/idtwo.md");
    fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
    fs::write(&to, idtwo.replace("repo: etest", "repo: eother")).expect("write");
    let paths = vec![idone, to];
    let report = same(&dir, &paths);
    assert_eq!(report.rc, 0);
    assert!(report.stderr.is_empty());
}

#[test]
fn ec7_the_pitfall_schema_comes_from_the_grammar() {
    let dir = PathBuf::from(TESTS).join("fixtures/engine");
    let paths = files(&dir, Some("ebad"));
    let report = same(&dir, &paths);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1);
    assert!(
        text.contains("pitfall 'badpf-p1' class must be one of: bug tech-debt gotcha drift-risk (got 'urgent')"),
        "{text}"
    );
    assert!(
        text.contains("pitfall 'badpf-p1' missing 'trigger:'"),
        "{text}"
    );
}

#[test]
fn an_unknown_block_header_is_refused() {
    let dir = scratch("block");
    let to = dir.join("docs/workspace/badblock.md");
    fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
    fs::copy(fixture("write/bad-block.md"), &to).expect("copy");
    let report = same(&dir, &[to]);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1);
    assert!(text.contains("unknown block header '@bogus'"), "{text}");
}

#[test]
fn a_line_number_an_invalid_kind_and_a_slug_mismatch_are_refused() {
    let dir = scratch("header");
    let unit = fs::read_to_string(fixture("write/unit.md")).expect("read");
    let mut paths = Vec::new();
    for (name, text) in [
        ("unit.md", unit.replace("\"firstSym\"", "\"file.sh:12\"")),
        (
            "kind.md",
            unit.replace("@doc capability unit", "@doc bogus kind"),
        ),
        (
            "named.md",
            unit.replace("@doc capability unit", "@doc capability other"),
        ),
    ] {
        let to = dir.join("docs/workspace").join(name);
        fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
        fs::write(&to, text).expect("write");
        paths.push(to);
    }
    let report = same(&dir, &paths);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1);
    assert!(
        text.contains("evidence must be greppable code symbols, never line numbers"),
        "{text}"
    );
    assert!(text.contains("error: invalid doc kind 'bogus'"), "{text}");
    assert!(
        text.contains("error: slug 'other' does not match filename 'named'"),
        "{text}"
    );
}

#[test]
fn w42_an_id_another_doc_of_the_repo_holds() {
    let dir = scratch("dup");
    let unit = fs::read_to_string(fixture("write/unit.md")).expect("read");
    let unit = unit.replace("repo: wtest", "repo: workspace");
    let dup = fs::read_to_string(fixture("write/dup.md"))
        .expect("read")
        .replace("repo: wtest", "repo: workspace");
    for (name, text) in [("unit.md", unit.clone()), ("dup.md", dup.clone())] {
        let to = dir.join("docs/workspace").join(name);
        fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
        fs::write(&to, text).expect("write");
    }
    let paths = files(&dir, Some("workspace"));
    assert_eq!(same(&dir, &paths).rc, 0);
    let unit_path = dir.join("docs/workspace/unit.md");
    fs::write(
        &unit_path,
        unit.replace("  - id: unit-p1", "  - id: unit-p5"),
    )
    .expect("write");
    let report = same(&dir, &paths);
    assert_eq!(report.rc, 1);
    assert!(
        String::from_utf8_lossy(&report.stderr).contains("duplicate id 'unit-p5'"),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
}

#[test]
fn a_line_number_evidence_with_the_l_form_reads_in_both_engines() {
    let dir = scratch("evidence-L");
    let unit = fs::read_to_string(fixture("write/unit.md")).expect("read");
    let to = dir.join("docs/workspace/unit.md");
    fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
    fs::write(&to, unit.replace("\"firstSym\"", "\"file:L9x\"")).expect("write");
    let report = same(&dir, &[to]);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1);
    assert!(
        text.contains("evidence must be greppable code symbols, never line numbers"),
        "{text}"
    );
}

#[test]
fn an_opaque_id_reads_as_one_id() {
    let dir = scratch("opaque");
    let unit = fs::read_to_string(fixture("write/unit.md"))
        .expect("read")
        .replace("repo: wtest", "repo: workspace")
        .replace("  - id: unit-p1", "  - id: unit-p-kb1uj");
    let dup = fs::read_to_string(fixture("write/dup.md"))
        .expect("read")
        .replace("repo: wtest", "repo: workspace");
    for (name, text) in [("unit.md", unit), ("dup.md", dup.clone())] {
        let to = dir.join("docs/workspace").join(name);
        fs::create_dir_all(to.parent().expect("parent")).expect("dirs");
        fs::write(&to, text).expect("write");
    }
    let paths = files(&dir, Some("workspace"));
    assert_eq!(same(&dir, &paths).rc, 0);
    let dup_path = dir.join("docs/workspace/dup.md");
    fs::write(
        &dup_path,
        dup.replace("  - id: unit-p5", "  - id: unit-p-kb1uj"),
    )
    .expect("write");
    let report = same(&dir, &paths);
    assert_eq!(report.rc, 1);
    assert!(
        String::from_utf8_lossy(&report.stderr).contains(
            ":26: error: duplicate id 'unit-p-kb1uj' in repo 'workspace' (first seen at "
        ) && String::from_utf8_lossy(&report.stderr).contains("dup.md:6"),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
}
