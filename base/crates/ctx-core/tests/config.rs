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

// SC-03 [the-engine-r-08d1g]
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

// SC-16 [the-engine-r-08d1g]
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
    assert_eq!(
        refusal(&job(".timeout"), &d),
        ConfigKind::GetMalformed {
            key: b".timeout".to_vec()
        }
    );
    assert_eq!(
        refusal(&job("search."), &d),
        ConfigKind::GetMalformed {
            key: b"search.".to_vec()
        }
    );
    assert_eq!(
        refusal(&job("catalog.other"), &d),
        ConfigKind::GetCatalogManaged
    );
    assert_eq!(
        got(&job("catalog.official"), &d),
        b"owner/repo/extensions@v1.2.3".to_vec()
    );
}

// SC-13 [the-engine-r-08d1g, the-engine-r21]
#[test]
fn a_malformed_quoted_value_on_get_is_the_config_fault() {
    let mut p = place();
    p.modules = vec![b"demo".to_vec()];
    let job = |p: &ConfigPlace, data: &Data| {
        let j = Job::ConfigGet(ConfigGet {
            caller: Caller::default(),
            place: p.clone(),
            key: b"demo.quoted".to_vec(),
        });
        refusal(&j, data)
    };
    let d = data(&[
        (".contexture/config", text("demo.quoted: \"open\n")),
        (
            ".contexture/modules/demo/config",
            text("quoted: optional string\n  Q.\n"),
        ),
    ]);
    match job(&p, &d) {
        ConfigKind::ConfigMalformedQuoted { key, line } => {
            assert_eq!(key, b"demo.quoted");
            assert_eq!(line, 1);
        }
        other => panic!("expected the quoted fault, got {other:?}"),
    }
    let bad_utf8 = data(&[
        (
            ".contexture/config",
            FileAnswer::Text(b"demo.quoted: a\xff\n".to_vec()),
        ),
        (
            ".contexture/modules/demo/config",
            text("quoted: optional string\n  Q.\n"),
        ),
    ]);
    assert!(matches!(job(&p, &bad_utf8), ConfigKind::ConfigNotUtf8));
    let unreadable = data(&[
        (".contexture/config", FileAnswer::Unreadable),
        (
            ".contexture/modules/demo/config",
            text("quoted: optional string\n  Q.\n"),
        ),
    ]);
    assert!(matches!(job(&p, &unreadable), ConfigKind::ConfigUnreadable));
}

