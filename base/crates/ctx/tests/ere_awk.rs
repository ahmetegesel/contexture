//! The run engine's pattern matcher against the system awk it replaces: every shipped filter's
//! `command:` and `match:` pattern from its `filter-rules/<name>` file over a corpus of command
//! lines and the filter pairs' stream lines, then a seeded set of generated patterns over
//! generated lines, each line's verdict read from `$0 ~ ENVIRON["P"]` as the shell engine's
//! selection read it.

// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

use ctx_engine::ere::Ere;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    v.retain(|p| p.extension().is_some_and(|e| e == ext));
    v.sort();
    v
}

/// Every shipped filter's rules file: each extension module's `filter-rules/<name>`. The
/// program's language is not this test's concern; the rules carry the selection patterns the run
/// engine reads. The run module's three are the binary's table, their patterns read from
/// `run_filters::streams` beside these.
fn shipped_filters() -> Vec<PathBuf> {
    let r = repo();
    let mut v = Vec::new();
    let plugins = r.join("extensions");
    let mut ps: Vec<PathBuf> = std::fs::read_dir(&plugins)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    ps.sort();
    for p in ps {
        let mods = p.join(".contexture/extensions/modules");
        let mut ms: Vec<PathBuf> = std::fs::read_dir(&mods)
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
            .unwrap_or_default();
        ms.sort();
        for m in ms {
            let mut rs: Vec<PathBuf> = std::fs::read_dir(m.join("filter-rules"))
                .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
                .unwrap_or_default();
            rs.retain(|f| f.is_file());
            rs.sort();
            v.extend(rs);
        }
    }
    v
}

/// The run module's builtin patterns, the command and signature bytes its table carries.
fn builtin_patterns() -> Vec<Vec<u8>> {
    ctx_engine::run_filters::streams()
        .iter()
        .flat_map(|s| [s.command, s.signature])
        .filter(|p| !p.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

/// The selection patterns a filter's rules file declares, its `command:` and `match:` lines.
fn patterns(rules: &Path) -> Vec<Vec<u8>> {
    std::fs::read(rules)
        .unwrap_or_default()
        .split(|&c| c == b'\n')
        .filter_map(|l| {
            l.strip_prefix(b"command: ")
                .or_else(|| l.strip_prefix(b"match: "))
        })
        .map(|v| {
            v.iter()
                .copied()
                .skip_while(|c| c.is_ascii_whitespace())
                .collect::<Vec<u8>>()
        })
        .map(|mut v| {
            while v.last().is_some_and(|c| c.is_ascii_whitespace()) {
                v.pop();
            }
            v
        })
        .collect()
}

/// The line numbers (from 1) awk's `$0 ~ ENVIRON["P"]` holds for, none when awk refuses the pattern.
fn awk_verdicts(pattern: &[u8], corpus: &Path) -> Vec<usize> {
    use std::os::unix::ffi::OsStrExt;
    let o = Command::new("awk")
        .arg("$0 ~ ENVIRON[\"P\"] { print NR }")
        .arg(corpus)
        .env("P", std::ffi::OsStr::from_bytes(pattern))
        .env("LC_ALL", "C")
        .output()
        .expect("awk runs");
    if !o.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| l.parse().ok())
        .collect()
}

fn native_verdicts(pattern: &[u8], lines: &[Vec<u8>]) -> Vec<usize> {
    let Some(e) = Ere::new(pattern) else {
        return Vec::new();
    };
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| e.is_match(l))
        .map(|(i, _)| i + 1)
        .collect()
}

fn corpus_file(name: &str, lines: &[Vec<u8>]) -> PathBuf {
    let dir = repo().join(".contexture/tmp");
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    let p = dir.join(format!("ere-awk-{}-{}", name, std::process::id()));
    std::fs::write(
        &p,
        lines
            .iter()
            .flat_map(|l| [l.as_slice(), b"\n"].concat())
            .collect::<Vec<u8>>(),
    )
    .expect("the corpus");
    p
}

