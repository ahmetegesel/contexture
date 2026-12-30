//! The loop's batched read over the opened file driver: values, base64 values, missing markers,
//! binary and unicode content decode in the asked order; a large ask is split into ordered
//! chunks within the argument budget, and a failed chunk keeps the storage's own exit code and
//! line.

#![cfg(test)]

pub mod common;

use ctx_loop::store::GET_ARGV_BUDGET;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const REFUSAL: &[u8] = b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";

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
    common::init_workspace(&root);
    common::declare(
        &root,
        "unit",
        "root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
    );
    root
}

#[test]
fn a_batched_get_decodes_binary_unicode_missing_and_markers_in_order() {
    let root = scratch("decode");
    common::plant(
        &root,
        b".contexture/units/u/a.md",
        b"hello\nworld\t\"q\"\\slash",
    );
    common::plant(&root, b".contexture/units/u/c.md", b"a\0b\xff");
    common::plant(
        &root,
        b".contexture/units/u/d.md",
        "\u{e7}\u{1f600}".as_bytes(),
    );
    common::plant(
        &root,
        b".contexture/units/u/f.md",
        b"{\"key\":\"u/other\",\"missing\":true}",
    );
    let store = common::store(&root, b"unit");
    let keys: [&[u8]; 5] = [b"u/a", b"u/b", b"u/c", b"u/d", b"u/f"];
    let got = store.get_many(&keys).expect("the decoded values");
    assert_eq!(
        got,
        vec![
            Some(b"hello\nworld\t\"q\"\\slash".to_vec()),
            None,
            Some(b"a\0b\xff".to_vec()),
            Some("\u{e7}\u{1f600}".as_bytes().to_vec()),
            Some(b"{\"key\":\"u/other\",\"missing\":true}".to_vec()),
        ]
    );
    remove_tree(&root);
}

#[test]
fn a_chunked_ask_keeps_every_value_in_the_asked_order() {
    let root = scratch("chunked");
    let pad = "k".repeat(180);
    let keys: Vec<Vec<u8>> = (0..100)
        .map(|i| format!("u/{i:03}-{pad}").into_bytes())
        .collect();
    assert!(
        keys.iter().map(|k| k.len() + 1).sum::<usize>() > GET_ARGV_BUDGET,
        "the ask crosses the argument budget"
    );
    for key in &keys {
        let mut rel = b".contexture/units/".to_vec();
        rel.extend_from_slice(key);
        rel.extend_from_slice(b".md");
        let mut value = key.clone();
        value.extend_from_slice(b"-val");
        common::plant(&root, &rel, &value);
    }
    let store = common::store(&root, b"unit");
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let got = store.get_many(&refs).expect("the chunked values");
    assert_eq!(got.len(), keys.len());
    for (i, (value, key)) in got.iter().zip(keys.iter()).enumerate() {
        let mut want = key.clone();
        want.extend_from_slice(b"-val");
        assert_eq!(value.as_deref(), Some(want.as_slice()), "key {i}");
    }
    remove_tree(&root);
}

#[test]
fn a_failed_get_keeps_the_drivers_code_and_line() {
    let root = scratch("failed");
    std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 2\nstorage.driver: ghost\n",
    )
    .expect("the config");
    let store = common::store(&root, b"unit");
    let fail = store
        .get_many(&[b"u/a", b"u/b"])
        .expect_err("the refused read");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.stderr, REFUSAL);
    remove_tree(&root);
}
