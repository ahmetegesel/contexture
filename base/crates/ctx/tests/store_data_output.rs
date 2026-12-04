//! The store-data entry when its answer cannot reach the reader: an output that refuses the
//! write answers rc 2 with one refusal line, never rc 0 with the answer lost, and a broken pipe
//! ends the process by SIGPIPE, as both ended the shell reader's awk.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(unix)]

use std::fs;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let m = w.join(".contexture/modules/m");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("data"), "key: <a>\n").unwrap();
    w
}

fn store_data(w: &Path, arg: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.arg0("store-data")
        .arg(arg)
        .env_clear()
        .env("CTX_STORE_WORKSPACE", w)
        .stderr(Stdio::piped());
    c
}

#[test]
fn an_output_refusing_the_write_answers_rc_2() {
    let w = workspace("output-refused");
    for arg in ["m", "--list"] {
        let read_only = fs::File::open(w.join(".contexture/modules/m/data")).unwrap();
        let o = store_data(&w, arg).stdout(read_only).output().unwrap();
        assert_eq!(o.status.code(), Some(2), "{arg}");
        assert_eq!(
            String::from_utf8_lossy(&o.stderr),
            "store-data: the answer cannot be written\n",
            "{arg}"
        );
    }
}

#[test]
fn a_broken_pipe_ends_it_by_sigpipe() {
    let w = workspace("broken-pipe");
    for arg in ["m", "--list"] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let o = store_data(&w, arg).stdout(writer).output().unwrap();
        assert_eq!(o.status.signal(), Some(13), "{arg}: {:?}", o.status);
        assert!(o.stderr.is_empty(), "{arg}");
    }
}

#[test]
fn a_writable_output_takes_the_whole_answer() {
    let w = workspace("output-taken");
    let o = store_data(&w, "--list").output().unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(o.stdout, b"m\tm\n");
    assert!(o.stderr.is_empty());
}