// SC-04 [the-engine-r-08d1g, the-engine-r-m2xwe, modules-r-cwijk]
// SC-25 [modules-r-cwijk, the-engine-r-08d1g]
#[test]
fn a_schema_reads_the_alias_from_the_install_record() {
    let mut p = place();
    p.extension_modules = vec![b"memo2".to_vec()];
    p.state_names = vec![b"pkg.files".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p.clone(),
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
    // the install record reads alike in CRLF for the aliased module
    let d = data(&[
        (
            ".contexture/extensions/modules/memo2/config",
            text("limit: optional integer min 1 default 20\n  Max memos.\n"),
        ),
        (".contexture/modules/memo2/config", FileAnswer::Absent),
        (
            ".contexture/extensions/.state/pkg.files",
            text("module memo2 memo\r\npackage pkg-memo\r\n"),
        ),
    ]);
    let g = groups(&job, &d);
    assert_eq!(g[0].alias.as_deref(), Some(&b"memo"[..]));
    assert_eq!(g[0].pkg.as_deref(), Some(&b"pkg-memo"[..]));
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

// SC-12 [the-engine-r-08d1g, the-engine-r21]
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
    let bad_utf8_config = data(&[
        (
            ".contexture/config",
            FileAnswer::Text(b"a: \xff\n".to_vec()),
        ),
        (".contexture/modules/demo/config", FileAnswer::Absent),
    ]);
    assert!(matches!(
        refusal(&load, &bad_utf8_config),
        ConfigKind::ConfigNotUtf8
    ));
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

// SC-02 [the-engine-r2, the-engine-r-08d1g, modules-r-cwijk]
// SC-11 [the-engine-r2, modules-r6]
#[test]
fn the_reserved_table_handed_in_decides_a_unit_verbs_folders_namespace() {
    let mut p = place();
    p.modules = vec![b"get".to_vec(), b"help".to_vec(), b"refresh".to_vec()];
    let d = data(&[
        (
            ".contexture/modules/get/config",
            text("opt: optional string default x\n"),
        ),
        (
            ".contexture/modules/help/config",
            text("opt: optional string default x\n"),
        ),
        (
            ".contexture/modules/refresh/config",
            text("opt: optional string default x\n"),
        ),
    ]);
    let schema_of = |p: &ConfigPlace, ns: &str| {
        Job::ConfigSchema(ConfigSchema {
            caller: Caller::default(),
            place: p.clone(),
            ns: ns.as_bytes().to_vec(),
        })
    };
    // the binary's reserved set holds the unit module's verb and help: neither folder is a
    // namespace, as the reserved table derived from the binary hands them in
    for ns in ["get", "help", "refresh"] {
        assert!(matches!(
            refusal(&schema_of(&p, ns), &d),
            ConfigKind::UnknownNamespace { namespace } if namespace == ns.as_bytes()
        ));
    }
    // a planted script header reserving nothing (an empty handed list) reserves none of them:
    // every listed folder reads as a namespace
    p.reserved_names = Vec::new();
    for ns in ["get", "help", "refresh"] {
        let g = groups(&schema_of(&p, ns), &d);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].ns, ns.as_bytes());
        assert_eq!(g[0].keys[0].key, b"opt");
    }
    // and the table's own verb alone reserves its name: get is refused while help is a namespace
    p.reserved_names = names(&[b"get"]);
    assert!(matches!(
        refusal(&schema_of(&p, "get"), &d),
        ConfigKind::UnknownNamespace { namespace } if namespace == b"get"
    ));
    let g = groups(&schema_of(&p, "help"), &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].ns, b"help");
}

fn storage_schema_files() -> Vec<(&'static str, FileAnswer)> {
    vec![
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Driver.\nmode: optional string default fast\n  Mode.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
    ]
}

fn files_with(
    mut base: Vec<(&'static str, FileAnswer)>,
    more: Vec<(&'static str, FileAnswer)>,
) -> Vec<(&'static str, FileAnswer)> {
    base.extend(more);
    base
}

// SC-01 [the-engine-r-08d1g, the-engine-r19, modules-r-cwijk]
#[test]
fn a_driver_schema_key_colliding_with_core_storage_driver_refuses() {
    let mut p = place();
    p.driver_dirs = vec![b"held".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p.clone(),
        ns: b"storage".to_vec(),
    });
    // a module config named like the driver is not read as a driver: no collision, no location
    let d = data(&files_with(
        storage_schema_files(),
        vec![
            (
                ".contexture/modules/held/config",
                text("driver: optional string default elsewhere\n  Driver.\n"),
            ),
            (
                ".contexture/extensions/storage/drivers/held/config",
                FileAnswer::Absent,
            ),
        ],
    ));
    let g = groups(&job, &d);
    let keys: Vec<&[u8]> = g[0].keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(keys, vec![&b"driver"[..], b"mode"]);
    // the resolver's driver place holds a key colliding with the core storage.driver schema
    let d = data(&files_with(
        storage_schema_files(),
        vec![(
            ".contexture/extensions/storage/drivers/held/config",
            text("driver: optional string default held\n  Driver.\n"),
        )],
    ));
    assert_eq!(
        refusal(&job, &d),
        ConfigKind::DriverCollision {
            driver: b"held".to_vec(),
            key: b"driver".to_vec(),
        }
    );
}

#[test]
fn an_extension_driver_folder_named_posix_is_never_read() {
    let mut p = place();
    p.driver_dirs = vec![b"posix".to_vec()];
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: p,
        ns: b"storage".to_vec(),
    });
    let d = data(&[
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Driver.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/extensions/storage/drivers/posix/config",
            text("driver: optional string default elsewhere\n  Driver.\nlocation: optional string default here\n  Where.\n"),
        ),
    ]);
    let g = groups(&job, &d);
    let keys: Vec<&[u8]> = g[0].keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(keys, vec![&b"driver"[..]]);
}

