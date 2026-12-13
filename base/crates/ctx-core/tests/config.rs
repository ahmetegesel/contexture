//! The configuration family called with data: the builtin schemas' data, the configuration
//! text's warnings in their order, the effective entries and one key's value, the schema groups
//! with an alias, and the refusals as kinds with their values. No storage and no process.

#![cfg(test)]

use ctx_core::config::{
    ConfigEntry, ConfigKind, ConfigPlace, ConfigSchemaGroup, ConfigSource, ConfigWarning,
};
use ctx_core::contract::{Answer, Ask, Data, Decision, FileAnswer, Lacked, Landing};
use ctx_core::job::{Caller, ConfigGet, ConfigLoad, ConfigSchema, Job};

/// The binary's tables as its edge hands them in: its builtin module names and its reserved
/// module names (the static words and the unit module's verbs).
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

fn data(files: &[(&str, FileAnswer)]) -> Data {
    Data::with(
        files
            .iter()
            .map(|(p, a)| Ask::File {
                path: p.as_bytes().to_vec(),
                answer: a.clone(),
            })
            .collect(),
    )
}

fn text(b: &str) -> FileAnswer {
    FileAnswer::Text(b.as_bytes().to_vec())
}

fn load(module: &str, owner: bool) -> Job {
    Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place: place(),
        module: module.as_bytes().to_vec(),
        owner,
    })
}

fn schema(ns: &str) -> Job {
    Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: place(),
        ns: ns.as_bytes().to_vec(),
    })
}

