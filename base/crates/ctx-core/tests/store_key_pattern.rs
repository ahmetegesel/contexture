//! The key rule and key pattern grammar called directly: the namespace token, the pattern
//! grammar, key and prefix checks, and the pure pattern refusal kinds. No storage, no process.

#![cfg(test)]

use ctx_core::store_rule::{
    admits, doc_pattern_ok, ends_multi, ends_with_suffix, is_multi_placeholder, is_placeholder,
    key_admits, key_ok, key_pattern_admits, key_pattern_ok, list_prefix_ok, multi, namespace_ok,
    pattern_admits, seg_ok, segments, whole_prefix_ok, KeyFacts, KeyPatternRefusal, SUFFIX_CAP,
};

// KP-01 [the-engine-r-kvr01, modules-r10]
#[test]
fn namespace_token_admits_and_refuses() {
    for ok in [&b"unit"[..], b"a", b"0x", b"docs-pro", b"a.b_c-d", b"9"] {
        assert!(namespace_ok(ok), "{:?}", String::from_utf8_lossy(ok));
    }
    for bad in [
        &b""[..],
        b"-a",
        b".a",
        b"_a",
        b"Unit",
        b"a b",
        b"a/b",
        b"a\n",
        b"caf\xc3\xa9",
    ] {
        assert!(!namespace_ok(bad), "{:?}", String::from_utf8_lossy(bad));
    }
}

// KP-02 [the-engine-r-kvr01, modules-r10]
#[test]
fn placeholder_and_pattern_grammar() {
    assert!(is_placeholder(b"<a>"));
    assert!(is_placeholder(b"<unit_1>"));
    assert!(!is_placeholder(b"<1a>"));
    assert!(!is_placeholder(b"<>"));
    assert!(!is_placeholder(b"<a-b>"));
    assert!(!is_placeholder(b"<a...>"));
    assert!(is_multi_placeholder(b"<rest...>"));
    assert!(!is_multi_placeholder(b"<...>"));
    assert!(!is_multi_placeholder(b"<a..>"));
    assert!(key_pattern_ok(b"<unit>/<file>"));
    assert!(key_pattern_ok(b"<path...>"));
    assert!(key_pattern_ok(b"<a>/<rest...>"));
    assert!(!key_pattern_ok(b""));
    assert!(!key_pattern_ok(b"<rest...>/<a>"));
    assert!(!key_pattern_ok(b"<a>/"));
    assert!(!key_pattern_ok(b"/<a>"));
    assert!(!key_pattern_ok(b"state/<a>"));
    assert!(doc_pattern_ok(b"<unit>/state.md"));
    assert!(doc_pattern_ok(b"<unit>/lanes/<lane>/<rest...>"));
    assert!(!doc_pattern_ok(b"<unit>/st ate"));
    assert!(!doc_pattern_ok(b"<unit>//x"));
    assert!(ends_multi(b"<a>/<b...>"));
    assert!(!ends_multi(b"<a>/<b>"));
    assert!(multi(b"<a>/<b...>"));
    assert!(!multi(b"<a>/<b>"));
    assert!(!multi(b""));
    assert_eq!(segments(b""), Vec::<&[u8]>::new());
    assert_eq!(segments(b"a/b"), vec![&b"a"[..], &b"b"[..]]);
    assert_eq!(SUFFIX_CAP, 48);
}

// KP-03 [the-engine-r-kvr01, modules-r10]
#[test]
fn pattern_admission_and_key_pattern_entry() {
    assert!(pattern_admits(b"<unit>/<file>", b"u1/state"));
    assert!(!pattern_admits(b"<unit>/<file>", b"u1"));
    assert!(!pattern_admits(b"<unit>/<file>", b"u1/a/b"));
    assert!(pattern_admits(b"<a>/<rest...>", b"x/y"));
    assert!(pattern_admits(b"<a>/<rest...>", b"x/y/z"));
    assert!(!pattern_admits(b"<a>/<rest...>", b"x"));
    assert!(!pattern_admits(b"<a>/<rest...>", b"x//z"));
    assert!(pattern_admits(
        b"<unit>/lanes/<lane>/report",
        b"u1/lanes/l1/report"
    ));
    assert!(!pattern_admits(
        b"<unit>/lanes/<lane>/report",
        b"u1/lanes/l1/recipe"
    ));
    assert!(!pattern_admits(b"<a>", b""));
    assert!(!pattern_admits(b"", b"a"));
    assert!(admits(
        &[b"<a>".to_vec(), b"<b...>".to_vec()],
        &[&b"x"[..], b"y", b"z"]
    ));
    assert!(key_pattern_admits(b"<unit>/<path...>", b"u1/a/b"));
    assert!(!key_pattern_admits(b"<unit>/<path...>", b"u1"));
    assert!(!key_pattern_admits(b"<unit>", b"u1/state"));
}

