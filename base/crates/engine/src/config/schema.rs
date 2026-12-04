//! The configuration schema: its line grammar (cfg_schema_parse_stream), the value check every
//! write and default meets (val_check), and the quoting and escaping the answers print.

use ctx_storage::conf::{parse_val, records, trim, trim_end, trim_start};
use ctx_storage::sys::{is_file, path_of, q, readable};

use crate::fail::Fail;

/// One declared key, as the nine column row carried it.
#[derive(Clone)]
pub struct Key {
    pub key: Vec<u8>,
    pub presence: Vec<u8>,
    pub typ: Vec<u8>,
    pub one_of: Vec<u8>,
    pub min: Vec<u8>,
    pub max: Vec<u8>,
    pub default: Option<Vec<u8>>,
    pub desc: Vec<u8>,
}

/// The core search schema, declared by the engine and never stored as a module.
pub const SEARCH: &[u8] = b"timeout: optional integer min 1 default 10\n  Maximum seconds per module during fan-out search.\n";

/// The core run schema: the filters to prefer when several claim one command.
pub const RUN: &[u8] = b"filter-prefer: optional string\n  Filters to prefer when several claim one command, as a space separated list of <module>/<filter>, the first listed winning.\n";

/// The core record schema: the format number a drawer's data is written at, 0 for a shell-era
/// drawer and an absent value reading current.
pub const RECORD: &[u8] = b"format: optional integer min 0\n  The record format this workspace's data is written at; 0 is a shell-era drawer, and an absent value reads current.\nwritten-by: optional string\n  The ctx version that last stamped the record format; a drawer newer than the running ctx names it in the refusal.\n";

