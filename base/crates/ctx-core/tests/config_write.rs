//! The configuration's set and unset called with data: the whole new text the plan writes, the
//! key and value checks as kinds, the storage hook's resolver answers read in today's order, and
//! the dangling driver's answer. No storage and no process.

#![cfg(test)]

use ctx_core::config::schema::{line_value, ValueFault};
use ctx_core::config::{ConfigKind, ConfigPlace, PlainFault};
use ctx_core::contract::{
    Answer, Ask, Data, Decision, FileAnswer, Lacked, Landing, Plan, ResolverAnswer, TurnSet, Write,
    ERR_INVALID_ARGUMENT,
};
use ctx_core::job::{Caller, ConfigWrite, Job};

const BUILTINS: &[&[u8]] = &[b"unit", b"run", b"lane", b"rhythm", b"store"];
const RESERVED: &[&[u8]] = &[
    b"refresh",
    b"run",
    b"hooks",
    b"compose",
    b"extension",
    b"package",
    b"search",
    b"config",
    b"append",
    b"amend",
    b"query",
    b"flip",
    b"drop",
    b"next",
    b"resolve",
    b"help",
    b"audit",
    b"board",
    b"bootstrap",
    b"close",
    b"diagnose",
    b"entry",
    b"finding",
    b"get",
    b"list",
    b"load",
    b"migrate",
    b"objective",
    b"record",
    b"refs",
    b"refs-to",
    b"reopen",
    b"stamp",
    b"task",
    b"transfer",
];

fn names(words: &[&[u8]]) -> Vec<Vec<u8>> {
    words.iter().map(|n| n.to_vec()).collect()
}

fn place() -> ConfigPlace {
    ConfigPlace {
        drawer: b".contexture".to_vec(),
        official: b"owner/repo/extensions@v1.2.3".to_vec(),
        modules: Vec::new(),
        extension_modules: Vec::new(),
        driver_dirs: Vec::new(),
        state_names: Vec::new(),
        builtin_modules: names(BUILTINS),
        reserved_names: names(RESERVED),
    }
}

fn files(files: &[(&str, FileAnswer)]) -> Vec<Ask> {
    files
        .iter()
        .map(|(p, a)| Ask::File {
            path: p.as_bytes().to_vec(),
            answer: a.clone(),
        })
        .collect()
}

fn text(b: &str) -> FileAnswer {
    FileAnswer::Text(b.as_bytes().to_vec())
}

fn resolver(code: i32, out: &str) -> ResolverAnswer {
    ResolverAnswer {
        code,
        out: out.as_bytes().to_vec(),
        err: Vec::new(),
    }
}

/// The storage namespace's schema files: the core's one key and the posix driver's absence.
fn storage_files() -> Vec<Ask> {
    let mut v = files(&[(
        ".contexture/storage/config",
        text("driver: optional string default posix\n  Active storage backend driver name.\nmode: optional string default fast\n  Mode.\n"),
    )]);
    v.extend(files(&[(
        ".contexture/storage/drivers/posix/config",
        FileAnswer::Absent,
    )]));
    v
}

fn write(place: ConfigPlace, ns: &str, key: &str, value: Option<&str>, hook: bool) -> Job {
    Job::ConfigWrite(ConfigWrite {
        caller: Caller::default(),
        place,
        namespace: ns.as_bytes().to_vec(),
        key: key.as_bytes().to_vec(),
        value: value.map(|v| v.as_bytes().to_vec()),
        hook,
    })
}

