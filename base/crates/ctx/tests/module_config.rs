//! The module config verb: the '# config: owner' manifest line answered by the engine through
//! the native configuration owner, for a module with no code and a module that carries a
//! command, with its help table and sections, and the two manifest refusals. A module without
//! the line answers no config verb, and a declared config command without the line still runs.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("module-config")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    fs::create_dir_all(w.join(".contexture/tmp")).unwrap();
    let ctx = w.join(".contexture/ctx");
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &ctx).unwrap();
    fs::set_permissions(&ctx, fs::Permissions::from_mode(0o755)).unwrap();
    w
}

fn put(path: &Path, text: &str, mode: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn module(ws: &Path, name: &str, manifest: &str, files: &[(&str, &str, u32)]) -> PathBuf {
    let dir = ws.join(".contexture/modules").join(name);
    put(&dir.join("module"), manifest, 0o644);
    for (rel, text, mode) in files {
        put(&dir.join(rel), text, *mode);
    }
    dir
}

fn run(ws: &Path, args: &[&str]) -> Output {
    Command::new(ws.join(".contexture/ctx"))
        .args(args)
        .current_dir(ws)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_commandless_module_answers_every_config_verb_and_the_help_forms() {
    let ws = workspace("verbs");
    module(
        &ws,
        "knobs",
        "# config: owner\n# description:\n# A knobs module with no code.\n",
        &[("config", "mode: optional string one-of fast|slow default fast\n  Picks the mode.\nretries: optional integer min 1 max 9 default 3\n", 0o644)],
    );

    let top = run(&ws, &["help"]);
    assert_eq!(top.status.code(), Some(0), "{}", err(&top));
    assert!(
        !text(&top).contains("knobs"),
        "a config only module stays unlisted: {}",
        text(&top)
    );
    for args in [&["knobs"][..], &["knobs", "help"][..]] {
        let o = run(&ws, args);
        assert_eq!(o.status.code(), Some(1), "{args:?}: {}", text(&o));
        assert!(
            err(&o).contains("unknown command: knobs"),
            "{args:?}: {}",
            err(&o)
        );
    }

    let table = run(&ws, &["knobs", "config"]);
    assert_eq!(table.status.code(), Some(0), "{}", err(&table));
    for line in [
        "usage: ctx knobs config <subcommand> [args...]",
        "load [--json]         show effective configuration for knobs",
        "get <key>             read one configuration value for knobs",
        "set <key> <value>     validate and write one configuration value for knobs",
        "unset <key>           remove one configuration value for knobs",
        "schema [--json]       show configuration schema for knobs",
    ] {
        assert!(text(&table).contains(line), "{line}: {}", text(&table));
    }

    let load = run(&ws, &["knobs", "config", "load"]);
    assert_eq!(load.status.code(), Some(0));
    assert_eq!(
        text(&load),
        "knobs.mode: fast (default)\nknobs.retries: 3 (default)\n"
    );

    assert_eq!(
        text(&run(&ws, &["knobs", "config", "get", "mode"])),
        "fast\n"
    );
    let set = run(&ws, &["knobs", "config", "set", "mode", "slow"]);
    assert_eq!(set.status.code(), Some(0), "{}", err(&set));
    assert_eq!(text(&set), "");
    assert_eq!(
        text(&run(&ws, &["knobs", "config", "get", "mode"])),
        "slow\n"
    );
    assert_eq!(text(&run(&ws, &["config", "get", "knobs.mode"])), "slow\n");

    let bad = run(&ws, &["knobs", "config", "set", "retries", "10"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(err(&bad).contains("ERR_SCHEMA_VIOLATION"), "{}", err(&bad));
    assert_eq!(
        text(&run(&ws, &["knobs", "config", "get", "retries"])),
        "3\n"
    );
    let unset = run(&ws, &["knobs", "config", "unset", "retries"]);
    assert_eq!(unset.status.code(), Some(0), "{}", err(&unset));
    assert_eq!(text(&unset), "");
    assert_eq!(
        text(&run(&ws, &["knobs", "config", "get", "retries"])),
        "3\n"
    );

    let schema = run(&ws, &["knobs", "config", "schema"]);
    assert_eq!(schema.status.code(), Some(0));
    assert_eq!(
        text(&schema),
        "knobs:\n  mode: optional string one-of fast|slow default fast\n    Picks the mode.\n  retries: optional integer min 1 max 9 default 3\n"
    );
    let schema_json = run(&ws, &["knobs", "config", "schema", "--json"]);
    assert_eq!(schema_json.status.code(), Some(0));
    assert!(text(&schema_json).contains("\"namespace\":\"knobs\""));
    assert!(text(&schema_json).contains("\"full_key\":\"knobs.mode\""));
    assert!(text(&schema_json).contains("\"one_of\":[\"fast\",\"slow\"]"));

    let help = run(&ws, &["knobs", "help", "config"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(text(&help).starts_with("ctx knobs config: module configuration (load, get, set, unset, schema)\n\nusage: ctx knobs config <subcommand>"));
    assert!(text(&help).ends_with("detail: ctx knobs help config <subcommand>\n"));
    assert_eq!(text(&run(&ws, &["knobs", "config", "--help"])), text(&help));
    assert_eq!(text(&run(&ws, &["knobs", "config", "-h"])), text(&help));

    let section = run(&ws, &["knobs", "help", "config", "get"]);
    assert_eq!(section.status.code(), Some(0));
    assert_eq!(text(&section), "ctx knobs config get: read one configuration value\n\nusage: ctx knobs config get <key>\nread one configuration value for knobs using its local key name\n");
    assert_eq!(
        text(&run(&ws, &["knobs", "config", "get", "-h"])),
        text(&section)
    );

    let unknown = run(&ws, &["knobs", "config", "bogus"]);
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        err(&unknown).contains("unknown subcommand: bogus"),
        "{}",
        err(&unknown)
    );
    assert!(
        err(&unknown).contains("usage: ctx knobs config <subcommand>"),
        "{}",
        err(&unknown)
    );
}

#[test]
fn a_listed_module_lists_the_config_verb_and_keeps_its_own_commands() {
    let ws = workspace("listed");
    module(
        &ws,
        "tuner",
        "# summary: the tuner\n# command: tune ./bin/tune\n# config: owner\n",
        &[
            ("bin/tune", "#!/bin/sh\necho tuned\n", 0o755),
            ("help/tune", "summary: tune the module\n", 0o644),
            ("config", "level: optional integer default 2\n", 0o644),
        ],
    );
    let top = run(&ws, &["help"]);
    assert_eq!(top.status.code(), Some(0), "{}", err(&top));
    assert!(text(&top).contains("the tuner"));

    let table = run(&ws, &["tuner", "help"]);
    assert_eq!(table.status.code(), Some(0), "{}", err(&table));
    assert!(
        text(&table).contains("config     module configuration (load, get, set, unset, schema)"),
        "{}",
        text(&table)
    );
    assert_eq!(text(&run(&ws, &["tuner", "tune"])), "tuned\n");
    assert_eq!(text(&run(&ws, &["tuner", "config", "get", "level"])), "2\n");
    assert_eq!(
        run(&ws, &["tuner", "config", "set", "level", "5"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(text(&run(&ws, &["tuner", "config", "get", "level"])), "5\n");
}

#[test]
fn the_refusals_are_line_numbered_and_write_nothing() {
    let ws = workspace("refusals");
    module(
        &ws,
        "noschema",
        "# summary: no schema\n# command: hi ./bin/hi\n# config: owner\n",
        &[
            ("bin/hi", "#!/bin/sh\necho hi\n", 0o755),
            ("help/hi", "summary: hi\n", 0o644),
        ],
    );
    module(
        &ws,
        "cfgcmd",
        "# summary: own config\n# command: config ./bin/config\n# config: owner\n",
        &[
            ("bin/config", "#!/bin/sh\necho own\n", 0o755),
            ("help/config", "summary: own config\n", 0o644),
            ("config", "mode: optional string\n", 0o644),
        ],
    );
    let top = run(&ws, &["help"]);
    assert_eq!(top.status.code(), Some(0), "{}", err(&top));
    assert!(
        err(&top).contains("skipping module noschema: line 3: the config line needs a config schema file beside the manifest"),
        "{}",
        err(&top)
    );
    assert!(
        err(&top).contains("skipping module cfgcmd: line 3: a module declaring # config: owner cannot declare a config command"),
        "{}",
        err(&top)
    );
    for name in ["noschema", "cfgcmd"] {
        let o = run(&ws, &[name, "config"]);
        assert_eq!(o.status.code(), Some(1), "{name}: {}", text(&o));
        assert!(
            err(&o).contains(&format!("unknown command: {name}")),
            "{name}: {}",
            err(&o)
        );
    }
    assert!(
        !ws.join(".contexture/config").exists(),
        "a refused module writes no configuration"
    );
}

#[test]
fn a_module_without_the_line_answers_no_config_verb_and_a_declared_config_command_still_runs() {
    let ws = workspace("null");
    module(
        &ws,
        "plain",
        "# summary: the plain module\n# command: go ./bin/go\n",
        &[
            ("bin/go", "#!/bin/sh\necho gone\n", 0o755),
            ("help/go", "summary: go\n", 0o644),
        ],
    );
    module(
        &ws,
        "own",
        "# summary: the own module\n# command: config ./bin/config\n",
        &[
            ("bin/config", "#!/bin/sh\necho own config\n", 0o755),
            ("help/config", "summary: own config\n", 0o644),
        ],
    );
    let plain = run(&ws, &["plain", "config"]);
    assert_eq!(plain.status.code(), Some(1));
    assert!(
        err(&plain).contains("unknown verb: config"),
        "{}",
        err(&plain)
    );
    let own = run(&ws, &["own", "config"]);
    assert_eq!(own.status.code(), Some(0), "{}", err(&own));
    assert_eq!(text(&own), "own config\n");
}
