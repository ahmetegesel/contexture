//! The configuration schema's grammar: the declared keys parsed from a schema text, the value
//! check every default meets, and the builtin schemas the binary carries as data. The failures
//! are kinds with their values; no sentence is made here, the renderer makes today's words.

use crate::contract::{Bytes, Code, ERR_INVALID_ARGUMENT};

use super::text::{parse_val, records, trim_end, trim_start};
use crate::text::trim_blank as trim;

const SEARCH: &str = include_str!("builtin/search.schema");
const RUN: &str = include_str!("builtin/run.schema");
const RECORD: &str = include_str!("builtin/record.schema");
const CATALOG: &str = include_str!("builtin/catalog.schema");

/// The builtin schema texts of the core namespaces: search, run, record, and the catalog whose
/// official address is the value the edge handed in; none for any other name.
pub fn builtin(name: &[u8], official: &[u8]) -> Option<Vec<u8>> {
    match name {
        b"search" => Some(SEARCH.as_bytes().to_vec()),
        b"run" => Some(RUN.as_bytes().to_vec()),
        b"record" => Some(RECORD.as_bytes().to_vec()),
        b"catalog" => Some(catalog(official)),
        _ => None,
    }
}

/// The catalog schema's text: the template's official placeholder filled with the address.
pub fn catalog(official: &[u8]) -> Vec<u8> {
    const PLACEHOLDER: &[u8] = b"{official}";
    let template = CATALOG.as_bytes();
    let mut out = Vec::with_capacity(template.len() + official.len());
    let mut rest = template;
    while let Some(at) = rest
        .windows(PLACEHOLDER.len())
        .position(|w| w == PLACEHOLDER)
    {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(official);
        rest = &rest[at + PLACEHOLDER.len()..];
    }
    out.extend_from_slice(rest);
    out
}

/// One declared key, as the nine column row carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: Bytes,
    pub presence: Bytes,
    pub typ: Bytes,
    pub one_of: Bytes,
    pub min: Bytes,
    pub max: Bytes,
    pub default: Option<Bytes>,
    pub desc: Bytes,
}

/// A schema line's fault: the line or key it names and the values the renderer turns into
/// today's sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaKind {
    CarriageReturn {
        line: usize,
    },
    NotUtf8 {
        line: usize,
    },
    OrphanDescription {
        line: usize,
    },
    EmptyDescription {
        line: usize,
        key: Bytes,
    },
    UnexpectedIndent {
        line: usize,
    },
    ExpectedLine {
        line: usize,
    },
    NamespaceLine {
        line: usize,
    },
    InvalidKey {
        line: usize,
        key: Bytes,
    },
    DuplicateKey {
        line: usize,
        key: Bytes,
    },
    ExpectedSpace {
        key: Bytes,
    },
    Presence {
        key: Bytes,
        word: Bytes,
    },
    Type {
        key: Bytes,
        word: Bytes,
    },
    RequiredDefault {
        key: Bytes,
    },
    DefaultMissing {
        key: Bytes,
    },
    MalformedDefault {
        key: Bytes,
    },
    DefaultNotFinal {
        key: Bytes,
    },
    OneOfTwice {
        key: Bytes,
    },
    OneOfMissing {
        key: Bytes,
    },
    OneOfControl {
        key: Bytes,
    },
    OneOfSetEmpty {
        key: Bytes,
        set: Bytes,
    },
    ClauseAfterOneOf {
        key: Bytes,
        clause: Bytes,
    },
    OneOfWhitespace {
        key: Bytes,
        value: Bytes,
    },
    BoundTwice {
        key: Bytes,
        min: bool,
    },
    BoundNotInteger {
        key: Bytes,
        min: bool,
        word: Bytes,
    },
    UnsupportedClause {
        key: Bytes,
        clause: Bytes,
        typ: Bytes,
    },
    MinExceedsMax {
        key: Bytes,
        min: Bytes,
        max: Bytes,
    },
    InvalidDefault {
        key: Bytes,
        value: Bytes,
        fault: ValueFault,
    },
}

