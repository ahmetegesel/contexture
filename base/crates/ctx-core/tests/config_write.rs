//! The configuration's set and unset called with data: the whole new text the plan writes, the
//! key and value checks as kinds, the storage hook's resolver answers read in today's order, and
//! the dangling driver's answer. No storage and no process.

#![cfg(test)]

use ctx_core::config::schema::{line_value, ValueFault};
use ctx_core::config::{ConfigKind, ConfigPlace};
use ctx_core::contract::{
    Answer, Ask, Data, Decision, FileAnswer, Lacked, Landing, Plan, ResolverAnswer, TurnSet, Write,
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
}

#[test]
fn the_schema_and_the_writers_checks_are_kinds_with_their_values() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let demo_files = || {
        files(&[(
            ".contexture/modules/demo/config",
            text("port: optional integer min 1 max 10\n  Port.\nname: required string\n  Name.\n"),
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
}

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
    // a failed namespace listing
    let mut v6 = v.clone();
    v6.push(Ask::MoveState {
        answer: resolver(0, "free\n"),
    });
    v6.push(Ask::Declarations {
        answer: resolver(0, "unit\tposix\n"),
    });
    v6.push(Ask::DriverKeys {
        driver: b"held".to_vec(),
        namespace: b"unit".to_vec(),
        answer: resolver(2, ""),
    });
    assert!(matches!(
        refusal(&job2, &Data::with(v6)),
        ConfigKind::HookNamespaceFailed { namespace, driver }
            if namespace == b"unit" && driver == b"held"
    ));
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
}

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