fn plan(job: &Job, data: &Data) -> Plan {
    match job.decide(data) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refusal(job: &Job, data: &Data) -> ConfigKind {
    match job.decide(data) {
        Decision::Refused(r) => match r.kind {
            ctx_core::contract::RefusalKind::Config { kind } => kind,
            other => panic!("expected a config kind, got {other:?}"),
        },
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn wanted(job: &Job, data: &Data) -> Lacked {
    match job.decide(data) {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn file_write(p: &Plan) -> (&[u8], &[u8]) {
    match p.writes.as_slice() {
        [Write::File { path, text }] => (path, text),
        other => panic!("expected one workspace file, got {other:?}"),
    }
}

fn set_timeout(value: &str) -> Job {
    write(place(), "search", "timeout", Some(value), false)
}

#[test]
fn a_set_asks_for_the_configuration_and_plans_its_whole_text() {
    let job = set_timeout("25");
    assert_eq!(
        job.turn_set(),
        TurnSet::File(b".contexture/config".to_vec())
    );
    match job.decide(&Data::new()) {
        Decision::Lacked(Lacked::File { path }) => assert_eq!(path, b".contexture/config"),
        other => panic!("expected the configuration lack, got {other:?}"),
    }
    // an absent file: the one line and its newline
    let p = plan(
        &job,
        &Data::with(files(&[(".contexture/config", FileAnswer::Absent)])),
    );
    assert_eq!(
        file_write(&p),
        (&b".contexture/config"[..], &b"search.timeout: 25\n"[..])
    );
    // an existing file: the line replaced in its place, every other line kept byte for byte
    let d = Data::with(files(&[(
        ".contexture/config",
        text("record.format: 1\n# keep\nsearch.timeout: 10\n"),
    )]));
    let p = plan(&job, &d);
    assert_eq!(
        file_write(&p).1,
        b"record.format: 1\n# keep\nsearch.timeout: 25\n"
    );
    // a CRLF file keeps its untouched lines' bytes; the new line is LF, as the writer made it
    let d = Data::with(files(&[(
        ".contexture/config",
        text("a: 1\r\nsearch.timeout: 10\r\n"),
    )]));
    let p = plan(&job, &d);
    assert_eq!(file_write(&p).1, b"a: 1\r\nsearch.timeout: 25\n");
    // a key the file does not hold is appended, a last line without a newline kept
    let d = Data::with(files(&[(".contexture/config", text("record.format: 1"))]));
    let p = plan(&job, &d);
    assert_eq!(file_write(&p).1, b"record.format: 1\nsearch.timeout: 25\n");
    // a value that needs quoting is quoted as the writer quoted it
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let demo = |v: &str| write(p.clone(), "demo", "name", Some(v), false);
    let d = Data::with(files(&[
        (".contexture/config", FileAnswer::Absent),
        (
            ".contexture/modules/demo/config",
            text("name: optional string\n  Name.\n"),
        ),
    ]));
    assert_eq!(file_write(&plan(&demo("a b"), &d)).1, b"demo.name: a b\n");
    assert_eq!(file_write(&plan(&demo(" a"), &d)).1, b"demo.name: \" a\"\n");
    assert_eq!(
        file_write(&plan(&demo("a#b"), &d)).1,
        b"demo.name: \"a#b\"\n"
    );
    assert_eq!(line_value(b"a b"), b"a b".to_vec());
    assert_eq!(line_value(b" a"), b"\" a\"".to_vec());
}

// SC-05 [the-engine-r-08d1g]
#[test]
fn an_unset_removes_the_line_or_plans_no_write() {
    let job = write(place(), "search", "timeout", None, false);
    assert_eq!(job.function(), ctx_core::contract::Function::ConfigUnset);
    let d = Data::with(files(&[(
        ".contexture/config",
        text("search.timeout: 10\nrecord.format: 1\n"),
    )]));
    let p = plan(&job, &d);
    assert_eq!(file_write(&p).1, b"record.format: 1\n");
    // a key the file does not hold: no write
    let d = Data::with(files(&[(".contexture/config", text("record.format: 1\n"))]));
    assert!(plan(&job, &d).writes.is_empty());
    // an absent file: no write, as today's writer answered before its lock
    let d = Data::with(files(&[(".contexture/config", FileAnswer::Absent)]));
    assert!(plan(&job, &d).writes.is_empty());
    // a zero-byte configuration file holds no line of the key: no write
    let d = Data::with(files(&[(".contexture/config", text(""))]));
    assert!(plan(&job, &d).writes.is_empty());
}

// SC-06 [the-engine-r-08d1g, modules-r-cwijk]
#[test]
fn the_schema_and_the_writers_checks_are_kinds_with_their_values() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let demo_files = || {
        files(&[(
            ".contexture/modules/demo/config",
            text("port: optional integer min 1 max 10\n  Port.\nname: required string\n  Name.\nchoice: optional string one-of a|b\n  Choice.\n"),
        )])
    };
    let with_config = |body: &str| {
        let mut v = demo_files();
        v.extend(files(&[(".contexture/config", text(body))]));
        Data::with(v)
    };
    // an unknown key
    assert_eq!(
        refusal(
            &write(p.clone(), "demo", "missing", Some("1"), false),
            &with_config("")
        ),
        ConfigKind::WriteUnknownKey {
            key: b"missing".to_vec()
        }
    );
    // an unset of a required key
    assert_eq!(
        refusal(
            &write(p.clone(), "demo", "name", None, false),
            &with_config("")
        ),
        ConfigKind::WriteRequiredUnset {
            key: b"name".to_vec()
        }
    );
    // a value outside its declared bounds
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "port", Some("99"), false),
            &with_config("")
        ),
        ConfigKind::WriteValueSchema {
            key,
            fault: ValueFault::AboveMax { .. }
        } if key == b"port"
    ));
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "port", Some("ten"), false),
            &with_config("")
        ),
        ConfigKind::WriteValueSchema {
            fault: ValueFault::NotInteger { .. },
            ..
        }
    ));
    // the configuration text it cannot serve
    let mut v = demo_files();
    v.extend(files(&[(".contexture/config", FileAnswer::Unreadable)]));
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "port", Some("3"), false),
            &Data::with(v)
        ),
        ConfigKind::ConfigUnreadable
    ));
    let mut v = demo_files();
    v.extend(files(&[(
        ".contexture/config",
        FileAnswer::Text(b"demo.port: 3\0\n".to_vec()),
    )]));
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "port", Some("3"), false),
            &Data::with(v)
        ),
        ConfigKind::ConfigNul
    ));
    let mut v = demo_files();
    v.extend(files(&[(
        ".contexture/config",
        FileAnswer::Text(b"demo.port: \xff\n".to_vec()),
    )]));
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "port", Some("3"), false),
            &Data::with(v)
        ),
        ConfigKind::ConfigNotUtf8
    ));
    // the value checks: empty and non-conforming values against the schema types
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "name", Some(""), false),
            &with_config("")
        ),
        ConfigKind::WriteValueSchema {
            fault: ValueFault::Empty,
            ..
        }
    ));
    assert!(matches!(
        refusal(
            &write(p.clone(), "demo", "choice", Some("c"), false),
            &with_config("")
        ),
        ConfigKind::WriteValueSchema {
            fault: ValueFault::NotOneOf { .. },
            ..
        }
    ));
    // a newline, a carriage return, and invalid UTF-8 refuse as value faults before the writer
    for bytes in [b"a\nb".to_vec(), b"a\rb".to_vec(), b"a\xffb".to_vec()] {
        let want = if bytes.contains(&0xff) {
            ValueFault::NotUtf8
        } else {
            ValueFault::Newline
        };
        let job = Job::ConfigWrite(ConfigWrite {
            caller: Caller::default(),
            place: p.clone(),
            namespace: b"demo".to_vec(),
            key: b"name".to_vec(),
            value: Some(bytes),
            hook: false,
        });
        match refusal(&job, &with_config("")) {
            ConfigKind::WriteValueInvalid { key, fault } => {
                assert_eq!(key, b"name");
                assert_eq!(fault, want);
            }
            other => panic!("expected the value fault, got {other:?}"),
        }
    }
    // the key checks past discovery are reached only by a declared key: an undeclared or empty
    // key refuses as an unknown key first, as the core's order reads
    assert_eq!(
        refusal(
            &write(p.clone(), "demo", "bad key", Some("x"), false),
            &with_config("")
        ),
        ConfigKind::WriteUnknownKey {
            key: b"bad key".to_vec()
        }
    );
    assert_eq!(
        refusal(
            &write(p.clone(), "demo", "", Some("x"), false),
            &with_config("")
        ),
        ConfigKind::WriteUnknownKey { key: Vec::new() }
    );
}

