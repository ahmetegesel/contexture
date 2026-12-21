//! The loop's batched read: one `store.get` answer's keys, values, base64 values, missing
//! markers and JSON escapes decode in the asked order; a malformed answer refuses; a large ask
//! is split into ordered chunks within the argument budget, and a failed chunk keeps the
//! storage's own exit code and line.

#![cfg(test)]

mod common;

use ctx_loop::store::{Store, GET_ARGV_BUDGET};
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const RESOLVER: &str = r##"
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn pack(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c => o.push(c),
        }
    }
    o
}

fn main() {
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let calls_path = root.join("calls");
    let before = fs::read_to_string(&calls_path).unwrap_or_default();
    let call_no = before.lines().count() + 1;
    let mut calls = before;
    calls.push_str(&args.join(" "));
    calls.push('\n');
    fs::write(&calls_path, calls).expect("the calls");
    let ns = args.get(1).cloned().unwrap_or_default();
    let keys: Vec<String> = args.iter().skip(2).cloned().collect();
    let mode = fs::read_to_string(root.join("mode"))
        .unwrap_or_else(|_| "normal".to_string())
        .trim()
        .to_string();
    if mode == "failsecond" && call_no >= 2 {
        let key = keys.last().cloned().unwrap_or_default();
        eprintln!(
            "store.get: error: cannot read key '{}' in namespace '{}' (ERR_STORAGE_READ)",
            key, ns
        );
        std::process::exit(2);
    }
    if mode == "normal" && keys.len() == 1 {
        let key = &keys[0];
        if key == "u/b" {
            eprintln!(
                "store.get: error: key 'u/b' not found in namespace '{}' (ERR_ENTITY_NOT_FOUND)",
                ns
            );
            std::process::exit(1);
        }
        let value = format!("{}-val", key);
        let _ = std::io::stdout().write_all(value.as_bytes());
        let _ = std::io::stdout().flush();
        return;
    }
    let item = |key: &str, body: &str| format!("{{\"key\":\"{}\",{}}}", pack(key), body);
    let mut items: Vec<String> = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let body = match mode.as_str() {
            "short" if i > 0 => continue,
            "wrongkey" => format!("\"value\":\"{}\"", pack("wrong")),
            "badb64" => "\"value_b64\":\"!!!\"".to_string(),
            "both" => "\"missing\":true,\"value\":\"x\"".to_string(),
            "badjson" => "\"value\":\"unterminated".to_string(),
            _ => match key.as_str() {
                "u/a" => "\"value\":\"hello\\nworld\\t\\\"q\\\"\\\\slash\"".to_string(),
                "u/b" => "\"missing\":true".to_string(),
                "u/c" => "\"value_b64\":\"YQBi/w==\"".to_string(),
                "u/d" => "\"value\":\"\\u00e7\\ud83d\\ude00\"".to_string(),
                "u/f" => "\"value\":\"{\\\"key\\\":\\\"u/other\\\",\\\"missing\\\":true}\"".to_string(),
                other => format!("\"value\":\"{}\"", pack(&format!("{}-val", other))),
            },
        };
        let key_text = if mode == "wrongkey" { "u/wrong" } else { key };
        items.push(item(key_text, &body));
    }
    let out = format!("{{\"namespace\":\"{}\",\"items\":[{}]}}\n", ns, items.join(","));
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stdout().flush();
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/build-loop-engine-search/get-many-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn drawer(name: &str) -> Vec<u8> {
    let root = scratch(name);
    common::place(&root, "get-many", RESOLVER);
    root
}

fn mode(root: &[u8], value: &str) {
    std::fs::write(path_of(&q(&[root, b"/mode"])), value).expect("the mode");
}

fn calls(root: &[u8]) -> Vec<Vec<String>> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .unwrap_or_default()
        .lines()
        .map(|l| l.split(' ').map(str::to_string).collect())
        .collect()
}

#[test]
fn a_batched_get_decodes_plain_base64_missing_escaped_keys_and_json_escapes_in_order() {
    let root = drawer("decode");
    let store = Store::open(&root, b"unit");
    let keys: [&[u8]; 6] = [b"u/a", b"u/b", b"u/c", b"u/d", b"u/x\"y\\z", b"u/f"];
    let got = store.get_many(&keys).expect("the decoded values");
    assert_eq!(
        got,
        vec![
            Some(b"hello\nworld\t\"q\"\\slash".to_vec()),
            None,
            Some(b"a\0b\xff".to_vec()),
            Some("\u{e7}\u{1f600}".as_bytes().to_vec()),
            Some(b"u/x\"y\\z-val".to_vec()),
            Some(b"{\"key\":\"u/other\",\"missing\":true}".to_vec()),
        ]
    );
    assert_eq!(
        calls(&root),
        vec![[
            "store.get".to_string(),
            "unit".to_string(),
            "u/a".to_string(),
            "u/b".to_string(),
            "u/c".to_string(),
            "u/d".to_string(),
            "u/x\"y\\z".to_string(),
            "u/f".to_string(),
        ]]
    );
    remove_tree(&root);
}

