//! The strict JSON reader the nudge and other data reads use: every value kind decodes, the
//! number's exact spelling is kept, and every non-RFC-8259 shape is refused.
#![cfg(test)]

use docs_core::json::{parse, parse_bytes, Json};

#[test]
fn every_json_kind_decodes_and_object_members_are_looked_up() {
    let value = parse(
        r#" { "scopes": [ { "slug": "work", "status": "in_hand", "count": 2 }, null, true, false ], "nested": { "text": "line\n\u00e9\uD83D\uDE00" }, "ratio": -1.25e+3 } "#,
    )
    .expect("json");
    let scopes = value
        .get("scopes")
        .and_then(Json::as_array)
        .expect("scopes array");
    assert_eq!(scopes.len(), 4);
    assert_eq!(scopes[0].get("slug").and_then(Json::as_str), Some("work"));
    assert_eq!(scopes[0].get("count").and_then(Json::as_u64), Some(2));
    assert_eq!(scopes[1], Json::Null);
    assert_eq!(scopes[2].as_bool(), Some(true));
    assert_eq!(scopes[3].as_bool(), Some(false));
    assert_eq!(
        value
            .get("nested")
            .and_then(|nested| nested.get("text"))
            .and_then(Json::as_str),
        Some("line\né😀")
    );
    assert_eq!(
        value.get("ratio"),
        Some(&Json::Number("-1.25e+3".to_string()))
    );
    assert_eq!(value.get("missing"), None);
    assert_eq!(value.as_object().map(<[(String, Json)]>::len), Some(3));
    assert_eq!(value.as_str(), None);
    assert_eq!(value.get("ratio").and_then(Json::as_u64), None);
}

#[test]
fn strict_json_shapes_are_refused() {
    for bad in [
        "",
        " ",
        "01",
        "-01",
        "+1",
        ".5",
        "1.",
        "1e",
        "1e+",
        "NaN",
        "Infinity",
        "undefined",
        "true false",
        "[1,]",
        "[,1]",
        "{\"a\":1,}",
        "{\"a\":1 \"b\":2}",
        "{\"a\":1,\"a\":2}",
        "\"unterminated",
        "\"bad \\x escape\"",
        "\"control \u{0001} byte\"",
        "\"\\uD800\"",
        "\"\\uDC00\"",
        "\"\\uD800\\u0041\"",
        "{",
        "[",
        "{\"a\" 1}",
    ] {
        assert!(parse(bad).is_err(), "should refuse {bad:?}");
    }
    assert!(parse_bytes(b"\"\xff\"").is_err());
    let deep = format!("{}1{}", "[".repeat(200), "]".repeat(200));
    assert!(parse(&deep).is_err());
}

#[test]
fn whitespace_and_escapes_are_accepted_in_their_places() {
    assert_eq!(
        parse(" \t\r\n [ ] \n").expect("array"),
        Json::Array(Vec::new())
    );
    assert_eq!(
        parse(r#"{"k": "\"\\\/\b\f\n\r\t"}"#)
            .expect("escapes")
            .get("k")
            .and_then(Json::as_str),
        Some("\"\\/\u{08}\u{0c}\n\r\t")
    );
}