/// The stream lines of every filter pair and mechanics input, and the command lines a selection
/// meets.
fn shipped_corpus() -> Vec<Vec<u8>> {
    let r = repo();
    let mut lines: Vec<Vec<u8>> = Vec::new();
    let mut inputs = files(&r.join("tests/filters/pairs"), "in");
    inputs.extend(files(&r.join("tests/filters/mechanics"), "in"));
    for dir in [
        "extensions/toolchain-filters/tests",
        "extensions/toolchain-filters/tests/mechanics",
    ] {
        inputs.extend(files(&r.join(dir), "in"));
    }
    for f in inputs {
        let b = std::fs::read(f).unwrap_or_default();
        lines.extend(
            b.split(|&c| c == b'\n')
                .filter(|l| !l.contains(&0))
                .map(<[u8]>::to_vec),
        );
    }
    for c in [
        "git diff",
        "git diff HEAD~1",
        "git show",
        "git show HEAD",
        "git showx",
        "git",
        "agit diff",
        "git  diff",
        "ls",
        "ls -la",
        "lsx",
        "ls\t-l",
        "cargo test",
        "cargo test --release",
        "cargo testx",
        "cargo build",
        "tsc",
        "tsc --noEmit",
        "gcc -c a.c",
        "clang a.c",
        "clang++ a.c",
        "go test ./...",
        "go testx",
        "pytest",
        "pytest -q",
        "python -m pytest",
        "python3 -m pytest -x",
        "python3 -m pytestx",
        "npx vitest run",
        "vitest",
        "jest --ci",
        "npx jest",
        "npx  vitest",
        "total 12",
        "drwxr-xr-x@ 5 me staff 160 x",
        "-rw-r--r--  1 me staff 0 x",
        "lrwxr-xr-x 1 a",
        "-rw-r--r-+ 1 a",
        "diff --git a/x b/x",
        "index 1a2b..3c4d 100644",
        "@@ -1,2 +1,2 @@",
        "running 3 tests",
        "=== RUN   TestX",
        "==== test session starts ====",
        "collected 4 items",
        "  ✓ ok",
        "❯ fail",
        " × x",
        "↓ skipped",
        "PASS x",
        "FAIL y",
        "Test Files  1 passed",
        "Tests:  2",
        "Test Suites: 1",
        "a.ts(1,2): error TS2322: x",
        "a.ts:1:2 - error TS1: y",
        "error TS1005: z",
        "warning TS6133: w",
        "a.c:3:4: error: e",
        "a.c:3:4: fatal error: f",
        "error[E0308]: mismatched",
        "an error",
        "",
        " ",
        "\t",
    ] {
        lines.push(c.as_bytes().to_vec());
    }
    lines
}

#[test]
fn every_shipped_pattern_matches_as_the_system_awk() {
    let filters = shipped_filters();
    assert!(
        filters.len() >= 5,
        "the shipped plugin filters: {}",
        filters.len()
    );
    for f in &filters {
        assert!(
            !patterns(f).is_empty(),
            "a shipped filter declares no selection pattern: {}",
            f.display()
        );
    }
    let pats: Vec<Vec<u8>> = filters
        .iter()
        .flat_map(|f| patterns(f))
        .chain(builtin_patterns())
        .collect();
    assert!(pats.len() >= 12, "the shipped patterns: {}", pats.len());
    let lines = shipped_corpus();
    let corpus = corpus_file("shipped", &lines);
    let mut differ = Vec::new();
    let mut hits = 0;
    for p in &pats {
        assert!(
            Ere::new(p).is_some(),
            "a shipped pattern the matcher refuses: {}",
            String::from_utf8_lossy(p)
        );
        let (a, n) = (awk_verdicts(p, &corpus), native_verdicts(p, &lines));
        hits += a.len();
        if a != n {
            differ.push(format!(
                "{}: awk {:?} native {:?}",
                String::from_utf8_lossy(p),
                a,
                n
            ));
        }
    }
    let _ = std::fs::remove_file(&corpus);
    assert!(
        hits > pats.len(),
        "the corpus meets every pattern: {hits} hits"
    );
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

struct Rng(u64);

impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A pattern of the subset the shipped filters use, valid for every awk.
fn gen_pattern(r: &mut Rng, depth: usize) -> String {
    let atom = |r: &mut Rng, depth: usize| -> String {
        match r.next(if depth > 0 { 9 } else { 7 }) {
            0 => "a".into(),
            1 => "b".into(),
            2 => ".".into(),
            3 => [
                "[ab]",
                "[^a]",
                "[a-c]",
                "[-a]",
                "[ \\t]",
                "[[:alpha:]]",
                "[]a]",
            ][r.next(7)]
            .into(),
            4 => "\\.".into(),
            5 => " ".into(),
            6 => "-".into(),
            _ => {
                let alts: Vec<String> = (0..1 + r.next(3))
                    .map(|_| gen_pattern(r, depth - 1))
                    .collect();
                format!("({})", alts.join("|"))
            }
        }
    };
    let mut s = String::new();
    if r.next(4) == 0 {
        s.push('^');
    }
    for _ in 0..1 + r.next(4) {
        s.push_str(&atom(r, depth));
        match r.next(9) {
            0 => s.push('*'),
            1 => s.push('+'),
            2 => s.push('?'),
            3 => s.push_str(["{2}", "{1,2}", "{0,1}", "{2,}"][r.next(4)]),
            _ => {}
        }
    }
    if r.next(4) == 0 {
        s.push('$');
    }
    s
}

/// Whether the system awk is the one true awk, whose matcher reads a line's start and end as
/// marks ^ and $ take (gawk and mawk read them as zero width assertions, so a second ^ or a $
/// before more of the pattern reads otherwise there; no shipped pattern holds either).
fn one_true_awk() -> bool {
    Command::new("awk")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.stdout.starts_with(b"awk version "))
}