#[test]
fn a_malformed_batched_get_answer_refuses_under_the_stores_own_line() {
    let want = b"store.get: error: the get answer is malformed (ERR_STORAGE_READ)\n";
    for (name, bad) in [
        ("short", "short"),
        ("wrongkey", "wrongkey"),
        ("badb64", "badb64"),
        ("both", "both"),
        ("badjson", "badjson"),
    ] {
        let root = drawer(&format!("malformed-{name}"));
        mode(&root, bad);
        let store = Store::open(&root, b"unit");
        let keys: [&[u8]; 2] = [b"u/a", b"u/b"];
        let fail = store.get_many(&keys).expect_err("the malformed answer");
        assert_eq!(fail.rc, 2, "{name}");
        assert_eq!(fail.stderr, want, "{name}");
        remove_tree(&root);
    }
}

#[test]
fn a_large_ask_is_split_into_ordered_chunks_within_the_argument_budget() {
    let root = drawer("chunked");
    let store = Store::open(&root, b"unit");
    let pad = "k".repeat(470);
    let keys: Vec<Vec<u8>> = (0..40)
        .map(|i| format!("u/{i:03}-{pad}").into_bytes())
        .collect();
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let got = store.get_many(&refs).expect("the chunked values");
    assert_eq!(got.len(), keys.len());
    for (i, (value, key)) in got.iter().zip(keys.iter()).enumerate() {
        let mut want = key.clone();
        want.extend_from_slice(b"-val");
        assert_eq!(value.as_deref(), Some(want.as_slice()), "key {i}");
    }
    let logged = calls(&root);
    assert_eq!(logged.len(), 2, "40 keys of 476 bytes split into two calls");
    for call in &logged {
        assert_eq!(call.first().map(String::as_str), Some("store.get"));
        assert_eq!(call.get(1).map(String::as_str), Some("unit"));
        let bytes: usize = call.iter().skip(2).map(|k| k.len() + 1).sum();
        assert!(
            bytes <= GET_ARGV_BUDGET || call.len() == 3,
            "each chunk stays within the budget, or is one oversized key: {bytes}"
        );
    }
    assert_eq!(logged[0].len() - 2, 34);
    assert_eq!(logged[1].len() - 2, 6);
    let flattened: Vec<String> = logged
        .iter()
        .flat_map(|c| c.iter().skip(2).cloned())
        .collect();
    let expected: Vec<String> = keys
        .iter()
        .map(|k| String::from_utf8(k.clone()).expect("utf8 key"))
        .collect();
    assert_eq!(
        flattened, expected,
        "the keys keep the asked order across chunks"
    );
    remove_tree(&root);
}

#[test]
fn an_oversized_single_key_is_asked_alone_in_one_call() {
    let root = drawer("oversized");
    let store = Store::open(&root, b"unit");
    let key = format!("u/{}", "z".repeat(GET_ARGV_BUDGET + 100)).into_bytes();
    let got = store
        .get_many(&[key.as_slice(), b"u/b"])
        .expect("the oversized key and the next");
    let mut want_first = key.clone();
    want_first.extend_from_slice(b"-val");
    assert_eq!(got[0].as_deref(), Some(want_first.as_slice()));
    assert_eq!(got[1], None);
    let logged = calls(&root);
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[0].len() - 2, 1, "the oversized key travels alone");
    assert_eq!(logged[0][2], String::from_utf8(key).expect("utf8 key"));
    assert_eq!(
        logged[1].len() - 2,
        1,
        "the next key follows in its own call"
    );
    remove_tree(&root);
}

#[test]
fn a_failed_chunk_keeps_the_storages_code_and_line_and_stops_the_later_chunks() {
    let root = drawer("failsecond");
    mode(&root, "failsecond");
    let store = Store::open(&root, b"unit");
    let pad = "k".repeat(470);
    let keys: Vec<Vec<u8>> = (0..40)
        .map(|i| format!("u/{i:03}-{pad}").into_bytes())
        .collect();
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let fail = store
        .get_many(&refs)
        .expect_err("the second chunk's refusal");
    let last = String::from_utf8(keys[39].clone()).expect("utf8 key");
    assert_eq!(fail.rc, 2);
    assert_eq!(
        fail.stderr,
        format!(
            "store.get: error: cannot read key '{}' in namespace 'unit' (ERR_STORAGE_READ)\n",
            last
        )
        .into_bytes()
    );
    assert_eq!(
        calls(&root).len(),
        2,
        "no chunk after the failed one is asked"
    );
    remove_tree(&root);
}