// SC-09 [the-engine-r-08d1g, modules-r-cwijk]
#[test]
fn schema_discovery_reads_manifestless_workspace_and_extension_modules_and_shadows() {
    let mut p = place();
    p.modules = vec![
        b"ws".to_vec(),
        b"same".to_vec(),
        b"unit".to_vec(),
        b"refresh".to_vec(),
    ];
    p.extension_modules = vec![
        b"ext".to_vec(),
        b"same".to_vec(),
        b"unit".to_vec(),
        b"help".to_vec(),
    ];
    let d = data(&[
        (".contexture/storage/config", FileAnswer::Absent),
        ("base/.contexture/storage/config", FileAnswer::Absent),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/modules/ws/config",
            text("wskey: optional string default w\n  W.\n"),
        ),
        (
            ".contexture/modules/same/config",
            text("wk: optional string default w\n  W.\n"),
        ),
        (
            ".contexture/modules/unit/config",
            text("uk: optional string default u\n  U.\n"),
        ),
        (
            ".contexture/modules/refresh/config",
            text("rk: optional string default r\n  R.\n"),
        ),
        (
            ".contexture/extensions/modules/ext/config",
            text("extkey: optional string default e\n  E.\n"),
        ),
        (".contexture/modules/ext/config", FileAnswer::Absent),
        (
            ".contexture/extensions/modules/same/config",
            text("xk: optional string default x\n  X.\n"),
        ),
        (
            ".contexture/extensions/modules/unit/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/extensions/modules/help/config",
            text("sk: optional string default s\n  S.\n"),
        ),
    ]);
    let schema_of = |ns: &str| {
        Job::ConfigSchema(ConfigSchema {
            caller: Caller::default(),
            place: p.clone(),
            ns: ns.as_bytes().to_vec(),
        })
    };
    // a manifestless workspace module listed by discovery reads its config
    let g = groups(&schema_of("ws"), &d);
    assert_eq!(g[0].ns, b"ws");
    assert_eq!(g[0].keys[0].key, b"wskey");
    // an extension module reads its config beside the absent workspace one
    let g = groups(&schema_of("ext"), &d);
    assert_eq!(g[0].ns, b"ext");
    assert_eq!(g[0].keys[0].key, b"extkey");
    // the workspace copy shadows the extension copy, and a builtin workspace module reads its own
    let g = groups(&schema_of("same"), &d);
    assert_eq!(g[0].keys[0].key, b"wk");
    let g = groups(&schema_of("unit"), &d);
    assert_eq!(g[0].keys[0].key, b"uk");
    // a reserved static name and a reserved extension module name are never namespaces
    assert!(matches!(
        refusal(&schema_of("refresh"), &d),
        ConfigKind::UnknownNamespace { .. }
    ));
    assert!(matches!(
        refusal(&schema_of("help"), &d),
        ConfigKind::UnknownNamespace { .. }
    ));
    let all = groups(
        &Job::ConfigSchema(ConfigSchema {
            caller: Caller::default(),
            place: p,
            ns: Vec::new(),
        }),
        &d,
    );
    let names: Vec<&[u8]> = all.iter().map(|g| g.ns.as_slice()).collect();
    assert!(names.contains(&b"ws".as_slice()));
    assert!(names.contains(&b"same".as_slice()));
    assert!(names.contains(&b"ext".as_slice()));
    assert!(!names.contains(&b"refresh".as_slice()));
    assert!(!names.contains(&b"help".as_slice()));
    assert!(!all.iter().any(|g| g.keys.iter().any(|k| k.key == b"sk")));
    let same = all.iter().find(|g| g.ns == b"same").expect("same group");
    let same_keys: Vec<&[u8]> = same.keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(same_keys, vec![&b"wk"[..]]);
    // an extension module whose name is a builtin is skipped
    assert!(!all
        .iter()
        .any(|g| g.ns == b"ext" && g.keys.iter().any(|k| k.key == b"uk")));
}

