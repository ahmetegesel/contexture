//! Resolver gate precedent and search-mode door checks: combined-invalid calls keep today's
//! exact refusal lines and order. The key rule, a list, promote, or sweep prefix, and a value
//! cap refuse first with the declaration facts read best effort; a driver argument-shape refusal
//! still comes before any declaration refusal; a valid shape meets the declaration gate and then
//! the namespace pattern; a batch payload is checked before the driver's argument count; and the
//! search door checks a non-exact mode against the card before reading stdin and forwards a
//! registered faster mode's raw stdin and answer bytes.

#![cfg(test)]

mod common;

use common::{
    data_file, fake_posix, gate_scratch, os_args, refused, resolver, resolver_with_held_stdin, s,
    scratch, END, START,
};
use std::time::Duration;

#[test]
fn gate_child() {
    let Ok(raw) = std::env::var("CTX_GATE_ARGS") else {
        return;
    };
    let args = os_args(&raw);
    let mut out = std::io::stdout();
    let _ = std::io::Write::write_all(&mut out, START);
    let _ = std::io::Write::flush(&mut out);
    let rc = ctx_storage::resolver::main(&std::ffi::OsString::from("driver-resolver"), &args);
    let _ = std::io::Write::write_all(&mut out, END);
    let _ = std::io::Write::flush(&mut out);
    std::process::exit(rc);
}

