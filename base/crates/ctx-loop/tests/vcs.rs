//! The version-control answer over scratch git repositories: a repository on a branch, one
//! detached from every branch, and a folder git cannot answer for. Only git is started.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ctx_core::contract::{Ask, Lacked};
use ctx_loop::store::Store;

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn scratch(label: &str) -> PathBuf {
    let dir = workspace()
        .join(".contexture/tmp/writing-bootstrap")
        .join(format!("vcs-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the scratch repository folder");
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let s = Command::new("git")
        .args(["-C"])
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "ctx-test")
        .env("GIT_AUTHOR_EMAIL", "ctx-test@example.invalid")
        .env("GIT_COMMITTER_NAME", "ctx-test")
        .env("GIT_COMMITTER_EMAIL", "ctx-test@example.invalid")
        .output()
        .expect("git starts");
    assert!(
        s.status.success(),
        "git {args:?} refused: {}",
        String::from_utf8_lossy(&s.stderr)
    );
}

fn bytes(p: &Path) -> Vec<u8> {
    ctx_storage::sys::os_bytes(p.as_os_str())
}

#[test]
fn the_branch_line_reads_a_scratch_repositorys_branch() {
    let dir = scratch("branch");
    git(&dir, &["init", "-q", "-b", "feature/scratch"]);
    fs::write(dir.join("seed"), "x\n").expect("the seed file");
    git(&dir, &["add", "seed"]);
    git(&dir, &["commit", "-q", "-m", "seed"]);
    assert_eq!(
        ctx_loop::vcs::branch(&bytes(&dir)),
        b"feature/scratch".to_vec()
    );
}

#[test]
fn a_detached_head_reads_the_line_todays_bootstrap_stored() {
    let dir = scratch("detached");
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("seed"), "x\n").expect("the seed file");
    git(&dir, &["add", "seed"]);
    git(&dir, &["commit", "-q", "-m", "seed"]);
    git(&dir, &["checkout", "-q", "--detach"]);
    assert_eq!(
        ctx_loop::vcs::branch(&bytes(&dir)),
        b"HEAD (no branch)".to_vec()
    );
}

#[test]
fn a_folder_git_cannot_answer_for_reads_none() {
    let dir = scratch("gone").join("no-such-folder");
    assert_eq!(ctx_loop::vcs::branch(&bytes(&dir)), b"none".to_vec());
}

#[test]
fn the_loop_answers_the_version_control_lack() {
    let dir = scratch("fetch");
    git(&dir, &["init", "-q", "-b", "fetch-branch"]);
    fs::write(dir.join("seed"), "x\n").expect("the seed file");
    git(&dir, &["add", "seed"]);
    git(&dir, &["commit", "-q", "-m", "seed"]);
    let store = Store::open(&bytes(&dir), b"unit");
    match ctx_loop::fetch::answer(&store, b"", &Lacked::VersionControl) {
        Ok(Ask::VersionControl { branch }) => assert_eq!(branch, b"fetch-branch".to_vec()),
        other => panic!("expected the branch line, got {other:?}"),
    }
}
