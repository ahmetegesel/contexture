//! Host needs: the package manifest's # os: tokens, its repeated # needs: lines, and the
//! version grammar they share, resolved against the machine before install and for the
//! catalog and info answers.

use std::cmp::Ordering;
use std::process::{Command, Stdio};

use ctx_storage::sys::{mktemp, q};

// the unix PATH walk alone reads these; Windows resolves through sys::which
#[cfg(unix)]
use ctx_storage::sys::{env_bytes, is_file, searchable};

use crate::children::{bounded, End};

/// The platform tokens a manifest's # os: line may name.
pub const PLATFORMS: &[&[u8]] = &[b"macos", b"linux", b"windows"];

/// The released target triples a package's # binary: lines may name, the release's platform
/// names and the archive names.
pub const TRIPLES: &[&[u8]] = &[
    b"aarch64-apple-darwin",
    b"x86_64-apple-darwin",
    b"x86_64-unknown-linux-musl",
    b"aarch64-unknown-linux-musl",
    b"x86_64-pc-windows-msvc",
    b"aarch64-pc-windows-msvc",
];

/// The running host's platform token.
pub fn platform() -> &'static [u8] {
    if cfg!(target_os = "macos") {
        b"macos"
    } else if cfg!(target_os = "linux") {
        b"linux"
    } else if cfg!(target_os = "windows") {
        b"windows"
    } else {
        b"other"
    }
}

/// The running host's released target triple, the token a binary line matches; a Linux build is
/// the static musl one the release ships, so a glibc host reads it too.
pub fn triple() -> &'static [u8] {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        b"aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        b"x86_64-apple-darwin"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        b"x86_64-unknown-linux-musl"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        b"aarch64-unknown-linux-musl"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        b"x86_64-pc-windows-msvc"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        b"aarch64-pc-windows-msvc"
    } else {
        b"other"
    }
}

pub fn platform_ok(token: &[u8]) -> bool {
    PLATFORMS.contains(&token)
}

pub fn triple_ok(token: &[u8]) -> bool {
    TRIPLES.contains(&token)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
}

#[derive(Clone, Debug)]
pub struct Range {
    pub op: Op,
    pub text: Vec<u8>,
    pub version: Vec<Vec<u8>>,
}

impl Range {
    pub fn met(&self, found: &[Vec<u8>]) -> bool {
        let c = compare(found, &self.version);
        match self.op {
            Op::Ge => c != Ordering::Less,
            Op::Gt => c == Ordering::Greater,
            Op::Le => c != Ordering::Greater,
            Op::Lt => c == Ordering::Less,
            Op::Eq => c == Ordering::Equal,
        }
    }
}

#[derive(Clone)]
pub struct Need {
    pub program: Vec<u8>,
    pub range: Option<Range>,
    pub flag: Option<Vec<u8>>,
}

impl Need {
    /// The need as its manifest line reads it: `<program> [<range>] [(<flag>)]`.
    pub fn text(&self) -> Vec<u8> {
        let mut o = self.program.clone();
        if let Some(r) = &self.range {
            o.extend_from_slice(b" ");
            o.extend_from_slice(&r.text);
        }
        if let Some(f) = &self.flag {
            o.extend_from_slice(b" (");
            o.extend_from_slice(f);
            o.extend_from_slice(b")");
        }
        o
    }
}

pub struct Answer {
    pub program: Vec<u8>,
    pub range: Option<Vec<u8>>,
    pub found: Option<Vec<u8>>,
    pub met: bool,
    /// why an unmet need is unmet, worded for the refusal and the text answers
    pub why: Vec<u8>,
}

fn trim_zeros(s: &[u8]) -> &[u8] {
    let n = s.iter().position(|&c| c != b'0').unwrap_or(s.len());
    &s[n..]
}

fn seg_cmp(a: &[u8], b: &[u8]) -> Ordering {
    let (a, b) = (trim_zeros(a), trim_zeros(b));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// Dotted numeric segments compared, a missing segment reading 0.
pub fn compare(a: &[Vec<u8>], b: &[Vec<u8>]) -> Ordering {
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).map(|s| s.as_slice()).unwrap_or(b"0");
        let y = b.get(i).map(|s| s.as_slice()).unwrap_or(b"0");
        match seg_cmp(x, y) {
            Ordering::Equal => {}
            o => return o,
        }
    }
    Ordering::Equal
}

fn segments(v: &[u8]) -> Option<Vec<Vec<u8>>> {
    if v.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for seg in v.split(|&c| c == b'.') {
        if seg.is_empty() || !seg.iter().all(u8::is_ascii_digit) {
            return None;
        }
        out.push(seg.to_vec());
    }
    Some(out)
}