// SC-10 [the-engine-r-08d1g, modules-r-cwijk]
#[test]
fn a_module_named_storage_never_becomes_a_configuration_namespace() {
    let mut p = place();
    p.modules = vec![b"storage".to_vec()];
    let d = data(&[
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Driver.\nmode: optional string default fast\n  Mode.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/modules/storage/config",
            text("modulekey: optional string default m\n  M.\n"),
        ),
    ]);
    let job = |ns: &str| {
        Job::ConfigSchema(ConfigSchema {
            caller: Caller::default(),
            place: p.clone(),
            ns: ns.as_bytes().to_vec(),
        })
    };
    let g = groups(&job("storage"), &d);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].ns, b"storage");
    let keys: Vec<&[u8]> = g[0].keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(keys, vec![&b"driver"[..], b"mode"]);
    // a whole discovery keeps storage as the core's own group and never reads the module config
    let all = groups(&job(""), &d);
    assert!(!all
        .iter()
        .any(|g| g.keys.iter().any(|k| k.key == b"modulekey")));
    let storage = all
        .iter()
        .find(|g| g.ns == b"storage")
        .expect("storage group");
    let storage_keys: Vec<&[u8]> = storage.keys.iter().map(|k| k.key.as_slice()).collect();
    assert_eq!(storage_keys, vec![&b"driver"[..], b"mode"]);
}

// SC-07 [the-engine-r-08d1g, the-engine-r25]
// SC-08 [the-engine-r-08d1g, the-engine-r25, the-engine-r-m2xwe]
#[test]
fn the_reader_grammar_takes_first_non_empty_exact_keys_and_crlf() {
    let job = load("", false);
    let d = data(&[
        (
            ".contexture/config",
            text("search.timeout: \"\"\r\nsearch.timeout : 25\r\nsearch.timeout: 99\r\nrecord.format = 1\r\nsearch.mode: \"exact\" # note\r\nsearch.timeout.extra: 1\r\ncatalog.official: \"owner/repo/extensions@v1.2.3\" # pin\r\n"),
        ),
        (".contexture/storage/config", FileAnswer::Absent),
        ("base/.contexture/storage/config", FileAnswer::Absent),
        (".contexture/storage/drivers/posix/config", FileAnswer::Absent),
        (".contexture/storage.conf", FileAnswer::Absent),
    ]);
    let (entries, warnings) = loaded(&job, &d);
    assert_eq!(
        warnings,
        vec![
            ConfigWarning::UndeclaredKey {
                key: b"search.mode".to_vec()
            },
            ConfigWarning::UndeclaredKey {
                key: b"search.timeout.extra".to_vec()
            },
        ]
    );
    let find = |key: &[u8]| {
        entries
            .iter()
            .find(|e| e.full_key == key)
            .expect("the entry")
    };
    let timeout = find(b"search.timeout");
    assert_eq!(timeout.value, b"25");
    assert_eq!(timeout.source, ConfigSource::Config);
    let format = find(b"record.format");
    assert_eq!(format.value, b"1");
    assert_eq!(format.source, ConfigSource::Config);
    let official = find(b"catalog.official");
    assert_eq!(official.value, b"owner/repo/extensions@v1.2.3");
    assert_eq!(official.source, ConfigSource::Config);
    // get reads the same first non-empty value of the key
    let get = Job::ConfigGet(ConfigGet {
        caller: Caller::default(),
        place: place(),
        key: b"search.timeout".to_vec(),
    });
    assert_eq!(got(&get, &d), b"25");
}

