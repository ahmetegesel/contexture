//! The field declaration check: every line of a container's field declaration, as the
//! module library's fields_decl_check answers it.

pub const RESERVED: [&str; 9] = ["json", "limit", "type", "mode", "container", "id", "ref", "unset", "stdin"];
pub const RESERVED_PREFIXES: [&str; 2] = ["add-", "remove-"];

pub const GRAMMAR: &str =
    "a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]";

/// A refused declaration: the 1 based line it stopped at and the validator's message, its
/// label and code aside.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub line: usize,
    pub message: Vec<u8>,
}

pub fn reserved(name: &[u8]) -> bool {
    RESERVED.iter().any(|r| name == r.as_bytes()) || RESERVED_PREFIXES.iter().any(|p| name.starts_with(p.as_bytes()))
}

fn reserved_list() -> String {
    let mut s = RESERVED.join(", ");
    for p in RESERVED_PREFIXES {
        s.push_str(", any name starting with ");
        s.push_str(p);
    }
    s
}

/// awk's substr(s, m[, n]) over bytes, 1 based and clamped.
fn substr(s: &[u8], m: i64, n: Option<i64>) -> &[u8] {
    let len = s.len() as i64;
    let start = m.max(1);
    let end = match n {
        Some(n) => (m + n - 1).min(len),
        None => len,
    };
    if end < start {
        return &[];
    }
    &s[(start - 1) as usize..end as usize]
}

/// awk's index(s, t), 1 based, 0 for none.
fn index(s: &[u8], t: &[u8]) -> usize {
    if t.is_empty() {
        return 0;
    }
    s.windows(t.len()).position(|w| w == t).map(|i| i + 1).unwrap_or(0)
}

fn word(s: &[u8]) -> &[u8] {
    match s.iter().position(|&c| c == b' ') {
        Some(i) => &s[..i],
        None => s,
    }
}

fn ltrim(s: &[u8]) -> &[u8] {
    let i = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    &s[i..]
}

fn name_ok(n: &[u8]) -> bool {
    match n.first() {
        Some(c) if c.is_ascii_lowercase() => {
            n.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
        }
        _ => false,
    }
}