// SC-14 [store-r-0s40c, the-engine-r-08d1g]
// SC-37 [store-r-0s40c]
#[test]
fn the_storage_hook_asks_its_resolver_answers_in_todays_order() {
    let mut p = place();
    p.driver_dirs = vec![b"held".to_vec()];
    p.state_names = vec![b"storage-held.files".to_vec()];
    let held_config = || {
        files(&[(
            ".contexture/extensions/storage/drivers/held/config",
            text("location: optional string default here\n  Where.\n"),
        )])
    };
    // the value already in force: no resolver answer is asked
    let mut v = storage_files();
    v.extend(held_config());
    v.extend(files(&[(
        ".contexture/config",
        text("storage.location: there\n"),
    )]));
    let job = write(p.clone(), "storage", "location", Some("there"), true);
    let p1 = plan(&job, &Data::with(v.clone()));
    assert_eq!(file_write(&p1).1, b"storage.location: there\n");
    // a malformed line for the key is no value in force: the hook runs, as today's silent
    // reader answered None and the guards ran; only a validly absent line takes the default
    let mut v = storage_files();
    v.extend(held_config());
    v.extend(files(&[(
        ".contexture/config",
        text("storage.location: \"open\n"),
    )]));
    let by_default = write(p.clone(), "storage", "location", Some("here"), true);
    assert!(matches!(
        wanted(&by_default, &Data::with(v)),
        Lacked::MoveState
    ));
    // a configuration the edge could not read is no value in force either: the hook runs
    let mut v = storage_files();
    v.extend(held_config());
    v.extend(files(&[(".contexture/config", FileAnswer::Unreadable)]));
    assert!(matches!(
        wanted(&by_default, &Data::with(v)),
        Lacked::MoveState
    ));
    // the default still stands for a validly absent line: no resolver answer is asked
    let mut v = storage_files();
    v.extend(held_config());
    v.extend(files(&[(".contexture/config", text("record.format: 1\n"))]));
    let d = Data::with(v.clone());
    assert_eq!(
        file_write(&plan(&by_default, &d)).1,
        b"record.format: 1\nstorage.location: here\n"
    );
    // the key belongs to the driver: the move state first, then the declaration listing
    let job2 = write(p.clone(), "storage", "location", Some("elsewhere"), true);
    let d = Data::with(v.clone());
    assert!(matches!(wanted(&job2, &d), Lacked::MoveState));
    let mut v2 = v.clone();
    v2.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    let d = Data::with(v2.clone());
    assert!(matches!(wanted(&job2, &d), Lacked::Declarations));
    v2.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    let d = Data::with(v2.clone());
    match wanted(&job2, &d) {
        Lacked::DriverKeys { driver, namespace } => {
            assert_eq!(driver, b"held");
            assert_eq!(namespace, b"unit");
        }
        other => panic!("expected the driver's key listing, got {other:?}"),
    }
    v2.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\",\"keys\":[\"u1/state\"]}\n"),
    });
    let d = Data::with(v2.clone());
    match wanted(&job2, &d) {
        Lacked::File { path } => {
            assert_eq!(path, b".contexture/extensions/.state/storage-held.files")
        }
        other => panic!("expected the package record, got {other:?}"),
    }
    v2.push(Ask::File {
        path: b".contexture/extensions/.state/storage-held.files".to_vec(),
        answer: text("package storage-held\nkind driver\ndriver held\n"),
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v2.clone())),
        ConfigKind::HookHoldsData { key, driver, pkg }
            if key == b"location" && driver == b"held" && pkg == b"storage-held"
    ));
    // an empty key list in one namespace moves to the next
    let mut v3 = v.clone();
    v3.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v3.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\nother\tposix\n"),
    });
    v3.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\",\"keys\":[]}\n"),
    });
    v3.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"other".to_vec(),
        answer: resolver(0, "{\"namespace\":\"other\",\"keys\":[\"o/state\"]}\n"),
    });
    v3.push(Ask::File {
        path: b".contexture/extensions/.state/storage-held.files".to_vec(),
        answer: FileAnswer::Absent,
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v3)),
        ConfigKind::HookHoldsData { pkg, .. } if pkg == b"<extension>"
    ));
    // the move held refuses before the listing
    let mut v4 = v.clone();
    v4.push(Ask::MoveState {
        answer: resolver(0, "held by 42\n"),
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v4)),
        ConfigKind::HookMoveHeld
    ));
    // a failed declaration listing
    let mut v5 = v.clone();
    v5.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v5.push(Ask::Declarations {
        answer: resolver(2, ""),
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v5)),
        ConfigKind::HookListingFailed { driver } if driver == b"held"
    ));
    // a failed namespace listing relays the storage's line as a read failure
    let mut v6 = v.clone();
    v6.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v6.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    let failed_line = b"store.list: error: driver refused (ERR_STORAGE_READ)\n".to_vec();
    v6.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: ResolverAnswer {
            code: 2,
            out: Vec::new(),
            err: failed_line.clone(),
        },
    });
    match job2.decide(&Data::with(v6)) {
        Decision::Refused(r) => match r.kind {
            ctx_core::contract::RefusalKind::ReadFailed { call, code, line } => {
                assert_eq!(call, ctx_core::contract::ReadCall::List);
                assert_eq!(code, 2);
                assert_eq!(line, failed_line);
            }
            other => panic!("expected the read failure relay, got {other:?}"),
        },
        other => panic!("expected a refusal, got {other:?}"),
    }
    // a namespace whose answer carries no key list
    let mut v7 = v.clone();
    v7.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v7.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    v7.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\"}\n"),
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v7)),
        ConfigKind::HookNamespaceNoKeys { namespace, .. } if namespace == b"unit"
    ));
    // a malformed line for a driver key is no value in force: the hook runs and a held move
    // refuses, leaving the configuration file untouched and no write planned
    let mut v8 = storage_files();
    v8.extend(held_config());
    v8.extend(files(&[(
        ".contexture/config",
        text("storage.location: \"open\n"),
    )]));
    v8.push(Ask::MoveState {
        answer: resolver(0, "held by 42\n"),
    });
    let by_default = write(p.clone(), "storage", "location", Some("here"), true);
    match refusal(&by_default, &Data::with(v8)) {
        ConfigKind::HookMoveHeld => {}
        other => panic!("expected the held move, got {other:?}"),
    }
    // a driver that holds nothing in every namespace lands the setting and writes the file
    let mut v9 = storage_files();
    v9.extend(held_config());
    v9.extend(files(&[(".contexture/config", text(""))]));
    v9.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v9.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    v9.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\",\"keys\":[]}\n"),
    });
    let d9 = Data::with(v9);
    let p9 = plan(&by_default, &d9);
    assert_eq!(file_write(&p9).1, b"storage.location: here\n");
    assert!(matches!(
        by_default.answer(&d9, &p9, &Landing::all()),
        Some(Answer::ConfigWritten { dangling: None })
    ));
    // every namespace empty is the same landing: no keys anywhere, so no data holds
    let mut v10 = storage_files();
    v10.extend(held_config());
    v10.extend(files(&[(".contexture/config", text(""))]));
    v10.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v10.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\nother\tposix\n"),
    });
    v10.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\",\"keys\":[]}\n"),
    });
    v10.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"other".to_vec(),
        answer: resolver(0, "{\"namespace\":\"other\",\"keys\":[]}\n"),
    });
    assert_eq!(
        file_write(&plan(&by_default, &Data::with(v10))).1,
        b"storage.location: here\n"
    );
}

