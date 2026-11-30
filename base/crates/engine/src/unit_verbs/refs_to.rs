//! ctx unit refs-to: the referrers of a unit or a full address, the ref_sessions that name a
//! unit and every REF and REFS value that names it.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::Inputs;

use super::wire::{self, line, unknown};

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let Some(target) = args.first() else {
        return wire::usage(&[b"Usage: ctx unit refs-to <unit>|<full address> [--all] [--json]", b"help: ctx unit help refs-to"]);
    };
    let mut json = false;
    let mut all = false;
    for a in &args[1..] {
        match a.as_slice() {
            b"--json" => json = true,
            b"--all" => all = true,
            _ => return unknown(b"refs-to", a),
        }
    }
    let target = target.clone();
    if target.first() == Some(&b'-') {
        return unknown(b"refs-to", &target);
    }
    let has_hash = target.contains(&b'#');
    let compressed = target.starts_with(b"~/") || target.starts_with(b"\"~/");
    if has_hash || compressed {
        if let Some(rc) = ref_ok(b"refs-to", &target) {
            return rc;
        }
    } else if !wire::slug_ok(&target) {
        return wire::usage(&[b"Usage: ctx unit refs-to <unit>|<full address> [--all] [--json]", b"help: ctx unit help refs-to"]);
    }
    let scope: Vec<Vec<u8>> = if all { vec![b"all".to_vec()] } else { Vec::new() };
    let a = wire::call(root, b"session.refs_to", &target, &scope, HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        return wire::ok(&a, &a.out);
    }
    let inp = Inputs { view: b"refs_to".to_vec(), ..Inputs::default() };
    match wire::view(&a.out, &inp) {
        Ok(r) => {
            if r.rc != 0 {
                let _ = std::io::stderr().write_all(&r.err);
                return r.rc;
            }
            wire::ok(&a, &r.out)
        }
        Err(rc) => rc,
    }
}

/// The compressed view form's refusal, then a retired short form's, then the full address shape.
fn ref_ok(label: &[u8], value: &[u8]) -> Option<i32> {
    let mut v = value;
    if v.len() >= 2 && v.first() == Some(&b'"') && v.last() == Some(&b'"') {
        v = &v[1..v.len() - 1];
    }
    if let Some(rest) = v.strip_prefix(b"~/") {
        line(&wire::cat(&[label, b": error: malformed ref '", &escape(value), b"': a compressed view form; a reference is a full address <owner>#<path>; write unit#<unit>/", rest, b" (ERR_INVALID_ARGUMENT)"]));
        return Some(1);
    }
    if let Some(full) = ref_full(v, b"<unit>") {
        line(&wire::cat(&[label, b": error: malformed ref '", &escape(value), b"': a reference is a full address <owner>#<path>; write ", &full, b" (ERR_INVALID_ARGUMENT)"]));
        return Some(1);
    }
    if !ref_shape_ok(v) {
        line(&wire::cat(&[label, b": error: malformed ref '", &escape(value), b"': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)"]));
        return Some(1);
    }
    None
}