fn msg(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// Every field line checked in order: rc 0 as Ok, or the first refusal.
pub fn decl_check(lines: &[&[u8]]) -> Result<(), Refusal> {
    let mut declared: Vec<&[u8]> = Vec::new();
    for (i0, &l) in lines.iter().enumerate() {
        let i = i0 + 1;
        let fail = |m: Vec<u8>| Err(Refusal { line: i, message: m });
        let ln = i.to_string();
        let ln = ln.as_bytes();
        if l.contains(&b'\r') {
            return fail(msg(&[b"declaration line ", ln, b" holds a carriage return"]));
        }
        if std::str::from_utf8(l).is_err() {
            return fail(msg(&[b"declaration line ", ln, b" is not valid UTF-8"]));
        }
        if l.is_empty() {
            return fail(msg(&[b"declaration line ", ln, b" is empty"]));
        }
        let c = index(l, b":");
        if c < 2 {
            return fail(msg(&[b"declaration line ", ln, b": ", GRAMMAR.as_bytes()]));
        }
        let name = &l[..c - 1];
        let field = |m: &[&[u8]]| {
            let mut v = msg(&[b"field '", name, b"': "]);
            v.extend_from_slice(&m.concat());
            v
        };
        if !name_ok(name) {
            return fail(field(&[b"a field name is lowercase letters, digits, underscore, and dash, starting with a letter"]));
        }
        if reserved(name) {
            return fail(field(&[b"the name is reserved (", reserved_list().as_bytes(), b")"]));
        }
        if declared.contains(&name) {
            return fail(field(&[b"declared twice"]));
        }
        if l.last() == Some(&b' ') {
            return fail(field(&[b"the line ends with a blank"]));
        }
        if index(l, b"  ") > 0 {
            return fail(field(&[b"the line holds a doubled blank"]));
        }
        let mut rest: &[u8] = &l[c..];
        if rest.first() != Some(&b' ') {
            return fail(field(&[GRAMMAR.as_bytes()]));
        }
        rest = ltrim(rest);
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"required" && w != b"optional" {
            return fail(field(&[b"the presence clause is required or optional, not '", w, b"'"]));
        }
        let required = w == b"required";
        let w = word(rest);
        rest = ltrim(&rest[w.len()..]);
        if w != b"line" && w != b"block" {
            return fail(field(&[b"the shape clause is line or block, not '", w, b"'"]));
        }
        let block = w == b"block";
        let mut list = false;
        if word(rest) == b"list" {
            list = true;
            rest = ltrim(substr(rest, 5, None));
        }
        let mut set: Vec<u8> = Vec::new();
        let mut oneof: Vec<Vec<u8>> = Vec::new();
        let mut hasset = false;
        let owned_rest: Vec<u8>;
        if word(rest) == b"one-of" {
            let mut s = substr(rest, 7, None).to_vec();
            s.push(b' ');
            let p = index(&s, b" default ") as i64;
            if p > 0 {
                set = substr(&s, 2, Some(p - 2)).to_vec();
                let r = substr(&s, p + 1, None);
                owned_rest = substr(r, 1, Some(r.len() as i64 - 1)).to_vec();
            } else {
                set = substr(&s, 2, Some(s.len() as i64 - 2)).to_vec();
                owned_rest = Vec::new();
            }
            if set.is_empty() {
                return fail(field(&[b"the one-of clause names no value"]));
            }
            for v in set.split(|&c| c == b'|') {
                if v.is_empty() {
                    return fail(field(&[b"the one-of set '", &set, b"' holds an empty value"]));
                }
                for w in v.split(|&c| c == b' ').skip(1) {
                    if w == b"list" || w == b"one-of" {
                        return fail(field(&[b"a clause after one-of ('", w, b"'): only a default may follow the one-of set"]));
                    }
                }
                oneof.push(v.to_vec());
            }
            hasset = true;
        } else {
            owned_rest = rest.to_vec();
        }
        let rest = owned_rest;
        let mut def: Vec<u8> = Vec::new();
        let mut hasdef = false;
        let mut leftover = rest.as_slice();
        if word(&rest) == b"default" {
            def = substr(&rest, 9, None).to_vec();
            if def.is_empty() {
                return fail(field(&[b"the default clause takes a value"]));
            }
            hasdef = true;
            leftover = &[];
        }
        if !leftover.is_empty() {
            return fail(field(&[b"unknown clause '", leftover, b"' (", GRAMMAR.as_bytes(), b")"]));
        }
        if block && list {
            return fail(field(&[b"a block field cannot be a list (no write form adds a block item)"]));
        }
        if block && hasset {
            return fail(field(&[b"a block field takes no one-of set"]));
        }
        if block && hasdef {
            return fail(field(&[b"a block field takes no default"]));
        }
        if list && hasdef {
            return fail(field(&[b"a list field takes no default"]));
        }
        if hasdef && required {
            return fail(field(&[b"a required field takes no default (a default fills an absent optional field)"]));
        }
        if hasdef && hasset && def == b"today" {
            return fail(field(&[b"a today default cannot satisfy a one-of set"]));
        }
        if hasdef && hasset && !oneof.iter().any(|v| *v == def) {
            return fail(field(&[b"the default '", &def, b"' is not one of ", &set]));
        }
        declared.push(name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(lines: &[&str]) -> Result<(), (usize, String)> {
        let b: Vec<&[u8]> = lines.iter().map(|l| l.as_bytes()).collect();
        decl_check(&b).map_err(|r| (r.line, String::from_utf8(r.message).unwrap()))
    }

    fn refused(lines: &[&str]) -> String {
        check(lines).unwrap_err().1
    }

    #[test]
    fn accepts_every_clause_in_order() {
        assert_eq!(
            check(&[
                "title: required line",
                "body: optional block",
                "tags: optional line list",
                "status: required line one-of OPEN|PICKED|DROPPED",
                "kind: optional line one-of a b|c default a b",
                "when: optional line default today",
                "note: optional line default some words here",
            ]),
            Ok(())
        );
    }

    #[test]
    fn refuses_the_line_shape() {
        assert_eq!(check(&["a: required line", "b\r: optional line"]), Err((2, "declaration line 2 holds a carriage return".into())));
        assert_eq!(refused(&["a: required l\u{e9}ne\u{0}"]).as_str(), "field 'a': the shape clause is line or block, not 'l\u{e9}ne\u{0}'");
        assert_eq!(check(&[""]), Err((1, "declaration line 1 is empty".into())));
        assert_eq!(refused(&[":x"]), format!("declaration line 1: {GRAMMAR}"));
        assert_eq!(refused(&["nocolon"]), format!("declaration line 1: {GRAMMAR}"));
        assert_eq!(refused(&["a:required line"]), format!("field 'a': {GRAMMAR}"));
        assert_eq!(refused(&["a: required line "]), "field 'a': the line ends with a blank");
        assert_eq!(refused(&["a: required  line"]), "field 'a': the line holds a doubled blank");
        let bad = decl_check(&[&b"a: required \xff"[..]]).unwrap_err();
        assert_eq!(bad.message, b"declaration line 1 is not valid UTF-8");
    }

    #[test]
    fn refuses_names() {
        assert!(refused(&["A: required line"]).ends_with("starting with a letter"));
        assert!(refused(&["1a: required line"]).starts_with("field '1a': a field name"));
        assert_eq!(
            refused(&["id: required line"]),
            "field 'id': the name is reserved (json, limit, type, mode, container, id, ref, unset, stdin, any name starting with add-, any name starting with remove-)"
        );
        assert!(refused(&["add-x: required line"]).contains("the name is reserved"));
        assert_eq!(check(&["a: required line", "a: optional line"]), Err((2, "field 'a': declared twice".into())));
    }

    #[test]
    fn refuses_clauses() {
        assert_eq!(refused(&["a: maybe line"]), "field 'a': the presence clause is required or optional, not 'maybe'");
        assert_eq!(refused(&["a: required text"]), "field 'a': the shape clause is line or block, not 'text'");
        assert_eq!(refused(&["a: required"]), "field 'a': the shape clause is line or block, not ''");
        assert_eq!(refused(&["a: optional line one-of"]), "field 'a': the one-of clause names no value");
        assert_eq!(refused(&["a: optional line one-of A||B"]), "field 'a': the one-of set 'A||B' holds an empty value");
        assert_eq!(
            refused(&["a: optional line one-of A list"]),
            "field 'a': a clause after one-of ('list'): only a default may follow the one-of set"
        );
        assert_eq!(refused(&["a: optional line default"]), "field 'a': the default clause takes a value");
        assert_eq!(refused(&["a: optional line extra"]), format!("field 'a': unknown clause 'extra' ({GRAMMAR})"));
        assert_eq!(refused(&["a: optional block list"]), "field 'a': a block field cannot be a list (no write form adds a block item)");
        assert_eq!(refused(&["a: optional block one-of X"]), "field 'a': a block field takes no one-of set");
        assert_eq!(refused(&["a: optional block default x"]), "field 'a': a block field takes no default");
        assert_eq!(refused(&["a: optional line list default x"]), "field 'a': a list field takes no default");
        assert_eq!(
            refused(&["a: required line default x"]),
            "field 'a': a required field takes no default (a default fills an absent optional field)"
        );
        assert_eq!(refused(&["a: optional line one-of X|today default today"]), "field 'a': a today default cannot satisfy a one-of set");
        assert_eq!(refused(&["a: optional line one-of X|Y default Z"]), "field 'a': the default 'Z' is not one of X|Y");
    }

    #[test]
    fn substr_clamps_as_awk() {
        assert_eq!(substr(b"abc", 2, None), b"bc");
        assert_eq!(substr(b"abc", 2, Some(-1)), b"");
        assert_eq!(substr(b"abc", 0, Some(2)), b"a");
        assert_eq!(substr(b"abc", 5, None), b"");
    }
}