/// A value's fault against its declared type and bounds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueFault {
    Newline,
    NotUtf8,
    Empty,
    NotOneOf { value: Bytes, set: Bytes },
    NotInteger { value: Bytes },
    BelowMin { value: Bytes, min: Bytes },
    AboveMax { value: Bytes, max: Bytes },
    NotBoolean { value: Bytes },
    PathEmpty,
    PathControl,
    UnknownType { typ: Bytes },
}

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

/// The integer shape: an optional minus, then 0 or a digit run with no leading zero.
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

/// A declared key's name: lowercase letters, digits, underscore, and dash, starting with a
/// letter.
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

/// The value's fault against its declared type and bounds, and the code today's line carries.
pub fn validate(k: &Key, val: &[u8]) -> Option<(ValueFault, Code)> {
    const SCHEMA: Code = Code::new(b"ERR_SCHEMA_VIOLATION");
    if val.contains(&b'\r') || val.contains(&b'\n') {
        return Some((ValueFault::Newline, ERR_INVALID_ARGUMENT));
    }
    if std::str::from_utf8(val).is_err() {
        return Some((ValueFault::NotUtf8, ERR_INVALID_ARGUMENT));
    }
    match k.typ.as_slice() {
        b"string" => {
            if val.is_empty() {
                return Some((ValueFault::Empty, SCHEMA));
            }
            if !k.one_of.is_empty() && !k.one_of.split(|&c| c == b'|').any(|v| v == val) {
                return Some((
                    ValueFault::NotOneOf {
                        value: val.to_vec(),
                        set: k.one_of.clone(),
                    },
                    SCHEMA,
                ));
            }
            None
        }
        b"integer" => {
            if !integer(val) {
                return Some((
                    ValueFault::NotInteger {
                        value: val.to_vec(),
                    },
                    SCHEMA,
                ));
            }
            if !k.min.is_empty() && num(val) < num(&k.min) {
                return Some((
                    ValueFault::BelowMin {
                        value: val.to_vec(),
                        min: k.min.clone(),
                    },
                    SCHEMA,
                ));
            }
            if !k.max.is_empty() && num(val) > num(&k.max) {
                return Some((
                    ValueFault::AboveMax {
                        value: val.to_vec(),
                        max: k.max.clone(),
                    },
                    SCHEMA,
                ));
            }
            None
        }
        b"boolean" => (val != b"true" && val != b"false").then(|| {
            (
                ValueFault::NotBoolean {
                    value: val.to_vec(),
                },
                SCHEMA,
            )
        }),
        b"path" => {
            if val.is_empty() {
                return Some((ValueFault::PathEmpty, SCHEMA));
            }
            val.iter()
                .any(|&c| ctl(c))
                .then_some((ValueFault::PathControl, ERR_INVALID_ARGUMENT))
        }
        t => Some((ValueFault::UnknownType { typ: t.to_vec() }, SCHEMA)),
    }
}

