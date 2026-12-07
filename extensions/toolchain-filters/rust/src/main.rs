//! The stream filters of the toolchain-filters extension: one binary, a mode per filter.
//!
//! The engine feeds the captured, ANSI-stripped text on stdin and the wrapped command's exit code
//! in COMPACT_EXIT, and takes the shortened text from stdout. The five modes reproduce the
//! extension's original awk filters byte for byte: cargo-test, compiler-errors, go-test, pytest,
//! and vitest. The compiler-errors false-green notice keeps the `compiler-errors.awk` name it
//! always printed, because that line is part of the shipped bytes.

use std::io::{self, Read, Write};

const MODES: &[&str] = &[
    "cargo-test",
    "compiler-errors",
    "go-test",
    "pytest",
    "vitest",
];
const ERROR_CAP: usize = 20;

fn main() -> std::process::ExitCode {
    let Some(mode) = std::env::args_os().nth(1) else {
        return usage();
    };
    let mode = mode.to_string_lossy();
    if !MODES.contains(&mode.as_ref()) {
        return usage();
    }
    let mut input = Vec::new();
    if let Err(e) = io::stdin().read_to_end(&mut input) {
        let _ = writeln!(io::stderr(), "toolchain-filter: cannot read stdin: {e}");
        return std::process::ExitCode::from(2);
    }
    let raw = records(&input);
    let out = match mode.as_ref() {
        "cargo-test" => cargo_test(&raw),
        "compiler-errors" => compiler_errors(&raw, exit_status()),
        "go-test" => go_test(&raw),
        "pytest" => pytest(&raw),
        "vitest" => vitest(&raw),
        _ => return usage(),
    };
    let _ = io::stdout().write_all(&out);
    std::process::ExitCode::SUCCESS
}

fn usage() -> std::process::ExitCode {
    let _ = writeln!(
        io::stderr(),
        "usage: toolchain-filter <{}>",
        MODES.join("|")
    );
    std::process::ExitCode::from(2)
}

/// The records awk reads from the engine's `printf '%s\n'`: the value split at its newlines,
/// with no trailing empty record when the value ends at a newline. An empty value holds none.
fn records(input: &[u8]) -> Vec<&[u8]> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<&[u8]> = input.split(|&c| c == b'\n').collect();
    if input.last() == Some(&b'\n') {
        v.pop();
    }
    v
}

/// COMPACT_EXIT's numeric prefix, as awk's `+ 0` reads it.
fn exit_status() -> i32 {
    let value = std::env::var_os("COMPACT_EXIT").unwrap_or_default();
    let s = value.to_string_lossy();
    let b = s.as_bytes();
    let mut i = 0;
    let negative = match b.first() {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return 0;
    }
    let n = s[start..i].parse::<i32>().unwrap_or(0);
    if negative {
        -n
    } else {
        n
    }
}

struct Out {
    lines: Vec<Vec<u8>>,
    bytes: usize,
}

impl Out {
    fn new() -> Self {
        Self {
            lines: Vec::new(),
            bytes: 0,
        }
    }

    fn emit(&mut self, line: &[u8]) {
        self.bytes += line.len() + 1;
        self.lines.push(line.to_vec());
    }
}

/// The awk filters' shared guard: an empty result or one larger than the input returns the input
/// lines unchanged; otherwise the collected lines print.
fn finish(raw: &[&[u8]], out: Out) -> Vec<u8> {
    let raw_bytes: usize = raw.iter().map(|l| l.len() + 1).sum();
    let mut bytes = Vec::with_capacity(if out.lines.is_empty() || out.bytes > raw_bytes {
        raw_bytes
    } else {
        out.bytes
    });
    if out.lines.is_empty() || out.bytes > raw_bytes {
        for line in raw {
            bytes.extend_from_slice(line);
            bytes.push(b'\n');
        }
    } else {
        for line in &out.lines {
            bytes.extend_from_slice(line);
            bytes.push(b'\n');
        }
    }
    bytes
}

fn flush_passed(out: &mut Out, passed: &mut usize, label: &str) {
    if *passed > 0 {
        out.emit(format!("[{label}: {passed}]").as_bytes());
        *passed = 0;
    }
}

fn flush_passed_tests(out: &mut Out, passed: &mut usize) {
    flush_passed(out, passed, "passed tests collapsed");
}

// ---------------------------------------------------------------------------------------------
// cargo test

fn cargo_test(raw: &[&[u8]]) -> Vec<u8> {
    let mut out = Out::new();
    let mut passed = 0usize;
    for &line in raw {
        if cargo_test_line(line, b" ... ok") {
            passed += 1;
        } else if cargo_test_line(line, b" ... FAILED")
            || line == b"failures:"
            || line.starts_with(b"test result: ")
        {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
        } else {
            out.emit(line);
        }
    }
    flush_passed_tests(&mut out, &mut passed);
    finish(raw, out)
}