fn answer(job: &Job, d: &Data) -> Answer {
    match job.decide(d) {
        Decision::Planned(_) => job
            .answer(d, &Default::default(), &Landing::all())
            .expect("an answer"),
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refusal(job: &Job, d: &Data) -> ConfigKind {
    match job.decide(d) {
        Decision::Refused(r) => match r.kind {
            ctx_core::contract::RefusalKind::Config { kind } => kind,
            other => panic!("expected a config kind, got {other:?}"),
        },
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn loaded(job: &Job, d: &Data) -> (Vec<ConfigEntry>, Vec<ConfigWarning>) {
    match answer(job, d) {
        Answer::ConfigLoaded { entries, warnings } => (entries, warnings),
        other => panic!("expected the load's answer, got {other:?}"),
    }
}

fn got(job: &Job, d: &Data) -> Vec<u8> {
    match answer(job, d) {
        Answer::ConfigGot { value } => value,
        other => panic!("expected the get's answer, got {other:?}"),
    }
}

fn groups(job: &Job, d: &Data) -> Vec<ConfigSchemaGroup> {
    match answer(job, d) {
        Answer::ConfigSchemas { groups } => groups,
        other => panic!("expected the schema's answer, got {other:?}"),
    }
}

#[test]
fn a_load_asks_for_the_configuration_it_lacks_and_answers_one_namespace() {
    let job = load("search", false);
    match job.decide(&Data::new()) {
        Decision::Lacked(Lacked::File { path }) => assert_eq!(path, b".contexture/config"),
        other => panic!("expected the configuration lack, got {other:?}"),
    }
    let d = data(&[(
        ".contexture/config",
        text("search.timeout: 25\nextension.x: y\nuninstalled.setting: v\n"),
    )]);
    let (entries, warnings) = loaded(&job, &d);
    assert!(warnings.is_empty());
    assert_eq!(
        entries,
        vec![ConfigEntry {
            ns: b"search".to_vec(),
            key: b"timeout".to_vec(),
            full_key: b"search.timeout".to_vec(),
            alias: None,
            value: b"25".to_vec(),
            typ: b"integer".to_vec(),
            source: ConfigSource::Config,
        }]
    );
}

#[test]
fn the_warnings_keep_the_readers_order_and_the_legacy_lines() {
    let job = load("", false);
    let d = data(&[
        (
            ".contexture/config",
            text("record.format: 1\nbad line\n: v\nsearch.timeout: \"open\nextension.x: y\nsession.storage.driver: posix\nuninstalled.setting: v\n"),
        ),
        (".contexture/storage.conf", text("storage.driver: posix\n")),
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Active storage backend driver name.\n"),
        ),
        (".contexture/storage/drivers/posix/config", FileAnswer::Absent),
    ]);
    let (entries, warnings) = loaded(&job, &d);
    assert_eq!(
        warnings,
        vec![
            ConfigWarning::MalformedLine { line: 2 },
            ConfigWarning::EmptyKey { line: 3 },
            ConfigWarning::MalformedQuotedValue {
                key: b"search.timeout".to_vec(),
                line: 4
            },
            ConfigWarning::LegacyStorage,
            ConfigWarning::LegacyKey {
                key: b"session.storage.driver".to_vec()
            },
            ConfigWarning::UndeclaredKey {
                key: b"uninstalled.setting".to_vec()
            },
        ]
    );
    let full: Vec<&[u8]> = entries.iter().map(|e| e.full_key.as_slice()).collect();
    assert_eq!(
        full,
        vec![
            &b"search.timeout"[..],
            b"record.format",
            b"storage.driver",
            b"catalog.official"
        ]
    );
    assert_eq!(entries[0].value, b"10");
    assert_eq!(entries[0].source, ConfigSource::Default);
    assert_eq!(entries[1].source, ConfigSource::Config);
    assert_eq!(entries[3].value, b"owner/repo/extensions@v1.2.3");
}

#[test]
fn a_package_line_refuses_after_the_text_warnings() {
    let job = load("", false);
    let d = data(&[
        (".contexture/config", text("bad line\npackage.old: x\n")),
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Active storage backend driver name.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
    ]);
    match refusal(&job, &d) {
        ConfigKind::LoadPackageRetired { key, warnings } => {
            assert_eq!(key, b"package.old");
            assert_eq!(warnings, vec![ConfigWarning::MalformedLine { line: 1 }]);
        }
        other => panic!("expected the package refusal, got {other:?}"),
    }
}

#[test]
fn one_key_reads_its_set_value_its_default_and_refuses_the_rest() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let job = |key: &str| {
        Job::ConfigGet(ConfigGet {
            caller: Caller::default(),
            place: p.clone(),
            key: key.as_bytes().to_vec(),
        })
    };
    let d = data(&[
        (".contexture/config", text("demo.port: 8080\ndemo.quoted: \"open\n")),
        (
            ".contexture/modules/demo/config",
            text("port: optional integer min 1 default 80\n  Port.\nname: optional string\n  Name.\nquoted: optional string\n  Q.\n"),
        ),
    ]);
    assert_eq!(got(&job("demo.port"), &d), b"8080");
    // the default answers when the configuration sets no value
    let d = data(&[
        (".contexture/config", text("")),
        (
            ".contexture/modules/demo/config",
            text("port: optional integer min 1 default 80\n  Port.\nname: optional string\n  Name.\n"),
        ),
    ]);
    assert_eq!(got(&job("demo.port"), &d), b"80".to_vec());
    // the unset key: name is declared with no default and the config sets no value
    assert_eq!(
        refusal(&job("demo.name"), &d),
        ConfigKind::GetUnset {
            key: b"demo.name".to_vec()
        }
    );
    assert_eq!(
        refusal(&job("demo.missing"), &d),
        ConfigKind::GetUnknownKey {
            key: b"demo.missing".to_vec()
        }
    );
    assert_eq!(
        refusal(&job("missing.key"), &d),
        ConfigKind::UnknownNamespace {
            namespace: b"missing".to_vec()
        }
    );
    assert!(matches!(
        refusal(&job("package.old"), &d),
        ConfigKind::GetPackageRetired
    ));
    assert!(matches!(
        refusal(&job("extension.x"), &d),
        ConfigKind::GetExtensionManaged
    ));
    assert!(matches!(
        refusal(&job("nodot"), &d),
        ConfigKind::GetNeedsDot { .. }
    ));
}

#[test]
fn a_malformed_quoted_value_on_get_is_the_config_fault() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let job = Job::ConfigGet(ConfigGet {
        caller: Caller::default(),
        place: p,
        key: b"demo.quoted".to_vec(),
    });
    let d = data(&[
        (".contexture/config", text("demo.quoted: \"open\n")),
        (
            ".contexture/modules/demo/config",
            text("quoted: optional string\n  Q.\n"),
        ),
    ]);
    match refusal(&job, &d) {
        ConfigKind::ConfigMalformedQuoted { key, line } => {
            assert_eq!(key, b"demo.quoted");
            assert_eq!(line, 1);
        }
        other => panic!("expected the quoted fault, got {other:?}"),
    }
}

#[test]
fn a_schema_reads_the_alias_from_the_install_record() {
    let mut p = place();
    p.extension_modules = vec![b"memo2".to_vec()];
    p.state_names = vec![b"pkg.files".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p,
        ns: b"memo2".to_vec(),
    });
    let d = data(&[
        (
            ".contexture/extensions/modules/memo2/config",
            text("limit: optional integer min 1 default 20\n  Max memos.\n"),
        ),
        (".contexture/modules/memo2/config", FileAnswer::Absent),
        (
            ".contexture/extensions/.state/pkg.files",
            text("module memo2 memo\npackage pkg-memo\n"),
        ),
    ]);
    let g = groups(&job, &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].ns, b"memo2");
    assert_eq!(g[0].alias.as_deref(), Some(&b"memo"[..]));
    assert_eq!(g[0].pkg.as_deref(), Some(&b"pkg-memo"[..]));
    assert_eq!(g[0].keys[0].key, b"limit");
    assert_eq!(g[0].keys[0].full_key, b"memo2.limit");
    assert_eq!(g[0].keys[0].default.as_deref(), Some(&b"20"[..]));
    assert_eq!(g[0].keys[0].description, b"Max memos.");
}