/// The declared keys in order, or the first line's fault.
///
/// # Errors
///
/// The kind naming the malformed line or key and its values.
pub fn parse(text: &[u8]) -> Result<Vec<Key>, SchemaKind> {
    let mut keys: Vec<Key> = Vec::new();
    let mut last: Option<usize> = None;
    for (i, raw) in records(text).into_iter().enumerate() {
        let n = i + 1;
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.contains(&b'\r') {
            return Err(SchemaKind::CarriageReturn { line: n });
        }
        if std::str::from_utf8(line).is_err() {
            return Err(SchemaKind::NotUtf8 { line: n });
        }
        let lead = trim_start(line);
        if lead.is_empty() || lead[0] == b'#' {
            last = None;
            continue;
        }
        if let Some(d) = line.strip_prefix(b"  ") {
            let Some(at) = last else {
                return Err(SchemaKind::OrphanDescription { line: n });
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
                return Err(SchemaKind::EmptyDescription {
                    line: n,
                    key: k.key.clone(),
                });
            }
            if !k.desc.is_empty() {
                k.desc.push(b'\n');
            }
            k.desc.extend_from_slice(d);
            continue;
        }
        if blank(line[0]) {
            return Err(SchemaKind::UnexpectedIndent { line: n });
        }
        let c = match line.iter().position(|&c| c == b':') {
            Some(c) if c > 0 => c,
            _ => return Err(SchemaKind::ExpectedLine { line: n }),
        };
        let key = &line[..c];
        if key == b"namespace" {
            return Err(SchemaKind::NamespaceLine { line: n });
        }
        if !key_name(key) {
            return Err(SchemaKind::InvalidKey {
                line: n,
                key: key.to_vec(),
            });
        }
        if keys.iter().any(|k| k.key == key) {
            return Err(SchemaKind::DuplicateKey {
                line: n,
                key: key.to_vec(),
            });
        }
        let named = || key.to_vec();
        let rest = &line[c + 1..];
        if !rest.first().is_some_and(|&c| blank(c)) {
            return Err(SchemaKind::ExpectedSpace { key: named() });
        }
        let rest = trim(rest);
        let pres = word(rest);
        let rest = trim_start(&rest[pres.len()..]);
        if pres != b"required" && pres != b"optional" {
            return Err(SchemaKind::Presence {
                key: named(),
                word: pres.to_vec(),
            });
        }
        let typ = word(rest);
        let mut rest = trim_start(&rest[typ.len()..]);
        if !matches!(typ, b"string" | b"integer" | b"boolean" | b"path") {
            return Err(SchemaKind::Type {
                key: named(),
                word: typ.to_vec(),
            });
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
                    return Err(SchemaKind::RequiredDefault { key: named() });
                }
                let raw = trim_start(&rest[7..]);
                if raw.is_empty() {
                    return Err(SchemaKind::DefaultMissing { key: named() });
                }
                let Some(v) = parse_val(raw) else {
                    return Err(SchemaKind::MalformedDefault { key: named() });
                };
                if v.is_empty() {
                    return Err(SchemaKind::DefaultMissing { key: named() });
                }
                if raw[0] != b'"' && raw[0] != b'\'' && v.iter().any(|&c| blank(c)) {
                    return Err(SchemaKind::DefaultNotFinal { key: named() });
                }
                k.default = Some(v);
                break;
            } else if typ == b"string" && cl == b"one-of" {
                if has_oneof {
                    return Err(SchemaKind::OneOfTwice { key: named() });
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
                    return Err(SchemaKind::OneOfMissing { key: named() });
                }
                if raw.iter().any(|&c| ctl(c)) {
                    return Err(SchemaKind::OneOfControl { key: named() });
                }
                for v in raw.split(|&c| c == b'|') {
                    if v.is_empty() {
                        return Err(SchemaKind::OneOfSetEmpty {
                            key: named(),
                            set: raw.to_vec(),
                        });
                    }
                    if v.iter().any(|&c| blank(c)) {
                        let w = split_blanks(v);
                        if w.len() >= 2 && !w[1].is_empty() {
                            return Err(SchemaKind::ClauseAfterOneOf {
                                key: named(),
                                clause: w[1].to_vec(),
                            });
                        }
                        return Err(SchemaKind::OneOfWhitespace {
                            key: named(),
                            value: v.to_vec(),
                        });
                    }
                }
                k.one_of = raw.to_vec();
                has_oneof = true;
            } else if typ == b"integer" && (cl == b"min" || cl == b"max") {
                let is_min = cl == b"min";
                if (is_min && has_min) || (!is_min && has_max) {
                    return Err(SchemaKind::BoundTwice {
                        key: named(),
                        min: is_min,
                    });
                }
                let r = trim_start(&rest[3..]);
                let mv = word(r);
                if !integer(mv) {
                    return Err(SchemaKind::BoundNotInteger {
                        key: named(),
                        min: is_min,
                        word: mv.to_vec(),
                    });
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
                return Err(SchemaKind::UnsupportedClause {
                    key: named(),
                    clause: cl.to_vec(),
                    typ: typ.to_vec(),
                });
            }
        }
        if has_min && has_max && num(&k.min) > num(&k.max) {
            return Err(SchemaKind::MinExceedsMax {
                key: named(),
                min: k.min.clone(),
                max: k.max.clone(),
            });
        }
        if let Some(d) = &k.default {
            if let Some((fault, _)) = validate(&k, d) {
                return Err(SchemaKind::InvalidDefault {
                    key: named(),
                    value: d.clone(),
                    fault,
                });
            }
        }
        last = Some(keys.len());
        keys.push(k);
    }
    Ok(keys)
}