/// `^test [^ ]+ <tail>$`: one non-space name between the literal parts.
fn cargo_test_line(line: &[u8], tail: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"test ") else {
        return false;
    };
    let Some(name) = rest.strip_suffix(tail) else {
        return false;
    };
    !name.is_empty() && !name.contains(&b' ')
}

// ---------------------------------------------------------------------------------------------
// go test

fn go_test(raw: &[&[u8]]) -> Vec<u8> {
    let mut out = Out::new();
    let mut passed = 0usize;
    for &line in raw {
        if line.starts_with(b"=== RUN ") {
            continue;
        } else if line.starts_with(b"--- PASS: ") {
            passed += 1;
        } else if line.starts_with(b"--- FAIL: ") || line == b"PASS" || line == b"FAIL" {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
        } else {
            out.emit(line);
        }
    }
    flush_passed_tests(&mut out, &mut passed);
    finish(raw, out)
}

// ---------------------------------------------------------------------------------------------
// pytest

fn pytest(raw: &[&[u8]]) -> Vec<u8> {
    let mut out = Out::new();
    let mut passed = 0usize;
    let mut progress = 0usize;
    for &line in raw {
        if pytest_word(line, b"PASSED") {
            passed += 1;
        } else if pytest_word(line, b"FAILED")
            || pytest_word(line, b"XPASS")
            || pytest_word(line, b"XFAIL")
            || pytest_banner(line, b"FAILURES")
            || pytest_banner(line, b"short test summary info")
            || pytest_summary(line)
        {
            flush_progress(&mut out, &mut progress);
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
        } else if pytest_progress(line) {
            progress += 1;
        } else {
            flush_progress(&mut out, &mut progress);
            out.emit(line);
        }
    }
    flush_passed_tests(&mut out, &mut passed);
    finish(raw, out)
}

fn flush_progress(out: &mut Out, progress: &mut usize) {
    if *progress > 0 {
        out.emit(
            format!("[progress collapsed: {progress} lines; COMPACT_DISABLE=1 for the raw stream]")
                .as_bytes(),
        );
        *progress = 0;
    }
}

/// `^.* <word>( +\[.*\])?$`: the word after a space, then end or a bracketed tail.
fn pytest_word(line: &[u8], word: &[u8]) -> bool {
    let mut pat = Vec::with_capacity(word.len() + 1);
    pat.push(b' ');
    pat.extend_from_slice(word);
    let Some(pos) = find_last(line, &pat) else {
        return false;
    };
    let suffix = &line[pos + pat.len()..];
    suffix.is_empty() || bracket_tail(suffix)
}

fn bracket_tail(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() && s[i] == b' ' {
        i += 1;
    }
    i > 0 && i < s.len() && s[i] == b'[' && s.ends_with(b"]")
}

/// `^===+ <text> ===+$`.
fn pytest_banner(line: &[u8], text: &[u8]) -> bool {
    let mut lead = 0;
    while lead < line.len() && line[lead] == b'=' {
        lead += 1;
    }
    if lead < 3 || line.get(lead) != Some(&b' ') {
        return false;
    }
    let Some(rest) = line[lead + 1..].strip_prefix(text) else {
        return false;
    };
    let Some(tail) = rest.strip_prefix(b" ") else {
        return false;
    };
    tail.len() >= 3 && tail.iter().all(|&c| c == b'=')
}