// KP-04 [the-engine-r-kvr01, modules-r10]
#[test]
fn key_rules_suffix_caps_and_prefixes() {
    let s200 = [b'a'; 200];
    let s201 = [b'a'; 201];
    assert!(seg_ok(&s200) && !seg_ok(&s201));
    for bad in [
        &b""[..],
        b".a",
        b"_a",
        b"-a",
        b"a b",
        b"a/b",
        b"caf\xc3\xa9",
    ] {
        assert!(!seg_ok(bad), "{:?}", String::from_utf8_lossy(bad));
    }
    assert!(key_ok(b"a/b.c_d-e/9", b"", false));
    assert!(
        !key_ok(b"", b"", false)
            && !key_ok(b"/a", b"", false)
            && !key_ok(b"a/", b"", false)
            && !key_ok(b"a//b", b"", false)
    );
    let k512 = [&s200[..], b"/", &s200[..], b"/", &[b'b'; 110][..]].concat();
    assert_eq!(k512.len(), 512);
    assert!(key_ok(&k512, b"", false) && !key_ok(&[&k512[..], b"c"].concat(), b"", false));
    assert!(
        !key_ok(b"a.md/b", b".md", true)
            && key_ok(b"a/b.md", b".md", true)
            && key_ok(b"a.md/b", b".md", false)
    );
    assert!(ends_with_suffix(b"a.md", b".md"));
    assert!(!ends_with_suffix(b"a.md", b""));
    assert!(
        list_prefix_ok(b"a/", b"", false)
            && list_prefix_ok(b"a/b", b"", false)
            && !list_prefix_ok(b"a//", b"", false)
            && !list_prefix_ok(b"a/.b", b"", false)
            && !list_prefix_ok(b"u/a.md/", b".md", true)
    );
    assert!(
        whole_prefix_ok(b"a/b/", b"", false)
            && !whole_prefix_ok(b"a/b", b"", false)
            && !whole_prefix_ok(b"/", b"", false)
            && !whole_prefix_ok(b"a/-b/", b"", false)
    );
    for bad in [
        "/workspace/x",
        "workspace/../x",
        "workspace/./x",
        "workspace/a b",
        "workspace/a\tb",
        "workspace/x/",
        "workspace/x\\y",
        "workspace/.x",
        "workspace/_x",
        "workspace/-x",
        "workspace/x:y",
        "workspace/x+y",
        "workspace//x",
        "bad key",
        "a\nb",
        ".x",
        "a/_b",
        "c/\u{03a3}",
    ] {
        assert!(!key_ok(bad.as_bytes(), b".md", false), "{bad}");
    }
}

// KP-05 [the-engine-r-kvr01, modules-r10]
#[test]
fn key_admits_reports_malformed_then_pattern() {
    let facts = KeyFacts {
        suffix: b".md".to_vec(),
        pattern: b"<unit>/<path...>".to_vec(),
    };
    assert_eq!(key_admits(&facts, b"u1/a/b.md"), Ok(()));
    assert_eq!(
        key_admits(&facts, b"bad key"),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits(&facts, b"u1/a.md/b"),
        Err(KeyPatternRefusal::Malformed),
        "a non-final segment ending in the suffix is malformed under multi"
    );
    assert_eq!(
        key_admits(&facts, b"bare"),
        Err(KeyPatternRefusal::Pattern {
            pattern: b"<unit>/<path...>".to_vec()
        })
    );
    assert_eq!(
        key_admits(&facts, b"/u/a"),
        Err(KeyPatternRefusal::Malformed),
        "the key rule is checked before the pattern"
    );
    let unit = KeyFacts {
        suffix: Vec::new(),
        pattern: b"<unit>/<path...>".to_vec(),
    };
    assert_eq!(key_admits(&unit, b"u/a/b"), Ok(()));
    assert_eq!(
        key_admits(&unit, b"unit"),
        Err(KeyPatternRefusal::Pattern {
            pattern: b"<unit>/<path...>".to_vec()
        })
    );
}