/// A value quoted for a configuration line, its backslashes and double quotes escaped, when
/// `need` says it must be: the writer's line form, composed as stored text.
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

/// The value a configuration line carries, quoted when it opens or ends with a blank or holds
/// a quote, a backslash, or a hash: the writer's one line form, byte for byte as it printed it.
pub fn line_value(v: &[u8]) -> Bytes {
    let edge = v.first().is_some_and(|&c| blank(c)) || v.last().is_some_and(|&c| blank(c));
    quoted(v, edge || special(v))
}

#[cfg(test)]
mod tests {
    use super::{builtin, catalog, integer, parse, validate, ValueFault};

    fn err(s: &str) -> String {
        format!("{:?}", parse(s.as_bytes()).expect_err("a parse fault"))
    }

    #[test]
    fn parses_as_the_shared_grammar() {
        let k = parse(b"mode: optional string one-of a|b\tdefault a # c\n  description: Picks.\n  More.\nn: optional integer min -1 max 10 default 3\n").expect("the schema");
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
        assert!(err("k: optional\tstring default x\n").contains("Presence"));
        assert!(err("k: optional string one-of a| b\n").contains("ClauseAfterOneOf"));
        assert!(err("k: optional string one-of a |b\n").contains("OneOfWhitespace"));
        assert!(err("k: optional integer min\n").contains("BoundNotInteger"));
        assert!(err("k: optional integer min 2 max 1\n").contains("MinExceedsMax"));
        assert!(err("k: optional string\n  description: \n").contains("EmptyDescription"));
        assert!(err(":x\n").contains("ExpectedLine"));
        assert!(err("k: optional string\r\r\n").contains("CarriageReturn"));
    }

    #[test]
    fn validates_as_the_shared_grammar() {
        let k = parse(b"ab: optional string one-of a|b\nr1: optional integer min 1 max 10\nbo: optional boolean\npa: optional path\n").expect("the schema");
        let key = |name: &str| {
            k.iter()
                .find(|key| key.key == name.as_bytes())
                .expect("the key")
        };
        assert_eq!(validate(key("ab"), b"a"), None);
        assert_eq!(
            validate(key("ab"), b"c").map(|(f, _)| f),
            Some(ValueFault::NotOneOf {
                value: b"c".to_vec(),
                set: b"a|b".to_vec()
            })
        );
        assert!(matches!(
            validate(key("r1"), b"05").map(|(f, _)| f),
            Some(ValueFault::NotInteger { .. })
        ));
        assert!(matches!(
            validate(key("r1"), b"0").map(|(f, _)| f),
            Some(ValueFault::BelowMin { .. })
        ));
        assert!(matches!(
            validate(key("bo"), b"1").map(|(f, _)| f),
            Some(ValueFault::NotBoolean { .. })
        ));
        assert_eq!(
            validate(key("pa"), b"").map(|(f, _)| f),
            Some(ValueFault::PathEmpty)
        );
        assert!(integer(b"-1") && integer(b"0") && !integer(b"05") && !integer(b""));
    }

    #[test]
    fn carries_the_builtin_texts_as_data() {
        assert!(builtin(b"search", b"off").is_some_and(|t| t.starts_with(b"timeout:")));
        assert!(builtin(b"run", b"off").is_some_and(|t| t.starts_with(b"filter-prefer:")));
        assert!(builtin(b"record", b"off").is_some_and(|t| t.starts_with(b"format:")));
        assert_eq!(builtin(b"unit", b"off"), None);
        let official = b"owner/repo/extensions@v1.2.3";
        let cat = catalog(official);
        assert!(cat.windows(official.len()).any(|w| w == official));
        assert!(!cat.windows(10).any(|w| w == b"{official}"));
    }
}