#[test]
fn the_installed_drivers_sort_by_their_leaf_config_key() {
    let mut p = place();
    p.driver_dirs = vec![b"a".to_vec(), b"a-b".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p,
        ns: b"storage".to_vec(),
    });
    // a-b/config sorts before a/config in the old glob, so a-b's keys come first
    let d = data(&[
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Active storage backend driver name.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/extensions/storage/drivers/a/config",
            text("k1: optional string default x\n  One.\n"),
        ),
        (
            ".contexture/extensions/storage/drivers/a-b/config",
            text("k2: optional string default y\n  Two.\n"),
        ),
    ]);
    let g = groups(&job, &d);
    let keys: Vec<&[u8]> = g[0].keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(keys, vec![&b"driver"[..], b"k2", b"k1"]);
    // the collision names the driver the leaf order meets second, as the old glob did
    let d = data(&[
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Active storage backend driver name.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/extensions/storage/drivers/a/config",
            text("location: optional string default here\n  Where.\n"),
        ),
        (
            ".contexture/extensions/storage/drivers/a-b/config",
            text("location: optional string default here\n  Where.\n"),
        ),
    ]);
    match refusal(&job, &d) {
        ConfigKind::DriverCollision { driver, key } => {
            assert_eq!(driver, b"a");
            assert_eq!(key, b"location");
        }
        other => panic!("expected the collision, got {other:?}"),
    }
}