/// The approved range forms: >=, >, <=, <, = and a dotted numeric version.
///
/// # Errors
///
/// The refusal's message bytes: an unapproved operator or a non-numeric version segment.
pub fn parse_range(tok: &[u8]) -> Result<Range, Vec<u8>> {
    let forms = b"the approved forms are >=1.22, >1.22, <=1.22, <1.22, and =1.22";
    let (op, rest) = if let Some(r) = tok.strip_prefix(b">=") {
        (Op::Ge, r)
    } else if let Some(r) = tok.strip_prefix(b">") {
        (Op::Gt, r)
    } else if let Some(r) = tok.strip_prefix(b"<=") {
        (Op::Le, r)
    } else if let Some(r) = tok.strip_prefix(b"<") {
        (Op::Lt, r)
    } else if let Some(r) = tok.strip_prefix(b"=") {
        (Op::Eq, r)
    } else {
        return Err(q(&[b"malformed range '", tok, b"' (", forms, b")"]));
    };
    let Some(version) = segments(rest) else {
        return Err(q(&[
            b"malformed range '",
            tok,
            b"' (dotted numeric segments, ",
            forms,
            b")",
        ]));
    };
    Ok(Range {
        op,
        text: tok.to_vec(),
        version,
    })
}

/// The first dotted numeric run in the answer, as its segments: `go1.22.3`, `v20.11.1`, and
/// `3.43.2` each read; a trailing dot ends the run rather than joining a segment.
pub fn first_version(b: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut i = 0;
    while i < b.len() {
        let start = i == 0 || !(b[i - 1].is_ascii_digit() || b[i - 1] == b'.');
        if b[i].is_ascii_digit() && start {
            let mut segs = Vec::new();
            let mut seg = Vec::new();
            loop {
                if i < b.len() && b[i].is_ascii_digit() {
                    seg.push(b[i]);
                    i += 1;
                } else if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    segs.push(seg);
                    seg = Vec::new();
                    i += 1;
                } else {
                    break;
                }
            }
            segs.push(seg);
            return Some(segs);
        }
        i += 1;
    }
    None
}

/// A program's path on the host, the PATH walked on unix and the platform resolver used on
/// Windows.
#[cfg(unix)]
pub(crate) fn resolve_program(name: &[u8]) -> Option<Vec<u8>> {
    let path = env_bytes("PATH");
    for dir in path.split(|&c| c == b':') {
        let dir = if dir.is_empty() {
            b".".to_vec()
        } else {
            dir.to_vec()
        };
        let p = q(&[&dir, b"/", name]);
        if is_file(&p) && searchable(&p) {
            return Some(p);
        }
    }
    None
}

#[cfg(windows)]
pub(crate) fn resolve_program(name: &[u8]) -> Option<Vec<u8>> {
    ctx_storage::sys::which(name).map(|f| f.path)
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn resolve_program(_name: &[u8]) -> Option<Vec<u8>> {
    None
}

fn program_command(program: &[u8]) -> Command {
    // the Windows PATH setup below is the only mutation; on unix the command is final as built
    #[cfg_attr(
        not(windows),
        expect(
            unused_mut,
            reason = "the Windows-only PATH setup is the only mutation"
        )
    )]
    let mut c = Command::new(ctx_storage::sys::path_of(program));
    #[cfg(windows)]
    if let Some(root) = ctx_storage::sys::which(program).and_then(|f| f.root) {
        ctx_storage::sys::child_path(&mut c, &root);
    }
    c
}

/// A bounded version answer: the exit code and the merged streams, under five seconds with
/// stdin from the null device; none when the run cannot be staged.
fn version_answer(
    program: &[u8],
    flag: &Option<Vec<u8>>,
    scratch: &[u8],
) -> Option<(i32, Vec<u8>)> {
    let (path, f) = mktemp(&q(&[scratch, b"/need."]))?;
    let mut c = program_command(program);
    if let Some(flag) = flag {
        c.arg(ctx_storage::sys::path_of(flag));
    }
    let out = f.try_clone().ok()?;
    let err = f.try_clone().ok()?;
    drop(f);
    c.stdin(Stdio::null()).stdout(out).stderr(err);
    let end = bounded(&mut c, scratch, Some(std::time::Duration::from_secs(5))).ok()?;
    let b = std::fs::read(ctx_storage::sys::path_of(&path)).unwrap_or_default();
    let _ = std::fs::remove_file(ctx_storage::sys::path_of(&path));
    match end {
        End::Rc(rc) => Some((rc, b)),
        End::Over => Some((124, b)),
    }
}

