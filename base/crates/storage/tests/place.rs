//! storage.place at the resolver front door and the drivers: the gate validates its argument and
//! declaration first, dispatch passes the driver's one compact JSON line unread after the
//! handshake, the freeze and an override treat it as a read, posix and a planted external
//! fixture-shaped driver answer the declared root in effect (alias included), a driver keeping no files answers an
//! empty root, and a missing or unknown driver refuses rc 2 with the resolver's line.

#![cfg(test)]

mod place_common;

use place_common::{
    data_file, external_driver, gate_scratch, os_args, posix_child, real_posix, resolver, s,
    scratch, END, START,
};
use std::io::Write;
use std::path::Path;

fn card_for(name: &str) -> String {
    format!(
        r#"{{"driver":"{name}","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{{"name":"exact","description":"d"}}],"optional":["store","store.promote","store.cond"]}}"#
    )
}

fn alias_module(sb: &Path, alias: &str, original: &str, data: &str) {
    let dir = sb.join(".contexture/extensions/modules").join(alias);
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::write(dir.join("data"), data).expect("test setup or child");
    let state = sb.join(".contexture/extensions/.state");
    std::fs::create_dir_all(&state).expect("test setup or child");
    std::fs::write(
        state.join(format!("pkg-{alias}.files")),
        format!("module {alias} {original}\n"),
    )
    .expect("test setup or child");
}