// SC-38 [store-r-0s40c, the-engine-r-dlc01]
#[test]
fn a_driver_unset_resolves_or_goes_dangling_as_todays_hook_read_it() {
    let mut p = place();
    p.driver_dirs = Vec::new();
    let config = || {
        files(&[(
            ".contexture/config",
            text("storage.driver: gone\nsearch.timeout: 25\n"),
        )])
    };
    let mut v = storage_files();
    v.extend(config());
    v.extend(files(&[(".contexture/storage.conf", FileAnswer::Absent)]));
    let job = write(p.clone(), "storage", "driver", None, true);
    // the resolver refuses resolve: the unset lands and the driver is the notice's
    let d = Data::with(v.clone());
    match wanted(&job, &d) {
        Lacked::Resolved { driver } => assert_eq!(driver, b"gone"),
        other => panic!("expected the resolve question, got {other:?}"),
    }
    let mut v1 = v.clone();
    v1.push(Ask::Resolved {
        driver: b"gone".to_vec(),
        answer: resolver(1, ""),
    });
    let d = Data::with(v1.clone());
    let p1 = plan(&job, &d);
    assert_eq!(file_write(&p1).1, b"search.timeout: 25\n");
    match job.answer(&d, &p1, &Landing::all()) {
        Some(Answer::ConfigWritten {
            dangling: Some(old),
        }) => assert_eq!(old, b"gone"),
        other => panic!("expected the dangling answer, got {other:?}"),
    }
    // the resolver answers resolve: driver is the extension lifecycle's
    let mut v2 = v;
    v2.push(Ask::Resolved {
        driver: b"gone".to_vec(),
        answer: resolver(0, ""),
    });
    assert!(matches!(
        refusal(&job, &Data::with(v2)),
        ConfigKind::HookDriverManaged
    ));
    // a set of driver is refused without a resolver call
    let set = write(p, "storage", "driver", Some("posix"), true);
    assert!(matches!(
        refusal(
            &set,
            &Data::with({
                let mut v = storage_files();
                v.extend(files(&[(".contexture/config", FileAnswer::Absent)]));
                v
            })
        ),
        ConfigKind::HookDriverManaged
    ));
}