/// The package's needs resolved against the host; `ctx` compares the running binary's own
/// version, never a PATH lookup, and a version is read only when a range is declared.
pub fn resolve(needs: &[Need], scratch: &[u8]) -> Vec<Answer> {
    let mut out = Vec::new();
    for n in needs {
        let range_text = n.range.as_ref().map(|r| r.text.clone());
        if n.program == b"ctx" {
            let v = env!("CARGO_PKG_VERSION").as_bytes().to_vec();
            let segs = segments(&v).unwrap_or_default();
            let met = n.range.as_ref().map(|r| r.met(&segs)).unwrap_or(true);
            let why = if met {
                Vec::new()
            } else {
                q(&[b"the running binary is ", &v])
            };
            out.push(Answer {
                program: n.program.clone(),
                range: range_text,
                found: Some(v),
                met,
                why,
            });
            continue;
        }
        let Some(path) = resolve_program(&n.program) else {
            out.push(Answer {
                program: n.program.clone(),
                range: range_text,
                found: None,
                met: false,
                why: b"not found on the PATH".to_vec(),
            });
            continue;
        };
        let Some(r) = &n.range else {
            out.push(Answer {
                program: n.program.clone(),
                range: None,
                found: None,
                met: true,
                why: Vec::new(),
            });
            continue;
        };
        let Some((rc, b)) = version_answer(&path, &n.flag, scratch) else {
            out.push(Answer {
                program: n.program.clone(),
                range: range_text,
                found: None,
                met: false,
                why: b"its version cannot be read".to_vec(),
            });
            continue;
        };
        if rc != 0 {
            let why = if rc == 124 {
                b"no version answer in 5 s".to_vec()
            } else {
                q(&[
                    b"its version cannot be read (exit ",
                    rc.to_string().as_bytes(),
                    b")",
                ])
            };
            out.push(Answer {
                program: n.program.clone(),
                range: range_text,
                found: None,
                met: false,
                why,
            });
            continue;
        }
        let Some(v) = first_version(&b) else {
            out.push(Answer {
                program: n.program.clone(),
                range: range_text,
                found: None,
                met: false,
                why: b"its version cannot be read (no dotted version in its answer)".to_vec(),
            });
            continue;
        };
        let found = v.join(&b'.');
        let met = r.met(&v);
        let why = if met {
            Vec::new()
        } else {
            q(&[b"the machine has ", &found])
        };
        out.push(Answer {
            program: n.program.clone(),
            range: range_text,
            found: Some(found),
            met,
            why,
        });
    }
    out
}

/// One refusal line for an unmet answer.
pub fn unmet(a: &Answer) -> Vec<u8> {
    let mut text = a.program.clone();
    if let Some(r) = &a.range {
        text.extend_from_slice(b" ");
        text.extend_from_slice(r);
    }
    q(&[b"unmet need '", &text, b"': ", &a.why])
}

/// The JSON object of one answer.
pub fn json(a: &Answer) -> Vec<u8> {
    let s = |v: &Option<Vec<u8>>| match v {
        Some(b) => q(&[b"\"", b, b"\""]),
        None => b"null".to_vec(),
    };
    q(&[
        b"{\"program\":\"",
        &a.program,
        b"\",\"range\":",
        &s(&a.range),
        b",\"found\":",
        &s(&a.found),
        b",\"met\":",
        if a.met { b"true" } else { b"false" },
        b"}",
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Vec<Vec<u8>> {
        segments(s.as_bytes()).unwrap_or_default()
    }

    #[test]
    fn ranges_compare_dotted_segments_with_a_missing_segment_as_zero() {
        assert!(parse_range(b">=1.22").unwrap().met(&v("1.22")));
        assert!(parse_range(b">=1.22").unwrap().met(&v("1.22.0")));
        assert!(!parse_range(b">1.22").unwrap().met(&v("1.22.0")));
        assert!(parse_range(b">1.22").unwrap().met(&v("1.22.1")));
        assert!(parse_range(b"<2").unwrap().met(&v("1.99.99")));
        assert!(parse_range(b"<=2.0").unwrap().met(&v("2")));
        assert!(!parse_range(b"=3.34").unwrap().met(&v("3.34.1")));
        assert_eq!(parse_range(b"1.22").unwrap_err(), b"malformed range '1.22' (the approved forms are >=1.22, >1.22, <=1.22, <1.22, and =1.22)".to_vec());
        assert_eq!(parse_range(b">=1..2").unwrap_err(), b"malformed range '>=1..2' (dotted numeric segments, the approved forms are >=1.22, >1.22, <=1.22, <1.22, and =1.22)".to_vec());
    }

    #[test]
    fn versions_read_from_answers_and_stop_at_a_trailing_dot() {
        assert_eq!(
            first_version(b"go version go1.22.3 darwin/arm64"),
            Some(v("1.22.3"))
        );
        assert_eq!(first_version(b"git version 2.39.5"), Some(v("2.39.5")));
        assert_eq!(first_version(b"v20.11.1"), Some(v("20.11.1")));
        assert_eq!(first_version(b"awk version 20200816"), Some(v("20200816")));
        assert_eq!(first_version(b"no version here"), None);
        assert_eq!(first_version(b"3.43.2."), Some(v("3.43.2")));
    }

    #[test]
    fn need_text_reconstructs_the_manifest_line() {
        let n = Need {
            program: b"go".to_vec(),
            range: Some(parse_range(b">=1.22").unwrap()),
            flag: Some(b"version".to_vec()),
        };
        assert_eq!(n.text(), b"go >=1.22 (version)".to_vec());
        let n = Need {
            program: b"bash".to_vec(),
            range: None,
            flag: None,
        };
        assert_eq!(n.text(), b"bash".to_vec());
    }
}