#[test]
fn generated_patterns_match_as_the_system_awk() {
    if !one_true_awk() {
        eprintln!("skipped: the generated patterns are read against the one true awk alone");
        return;
    }
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let alphabet = *b"abc- .\t]";
    let lines: Vec<Vec<u8>> = (0..120)
        .map(|_| {
            (0..r.next(9))
                .map(|_| alphabet[r.next(alphabet.len())])
                .collect()
        })
        .collect();
    let corpus = corpus_file("generated", &lines);
    let mut differ = Vec::new();
    let mut matched = 0;
    for _ in 0..400 {
        let p = gen_pattern(&mut r, 2);
        assert!(
            Ere::new(p.as_bytes()).is_some(),
            "a generated pattern the matcher refuses: {p}"
        );
        let (a, n) = (
            awk_verdicts(p.as_bytes(), &corpus),
            native_verdicts(p.as_bytes(), &lines),
        );
        matched += usize::from(!a.is_empty());
        if a != n {
            differ.push(format!("{p}: awk {a:?} native {n:?}"));
        }
    }
    let _ = std::fs::remove_file(&corpus);
    assert!(
        matched > 100,
        "the generated patterns meet the lines: {matched}"
    );
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Patterns outside the POSIX subset the shipped filters use, read as awk reads them: an empty
/// group or bracket set matching the empty string, an escape naming 0 reading as $ (inside a
/// bracket ending the set), an escape above 255 matching no byte, a ')' closing no group a
/// character, a quantifier after a bound taking the bound's last copy.
#[test]
fn edge_patterns_match_as_the_system_awk() {
    if !one_true_awk() {
        eprintln!("skipped: the edge patterns are read against the one true awk alone");
        return;
    }
    let pats = [
        "()",
        "a()b",
        "()a",
        "(())",
        "(()|x)",
        "(()|())",
        "a()*b",
        "[z-a]",
        "a[z-a]b",
        "[z-a]+",
        "[z-a]?",
        "([z-a])",
        "[^z-a]",
        "[\\0-z]",
        "[a-\\0]",
        "[\\0a]",
        "[a\\0b]",
        "[\\x]",
        "[a\\x]",
        "\\0",
        "a\\0",
        "\\0a",
        "(\\0)",
        "\\00",
        "\\x00",
        "\\x",
        "a\\x",
        "\\",
        "a\\",
        "a\\0$",
        "\\777",
        "\\401",
        "[\\777]",
        "[a\\777]",
        "[\\401]",
        "\\777*",
        ")",
        "a)",
        "a)b",
        "())",
        "(a))",
        "a|)",
        ")*",
        "^)",
        "a)*",
        "(a|))",
        "^a{2}?$",
        "^a{2}{3}$",
        "^(ab){2}*$",
        "^a{2,3}*$",
        "^a{0,2}+$",
        "^x{2,}?$",
        "^a{1}*$",
        "^a{0}*b$",
        "^a{2}+$",
    ];
    let lines: Vec<Vec<u8>> = [
        &b""[..],
        b"a",
        b"b",
        b"ab",
        b"ba",
        b"x",
        b"xa",
        b"a)",
        b"a()b",
        b"]",
        b"z",
        b"-",
        b"\xff",
        b"\x01",
        b"A",
        b")",
        b"aa",
        b"aaa",
        b"aaaa",
        b"aaaaaa",
        b"abab",
        b"xx",
        b"ababab",
    ]
    .iter()
    .map(|l| l.to_vec())
    .collect();
    let corpus = corpus_file("edges", &lines);
    let mut differ = Vec::new();
    for p in pats {
        let (a, n) = (
            awk_verdicts(p.as_bytes(), &corpus),
            native_verdicts(p.as_bytes(), &lines),
        );
        if a != n {
            differ.push(format!("{p}: awk {a:?} native {n:?}"));
        }
    }
    let _ = std::fs::remove_file(&corpus);
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
}