#[test]
fn gate_child() {
    let Ok(raw) = std::env::var("CTX_GATE_ARGS") else {
        return;
    };
    let args = os_args(&raw);
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = ctx_storage::resolver::main(&std::ffi::OsString::from("driver-resolver"), &args);
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

#[test]
fn posix_child_helper() {
    let Some(raw) = std::env::var_os("CTX_POSIX_ARGS") else {
        return;
    };
    let args = os_args(&raw.to_string_lossy());
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = ctx_storage::posix::main(&args);
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

// the posix driver answers the declared root in effect directly: a workspace module's root, an
// alias namespace's own name, and the namespace itself when the data file declares no root;
// storage.place writes, locks, and recovers nothing
#[test]
fn posix_driver_place_answers_declared_alias_and_default_roots() {
    use ctx_storage::datafile::raw_facts;
    let sb = scratch("place-posix");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    data_file(&sb, "plain", "key: <id>\n");
    alias_module(
        &sb,
        "kb",
        "docs",
        "root: .contexture/docs\nkey: <repo>/<slug>\n",
    );
    let (rc, out, err) = posix_child(&sb, &["storage.place", "notes"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n"
    );
    let (rc, out, err) = posix_child(&sb, &["storage.place", "kb"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(out, b"{\"namespace\":\"kb\",\"root\":\"kb\"}\n");
    let (rc, out, err) = posix_child(&sb, &["storage.place", "plain"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(out, b"{\"namespace\":\"plain\",\"root\":\"plain\"}\n");
    // the raw facts match what posix answers: the alias drops the declared root for its name
    assert_eq!(
        raw_facts(
            b"root: .contexture/docs\nkey: <a>/<b>\n",
            b"kb",
            true,
            false
        )
        .root,
        b"kb"
    );
    assert!(
        !sb.join(".contexture/notes").exists(),
        "place creates no store root"
    );
    assert!(
        !sb.join(".contexture/tmp/locks").exists(),
        "place takes no lock"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// the posix driver mirrors the gate's argument refusals when called directly
#[test]
fn posix_driver_place_refuses_its_missing_and_extra_argument() {
    let sb = scratch("place-posix-args");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    let (rc, out, err) = posix_child(&sb, &["storage.place"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "storage.place: error: storage.place takes the namespace (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = posix_child(&sb, &["storage.place", "notes", "extra"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "storage.place: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// the resolver door reaches the posix driver and answers its exact bytes for a declared root
// and for an aliased namespace
#[test]
fn resolver_door_storage_place_answers_posix_bytes() {
    let sb = gate_scratch("place-posix-door");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    alias_module(
        &sb,
        "kb",
        "docs",
        "root: .contexture/docs\nkey: <repo>/<slug>\n",
    );
    let (rc, out, err) = resolver(&sb, &["storage.place", "notes"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n"
    );
    let (rc, out, err) = resolver(&sb, &["storage.place", "kb"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(out, b"{\"namespace\":\"kb\",\"root\":\"kb\"}\n");
    let _ = std::fs::remove_dir_all(&sb);
}

// the resolver door runs the handshake before a configured planted driver's storage.place and
// returns its exact place-prefixed bytes unread, the arguments passed through
#[test]
fn resolver_door_storage_place_answers_fixture_bytes_after_handshake() {
    let sb = scratch("place-fixture-door");
    std::fs::write(
        sb.join(".contexture/config"),
        "record.format: 1\nstorage.driver: fixture\n",
    )
    .expect("test setup or child");
    data_file(
        &sb,
        "docs",
        "root: .contexture/docs\nsuffix: .md\nkey: <repo>/<slug>\n",
    );
    external_driver(
        &sb,
        "fixture",
        &card_for("fixture"),
        &[(
            "storage.place.out",
            b"{\"namespace\":\"docs\",\"root\":\".contexture/fixture/.contexture/docs\"}\n",
        )],
    );
    let (rc, out, err) = resolver(&sb, &["storage.place", "docs"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"docs\",\"root\":\".contexture/fixture/.contexture/docs\"}\n"
    );
    let calls =
        std::fs::read(sb.join(".contexture/extensions/storage/drivers/fixture/driver.d/calls"))
            .expect("the planted driver's call log");
    assert_eq!(s(&calls), "capability\nstorage.place\ndocs\n");
    let _ = std::fs::remove_dir_all(&sb);
}

// the contract 6 handshake guards storage.place like every other method: a contract 4 card
// refuses rc 2 before the driver is called with the method
#[test]
fn resolver_door_storage_place_rides_the_contract_6_handshake() {
    let sb = scratch("place-handshake");
    data_file(&sb, "docs", "root: .contexture/docs\nkey: <repo>/<slug>\n");
    let bad = r#"{"driver":"bad","version":"4.0.0","contract":"4","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"d"}]}"#;
    external_driver(
        &sb,
        "bad",
        bad,
        &[(
            "storage.place.out",
            b"{\"namespace\":\"docs\",\"root\":\"never\"}\n",
        )],
    );
    let (rc, out, err) = resolver(&sb, &["--driver=bad", "storage.place", "docs"], b"");
    assert_eq!(rc, 2);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "driver-resolver: ERROR: driver 'bad' declares contract '4', not 6 (ERR_DRIVER_PROTOCOL)\n"
    );
    let calls = std::fs::read(sb.join(".contexture/extensions/storage/drivers/bad/driver.d/calls"))
        .expect("the planted driver's call log");
    assert_eq!(s(&calls), "capability\n");
    let _ = std::fs::remove_dir_all(&sb);
}

// a driver that keeps no files answers an empty root and the door returns its bytes; malformed
// bytes pass unread; a driver lacking the method keeps its own unknown function refusal
#[test]
fn resolver_door_storage_place_passes_no_files_malformed_and_unknown_function_bytes() {
    let sb = scratch("place-driver-answers");
    data_file(&sb, "ns", "key: <id>\n");
    external_driver(
        &sb,
        "db",
        &card_for("db"),
        &[(
            "storage.place.out",
            b"{\"namespace\":\"ns\",\"root\":\"\"}\n",
        )],
    );
    let (rc, out, err) = resolver(&sb, &["--driver=db", "storage.place", "ns"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(out, b"{\"namespace\":\"ns\",\"root\":\"\"}\n");

    external_driver(
        &sb,
        "raw",
        &card_for("raw"),
        &[("storage.place.out", b"not json at all\n")],
    );
    let (rc, out, err) = resolver(&sb, &["--driver=raw", "storage.place", "ns"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(out, b"not json at all\n");

    external_driver(
        &sb,
        "old",
        &card_for("old"),
        &[
            (
                "storage.place.err",
                b"storage.place: error: unknown function 'storage.place' (ERR_CAPABILITY_UNSUPPORTED)\n",
            ),
            ("storage.place.rc", b"2"),
        ],
    );
    let (rc, out, err) = resolver(&sb, &["--driver=old", "storage.place", "ns"], b"");
    assert_eq!(rc, 2);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "storage.place: error: unknown function 'storage.place' (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// the gate's own argument and declaration refusals under the storage.place label, exact lines
#[test]
fn resolver_door_storage_place_refuses_arguments_and_declarations_at_the_gate() {
    let sb = scratch("place-gate");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    data_file(&sb, "probe", "key: <a>/<b>\nmode: fast\n");
    let cases: &[(&[&str], i32, &str)] = &[
        (
            &["storage.place"],
            1,
            "storage.place: error: storage.place takes the namespace (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.place", "notes", "extra"],
            1,
            "storage.place: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.place", "probe", "extra"],
            1,
            "storage.place: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.place", "probe"],
            1,
            "storage.place: error: unknown field 'mode' in the data file (ERR_INVALID_ARGUMENT)",
        ),
        (
            &["storage.place", "nosuch"],
            1,
            "storage.place: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)",
        ),
        (
            &["storage.place", "Bad!"],
            1,
            "storage.place: error: malformed namespace 'Bad!' (ERR_INVALID_ARGUMENT)",
        ),
    ];
    for &(args, rc, line) in cases {
        let (got_rc, out, err) = resolver(&sb, args, b"");
        assert_eq!(got_rc, rc, "{args:?}: {}", s(&err));
        assert!(out.is_empty(), "{args:?}: {}", s(&out));
        assert_eq!(s(&err), format!("{line}\n"), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&sb);
}

#[cfg(unix)]
// an unreadable declaration file refuses rc 2 ERR_STORAGE_READ under the storage.place label
#[test]
fn resolver_door_storage_place_refuses_an_unreadable_declaration() {
    use std::os::unix::fs::PermissionsExt;
    let sb = scratch("place-unreadable");
    let p = data_file(&sb, "secret", "key: <id>\n");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000))
        .expect("test setup or child");
    let readable = std::fs::read(&p).is_ok();
    let r = resolver(&sb, &["storage.place", "secret"], b"");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644))
        .expect("test setup or child");
    if !readable {
        assert_eq!(r.0, 2);
        assert!(r.1.is_empty());
        assert_eq!(
            s(&r.2),
            "storage.place: error: the data file of namespace 'secret' cannot be read (ERR_STORAGE_READ)\n"
        );
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// an unknown configured driver and a missing or non-executable extension driver refuse rc 2 with
// the resolver's path-free line; posix with no placed file answers storage.place equal to the
// placed case
#[test]
fn resolver_door_storage_place_refuses_unknown_and_missing_drivers_rc2() {
    let sb = scratch("place-ghost");
    data_file(&sb, "unit", "root: .contexture/unit\nkey: <id>\n");
    std::fs::write(
        sb.join(".contexture/config"),
        "record.format: 1\nstorage.driver: ghost\n",
    )
    .expect("test setup or child");
    let (rc, out, err) = resolver(&sb, &["storage.place", "unit"], b"");
    assert_eq!(rc, 2);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);

    let sb = scratch("place-bare-posix");
    data_file(&sb, "unit", "root: .contexture/unit\nkey: <id>\n");
    let (rc, out, err) = resolver(&sb, &["storage.place", "unit"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"unit\",\"root\":\".contexture/unit\"}\n"
    );
    real_posix(&sb);
    let placed = resolver(&sb, &["storage.place", "unit"], b"");
    assert_eq!(placed.0, rc);
    assert_eq!(placed.1, out);
    assert_eq!(placed.2, err);
    let _ = std::fs::remove_dir_all(&sb);

    let sb = scratch("place-missing-gone");
    data_file(&sb, "unit", "root: .contexture/unit\nkey: <id>\n");
    std::fs::write(
        sb.join(".contexture/config"),
        "record.format: 1\nstorage.driver: gone\n",
    )
    .expect("test setup or child");
    let root = s(sb.to_string_lossy().as_bytes());
    let (rc, out, err) = resolver(&sb, &["storage.place", "unit"], b"");
    assert_eq!(rc, 2);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "driver-resolver: ERROR: storage driver 'gone' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n"
    );
    assert!(!s(&err).contains(&root), "{}", s(&err));
    assert!(!s(&err).contains(".contexture"), "{}", s(&err));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = sb.join(".contexture/extensions/storage/drivers/gone");
        std::fs::create_dir_all(&dir).expect("test setup or child");
        let driver = dir.join("driver");
        std::fs::write(&driver, b"#!/bin/sh\nexit 0\n").expect("test setup or child");
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o644))
            .expect("test setup or child");
        let (rc, out, err) = resolver(&sb, &["storage.place", "unit"], b"");
        assert_eq!(rc, 2);
        assert!(out.is_empty());
        assert_eq!(
            s(&err),
            "driver-resolver: ERROR: storage driver 'gone' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n"
        );
        assert!(!s(&err).contains(&root), "{}", s(&err));
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// the freeze's read list holds storage.place: while a live move freeze refuses a write, place
// answers, and an override reads it through the other driver
#[test]
fn freeze_reads_storage_place_and_override_allows_the_read() {
    let sb = gate_scratch("place-freeze");
    data_file(&sb, "unit2", "root: .contexture/unit2\nkey: <id>\n");
    let mark = sb.join(".contexture/tmp/locks/storage-moving");
    std::fs::create_dir_all(&mark).expect("test setup or child");
    std::fs::write(mark.join("pid"), format!("{}\n", std::process::id()))
        .expect("test setup or child");
    std::fs::write(mark.join("target"), "other\n").expect("test setup or child");
    std::fs::write(mark.join("source"), "posix\n").expect("test setup or child");

    // null check: the marker refuses a write with the freeze's exact line
    let (rc, out, err) = resolver(&sb, &["store.put", "unit2", "a"], b"v\n");
    assert_eq!(rc, 2, "{}", s(&err));
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n"
    );

    // storage.place is a read: the freeze lets it through to the posix driver
    let (rc, out, err) = resolver(&sb, &["storage.place", "unit2"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"unit2\",\"root\":\".contexture/unit2\"}\n"
    );

    // an override reads it through the other driver while the freeze stands
    external_driver(
        &sb,
        "fixture",
        &card_for("fixture"),
        &[(
            "storage.place.out",
            b"{\"namespace\":\"unit2\",\"root\":\".contexture/fixture/.contexture/unit2\"}\n",
        )],
    );
    let (rc, out, err) = resolver(&sb, &["--driver=fixture", "storage.place", "unit2"], b"");
    assert_eq!(rc, 0, "{}", s(&err));
    assert_eq!(err, b"");
    assert_eq!(
        out,
        b"{\"namespace\":\"unit2\",\"root\":\".contexture/fixture/.contexture/unit2\"}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}