#[test]
fn the_schema_and_the_configuration_faults_are_kinds_with_their_scope() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p.clone(),
        ns: b"demo".to_vec(),
    });
    let unreadable = data(&[(".contexture/modules/demo/config", FileAnswer::Unreadable)]);
    match refusal(&job, &unreadable) {
        ConfigKind::SchemaUnreadable { scope } => assert_eq!(scope.as_deref(), Some(&b"demo"[..])),
        other => panic!("expected the unreadable schema, got {other:?}"),
    }
    let nul = data(&[(
        ".contexture/modules/demo/config",
        FileAnswer::Text(b"limit: optional string\0\n".to_vec()),
    )]);
    assert!(matches!(
        refusal(&job, &nul),
        ConfigKind::SchemaNul { scope } if scope.as_deref() == Some(&b"demo"[..])
    ));
    let bad = data(&[(
        ".contexture/modules/demo/config",
        text("broken line without colon\n"),
    )]);
    match refusal(&job, &bad) {
        ConfigKind::Schema { scope, kind } => {
            assert_eq!(scope.as_deref(), Some(&b"demo"[..]));
            assert!(matches!(
                kind,
                ctx_core::config::schema::SchemaKind::ExpectedLine { line: 1 }
            ));
        }
        other => panic!("expected the schema fault, got {other:?}"),
    }
    let load = Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place: p,
        module: b"demo".to_vec(),
        owner: false,
    });
    let unreadable_config = data(&[
        (".contexture/config", FileAnswer::Unreadable),
        (".contexture/modules/demo/config", FileAnswer::Absent),
    ]);
    assert!(matches!(
        refusal(&load, &unreadable_config),
        ConfigKind::ConfigUnreadable
    ));
    let nul_config = data(&[
        (".contexture/config", FileAnswer::Text(b"a: b\0\n".to_vec())),
        (".contexture/modules/demo/config", FileAnswer::Absent),
    ]);
    assert!(matches!(refusal(&load, &nul_config), ConfigKind::ConfigNul));
}

#[test]
fn the_catalog_schema_carries_the_official_address_it_was_handed() {
    let job = schema("catalog");
    let d = data(&[]);
    let g = groups(&job, &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].keys[0].key, b"official");
    assert_eq!(
        g[0].keys[0].default.as_deref(),
        Some(&b"owner/repo/extensions@v1.2.3"[..])
    );
}

#[test]
fn a_unit_that_is_not_a_module_namespace_is_unknown() {
    let job = schema("unit");
    let d = data(&[]);
    // a builtin module folder with no config declares no keys: unit's own folder is absent here,
    // so the namespace is unknown, as today's discovery reads it
    assert!(matches!(
        refusal(&job, &d),
        ConfigKind::UnknownNamespace { namespace } if namespace == b"unit"
    ));
}

#[test]
fn the_builtin_table_handed_in_decides_an_extension_modules_collision() {
    let mut p = place();
    p.extension_modules = vec![b"unit".to_vec()];
    let at = ".contexture/extensions/modules/unit/config";
    let d = data(&[
        (".contexture/modules/unit/config", FileAnswer::Absent),
        (at, text("opt: optional string default x\n")),
    ]);
    // the binary's table holds unit: an extension folder of that name is no namespace
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p.clone(),
        ns: b"unit".to_vec(),
    });
    assert!(matches!(
        refusal(&job, &d),
        ConfigKind::UnknownNamespace { namespace } if namespace == b"unit"
    ));
    // the same folder is a namespace once the handed table does not name it
    p.builtin_modules = Vec::new();
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p,
        ns: b"unit".to_vec(),
    });
    let g = groups(&job, &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].ns, b"unit");
    assert_eq!(g[0].keys[0].key, b"opt");
}

#[test]
fn the_reserved_table_handed_in_decides_a_unit_verbs_folders_namespace() {
    let mut p = place();
    p.modules = vec![b"get".to_vec()];
    let at = ".contexture/modules/get/config";
    let d = data(&[(at, text("opt: optional string default x\n"))]);
    // the binary's reserved set holds the unit module's verb: the folder is no namespace
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p.clone(),
        ns: b"get".to_vec(),
    });
    assert!(matches!(
        refusal(&job, &d),
        ConfigKind::UnknownNamespace { namespace } if namespace == b"get"
    ));
    // and it is one once the handed set does not name it
    p.reserved_names = Vec::new();
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p,
        ns: b"get".to_vec(),
    });
    let g = groups(&job, &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].ns, b"get");
    assert_eq!(g[0].keys[0].key, b"opt");
}
