//! The reserved areas and the reserved-aware key admission called directly: `seg_ok` keeps
//! refusing a leading underscore, `reserved_area` classifies `_decl` and `_trace`, and
//! `key_admits_for` admits reserved keys only for the reserved path while strict `key_admits`
//! stays for module data programs. Pure: no storage, file, process, or clock.

#![cfg(test)]

use ctx_core::store_rule::key::{
    key_admits_for, list_prefix_ok_for, reserved_area, reserved_key_ok, seg_ok, KeyFacts,
    KeyPatternRefusal, ReservedArea, RESERVED_DECL, RESERVED_TRACE,
};
use ctx_core::store_rule::{key_admits, pattern_admits};

fn facts() -> KeyFacts {
    KeyFacts {
        suffix: Vec::new(),
        pattern: b"<name...>".to_vec(),
    }
}

#[test]
fn seg_ok_still_refuses_a_leading_underscore_segment() {
    assert!(!seg_ok(b"_decl"));
    assert!(!seg_ok(b"_trace"));
    assert!(!seg_ok(b"_born"));
    assert!(!seg_ok(b"_x"));
    assert!(seg_ok(b"decl"));
    assert!(seg_ok(b"trace"));
    assert!(seg_ok(&[b'a'; 200]));
    assert!(!seg_ok(&[b'a'; 201]));
}

#[test]
fn reserved_area_finds_decl_and_trace_and_nothing_else() {
    assert_eq!(RESERVED_DECL, b"_decl");
    assert_eq!(RESERVED_TRACE, b"_trace");
    assert_eq!(reserved_area(b"_decl/idea"), Some(ReservedArea::Decl));
    assert_eq!(reserved_area(b"_decl/unit/scope"), Some(ReservedArea::Decl));
    assert_eq!(reserved_area(b"_trace/alpha/1"), Some(ReservedArea::Trace));
    assert_eq!(
        reserved_area(b"_trace/_decl/idea/1"),
        Some(ReservedArea::Trace)
    );
    assert_eq!(reserved_area(b"_decl"), Some(ReservedArea::Decl));
    assert_eq!(reserved_area(b"_trace"), Some(ReservedArea::Trace));
    assert_eq!(reserved_area(b"_decl/"), Some(ReservedArea::Decl));
    assert_eq!(reserved_area(b"decl/idea"), None);
    assert_eq!(reserved_area(b"_declx/idea"), None);
    assert_eq!(reserved_area(b"alpha/_decl/idea"), None);
    assert!(!reserved_key_ok(b"_decl"));
    assert!(!reserved_key_ok(b"_decl//idea"));
    assert!(!reserved_key_ok(b"_decl/"));
    assert!(reserved_key_ok(b"_decl/idea"));
    assert!(reserved_key_ok(b"_trace/alpha/scope/x/1"));
    assert!(reserved_key_ok(b"_trace/_decl/idea/1"));
    assert!(reserved_key_ok(b"_trace/_decl/unit/scope/2"));
    assert!(reserved_key_ok(b"_trace/_decl/unit/lane/journal/removed"));
    assert!(!reserved_key_ok(b"_trace/_decl/idea"));
    assert!(!reserved_key_ok(b"_trace/_decl/idea/0"));
    assert!(!reserved_key_ok(b"_trace/_decl/idea/not-a-version"));
}

#[test]
fn key_admits_for_admits_reserved_only_when_reserved_is_true() {
    let f = facts();
    for key in [
        &b"_decl/idea"[..],
        b"_decl/unit/scope",
        b"_decl/unit/lane/journal",
        b"_decl/rhythm",
        b"_trace/alpha/scope/begin-the-work/1",
        b"_trace/_decl/idea/1",
        b"_trace/_decl/unit/scope/2",
        b"_trace/_decl/unit/lane/journal/removed",
    ] {
        assert_eq!(
            key_admits_for(&f, key, true),
            Ok(()),
            "{:?}",
            String::from_utf8_lossy(key)
        );
        assert_eq!(
            key_admits_for(&f, key, false),
            Err(KeyPatternRefusal::Malformed),
            "module path must refuse {:?}",
            String::from_utf8_lossy(key)
        );
        assert_eq!(
            key_admits(&f, key),
            Err(KeyPatternRefusal::Malformed),
            "strict key_admits must refuse {:?}",
            String::from_utf8_lossy(key)
        );
    }
    // a reserved key under a strict module pattern that would not admit it still refuses
    let module_facts = KeyFacts {
        suffix: Vec::new(),
        pattern: b"<unit>/<rest...>".to_vec(),
    };
    assert_eq!(
        key_admits_for(&module_facts, b"_decl/idea", false),
        Err(KeyPatternRefusal::Malformed)
    );
}