/// The full address a retired form is written as, the suggest mode's shapes; nothing when no
/// class rewrites the value.
fn ref_full(v: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    let tail = |lead: &[u8], kind: &[u8]| -> Option<Vec<u8>> {
        v.strip_prefix(lead).filter(|r| !r.is_empty()).map(|r| wire::cat(&[b"unit#", unit, b"/", kind, b"/", r]))
    };
    for (lead, kind) in [
        (b"journal#".as_slice(), b"entry".as_slice()),
        (b"knowledge#", b"finding"),
        (b"backlog#", b"task"),
        (b"entry#", b"entry"),
        (b"task#", b"task"),
        (b"finding#", b"finding"),
    ] {
        if let Some(x) = tail(lead, kind) {
            return Some(x);
        }
    }
    for (md, kind) in [(b"journal.md#".as_slice(), b"entry".as_slice()), (b"knowledge.md#", b"finding"), (b"backlog.md#", b"task")] {
        for lead in [md.to_vec(), wire::cat(&[b"file#", md]), wire::cat(&[b"./", md])] {
            if let Some(r) = v.strip_prefix(&lead[..]).filter(|r| !r.is_empty()) {
                return Some(wire::cat(&[b"unit#", unit, b"/", kind, b"/", r]));
            }
        }
    }
    for lead in [b"lanes/".as_slice(), b"file#lanes/"] {
        if let Some(r) = v.strip_prefix(lead).filter(|r| !r.is_empty()) {
            return Some(wire::cat(&[b"unit#", unit, b"/lane/", r]));
        }
    }
    if let Some(r) = v.strip_prefix(b"lane#") {
        let (l, rest) = match r.iter().position(|&c| c == b'/') {
            Some(p) => (&r[..p], &r[p + 1..]),
            None => (r, b"recipe".as_slice()),
        };
        if l.is_empty() || rest.is_empty() {
            return None;
        }
        let mut it = rest.splitn(2, |&c| c == b'#');
        let art = it.next().unwrap_or_default();
        if !matches!(art, b"recipe" | b"report" | b"journal") {
            return None;
        }
        let mut path = wire::cat(&[b"unit#", unit, b"/lane/", l, b"/", art]);
        if let Some(id) = it.next().filter(|x| !x.is_empty()) {
            path.extend_from_slice(&wire::cat(&[b"/", id]));
        }
        return Some(path);
    }
    if let Some(r) = v.strip_prefix(b"IDEAS.md#").filter(|r| !r.is_empty()) {
        return Some(wire::cat(&[b"store#ideas/", r]));
    }
    if v == b"IDEAS.md" || v.ends_with(b"/IDEAS.md") {
        return Some(b"store#containers/ideas".to_vec());
    }
    if v.starts_with(b"@") {
        return None;
    }
    for owner in [b"unit#".as_slice(), b"store#", b"docs#", b"file#", b"./"] {
        if v.starts_with(owner) && (owner != b"./" || v.contains(&b'/')) {
            if v.contains(&b'/') {
                return None;
            }
        }
    }
    if v.contains(&b'/') {
        return Some(wire::cat(&[b"file#", v]));
    }
    if v.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-')) {
        if let Some(dot) = v.iter().rposition(|&c| c == b'.') {
            if dot > 0 && dot + 1 < v.len() && v[dot + 1].is_ascii_alphabetic() && v[dot + 1..].iter().all(u8::is_ascii_alphanumeric) {
                return Some(wire::cat(&[b"file#./", v]));
            }
        }
    }
    if [b"journal#".as_slice(), b"knowledge#", b"backlog#", b"lane#", b"task#", b"finding#", b"entry#"].iter().any(|p| v.starts_with(p)) {
        return Some(wire::cat(&[b"unit#", unit, b"/<entry|task|finding|lane>/<id>"]));
    }
    None
}

fn ref_shape_ok(r: &[u8]) -> bool {
    const BLANKS: &[&[u8]] = &[
        b"\xc2\x85", b"\xc2\xa0", b"\xe1\x9a\x80", b"\xe2\x80\x80", b"\xe2\x80\x81", b"\xe2\x80\x82", b"\xe2\x80\x83", b"\xe2\x80\x84", b"\xe2\x80\x85", b"\xe2\x80\x86",
        b"\xe2\x80\x87", b"\xe2\x80\x88", b"\xe2\x80\x89", b"\xe2\x80\x8a", b"\xe2\x80\xa8", b"\xe2\x80\xa9", b"\xe2\x80\xaf", b"\xe2\x81\x9f", b"\xe3\x80\x80",
    ];
    if r.iter().any(|&c| c <= 0x20 || c == 0x7f || c == b'"') || BLANKS.iter().any(|b| r.windows(b.len()).any(|w| w == *b)) {
        return false;
    }
    let Some(h) = r.iter().position(|&c| c == b'#') else { return false };
    if h < 1 || h + 1 >= r.len() {
        return false;
    }
    let owner = &r[..h];
    (owner[0].is_ascii_lowercase() || owner[0].is_ascii_digit())
        && owner.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'_' | b'-'))
}

/// The payload escape a refusal names a value by.
fn escape(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c => o.push(c),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::ref_shape_ok;

    #[test]
    fn an_owner_shape_is_read_whole() {
        assert!(ref_shape_ok(b"a#b"));
        assert!(ref_shape_ok(b"9x#y"));
        assert!(ref_shape_ok(b"a.b#y"));
        assert!(ref_shape_ok(b"a_b-c#z"));
        assert!(!ref_shape_ok(b"fooBAR#x"));
        assert!(!ref_shape_ok(b"aB#x"));
        assert!(!ref_shape_ok(b"a@b#x"));
        assert!(!ref_shape_ok(b"a:b#x"));
        assert!(!ref_shape_ok(b"#x"));
        assert!(!ref_shape_ok(b"a#"));
    }
}
