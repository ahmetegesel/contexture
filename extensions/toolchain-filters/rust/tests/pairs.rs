//! The extension's fixture pairs through the built binary, byte for byte.
//!
//! The harness gives the binary what the engine gives a filter: the captured text with ANSI
//! escaped stripped and NUL bytes dropped, its trailing newlines removed and one newline put back,
//! and the wrapped command's status in COMPACT_EXIT. The expected files are the engine's final
//! bytes, so the program's stdout must equal each one exactly.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Case {
    name: &'static str,
    mode: &'static str,
    exit: i32,
}

const CASES: &[Case] = &[
    Case {
        name: "cargo-test-passfail",
        mode: "cargo-test",
        exit: 0,
    },
    Case {
        name: "compiler-errors-clang",
        mode: "compiler-errors",
        exit: 0,
    },
    Case {
        name: "compiler-errors-pretty",
        mode: "compiler-errors",
        exit: 0,
    },
    Case {
        name: "compiler-errors-terse",
        mode: "compiler-errors",
        exit: 0,
    },
    Case {
        name: "go-test-passfail",
        mode: "go-test",
        exit: 0,
    },
    Case {
        name: "pytest-quiet",
        mode: "pytest",
        exit: 0,
    },
    Case {
        name: "pytest-verbose",
        mode: "pytest",
        exit: 0,
    },
    Case {
        name: "vitest-corporate",
        mode: "vitest",
        exit: 0,
    },
    Case {
        name: "vitest-jest-smoke",
        mode: "vitest",
        exit: 0,
    },
    Case {
        name: "vitest-smoke",
        mode: "vitest",
        exit: 0,
    },
    Case {
        name: "vitest-ui-trimmed",
        mode: "vitest",
        exit: 0,
    },
    Case {
        name: "mechanics/compact-false-green",
        mode: "compiler-errors",
        exit: 2,
    },
];

#[test]
fn every_pair_matches_the_expected_bytes() {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests");
    let mut failures = Vec::new();
    for case in CASES {
        let input = fs::read(tests.join(format!("{}.in", case.name))).expect("read the pair input");
        let expected =
            fs::read(tests.join(format!("{}.expected", case.name))).expect("read the pair output");
        let fed = engine_input(&input);
        let mut child = Command::new(env!("CARGO_BIN_EXE_toolchain-filter"))
            .arg(case.mode)
            .env("COMPACT_EXIT", case.exit.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start the filter");
        child
            .stdin
            .take()
            .expect("the filter's stdin")
            .write_all(&fed)
            .expect("feed the filter");
        let out = child.wait_with_output().expect("wait for the filter");
        if !out.status.success() {
            failures.push(format!("{}: exit {:?}", case.name, out.status.code()));
            continue;
        }
        if !out.stderr.is_empty() {
            failures.push(format!(
                "{}: stderr {}",
                case.name,
                String::from_utf8_lossy(&out.stderr)
            ));
            continue;
        }
        if let Some(at) = first_difference(&out.stdout, &expected) {
            failures.push(format!(
                "{}: first difference at byte {at} (wrote {} bytes, expected {})",
                case.name,
                out.stdout.len(),
                expected.len()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "the filter did not reproduce every pair:\n{}",
        failures.join("\n")
    );
}

/// The engine's clean value plus the newline its `printf '%s\n'` adds.
fn engine_input(raw: &[u8]) -> Vec<u8> {
    let stripped = strip_ansi(raw);
    let mut value: Vec<u8> = stripped.into_iter().filter(|&c| c != 0).collect();
    while value.last() == Some(&b'\n') {
        value.pop();
    }
    value.push(b'\n');
    value
}

fn strip_ansi(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len());
    let mut i = 0;
    while i < v.len() {
        if v[i] == 0x1b && v.get(i + 1) == Some(&b'[') {
            let mut j = i + 2;
            while j < v.len() && (v[j].is_ascii_digit() || v[j] == b';') {
                j += 1;
            }
            if j < v.len() && v[j].is_ascii_alphabetic() {
                i = j + 1;
                continue;
            }
        }
        o.push(v[i]);
        i += 1;
    }
    o
}

fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    let n = a.len().min(b.len());
    (0..n)
        .find(|&i| a[i] != b[i])
        .or(if a.len() == b.len() { None } else { Some(n) })
}