// SC-15 [the-engine-r-08d1g, modules-r-cwijk]
#[test]
fn a_load_and_get_read_an_aliased_module_and_storage_legacy_warnings() {
    let mut p = place();
    p.extension_modules = vec![b"memo2".to_vec()];
    p.state_names = vec![b"pkg.files".to_vec()];
    let module_files = || {
        vec![
            (
                ".contexture/extensions/modules/memo2/config",
                text("limit: optional integer min 1 default 20\n  Max memos.\nname: optional string\n  Name.\n"),
            ),
            (".contexture/modules/memo2/config", FileAnswer::Absent),
            (
                ".contexture/extensions/.state/pkg.files",
                text("module memo2 memo\npackage pkg-memo\n"),
            ),
        ]
    };
    let load_module = |config: Option<&str>| {
        let mut v = module_files();
        match config {
            Some(c) => v.push((".contexture/config", text(c))),
            None => v.push((".contexture/config", FileAnswer::Absent)),
        }
        let job = Job::ConfigLoad(ConfigLoad {
            caller: Caller::default(),
            place: p.clone(),
            module: b"memo2".to_vec(),
            owner: false,
        });
        let d = Data::with(
            v.into_iter()
                .map(|(path, answer)| Ask::File {
                    path: path.as_bytes().to_vec(),
                    answer,
                })
                .collect(),
        );
        match answer(&job, &d) {
            Answer::ConfigLoaded { entries, warnings } => (entries, warnings),
            other => panic!("expected the load's answer, got {other:?}"),
        }
    };
    let (entries, warnings) = load_module(Some("memo2.name: \"a b\"\nmemo2.limit: 7\n"));
    assert!(warnings.is_empty());
    let name = entries
        .iter()
        .find(|e| e.full_key == b"memo2.name")
        .expect("the name");
    assert_eq!(name.value, b"a b");
    assert_eq!(name.alias.as_deref(), Some(&b"memo"[..]));
    let limit = entries
        .iter()
        .find(|e| e.full_key == b"memo2.limit")
        .expect("the limit");
    assert_eq!(limit.value, b"7");
    let get = |key: &str, data: &Data| {
        let job = Job::ConfigGet(ConfigGet {
            caller: Caller::default(),
            place: p.clone(),
            key: key.as_bytes().to_vec(),
        });
        got(&job, data)
    };
    let mut v = module_files();
    v.push((
        ".contexture/config",
        text("memo2.name: \"a b\"\nmemo2.limit: 7\n"),
    ));
    let data_alias = Data::with(
        v.into_iter()
            .map(|(path, answer)| Ask::File {
                path: path.as_bytes().to_vec(),
                answer,
            })
            .collect(),
    );
    assert_eq!(get("memo2.name", &data_alias), b"a b");
    assert_eq!(get("memo2.limit", &data_alias), b"7");
    // a module without its configuration still answers its defaults
    let (entries, warnings) = load_module(None);
    assert!(warnings.is_empty());
    let limit = entries
        .iter()
        .find(|e| e.full_key == b"memo2.limit")
        .expect("the default");
    assert_eq!(limit.value, b"20");
    assert_eq!(limit.source, ConfigSource::Default);
    // --module=storage warns the legacy lines in order while it answers the storage schema
    let p = place();
    let job = Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place: p,
        module: b"storage".to_vec(),
        owner: false,
    });
    let d = data(&[
        (
            ".contexture/storage/config",
            text("driver: optional string default posix\n  Driver.\n"),
        ),
        (
            ".contexture/storage/drivers/posix/config",
            FileAnswer::Absent,
        ),
        (
            ".contexture/config",
            text("session.storage.driver: posix\n"),
        ),
        (".contexture/storage.conf", text("storage.driver: posix\n")),
    ]);
    let (entries, warnings) = loaded(&job, &d);
    assert_eq!(
        warnings,
        vec![
            ConfigWarning::LegacyStorage,
            ConfigWarning::LegacyKey {
                key: b"session.storage.driver".to_vec()
            },
        ]
    );
    let driver = entries
        .iter()
        .find(|e| e.full_key == b"storage.driver")
        .expect("driver");
    assert_eq!(driver.value, b"posix");
    assert_eq!(driver.source, ConfigSource::Default);
}