#[test]
fn the_config_write_is_one_job_of_its_own_kind() {
    let job = set_timeout("25");
    assert_eq!(job.mode(), ctx_core::job::Mode::Write);
    assert_eq!(job.function(), ctx_core::contract::Function::ConfigSet);
    assert_eq!(
        write(place(), "search", "timeout", None, false).function(),
        ctx_core::contract::Function::ConfigUnset
    );
}

// SC-36 [store-r-0s40c, the-engine-r-08d1g]
#[test]
fn a_driver_set_over_a_legacy_storage_driver_line_refuses() {
    let mut p = place();
    p.driver_dirs = vec![b"held".to_vec()];
    let job = write(p, "storage", "driver", Some("held"), true);
    let mut v = storage_files();
    v.extend(files(&[
        (
            ".contexture/extensions/storage/drivers/held/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/config",
            text("session.storage.driver: posix\nstorage.driver: posix\n"),
        ),
        (".contexture/storage.conf", text("storage.driver: posix\n")),
    ]));
    assert!(matches!(
        refusal(&job, &Data::with(v)),
        ConfigKind::HookDriverManaged
    ));
}

// SC-35 [store-r-0s40c, the-engine-r19]
#[test]
fn a_posix_setting_lands_while_posix_holds_data_and_an_extension_posix_folder_is_never_read() {
    let mut p = place();
    p.driver_dirs = vec![b"posix".to_vec()];
    let base = || {
        vec![
            (
                ".contexture/storage/config",
                text("driver: optional string default posix\n  Driver.\nmode: optional string default fast\n  Mode.\n"),
            ),
            (
                ".contexture/storage/drivers/posix/config",
                text("location: optional string\n  Where.\n"),
            ),
            (
                ".contexture/extensions/storage/drivers/posix/config",
                text("location: optional string\n  Where.\nother: optional string\n  Other.\n"),
            ),
        ]
    };
    let data = |extra: &[(&str, FileAnswer)]| {
        let mut all = base();
        all.extend(extra.iter().cloned());
        Data::with(files(&all))
    };
    // the built-in posix driver's own setting lands without the storage hook asking the
    // resolver, whatever the extension folder named posix declares
    let job = write(p.clone(), "storage", "location", Some("here"), true);
    let d = data(&[(".contexture/config", FileAnswer::Absent)]);
    let p1 = plan(&job, &d);
    assert_eq!(file_write(&p1).1, b"storage.location: here\n");
    // a key only the extension folder named posix declares is no key of the schema
    let job = write(p, "storage", "other", Some("x"), true);
    let d = data(&[(".contexture/config", FileAnswer::Absent)]);
    assert_eq!(
        refusal(&job, &d),
        ConfigKind::WriteUnknownKey {
            key: b"other".to_vec()
        }
    );
}

