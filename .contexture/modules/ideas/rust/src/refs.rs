//! A reference's shape and its target: `<owner>#<path>`, one token; a file path checked
//! inside the workspace, every other owner through its own `ctx <owner> get`.

use crate::text::{esc, os_from_bytes, q};
use std::collections::HashMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// The owner's shape: a lowercase word.
fn owner_ok(o: &[u8]) -> bool {
    match o.first() {
        Some(&c) if c.is_ascii_lowercase() || c.is_ascii_digit() => o.iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'_' || c == b'-'
        }),
        _ => false,
    }
}

/// The reference's shape: one `#`, a nonempty owner and path, and no blank, control byte, or
/// double quote.
pub fn shape_ok(r: &[u8]) -> bool {
    let Some(h) = r.iter().position(|&c| c == b'#') else {
        return false;
    };
    if h == 0 || h + 1 >= r.len() {
        return false;
    }
    if r.iter().any(|&c| c <= 32 || c == b'"' || c == 127) {
        return false;
    }
    owner_ok(&r[..h])
}

/// The refusal line for a malformed reference.
pub fn shape_fail(r: &[u8]) -> Vec<u8> {
    q(&[
        b"malformed ref '",
        &esc(r),
        b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes",
    ])
}

/// The caller's runtime facts a target check needs.
pub struct Check<'a> {
    pub bin: &'a [u8],
    pub root: &'a [u8],
}

/// Whether a file path lies inside the workspace: an absolute path under the root, or a
/// relative one that never climbs above it; outside is not checked for existing.
fn file_inside(path: &[u8], root: &[u8]) -> bool {
    if path.first() == Some(&b'/') {
        let root_slash = q(&[root, b"/"]);
        return path.len() >= root_slash.len()
            && &path[..root_slash.len()] == root_slash.as_slice();
    }
    let mut depth: i64 = 0;
    for seg in path.split(|&c| c == b'/') {
        match seg {
            b".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            b"" | b"." => {}
            _ => depth += 1,
        }
    }
    true
}

fn exists(target: &[u8]) -> bool {
    let os = os_from_bytes(target);
    Path::new(&os).exists()
}

/// The owner's kind: has its `get`, is installed without one, or is not installed.
enum Kind {
    Has,
    NoGet,
    None,
}

/// The whole check: every added ref names something that exists.
pub fn check(c: &Check<'_>, refs: &[Vec<u8>]) -> Result<(), (i32, Vec<u8>, &'static str)> {
    let mut kinds: HashMap<Vec<u8>, Kind> = HashMap::new();
    for r in refs {
        let Some(h) = r.iter().position(|&x| x == b'#') else {
            return Err((1, shape_fail(r), "ERR_INVALID_ARGUMENT"));
        };
        let owner = &r[..h];
        let path = &r[h + 1..];
        if owner == b"file" {
            let file = match path.iter().position(|&x| x == b'#') {
                Some(p) => &path[..p],
                None => path,
            };
            if !file_inside(file, c.root) {
                continue;
            }
            let target = if file.first() == Some(&b'/') {
                file.to_vec()
            } else {
                q(&[c.root, b"/", file])
            };
            if exists(&target) {
                continue;
            }
            return Err((
                1,
                q(&[b"ref '", &esc(r), b"': target not found"]),
                "ERR_ENTITY_NOT_FOUND",
            ));
        }
        let kind = kinds
            .entry(owner.to_vec())
            .or_insert_with(|| owner_kind(c, owner));
        match kind {
            Kind::None => {
                return Err((
                    1,
                    q(&[
                        b"ref '",
                        &esc(r),
                        b"': owner '",
                        &esc(owner),
                        b"' is not installed",
                    ]),
                    "ERR_ENTITY_NOT_FOUND",
                ))
            }
            Kind::NoGet => {
                return Err((
                    1,
                    q(&[
                        b"ref '",
                        &esc(r),
                        b"': owner '",
                        &esc(owner),
                        b"' has no get verb",
                    ]),
                    "ERR_ENTITY_NOT_FOUND",
                ))
            }
            Kind::Has => {}
        }
        if path.first() == Some(&b'-') {
            return Err((
                1,
                q(&[b"ref '", &esc(r), b"': target not found"]),
                "ERR_ENTITY_NOT_FOUND",
            ));
        }
        if run(c, owner, &[b"get", path]) {
            continue;
        }
        return Err((
            1,
            q(&[b"ref '", &esc(r), b"': target not found"]),
            "ERR_ENTITY_NOT_FOUND",
        ));
    }
    Ok(())
}

fn run(c: &Check<'_>, owner: &[u8], args: &[&[u8]]) -> bool {
    let mut cmd = Command::new(os_from_bytes(c.bin));
    cmd.arg(os_from_bytes(owner));
    for a in args {
        cmd.arg(os_from_bytes(a));
    }
    cmd.current_dir(os_from_bytes(c.root))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn owner_kind(c: &Check<'_>, owner: &[u8]) -> Kind {
    let reserved = run(c, b"_reserved", &[owner]);
    if reserved {
        return if run(c, b"_builtin", &[owner]) {
            Kind::NoGet
        } else {
            Kind::None
        };
    }
    if run(c, owner, &[b"help", b"get"]) {
        Kind::Has
    } else if run(c, owner, &[b"help"]) {
        Kind::NoGet
    } else {
        Kind::None
    }
}