#[test]
fn malformed_declaration_keeps_key_prefix_and_value_refusals_first() {
    let sb = gate_scratch("key-first");
    for (args, input, line) in [
        (
            &["store.put", "note", "bad key"][..],
            &b"v\n"[..],
            "store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.get", "note", "bad key"][..],
            &b""[..],
            "store.get: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.delete", "note", "bad key"][..],
            &b""[..],
            "store.delete: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.list", "note", "bad key"][..],
            &b""[..],
            "store.list: error: malformed key prefix 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.promote", "note", "abc"][..],
            &b""[..],
            "store.promote: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.promote", "note", "a/b"][..],
            &b""[..],
            "store.promote: error: malformed key prefix 'a/b' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--prefix=abc"][..],
            &b""[..],
            "storage.sweep: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--prefix=abc", "--bogus"][..],
            &b""[..],
            "storage.sweep: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--bogus", "--prefix=abc"][..],
            &b""[..],
            "storage.sweep: error: malformed key prefix 'abc' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.cond", "note", "put", "bad key", "absent"][..],
            &b"v\n"[..],
            "store.cond: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.batch", "note"][..],
            &b"action=put\nkey=bad key\nvalue_b64=QQ==\n"[..],
            "store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.batch", "note", "extra"][..],
            &b"action=put\nkey=bad key\nvalue_b64=QQ==\n"[..],
            "store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.put", "note", "bad key", "extra"][..],
            &b"v\n"[..],
            "store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.get", "note", "bad key", "other"][..],
            &b""[..],
            "store.get: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.list", "note", "bad key", "extra"][..],
            &b""[..],
            "store.list: error: malformed key prefix 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
    ] {
        refused(&sb, args, input, line);
    }
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn valid_shape_meets_the_declaration_gate_then_the_namespace_pattern() {
    let sb = gate_scratch("declaration-then-pattern");
    let unknown = "error: unknown field 'bogus' in the data file (ERR_INVALID_ARGUMENT)";
    for (args, input, method) in [
        (&["store.get", "note", "a"][..], &b""[..], "store.get"),
        (&["store.put", "note", "a"][..], &b"v\n"[..], "store.put"),
        (&["store.delete", "note", "a"][..], &b""[..], "store.delete"),
        (&["store.list", "note"][..], &b""[..], "store.list"),
        (&["store.list", "note", "a"][..], &b""[..], "store.list"),
        (
            &["store.promote", "note", "a/"][..],
            &b""[..],
            "store.promote",
        ),
        (
            &["storage.sweep", "note", "--prefix=a/"][..],
            &b""[..],
            "storage.sweep",
        ),
        (&["store.scan", "note"][..], &b""[..], "store.scan"),
        (
            &["store.cond", "note", "put", "key", "absent"][..],
            &b"v\n"[..],
            "store.cond",
        ),
        (
            &["store.batch", "note"][..],
            &b"action=put\nkey=a\nvalue_b64=QQ==\n"[..],
            "store.batch",
        ),
        (
            &["store.search", "note", "exact", "20"][..],
            &b"query=x\n"[..],
            "store.search",
        ),
        (&["storage.health", "note"][..], &b""[..], "storage.health"),
        (
            &["storage.leftovers", "note"][..],
            &b""[..],
            "storage.leftovers",
        ),
    ] {
        refused(&sb, args, input, &format!("{method}: {unknown}"));
    }
    for (args, input, line) in [
        (
            &["store.put", "pair", "a"][..],
            &b"v\n"[..],
            "store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.get", "pair", "a"][..],
            &b""[..],
            "store.get: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.cond", "pair", "put", "a", "absent"][..],
            &b"v\n"[..],
            "store.cond: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.batch", "pair"][..],
            &b"action=put\nkey=a\nvalue_b64=QQ==\n"[..],
            "store.batch: error: action 1 (put 'a'): key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.batch", "pair"][..],
            &b"action=put\nkey=a\nvalue_b64=QQ==\naction=put\nkey=bad key\nvalue_b64=QQ==\n"[..],
            "store.batch: error: action 2 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
        ),
    ] {
        refused(&sb, args, input, line);
    }
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn driver_argument_shapes_still_refuse_before_the_declaration_gate() {
    let sb = gate_scratch("arg-shapes");
    for (args, input, line) in [
        (
            &["store.scan", "note", "extra"][..],
            &b""[..],
            "store.scan: error: store.scan takes one argument, the namespace (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.list", "note", "extra", "extra"][..],
            &b""[..],
            "store.list: error: store.list takes the namespace and an optional key prefix (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.cond", "note", "bogus", "key", "absent"][..],
            &b""[..],
            "store.cond: error: unknown condition action 'bogus' (put or delete) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.cond", "note", "put", "key"][..],
            &b"v\n"[..],
            "store.cond: error: store.cond takes the namespace, put or delete, the key, and the expected fingerprint (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.cond", "note", "delete", "key"][..],
            &b""[..],
            "store.cond: error: store.cond takes the namespace, put or delete, the key, and the expected fingerprint (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.put", "note", "key", "extra"][..],
            &b"v\n"[..],
            "store.put: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.delete", "note", "key", "extra"][..],
            &b""[..],
            "store.delete: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.put", "pair", "a", "extra"][..],
            &b"v\n"[..],
            "store.put: error: unknown argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--bogus"][..],
            &b""[..],
            "storage.sweep: error: unknown argument '--bogus' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--dry-run", "--dry-run"][..],
            &b""[..],
            "storage.sweep: error: the flag '--dry-run' is given twice (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--stamp=-x"][..],
            &b""[..],
            "storage.sweep: error: malformed stamp '-x' (letters, digits, underscore, and dash, not starting with a dash) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.sweep", "note", "--prefix=a/", "--loose"][..],
            &b""[..],
            "storage.sweep: error: --prefix and --loose name two scopes; give one or neither (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.health", "note", "extra"][..],
            &b""[..],
            "storage.health: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.leftovers", "note", "extra"][..],
            &b""[..],
            "storage.leftovers: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.search", "note", "BOGUS", "20"][..],
            &b"query=x\n"[..],
            "store.search: error: malformed mode 'BOGUS' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["store.search", "note", "exact", "abc"][..],
            &b"query=x\n"[..],
            "store.search: error: --limit takes a number, 0 for every result: 'abc' (ERR_INVALID_ARGUMENT)",
        ),
    ] {
        refused(&sb, args, input, line);
    }
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn batch_extra_argument_checks_its_payload_before_the_driver_argument_count() {
    let sb = gate_scratch("batch-extra");
    refused(
        &sb,
        &["store.batch", "unit", "extra"],
        b"action=put\nkey=bad key\nvalue_b64=QQ==\n",
        "store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)",
    );
    refused(
        &sb,
        &["store.batch", "note", "extra"],
        b"action=put\nkey=a\nvalue_b64=QQ==\n",
        "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)",
    );
    refused(
        &sb,
        &["store.batch", "unit", "extra"],
        b"action=put\nkey=a\nvalue_b64=QQ==\n",
        "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)",
    );
    // a pattern refusal waits for the declaration and the valid single-argument shape: an extra
    // argument still reaches the driver's own argument count line
    refused(
        &sb,
        &["store.batch", "pair", "extra"],
        b"action=put\nkey=a\nvalue_b64=QQ==\n",
        "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)",
    );
    refused(
        &sb,
        &["store.batch", "note"],
        b"action=put\nkey=a\nvalue_b64=QQ==\n",
        "store.batch: error: unknown field 'bogus' in the data file (ERR_INVALID_ARGUMENT)",
    );
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn the_resolver_gate_checks_a_batch_conditions_shape_before_the_key_rule_and_the_driver() {
    let sb = gate_scratch("batch-condition-shape");
    for (wire, line) in [
        (
            &b"action=put\nkey=u\nvalue_b64=QQ==\nif-match=\n"[..],
            "store.batch: error: action 1 (put 'u'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &b"action=put\nkey=u\nvalue_b64=QQ==\nif-match=absent\nif-match=absent\n"[..],
            "store.batch: error: action 1 (put 'u'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &b"if-match=absent\naction=put\nkey=u\n"[..],
            "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)",
        ),
        (
            &b"action=put\nkey=bad key\nvalue_b64=QQ==\nif-match=\n"[..],
            "store.batch: error: action 1 (put 'bad key'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)",
        ),
        (
            &b"action=put\nkey=a\nif-match=absent\naction=put\nkey=b\nif-match=x\nif-match=y\n"[..],
            "store.batch: error: action 2 (put 'b'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)",
        ),
    ] {
        refused(&sb, &["store.batch", "unit"], wire, line);
    }
    assert!(
        !sb.join(".contexture/units/u").exists() && !sb.join(".contexture/units/u.md").exists(),
        "a malformed condition lands nothing"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn value_cap_keeps_its_place_before_the_declaration_and_the_pattern() {
    let sb = gate_scratch("value-cap");
    let big = vec![b'A'; 16 * 1024 * 1024 + 1];
    let cap = "store.put: error: the value of key 'a' is 16777217 bytes, past the 16 MiB cap (16777216 bytes) (ERR_INVALID_ARGUMENT)";
    refused(&sb, &["store.put", "note", "a"], &big, cap);
    refused(&sb, &["store.put", "pair", "a"], &big, cap);
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn registered_faster_mode_forwards_raw_stdin_and_answer_bytes() {
    let sb = scratch("search-faster");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let card = b"{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"d\"},{\"name\":\"hybrid\",\"description\":\"faster\"}],\"optional\":[\"store\"]}\n";
    let answer = b"{\"namespace\":\"docs\",\"query\":\"needle\",\"mode\":\"hybrid\",\"total_matches\":1,\"results\":[]}\n";
    let notice = b"store.search: notice: faster mode answered\n";
    fake_posix(
        &sb,
        &[
            ("capability.out", card),
            ("store.search.out", answer),
            ("store.search.err", notice),
        ],
    );
    let raw = b"query=needle\n\x00trailing\n";
    let (rc, out, err) = resolver(&sb, &["store.search", "docs", "hybrid", "5"], raw);
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(out, answer);
    assert_eq!(err, notice);
    let data = sb.join(".contexture/extensions/storage/drivers/fake/driver.d");
    assert_eq!(
        std::fs::read(data.join("store.search.stdin")).expect("test setup or child"),
        raw
    );
    assert_eq!(
        s(&std::fs::read(data.join("store.search.args")).expect("test setup or child")),
        "store.search\ndocs\nhybrid\n5\n"
    );
    std::fs::write(data.join("store.search.out"), b"").expect("test setup or child");
    std::fs::write(
        data.join("store.search.err"),
        b"store.search: error: hybrid refused by the driver (ERR_INVALID_ARGUMENT)\n",
    )
    .expect("test setup or child");
    std::fs::write(data.join("store.search.rc"), b"1").expect("test setup or child");
    let (rc, out, err) = resolver(&sb, &["store.search", "docs", "hybrid", "5"], raw);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: hybrid refused by the driver (ERR_INVALID_ARGUMENT)\n"
    );
    assert_eq!(
        std::fs::read(data.join("store.search.stdin")).expect("test setup or child"),
        raw
    );
    let _ = std::fs::remove_dir_all(&sb);
}

#[test]
fn unregistered_mode_refuses_with_stdin_held_open() {
    let sb = scratch("search-held-open");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let card = b"{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"d\"}],\"optional\":[\"store\"]}\n";
    fake_posix(&sb, &[("capability.out", card)]);
    let (rc, out, err) = resolver_with_held_stdin(
        &sb,
        &["store.search", "docs", "hybrid", "5"],
        Duration::from_secs(5),
    )
    .expect("an unregistered mode must refuse without reading stdin");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: mode 'hybrid' is not registered; registered modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    assert!(!sb
        .join(".contexture/extensions/storage/drivers/fake/driver.d/store.search.stdin")
        .exists());
    let _ = std::fs::remove_dir_all(&sb);
}