fn blank(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn ctl(c: u8) -> bool {
    (1..=31).contains(&c) || c == 127
}

/// awk's word(): the text before the first space, else before the first tab.
fn word(s: &[u8]) -> &[u8] {
    match s
        .iter()
        .position(|&c| c == b' ')
        .or_else(|| s.iter().position(|&c| c == b'\t'))
    {
        Some(i) => &s[..i],
        None => s,
    }
}

pub fn integer(s: &[u8]) -> bool {
    let d = s.strip_prefix(b"-").unwrap_or(s);
    match d {
        [b'0'] => true,
        [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

/// awk's numeric value of a string of the integer shape.
fn num(s: &[u8]) -> f64 {
    std::str::from_utf8(s)
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0.0)
}

fn key_name(k: &[u8]) -> bool {
    k.first().is_some_and(u8::is_ascii_lowercase)
        && k.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// The fields awk's split(s, a, /[ \t]+/) makes: an empty field before a leading run and after a
/// trailing one.
fn split_blanks(s: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        if blank(s[i]) {
            out.push(&s[start..i]);
            while i < s.len() && blank(s[i]) {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    out.push(&s[start..]);
    out
}

/// match(after, /[ \t]+default([ \t]|$)/): where the run before a default clause starts.
fn default_clause(after: &[u8]) -> Option<usize> {
    for i in 0..after.len() {
        if !blank(after[i]) {
            continue;
        }
        let mut j = i;
        while j < after.len() && blank(after[j]) {
            j += 1;
        }
        if after[j..].starts_with(b"default") && after.get(j + 7).is_none_or(|&c| blank(c)) {
            return Some(i);
        }
    }
    None
}

/// The value's fault against its declared type and bounds: its message and its code.
pub fn check(k: &Key, val: &[u8]) -> Option<(Vec<u8>, &'static str)> {
    const SCHEMA: &str = "ERR_SCHEMA_VIOLATION";
    const INVALID: &str = "ERR_INVALID_ARGUMENT";
    if val.contains(&b'\r') || val.contains(&b'\n') {
        return Some((b"holds a newline or carriage return".to_vec(), INVALID));
    }
    if std::str::from_utf8(val).is_err() {
        return Some((b"is not valid UTF-8".to_vec(), INVALID));
    }
    match k.typ.as_slice() {
        b"string" => {
            if val.is_empty() {
                return Some((b"cannot be empty".to_vec(), SCHEMA));
            }
            if !k.one_of.is_empty() && !k.one_of.split(|&c| c == b'|').any(|v| v == val) {
                return Some((q(&[b"'", val, b"' is not one of ", &k.one_of]), SCHEMA));
            }
            None
        }
        b"integer" => {
            if !integer(val) {
                return Some((q(&[b"takes an integer, not '", val, b"'"]), SCHEMA));
            }
            if !k.min.is_empty() && num(val) < num(&k.min) {
                return Some((q(&[val, b" is less than minimum ", &k.min]), SCHEMA));
            }
            if !k.max.is_empty() && num(val) > num(&k.max) {
                return Some((q(&[val, b" exceeds maximum ", &k.max]), SCHEMA));
            }
            None
        }
        b"boolean" => (val != b"true" && val != b"false")
            .then(|| (q(&[b"takes true or false, not '", val, b"'"]), SCHEMA)),
        b"path" => {
            if val.is_empty() {
                return Some((b"path cannot be empty".to_vec(), SCHEMA));
            }
            val.iter()
                .any(|&c| ctl(c))
                .then(|| (b"path holds a control character".to_vec(), INVALID))
        }
        t => Some((q(&[b"unknown type ", t]), SCHEMA)),
    }
}

/// cfg_schema_parse_stream: the declared keys in order, or the refusal's message.
///
/// # Errors
///
/// The refusal's message bytes, without the caller's label or code: a malformed line, an invalid
/// key, a duplicated clause, or a default that breaks its type.
pub fn parse(text: &[u8]) -> Result<Vec<Key>, Vec<u8>> {
    let mut keys: Vec<Key> = Vec::new();
    let mut last: Option<usize> = None;
    for (i, raw) in records(text).into_iter().enumerate() {
        let n = (i + 1).to_string();
        let n = n.as_bytes();
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.contains(&b'\r') {
            return Err(q(&[b"line ", n, b" holds a carriage return"]));
        }
        if std::str::from_utf8(line).is_err() {
            return Err(q(&[b"line ", n, b" is not valid UTF-8"]));
        }
        let lead = trim_start(line);
        if lead.is_empty() || lead[0] == b'#' {
            last = None;
            continue;
        }
        if let Some(d) = line.strip_prefix(b"  ") {
            let Some(at) = last else {
                return Err(q(&[
                    b"line ",
                    n,
                    b": orphaned description line with no preceding key",
                ]));
            };
            let k = &mut keys[at];
            let mut d = d;
            if k.desc.is_empty() {
                if let Some(rest) = d.strip_prefix(b"description:") {
                    if rest.first().is_some_and(|&c| blank(c)) {
                        d = trim_start(rest);
                    }
                }
            }
            if trim_start(d).is_empty() {
                return Err(q(&[
                    b"line ",
                    n,
                    b": empty description line for key '",
                    &k.key,
                    b"'",
                ]));
            }
            if !k.desc.is_empty() {
                k.desc.push(b'\n');
            }
            k.desc.extend_from_slice(d);
            continue;
        }
        if blank(line[0]) {
            return Err(q(&[
                b"line ",
                n,
                b": unexpected indentation (descriptions use 2 spaces)",
            ]));
        }
        let c = match line.iter().position(|&c| c == b':') {
            Some(c) if c > 0 => c,
            _ => {
                return Err(q(&[
                    b"line ",
                    n,
                    b": expected <key>: <required|optional> <type> ...",
                ]))
            }
        };
        let key = &line[..c];
        if key == b"namespace" {
            return Err(q(&[
                b"line ",
                n,
                b": 'namespace:' is not allowed in a config schema",
            ]));
        }
        if !key_name(key) {
            return Err(q(&[
                b"line ",
                n,
                b": invalid key '",
                key,
                b"' (expected ^[a-z][a-z0-9_-]*$)",
            ]));
        }
        if keys.iter().any(|k| k.key == key) {
            return Err(q(&[b"line ", n, b": key '", key, b"' declared twice"]));
        }
        let fail = |what: &[u8]| q(&[b"key '", key, b"': ", what]);
        let rest = &line[c + 1..];
        if !rest.first().is_some_and(|&c| blank(c)) {
            return Err(fail(b"expected space after ':'"));
        }
        let rest = trim(rest);
        let pres = word(rest);
        let rest = trim_start(&rest[pres.len()..]);
        if pres != b"required" && pres != b"optional" {
            return Err(fail(&q(&[
                b"presence must be required or optional, not '",
                pres,
                b"'",
            ])));
        }
        let typ = word(rest);
        let mut rest = trim_start(&rest[typ.len()..]);
        if !matches!(typ, b"string" | b"integer" | b"boolean" | b"path") {
            return Err(fail(&q(&[
                b"type must be string, integer, boolean, or path, not '",
                typ,
                b"'",
            ])));
        }
        let mut k = Key {
            key: key.to_vec(),
            presence: pres.to_vec(),
            typ: typ.to_vec(),
            one_of: Vec::new(),
            min: Vec::new(),
            max: Vec::new(),
            default: None,
            desc: Vec::new(),
        };
        let (mut has_oneof, mut has_min, mut has_max) = (false, false, false);
        while !rest.is_empty() {
            let cl = word(rest);
            if cl == b"default" {
                if pres == b"required" {
                    return Err(fail(b"required key cannot declare a default"));
                }
                let raw = trim_start(&rest[7..]);
                if raw.is_empty() {
                    return Err(fail(b"default clause requires a value"));
                }
                let Some(v) = parse_val(raw) else {
                    return Err(fail(b"malformed quoted default value"));
                };
                if v.is_empty() {
                    return Err(fail(b"default clause requires a value"));
                }
                if raw[0] != b'"' && raw[0] != b'\'' && v.iter().any(|&c| blank(c)) {
                    return Err(fail(b"default must be the final clause"));
                }
                k.default = Some(v);
                break;
            } else if typ == b"string" && cl == b"one-of" {
                if has_oneof {
                    return Err(fail(b"duplicate one-of clause"));
                }
                let after = trim_start(&rest[6..]);
                let raw = match default_clause(after) {
                    Some(at) => {
                        rest = trim_start(&after[at..]);
                        trim_end(&after[..at])
                    }
                    None => {
                        rest = b"";
                        after
                    }
                };
                if raw.is_empty() {
                    return Err(fail(b"one-of clause requires values"));
                }
                if raw.iter().any(|&c| ctl(c)) {
                    return Err(fail(b"one-of set holds a control character"));
                }
                for v in raw.split(|&c| c == b'|') {
                    if v.is_empty() {
                        return Err(fail(&q(&[b"one-of set '", raw, b"' holds an empty value"])));
                    }
                    if v.iter().any(|&c| blank(c)) {
                        let w = split_blanks(v);
                        if w.len() >= 2 && !w[1].is_empty() {
                            return Err(fail(&q(&[
                                b"unexpected clause '",
                                w[1],
                                b"' after one-of",
                            ])));
                        }
                        return Err(fail(&q(&[
                            b"one-of value '",
                            v,
                            b"' cannot contain whitespace",
                        ])));
                    }
                }
                k.one_of = raw.to_vec();
                has_oneof = true;
            } else if typ == b"integer" && (cl == b"min" || cl == b"max") {
                let is_min = cl == b"min";
                if (is_min && has_min) || (!is_min && has_max) {
                    return Err(fail(&q(&[b"duplicate ", cl, b" clause"])));
                }
                let r = trim_start(&rest[3..]);
                let mv = word(r);
                if !integer(mv) {
                    return Err(fail(&q(&[cl, b" takes an integer, not '", mv, b"'"])));
                }
                if is_min {
                    has_min = true;
                    k.min = mv.to_vec();
                } else {
                    has_max = true;
                    k.max = mv.to_vec();
                }
                rest = trim_start(&r[mv.len()..]);
            } else {
                return Err(fail(&q(&[
                    b"unsupported clause '",
                    cl,
                    b"' for type ",
                    typ,
                ])));
            }
        }
        if has_min && has_max && num(&k.min) > num(&k.max) {
            return Err(fail(&q(&[
                b"min (",
                &k.min,
                b") exceeds max (",
                &k.max,
                b")",
            ])));
        }
        if let Some(d) = &k.default {
            if let Some((why, _)) = check(&k, d) {
                return Err(fail(&q(&[b"invalid default '", d, b"': ", &why])));
            }
        }
        last = Some(keys.len());
        keys.push(k);
    }
    Ok(keys)
}

/// cfg_schema_parse <file> <label>: the declared keys, or the refusal line and its exit code.
///
/// # Errors
///
/// The refusal carrier: the file is unreadable or holds a NUL byte, or its body is malformed.
pub fn parse_file(file: &[u8], label: &[u8]) -> Result<Vec<Key>, Fail> {
    let read = || {
        if is_file(file) && readable(file) {
            std::fs::read(path_of(file)).ok()
        } else {
            None
        }
    };
    let Some(b) = read() else {
        return Err(Fail::line(
            2,
            q(&[
                label,
                b": error: cannot read schema file (ERR_STORAGE_READ)",
            ]),
        ));
    };
    if b.contains(&0) {
        return Err(Fail::line(
            1,
            q(&[
                label,
                b": error: schema file contains a NUL byte (ERR_INVALID_ARGUMENT)",
            ]),
        ));
    }
    parse_text(&b, label)
}

/// The declared keys of a schema body, framed with the caller's label.
///
/// # Errors
///
/// The refusal line naming the malformed line, with `ERR_INVALID_ARGUMENT`.
pub fn parse_text(b: &[u8], label: &[u8]) -> Result<Vec<Key>, Fail> {
    parse(b).map_err(|m| Fail::line(1, q(&[label, b": error: ", &m, b" (ERR_INVALID_ARGUMENT)"])))
}

/// cfg_jq: a JSON string, control characters escaped, other bytes as they are.
pub fn jq(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() + 2);
    o.push(b'"');
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c if c < 32 || c == 127 => o.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
            c => o.push(c),
        }
    }
    o.push(b'"');
    o
}

/// A value quoted for a configuration line or a schema's text, its backslashes and double
/// quotes escaped, when `need` says it must be.
fn quoted(v: &[u8], need: bool) -> Vec<u8> {
    if v.is_empty() {
        return b"\"\"".to_vec();
    }
    if !need {
        return v.to_vec();
    }
    let mut o = vec![b'"'];
    for &c in v {
        if c == b'\\' || c == b'"' {
            o.push(b'\\');
        }
        o.push(c);
    }
    o.push(b'"');
    o
}

fn special(v: &[u8]) -> bool {
    v.iter().any(|c| b"\"'\\#".contains(c))
}

/// cfg_format_val: the value a configuration line carries, quoted when it opens or ends with a
/// blank or holds a quote, a backslash, or a hash.
pub fn line_value(v: &[u8]) -> Vec<u8> {
    let edge = v.first().is_some_and(|&c| blank(c)) || v.last().is_some_and(|&c| blank(c));
    quoted(v, edge || special(v))
}

/// cfg_schema_val: a default in the schema's text form, quoted when it holds a blank, a quote,
/// a backslash, or a hash.
pub fn schema_value(v: &[u8]) -> Vec<u8> {
    quoted(v, v.iter().any(|&c| blank(c)) || special(v))
}

#[cfg(test)]
mod tests {
    use super::{check, default_clause, line_value, parse, schema_value, split_blanks, word};

    fn err(s: &str) -> String {
        String::from_utf8(parse(s.as_bytes()).err().unwrap()).unwrap()
    }

    #[test]
    fn parses_as_the_shell_awk() {
        let k = parse(b"mode: optional string one-of a|b\tdefault a # c\n  description: Picks.\n  More.\nn: optional integer min -1 max 10 default 3\n").unwrap();
        assert_eq!(
            (
                k[0].one_of.as_slice(),
                k[0].default.as_deref(),
                k[0].desc.as_slice()
            ),
            (&b"a|b"[..], Some(&b"a"[..]), &b"Picks.\nMore."[..])
        );
        assert_eq!(
            (k[1].min.as_slice(), k[1].max.as_slice()),
            (&b"-1"[..], &b"10"[..])
        );
        assert_eq!(
            err("k: optional\tstring default x\n"),
            "key 'k': presence must be required or optional, not 'optional\tstring'"
        );
        assert_eq!(
            err("k: optional string one-of a| b\n"),
            "key 'k': unexpected clause 'b' after one-of"
        );
        assert_eq!(
            err("k: optional string one-of a |b\n"),
            "key 'k': one-of value 'a ' cannot contain whitespace"
        );
        assert_eq!(
            err("k: optional integer min\n"),
            "key 'k': min takes an integer, not ''"
        );
        assert_eq!(
            err("k: optional integer min 2 max 1\n"),
            "key 'k': min (2) exceeds max (1)"
        );
        assert_eq!(
            err("k: optional string\n  description: \n"),
            "line 2: empty description line for key 'k'"
        );
        assert_eq!(
            err(":x\n"),
            "line 1: expected <key>: <required|optional> <type> ..."
        );
        assert_eq!(
            err("k: optional string\r\r\n"),
            "line 1 holds a carriage return"
        );
    }

    #[test]
    fn words_splits_and_quoting() {
        assert_eq!(word(b"a\tb c"), b"a\tb");
        assert_eq!(word(b"a\tb"), b"a");
        assert_eq!(split_blanks(b" b"), vec![&b""[..], b"b"]);
        assert_eq!(split_blanks(b"a "), vec![&b"a"[..], b""]);
        assert_eq!(default_clause(b"a|b  default x"), Some(3));
        assert_eq!(default_clause(b"a|defaults"), None);
        assert_eq!(line_value(b" x"), b"\" x\"");
        assert_eq!(line_value(b"a b"), b"a b");
        assert_eq!(schema_value(b"a b"), b"\"a b\"");
        assert_eq!(schema_value(br#"a"\"#), br#""a\"\\""#);
    }

    #[test]
    fn parses_the_shipped_grammar_fields_as_the_shell_did() {
        let k = parse(
            b"# module config\nmode: optional string one-of fast|balanced|thorough default balanced # comment\n  Selects execution mode.\ntab_mode: optional string one-of a|b\tdefault a\n  Tab before default.\nretries: optional integer min -1 max 10 default 3 # retry count\n  Retry budget.\nenabled: required boolean\n  Whether module is active.\ndb_path: optional path default .data/local.db\n  Storage file location.\nnote: optional string default \"hello # world\" # quoted default\n  Quoted default with hash.\n",
        )
        .unwrap();
        assert_eq!(k.len(), 6);
        assert_eq!(
            (
                k[0].key.as_slice(),
                k[0].presence.as_slice(),
                k[0].typ.as_slice()
            ),
            (&b"mode"[..], &b"optional"[..], &b"string"[..])
        );
        assert_eq!(
            (
                k[0].one_of.as_slice(),
                k[0].default.as_deref(),
                k[0].desc.as_slice()
            ),
            (
                &b"fast|balanced|thorough"[..],
                Some(&b"balanced"[..]),
                &b"Selects execution mode."[..]
            )
        );
        assert_eq!(
            (
                k[1].one_of.as_slice(),
                k[1].default.as_deref(),
                k[1].desc.as_slice()
            ),
            (&b"a|b"[..], Some(&b"a"[..]), &b"Tab before default."[..])
        );
        assert_eq!(
            (
                k[2].min.as_slice(),
                k[2].max.as_slice(),
                k[2].default.as_deref()
            ),
            (&b"-1"[..], &b"10"[..], Some(&b"3"[..]))
        );
        assert_eq!(
            (
                k[3].presence.as_slice(),
                k[3].typ.as_slice(),
                k[3].default.as_deref()
            ),
            (&b"required"[..], &b"boolean"[..], None)
        );
        assert_eq!(k[4].default.as_deref(), Some(&b".data/local.db"[..]));
        assert_eq!(k[5].default.as_deref(), Some(&b"hello # world"[..]));
    }

    #[test]
    fn refuses_schema_bodies_as_the_shell_grammar_did() {
        for (body, expected) in [
            ("namespace: mymod\n", "namespace"),
            ("UpperKey: optional string\n", "invalid key"),
            ("1digit: optional string\n", "invalid key"),
            ("a.b: optional string\n", "invalid key"),
            (
                "dup: optional string\ndup: optional integer\n",
                "declared twice",
            ),
            (
                "k: required string default abc\n",
                "required key cannot declare a default",
            ),
            (
                "k: optional string one-of a|b default c\n",
                "invalid default",
            ),
            ("k: optional string one-of a||b\n", "empty value"),
            ("k: optional string one-of a\tb|c\n", "control character"),
            ("k: optional string one-of a|b bogus\n", "unexpected clause"),
            (
                "k: optional string default foo one-of bar|baz\n",
                "final clause",
            ),
            (
                "k: optional string default \"foo\" one-of bar|baz\n",
                "malformed quoted default",
            ),
            ("k: optional integer default 10 min 1\n", "final clause"),
            (
                "k: optional string default # only comment\n",
                "requires a value",
            ),
            ("k: optional integer min 10 max 5\n", "exceeds max"),
            ("k: optional integer min abc\n", "integer"),
            ("k: optional integer min 007\n", "integer"),
            ("k: optional integer max 05\n", "integer"),
            ("k: optional integer default 05\n", "invalid default"),
            ("k: optional integer min 5 default 2\n", "invalid default"),
            ("k: optional integer max 5 default 9\n", "invalid default"),
            ("k: optional boolean default yes\n", "invalid default"),
            ("k: optional string min 1\n", "unsupported clause"),
            ("k: optional integer one-of 1|2\n", "unsupported clause"),
            (
                "  orphaned description\nk: optional string\n",
                "orphaned description",
            ),
            (
                "k: optional string\n\n  orphaned after blank\n",
                "orphaned description",
            ),
            (" badindent: optional string\n", "unexpected indentation"),
            ("k: optional string\r\r\n", "holds a carriage return"),
        ] {
            let err = String::from_utf8(parse(body.as_bytes()).err().unwrap()).unwrap();
            assert!(
                err.contains(expected),
                "body {body:?} read {err:?}, not {expected:?}"
            );
        }
    }

    #[test]
    fn checks_values_against_type_and_constraints_as_the_shell_did() {
        let k = parse(b"ab: optional string one-of a|b\nr1: optional integer min 1 max 10\nr0: optional integer min 0 max 10\nrn: optional integer min -5 max 10\nrm: optional integer min -10 max 10\nbo: optional boolean\npa: optional path\n").unwrap();
        let key = |name: &str| k.iter().find(|key| key.key == name.as_bytes()).unwrap();
        let ok =
            |name: &str, v: &str| assert_eq!(check(key(name), v.as_bytes()), None, "{name}={v}");
        let bad = |name: &str, v: &str, why: &str| {
            let (got, code) =
                check(key(name), v.as_bytes()).unwrap_or_else(|| panic!("{name}={v} passed"));
            assert!(
                String::from_utf8_lossy(&got).contains(why),
                "{name}={v} read {got:?}"
            );
            assert!(code == "ERR_SCHEMA_VIOLATION" || code == "ERR_INVALID_ARGUMENT");
        };
        ok("ab", "a");
        bad("ab", "c", "not one of");
        ok("r1", "1");
        ok("r0", "0");
        ok("rn", "-1");
        bad("r1", "05", "takes an integer");
        bad("rm", "-05", "takes an integer");
        bad("r1", "0", "less than minimum");
        bad("r1", "11", "exceeds maximum");
        bad("r1", "ten", "takes an integer");
        ok("bo", "true");
        ok("bo", "false");
        bad("bo", "1", "takes true or false");
        ok("pa", "data/file.db");
        bad("pa", "", "path cannot be empty");
        bad("pa", "a\rb", "holds a newline or carriage return");
    }
}