/// The final counter line, decorated (`^=+ .* in Ns ?=*$`) or bare (`^N word ... in Ns$`).
fn pytest_summary(line: &[u8]) -> bool {
    if decorated_summary(line) {
        return true;
    }
    let mut i = 0;
    while i < line.len() && line[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 || line.get(i) != Some(&b' ') {
        return false;
    }
    let rest = &line[i + 1..];
    let words: [&[u8]; 8] = [
        b"passed",
        b"failed",
        b"error",
        b"errors",
        b"skipped",
        b"xfailed",
        b"xpassed",
        b"deselected",
    ];
    words.iter().any(|w| rest.starts_with(w)) && ends_with_seconds(line)
}

fn decorated_summary(line: &[u8]) -> bool {
    let mut lead = 0;
    while lead < line.len() && line[lead] == b'=' {
        lead += 1;
    }
    if lead == 0 || line.get(lead) != Some(&b' ') {
        return false;
    }
    let mut end = line.len();
    while end > lead && line[end - 1] == b'=' {
        end -= 1;
    }
    if end > lead && line[end - 1] == b' ' {
        end -= 1;
    }
    ends_with_seconds(&line[..end])
}

fn ends_with_seconds(s: &[u8]) -> bool {
    let Some(pos) = find_last(s, b" in ") else {
        return false;
    };
    let t = &s[pos + 4..];
    if !t.ends_with(b"s") {
        return false;
    }
    let n = &t[..t.len() - 1];
    !n.is_empty() && n.iter().all(|&c| c.is_ascii_digit() || c == b'.')
}

/// `^[.FEsxX]+( +\[[ 0-9]+%\])?$`.
fn pytest_progress(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() && matches!(line[i], b'.' | b'F' | b'E' | b's' | b'x' | b'X') {
        i += 1;
    }
    if i == 0 {
        return false;
    }
    if i == line.len() {
        return true;
    }
    let mut j = i;
    while j < line.len() && line[j] == b' ' {
        j += 1;
    }
    if j == i || line.get(j) != Some(&b'[') {
        return false;
    }
    let Some(inner) = line[j + 1..].strip_suffix(b"]") else {
        return false;
    };
    let Some(body) = inner.strip_suffix(b"%") else {
        return false;
    };
    !body.is_empty() && body.iter().all(|&c| c == b' ' || c.is_ascii_digit())
}

// ---------------------------------------------------------------------------------------------
// vitest and jest

fn vitest(raw: &[&[u8]]) -> Vec<u8> {
    let mut out = Out::new();
    let mut passed = 0usize;
    let mut detail = false;
    for &line in raw {
        if vitest_fail_file(line) {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
            detail = true;
        } else if leading_ws_then(line, "↓ ".as_bytes()) {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
            detail = false;
        } else if detail {
            if vitest_pass_file(line) || line.starts_with(b"PASS ") {
                detail = false;
                passed += 1;
            } else if line.starts_with(b"FAIL ") {
                out.emit(line);
            } else if vitest_summary(line) {
                detail = false;
                flush_passed_tests(&mut out, &mut passed);
                out.emit(line);
            } else {
                out.emit(line);
            }
        } else if vitest_pass_file(line) || line.starts_with(b"PASS ") {
            passed += 1;
        } else if leading_ws_then(line, "× ".as_bytes()) || line.starts_with(b"FAIL ") {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
            detail = true;
        } else if vitest_summary(line) {
            flush_passed_tests(&mut out, &mut passed);
            out.emit(line);
        } else if leading_ws_then(line, "✓ ".as_bytes()) {
            passed += 1;
        } else {
            out.emit(line);
        }
    }
    flush_passed_tests(&mut out, &mut passed);
    finish(raw, out)
}

/// `^[ \t]*✓ ` with a test-count parenthetical anywhere: a file-level pass line.
fn vitest_pass_file(line: &[u8]) -> bool {
    leading_ws_then(line, "✓ ".as_bytes()) && has_test_count(line, false)
}

/// `^[ \t]*❯ ` with `(N tests |`: a file-level fail line.
fn vitest_fail_file(line: &[u8]) -> bool {
    leading_ws_then(line, "❯ ".as_bytes()) && has_test_count(line, true)
}

fn has_test_count(line: &[u8], failed: bool) -> bool {
    let mut i = 0;
    while i < line.len() {
        if line[i] == b'(' {
            let mut j = i + 1;
            while j < line.len() && line[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && line[j..].starts_with(b" test") {
                let mut k = j + 5;
                if line.get(k) == Some(&b's') {
                    k += 1;
                }
                if !failed || line[k..].starts_with(b" |") {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

fn vitest_summary(line: &[u8]) -> bool {
    if line.starts_with(b"Tests:") || line.starts_with(b"Test Suites:") {
        return true;
    }
    for marker in ["Test Files".as_bytes(), "Tests".as_bytes()] {
        let ws = leading_ws(line);
        if line[ws..].starts_with(marker) {
            let rest = &line[ws + marker.len()..];
            if rest.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------
// compiler diagnostics

#[derive(Clone, Copy, PartialEq)]
enum State {
    Normal,
    Allowed,
    Suppressed,
}

fn compiler_errors(raw: &[&[u8]], status: i32) -> Vec<u8> {
    let mut out = Out::new();
    let mut errors = 0usize;
    let mut suppressed = 0usize;
    let mut state = State::Normal;
    for &line in raw {
        if compiler_error_start(line) {
            errors += 1;
            if errors <= ERROR_CAP {
                state = State::Allowed;
                out.emit(line);
            } else {
                state = State::Suppressed;
                suppressed += 1;
            }
            continue;
        }
        match state {
            State::Allowed => out.emit(line),
            State::Suppressed => {
                if compiler_detail(line) {
                    continue;
                }
                state = State::Normal;
                out.emit(line);
            }
            State::Normal => out.emit(line),
        }
    }
    if suppressed > 0 {
        out.emit(
            format!("[... elided {suppressed} additional errors; capped at {ERROR_CAP}]")
                .as_bytes(),
        );
    }
    if status != 0 && errors == 0 {
        return format!(
            "[ctx: compiler-errors.awk: exit {status} with no parsed diagnostics; COMPACT_DISABLE=1 for the raw stream]\n"
        )
        .into_bytes();
    }
    finish(raw, out)
}

/// The five diagnostic heads the original filter recognized.
fn compiler_error_start(line: &[u8]) -> bool {
    if let Some(rest) = line.strip_prefix(b"error") {
        if let Some(tail) = rest.strip_prefix(b"[") {
            let mut j = 0;
            while j < tail.len()
                && (tail[j].is_ascii_alphanumeric() || tail[j] == b'_' || tail[j] == b'-')
            {
                j += 1;
            }
            if j > 0 && tail[j..].starts_with(b"]:") {
                return true;
            }
        } else if rest.starts_with(b":") && !line.starts_with(b"error: could not compile") {
            return true;
        }
    }
    linecol_error(line) || paren_ts(line) || linecol_ts(line) || starts_ts(line)
}

/// `:[0-9]+:[0-9]+: (fatal )?error:` anywhere on the line.
fn linecol_error(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        if line[i] == b':' {
            let mut j = i + 1;
            while j < line.len() && line[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && line.get(j) == Some(&b':') {
                let mut k = j + 1;
                while k < line.len() && line[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1 && line.get(k) == Some(&b':') && line.get(k + 1) == Some(&b' ') {
                    let rest = &line[k + 2..];
                    if rest.starts_with(b"fatal error:") || rest.starts_with(b"error:") {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// `\([0-9]+,[0-9]+\): (error|warning) TS[0-9]+:` anywhere on the line.
fn paren_ts(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        if line[i] == b'(' {
            let mut j = i + 1;
            while j < line.len() && line[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && line.get(j) == Some(&b',') {
                let mut k = j + 1;
                while k < line.len() && line[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1
                    && line.get(k) == Some(&b')')
                    && line.get(k + 1) == Some(&b':')
                    && line.get(k + 2) == Some(&b' ')
                {
                    let rest = &line[k + 3..];
                    if ts_code(rest, b"error") || ts_code(rest, b"warning") {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// `:[0-9]+:[0-9]+ - (error|warning) TS[0-9]+:` anywhere on the line.
fn linecol_ts(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        if line[i] == b':' {
            let mut j = i + 1;
            while j < line.len() && line[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && line.get(j) == Some(&b':') {
                let mut k = j + 1;
                while k < line.len() && line[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1 && line[k..].starts_with(b" - ") {
                    let rest = &line[k + 3..];
                    if ts_code(rest, b"error") || ts_code(rest, b"warning") {
                        return true;
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// `^(error|warning) TS[0-9]+:` at the start.
fn starts_ts(line: &[u8]) -> bool {
    ts_code(line, b"error") || ts_code(line, b"warning")
}

fn ts_code(s: &[u8], word: &[u8]) -> bool {
    let Some(rest) = s.strip_prefix(word) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(b" TS") else {
        return false;
    };
    let mut i = 0;
    while i < rest.len() && rest[i].is_ascii_digit() {
        i += 1;
    }
    i > 0 && rest.get(i) == Some(&b':')
}

/// A suppressed error's continuation: indented, a code frame row, a `-->` pointer, or blank.
fn compiler_detail(line: &[u8]) -> bool {
    if line.is_empty() || line[0] == b' ' || line[0] == b'\t' {
        return true;
    }
    let mut i = 0;
    while i < line.len() && line[i].is_ascii_digit() {
        i += 1;
    }
    let mut j = i;
    while j < line.len() && (line[j] == b' ' || line[j] == b'\t') {
        j += 1;
    }
    if i > 0 && line.get(j) == Some(&b'|') {
        return true;
    }
    let ws = leading_ws(line);
    line[ws..].starts_with(b"|") || line[ws..].starts_with(b"-->")
}

// ---------------------------------------------------------------------------------------------
// byte helpers

fn find_last(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len())
        .rev()
        .find(|&i| &haystack[i..i + needle.len()] == needle)
}

fn leading_ws(line: &[u8]) -> usize {
    let mut i = 0;
    while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
        i += 1;
    }
    i
}

fn leading_ws_then(line: &[u8], marker: &[u8]) -> bool {
    line[leading_ws(line)..].starts_with(marker)
}
