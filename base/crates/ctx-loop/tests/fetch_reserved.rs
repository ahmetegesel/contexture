//! The fetch's prefix routing: a reserved `_trace/` or `_decl/` prefix asks the resolved
//! `record.list` call where storage's reserved areas are admitted, while every ordinary prefix
//! keeps the strict `store.list` call of a module's own keys.

#![cfg(test)]

mod common;

use ctx_core::contract::{Ask, Key, Lacked, ListAnswer};
use ctx_loop::fetch::answer;
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const RESOLVER: &str = r##"
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    let args: Vec<String> = std::env::args().skip(1).collect();
    let calls_path = root.join("calls");
    let mut calls = fs::read_to_string(&calls_path).unwrap_or_default();
    calls.push_str(&args.join(" "));
    calls.push('\n');
    fs::write(&calls_path, calls).expect("the calls");
    let method = args.first().map(String::as_str).unwrap_or("");
    let prefix = args.get(2).map(String::as_str).unwrap_or("");
    let keys: Vec<String> = match (method, prefix) {
        ("record.list", "_trace/u/finding/F/") => vec!["_trace/u/finding/F/1".to_string()],
        ("record.list", "_decl/") => vec!["_decl/unit".to_string()],
        ("store.list", "u/") => vec!["u/note/n1".to_string()],
        _ => Vec::new(),
    };
    let quoted: Vec<String> = keys.iter().map(|k| format!("\"{}\"", k)).collect();
    let out = format!(
        "{{\"namespace\":\"{}\",\"keys\":[{}]}}\n",
        args.get(1).cloned().unwrap_or_default(),
        quoted.join(",")
    );
    let _ = std::io::stdout().write_all(out.as_bytes());
    let _ = std::io::stdout().flush();
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/build-loop-engine-search/fetch-reserved-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::place(&root, "fetch-reserved", RESOLVER);
    root
}

fn calls(root: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn prefix_lack(prefix: &[u8]) -> Lacked {
    Lacked::Prefix {
        prefix: Key::new(prefix.to_vec()),
    }
}

#[test]
fn a_reserved_prefix_answers_through_record_list_and_the_message_is_the_stores() {
    let root = scratch("reserved");
    let store = Store::open(&root, b"unit");
    let a = answer(&store, b"", &prefix_lack(b"_trace/u/finding/F/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"_trace/u/finding/F/".to_vec()),
            answer: ListAnswer::Keys(vec![b"_trace/u/finding/F/1".to_vec()]),
        }
    );
    let a = answer(&store, b"", &prefix_lack(b"_decl/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"_decl/".to_vec()),
            answer: ListAnswer::Keys(vec![b"_decl/unit".to_vec()]),
        }
    );
    let a = answer(&store, b"", &prefix_lack(b"u/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"u/".to_vec()),
            answer: ListAnswer::Keys(vec![b"u/note/n1".to_vec()]),
        }
    );
    assert_eq!(
        calls(&root),
        vec![
            "record.list unit _trace/u/finding/F/".to_string(),
            "record.list unit _decl/".to_string(),
            "store.list unit u/".to_string(),
        ]
    );
    remove_tree(&root);
}