// SC-39 [store-r-0s40c, the-engine-r8]
#[test]
fn the_driver_schema_required_unset_refuses_and_a_driver_holding_nothing_lands() {
    let mut p = place();
    p.driver_dirs = vec![b"held".to_vec()];
    p.state_names = vec![b"storage-held.files".to_vec()];
    let base = || {
        let mut v = storage_files();
        v.extend(files(&[
            (
                ".contexture/extensions/storage/drivers/held/config",
                text("location: required string\n  Where.\n"),
            ),
            (
                ".contexture/extensions/.state/storage-held.files",
                text("package storage-held\nkind driver\ndriver held\n"),
            ),
            (".contexture/config", text("")),
        ]));
        v
    };
    // an unset of a required key of the driver's schema refuses before the hook
    let unset = write(p.clone(), "storage", "location", None, true);
    assert_eq!(
        refusal(&unset, &Data::with(base())),
        ConfigKind::WriteRequiredUnset {
            key: b"location".to_vec()
        }
    );
    // a set on a driver that holds nothing lands and writes the new configuration text
    let set = write(p, "storage", "location", Some("there"), true);
    let mut v = base();
    v.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    v.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(0, "{\"namespace\":\"unit\",\"keys\":[]}\n"),
    });
    let d = Data::with(v);
    let p1 = plan(&set, &d);
    assert_eq!(file_write(&p1).1, b"storage.location: there\n");
}

#[test]
fn the_writer_check_kinds_carry_their_code_and_fixed_config_label() {
    let kinds = [
        ConfigKind::WriteKeyEmpty { key: Vec::new() },
        ConfigKind::WriteKeyPlain {
            key: b"a\nb".to_vec(),
            fault: PlainFault::Newline,
        },
        ConfigKind::WriteKeyPlain {
            key: b"a\rb".to_vec(),
            fault: PlainFault::CarriageReturn,
        },
        ConfigKind::WriteKeyPlain {
            key: b"a\xffb".to_vec(),
            fault: PlainFault::NotUtf8,
        },
        ConfigKind::WriteKeyMalformed {
            key: b"a b".to_vec(),
        },
        ConfigKind::WriteValueEmpty {
            key: b"demo.name".to_vec(),
        },
        ConfigKind::WriteValuePlain {
            key: b"demo.name".to_vec(),
            fault: PlainFault::Newline,
        },
        ConfigKind::WriteValuePlain {
            key: b"demo.name".to_vec(),
            fault: PlainFault::NotUtf8,
        },
    ];
    for kind in kinds {
        assert_eq!(kind.code(), ERR_INVALID_ARGUMENT);
        assert!(kind.fixed_config_label(), "{kind:?}");
    }
}