#[test]
fn key_admits_for_keeps_caps_and_non_empty_segments_for_reserved_and_keeps_module_patterns() {
    let f = facts();
    let over = {
        let mut k = b"_decl/".to_vec();
        k.extend_from_slice(&[b'a'; 512]);
        k
    };
    assert!(over.len() > 512);
    assert_eq!(
        key_admits_for(&f, &over, true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits_for(&f, b"_decl//idea", true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits_for(&f, b"_decl/", true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits_for(&f, b"_decl", true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits_for(&f, b"_trace", true),
        Err(KeyPatternRefusal::Malformed)
    );
    // ordinary module keys behave alike on both paths
    for key in [&b"alpha"[..], b"alpha/scope/x"] {
        assert_eq!(key_admits_for(&f, key, true), Ok(()));
        assert_eq!(key_admits_for(&f, key, false), Ok(()));
    }
    let narrow = KeyFacts {
        suffix: Vec::new(),
        pattern: b"<unit>/<rest...>".to_vec(),
    };
    assert_eq!(key_admits_for(&narrow, b"u1/a/b", true), Ok(()));
    assert_eq!(
        key_admits_for(&narrow, b"u1", true),
        Err(KeyPatternRefusal::Pattern {
            pattern: b"<unit>/<rest...>".to_vec()
        })
    );
    assert!(pattern_admits(b"<name...>", b"_decl/idea"));
    assert!(pattern_admits(b"<name...>", b"alpha/scope/x"));
}

#[test]
fn list_prefix_ok_for_admits_reserved_only_when_reserved_is_true() {
    let sfx: &[u8] = b".md";
    for prefix in [
        &b"_trace/"[..],
        b"_trace/u/",
        b"_trace/u/finding/F/",
        b"_trace/u/scope/begin-the-work/",
        b"_decl/",
        b"_decl/unit/",
        b"_decl/unit/finding",
    ] {
        assert!(
            list_prefix_ok_for(prefix, sfx, true, true),
            "record path admits {:?}",
            String::from_utf8_lossy(prefix)
        );
        assert!(
            !list_prefix_ok_for(prefix, sfx, true, false),
            "module path must refuse {:?}",
            String::from_utf8_lossy(prefix)
        );
    }
    for prefix in [
        &b"_trace/u//"[..],
        b"_trace/../x/",
        b"_trace/bad name/",
        b"_trace",
        b"_decl",
    ] {
        assert!(
            !list_prefix_ok_for(prefix, sfx, true, true),
            "record path refuses malformed {:?}",
            String::from_utf8_lossy(prefix)
        );
    }
    let over = {
        let mut p = b"_trace/".to_vec();
        p.extend_from_slice(&[b'a'; 512]);
        p
    };
    assert!(over.len() > 512);
    assert!(!list_prefix_ok_for(&over, sfx, true, true));
    // module prefixes behave alike on both paths
    for prefix in [&b"u/"[..], b"u/scope/", b"u/finding/F"] {
        assert!(list_prefix_ok_for(prefix, sfx, true, true));
        assert!(list_prefix_ok_for(prefix, sfx, true, false));
    }
    assert!(!list_prefix_ok_for(b"u//", sfx, true, true));
    assert!(!list_prefix_ok_for(b"u//", sfx, true, false));
}

#[test]
fn reserved_keys_refuse_traversal_invalid_segments_suffix_conflicts_and_oversize() {
    let facts = KeyFacts {
        suffix: b".md".to_vec(),
        pattern: b"<name...>".to_vec(),
    };
    let over_key = {
        let mut k = b"_decl/".to_vec();
        k.extend_from_slice(&[b'a'; 512]);
        k
    };
    let over_seg = {
        let mut k = b"_decl/".to_vec();
        k.extend_from_slice(&[b'a'; 201]);
        k
    };
    assert!(over_key.len() > 512);
    assert!(!reserved_key_ok(&over_key));
    assert!(!reserved_key_ok(&over_seg));
    assert_eq!(
        key_admits_for(&facts, &over_key, true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert_eq!(
        key_admits_for(&facts, &over_seg, true),
        Err(KeyPatternRefusal::Malformed)
    );
    for bad in [
        &b"_decl/.."[..],
        b"_trace/../x",
        b"_decl/a b",
        b"_decl/a//b",
        b"_decl/",
        b"_decl",
        b"_trace",
        b"_trace/_decl/../1",
        b"_trace/_decl//1",
        b"_trace/_decl/_decl/idea/1",
        b"_trace/alpha/_decl/1",
        b"_decl/_trace/1",
        b"_decl/_decl/x",
    ] {
        assert!(
            !reserved_key_ok(bad),
            "structural reserved key refuses {:?}",
            String::from_utf8_lossy(bad)
        );
        assert_eq!(
            key_admits_for(&facts, bad, true),
            Err(KeyPatternRefusal::Malformed),
            "record admission refuses {:?}",
            String::from_utf8_lossy(bad)
        );
        if bad != b"_decl" && bad != b"_trace" {
            assert!(
                !list_prefix_ok_for(&[bad, b"/"].concat(), b".md", true, true),
                "record list prefix refuses {:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }
    assert_eq!(
        key_admits_for(&facts, b"_decl/a/b.md/c", true),
        Err(KeyPatternRefusal::Malformed)
    );
    assert!(!list_prefix_ok_for(b"_trace/a/b.md/", b".md", true, true));
    assert!(list_prefix_ok_for(b"_decl/", b".md", true, true));
    assert!(list_prefix_ok_for(b"_trace/", b".md", true, true));
    assert_eq!(key_admits_for(&facts, b"_decl/unit/scope", true), Ok(()));
    // declaration traces and their listing prefixes are admitted under the trace area
    for key in [
        &b"_trace/_decl/idea/1"[..],
        b"_trace/_decl/unit/scope/2",
        b"_trace/_decl/unit/lane/journal/removed",
    ] {
        assert_eq!(
            key_admits_for(&facts, key, true),
            Ok(()),
            "{:?}",
            String::from_utf8_lossy(key)
        );
        assert_eq!(
            key_admits_for(&facts, key, false),
            Err(KeyPatternRefusal::Malformed)
        );
    }
    for prefix in [
        &b"_trace/_decl/"[..],
        b"_trace/_decl/idea/",
        b"_trace/_decl/unit/scope/",
    ] {
        assert!(
            list_prefix_ok_for(prefix, b".md", true, true),
            "record path admits prefix {:?}",
            String::from_utf8_lossy(prefix)
        );
        assert!(!list_prefix_ok_for(prefix, b".md", true, false));
    }
    for bad in [
        &b"_trace/_decl/idea"[..],
        b"_trace/_decl/idea/0",
        b"_trace/_decl/idea/not-a-version",
        b"_trace/_decl/idea/1/extra",
        b"_trace/_decl/idea.md/1",
        b"_trace/_decl",
    ] {
        assert_eq!(
            key_admits_for(&facts, bad, true),
            Err(KeyPatternRefusal::Malformed),
            "declaration trace key refuses {:?}",
            String::from_utf8_lossy(bad)
        );
    }
    assert!(!list_prefix_ok_for(b"_trace/_decl", b".md", true, true));
    assert!(!list_prefix_ok_for(b"_trace/_decl//", b".md", true, true));
    assert!(!list_prefix_ok_for(
        b"_trace/_decl/_decl/",
        b".md",
        true,
        true
    ));
    assert!(!list_prefix_ok_for(b"_trace/x/_decl/", b".md", true, true));
    assert!(!list_prefix_ok_for(b"_trace/_decl/../", b".md", true, true));
}
