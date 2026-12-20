//! The configuration family's read assembly (load, get, schema), its set and unset hand-in, the
//! owner config verb over one namespace, and the read only ctx config verb.

use ctx_core::config::{ConfigEntry, ConfigPlace, ConfigSchemaGroup, ConfigSource, ConfigWarning};
use ctx_core::contract::{Answer, RefusalKind};
use ctx_core::job::{Caller, ConfigGet, ConfigLoad, ConfigSchema, Job};
use ctx_storage::conf::{line, parse_val, records, Line};
use ctx_storage::flags;
use ctx_storage::sys::{is_dir, names, q};

use super::schema::{self, jq, schema_value};
use super::{emit, say, writer};
use crate::discovery::{builtin_names, Reserved};
use crate::fail::Fail;
use crate::inputs::{ConfigText, Inputs};
use crate::stream::Output;
use crate::unit_verbs::wire::{self, Ran};

/// One key's first non-empty value in the configuration text the edge read, the shared reader's
/// grammar over bytes; a malformed quoted value carries the line the file reader would name.
fn text_get(content: &[u8], key: &[u8]) -> Result<Option<Vec<u8>>, Vec<u8>> {
    for (i, raw) in records(content).into_iter().enumerate() {
        let Line::Entry(k, rest) = line(raw) else {
            continue;
        };
        if k != key {
            continue;
        }
        let Some(v) = parse_val(rest) else {
            let n = (i + 1).to_string();
            return Err(q(&[
                b"config: error: malformed quoted value for key '",
                k,
                b"' at line ",
                n.as_bytes(),
                b" (ERR_INVALID_ARGUMENT)",
            ]));
        };
        if !v.is_empty() {
            return Ok(Some(v));
        }
    }
    Ok(None)
}

/// [`text_get`] over the value's configuration text: an absent file answers no value, an
/// unreadable one its refusal line.
pub fn config_get(config: &ConfigText, key: &[u8]) -> Result<Option<Vec<u8>>, Vec<u8>> {
    match config {
        ConfigText::Absent => Ok(None),
        ConfigText::Unreadable(l) => Err(l.clone()),
        ConfigText::Text(b) => text_get(b, key),
    }
}

/// The configured storage driver over the texts the edge read, in the reader's precedence: the
/// drawer's configuration, then its legacy storage.conf, storage.driver before
/// session.storage.driver in each; none when neither names one, the caller's posix default.
pub fn driver_from(config: &ConfigText, legacy: &ConfigText) -> Option<Vec<u8>> {
    for text in [config, legacy] {
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Ok(Some(v)) = config_get(text, key) {
                return Some(v);
            }
        }
    }
    None
}

/// The drawer's folder as a path relative to the workspace root: the core asks every file by
/// that path and the loop reads it under the root.
fn drawer_rel(root: &[u8], drawer: &[u8]) -> Vec<u8> {
    let r = root.strip_suffix(b"/").unwrap_or(root);
    drawer
        .strip_prefix(r)
        .and_then(|rest| rest.strip_prefix(b"/"))
        .map_or_else(|| drawer.to_vec(), <[u8]>::to_vec)
}

/// The non-dot names one folder holds, as the edge reads them; the core filters them.
fn names_of(dir: &[u8]) -> Vec<Vec<u8>> {
    names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .collect()
}

/// The non-dot folder names one folder holds.
fn folders_of(dir: &[u8]) -> Vec<Vec<u8>> {
    names_of(dir)
        .into_iter()
        .filter(|n| is_dir(&q(&[dir, b"/", n])))
        .collect()
}

/// The configuration's place and the raw folder listings the configuration's jobs carry, with
/// the binary's own tables: its builtin module names and its reserved module names, which the
/// core filters the raw listing by instead of a list of its own.
fn place(inputs: &Inputs) -> ConfigPlace {
    let drawer = &inputs.drawer;
    ConfigPlace {
        drawer: drawer_rel(&inputs.root, drawer),
        official: super::official_catalog(),
        modules: folders_of(&q(&[drawer, b"/modules"])),
        extension_modules: folders_of(&q(&[drawer, b"/extensions/modules"])),
        driver_dirs: names_of(&q(&[drawer, b"/extensions/storage/drivers"])),
        state_names: names_of(&q(&[drawer, b"/extensions/.state"])),
        builtin_modules: builtin_names(),
        reserved_names: Reserved::load().names(),
    }
}

/// One configuration warning's line, in the reader's order; the fixed `config:` label for the
/// text reader's own warnings, the verb's label for the rest.
fn warning_line(lbl: &[u8], w: &ConfigWarning) -> Vec<u8> {
    let label: &[u8] = if w.fixed_config_label() {
        b"config"
    } else {
        lbl
    };
    match w {
        ConfigWarning::MalformedLine { line } => q(&[
            label,
            b": warning: ignoring malformed line ",
            line.to_string().as_bytes(),
            b" in the workspace configuration\n",
        ]),
        ConfigWarning::EmptyKey { line } => q(&[
            label,
            b": warning: ignoring empty key at line ",
            line.to_string().as_bytes(),
            b" in the workspace configuration\n",
        ]),
        ConfigWarning::MalformedQuotedValue { key, line } => q(&[
            label,
            b": warning: ignoring malformed quoted value for '",
            key,
            b"' at line ",
            line.to_string().as_bytes(),
            b"\n",
        ]),
        ConfigWarning::LegacyStorage => q(&[
            label,
            b": warning: legacy storage configuration is deprecated; move settings into the workspace configuration\n",
        ]),
        ConfigWarning::LegacyKey { key } => q(&[
            label,
            b": warning: legacy key '",
            key,
            b"' is deprecated; use 'storage.",
            key.get(16..).unwrap_or_default(),
            b"'\n",
        ]),
        ConfigWarning::UndeclaredKey { key } => q(&[
            label,
            b": warning: undeclared configuration key '",
            key,
            b"'\n",
        ]),
    }
}

/// A configuration refusal's lines: the warnings the refusal carries first, then the one renderer's
/// sentence under the verb's label (the fixed `config:` label for the configuration text's own
/// faults, and the schema scope in parentheses), then the exit code.
fn refused(lbl: &[u8], r: &ctx_core::contract::Refusal, sink: &mut Output) -> i32 {
    let kind = match &r.kind {
        RefusalKind::Config { kind } => Some(kind),
        _ => None,
    };
    if let Some(k) = kind {
        for w in k.warnings() {
            sink.err(&warning_line(lbl, w));
        }
    }
    let label: Vec<u8> = match kind {
        Some(k) if k.fixed_config_label() => b"config".to_vec(),
        Some(k) => match k.scope() {
            Some(scope) => q(&[lbl, b" (", scope, b")"]),
            None => lbl.to_vec(),
        },
        None => lbl.to_vec(),
    };
    let line = q(&[
        &label,
        b": error: ",
        &ctx_record::refusal::body(r),
        b" (",
        r.code.as_bytes(),
        b")\n",
    ]);
    sink.err(&line);
    match kind {
        // today's malformed quoted value ends with the code word of an argument fault but rc 2
        Some(ctx_core::config::ConfigKind::ConfigMalformedQuoted { .. }) => 2,
        _ => ctx_record::refusal::exit_class(r),
    }
}

/// One configuration job through the pure core and the shared loop. The read family takes no
/// turn, so no signal cleanup is armed: today's read forms arm none.
fn ran(inputs: &Inputs, job: &Job, lbl: &[u8], sink: &mut Output) -> Result<Answer, i32> {
    match wire::job_with(inputs, job, false) {
        Ran::Answered { answer, .. } => Ok(*answer),
        Ran::Refused(r) => Err(refused(lbl, &r, sink)),
        Ran::Failed { rc, err } => {
            sink.err(&err);
            Err(rc)
        }
    }
}

/// A set or unset through the pure core and the shared loop: the write's turn is the file's, so
/// the signal cleanup is armed for it; the loop's own writer lines print verbatim and the
/// dangling driver's notice follows a landed write, as today.
fn run_write(lbl: &[u8], inputs: &Inputs, job: &Job, sink: &mut Output) -> i32 {
    crate::signals::arm();
    let store = ctx_record::store::Store::open(&inputs.root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match ctx_loop::Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(job) {
        ctx_loop::Outcome::Answered { answer, .. } => match answer {
            Answer::ConfigWritten { dangling } => match dangling {
                Some(old) => say(
                    0,
                    &q(&[
                        b"notice: storage.driver named '",
                        &old,
                        b"', which resolves nothing, so it is unset and the record reads from ",
                        &super::effective_driver(&inputs.drawer),
                        b" again",
                    ]),
                    sink,
                ),
                None => 0,
            },
            _ => say(
                2,
                &q(&[
                    lbl,
                    b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
                ]),
                sink,
            ),
        },
        ctx_loop::Outcome::Refused(r) => refused(lbl, &r, sink),
        ctx_loop::Outcome::LandingRefused { refusal, .. } => refused(lbl, &refusal, sink),
        ctx_loop::Outcome::TurnFailed(f) => {
            sink.err(&f.stderr);
            f.rc
        }
        ctx_loop::Outcome::Unsupported(_) | ctx_loop::Outcome::Unanswered(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
            sink,
        ),
    }
}

/// ctx config load's answer: the effective entries, text or JSON, the warnings already out.
fn print_entries(entries: &[ConfigEntry], json: bool, sink: &mut Output) -> i32 {
    let mut out = Vec::new();
    let mut first = true;
    if json {
        out.extend_from_slice(b"{\"entries\":[");
    }
    for e in entries {
        if json {
            out.extend_from_slice(if first { b"{" } else { b",{" });
            out.extend_from_slice(&q(&[
                b"\"namespace\":",
                &jq(&e.ns),
                b",\"key\":",
                &jq(&e.key),
                b",\"full_key\":",
                &jq(&e.full_key),
            ]));
            if let Some(alias) = &e.alias {
                out.extend_from_slice(&q(&[b",\"alias_of\":", &jq(alias)]));
            }
            out.extend_from_slice(&q(&[
                b",\"value\":",
                &jq(&e.value),
                b",\"type\":",
                &jq(&e.typ),
                b",\"source\":",
                &jq(e.source.as_bytes()),
                b"}",
            ]));
        } else if e.source == ConfigSource::Default {
            out.extend_from_slice(&q(&[&e.full_key, b": ", &e.value, b" (default)\n"]));
        } else {
            out.extend_from_slice(&q(&[&e.full_key, b": ", &e.value, b"\n"]));
        }
        first = false;
    }
    if json {
        out.extend_from_slice(b"]}\n");
    }
    emit(&out, sink)
}

/// cfg_assembly_load: the effective value of every declared key of the module's namespace, or of
/// every namespace, the workspace configuration over the schema's default. The core decides and
/// the loop reads; this function makes today's warning order and bytes.
pub fn run_load(
    lbl: &[u8],
    inputs: &Inputs,
    module: &[u8],
    json: bool,
    owner: bool,
    sink: &mut Output,
) -> i32 {
    let job = Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place: place(inputs),
        module: module.to_vec(),
        owner,
    });
    match ran(inputs, &job, lbl, sink) {
        Ok(Answer::ConfigLoaded { entries, warnings }) => {
            for w in &warnings {
                sink.err(&warning_line(lbl, w));
            }
            print_entries(&entries, json, sink)
        }
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
            sink,
        ),
        Err(rc) => rc,
    }
}

fn local_key(k: &[u8]) -> bool {
    k.first().is_some_and(u8::is_ascii_lowercase)
        && k.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

fn print_get(lbl: &[u8], inputs: &Inputs, key: &[u8], sink: &mut Output) -> i32 {
    let job = Job::ConfigGet(ConfigGet {
        caller: Caller::default(),
        place: place(inputs),
        key: key.to_vec(),
    });
    match ran(inputs, &job, lbl, sink) {
        Ok(Answer::ConfigGot { value }) => emit(&q(&[&value, b"\n"]), sink),
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
            sink,
        ),
        Err(rc) => rc,
    }
}

/// cfg_assembly_schema: the declared schemas, by namespace in discovery order. The core decides
/// and the loop reads; this function makes today's text or JSON.
pub fn run_schema(lbl: &[u8], inputs: &Inputs, ns: &[u8], json: bool, sink: &mut Output) -> i32 {
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: place(inputs),
        ns: ns.to_vec(),
    });
    match ran(inputs, &job, lbl, sink) {
        Ok(Answer::ConfigSchemas { groups }) => print_groups(&groups, json, sink),
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
            sink,
        ),
        Err(rc) => rc,
    }
}

/// The schema groups' answer: text or one compact JSON object, as today's form made them.
fn print_groups(groups: &[ConfigSchemaGroup], json: bool, sink: &mut Output) -> i32 {
    let mut out = Vec::new();
    if json {
        out.extend_from_slice(b"{\"schemas\":[");
        for (i, g) in groups.iter().enumerate() {
            out.extend_from_slice(&q(&[
                if i > 0 { b"," } else { b"" },
                b"{\"namespace\":",
                &jq(&g.ns),
            ]));
            if let Some(alias) = &g.alias {
                out.extend_from_slice(&q(&[b",\"alias_of\":", &jq(alias)]));
            }
            if let Some(pkg) = &g.pkg {
                out.extend_from_slice(&q(&[b",\"extension\":", &jq(pkg)]));
            }
            out.extend_from_slice(b",\"keys\":[");
            for (j, k) in g.keys.iter().enumerate() {
                out.extend_from_slice(&q(&[
                    if j > 0 { b"," } else { b"" },
                    b"{\"key\":",
                    &jq(&k.key),
                    b",\"full_key\":",
                    &jq(&k.full_key),
                    b",\"presence\":",
                    &jq(&k.presence),
                    b",\"type\":",
                    &jq(&k.typ),
                ]));
                if let Some(one) = &k.one_of {
                    let vs: Vec<Vec<u8>> = one.split(|&c| c == b'|').map(jq).collect();
                    out.extend_from_slice(&q(&[b",\"one_of\":[", &vs.join(&b","[..]), b"]"]));
                }
                if let Some(min) = &k.min {
                    out.extend_from_slice(&q(&[b",\"min\":", min]));
                }
                if let Some(max) = &k.max {
                    out.extend_from_slice(&q(&[b",\"max\":", max]));
                }
                if let Some(d) = &k.default {
                    out.extend_from_slice(&q(&[b",\"default\":", &jq(d)]));
                }
                if !k.description.is_empty() {
                    out.extend_from_slice(&q(&[b",\"description\":", &jq(&k.description)]));
                }
                out.push(b'}');
            }
            out.extend_from_slice(b"]}");
        }
        out.extend_from_slice(b"]}\n");
        return emit(&out, sink);
    }
    for g in groups {
        match (&g.alias, &g.pkg) {
            (Some(alias), pkg) => out.extend_from_slice(&q(&[
                &g.ns,
                b" (alias of ",
                alias,
                b" from extension ",
                pkg.as_deref().unwrap_or_default(),
                b"):\n",
            ])),
            (None, _) => out.extend_from_slice(&q(&[&g.ns, b":\n"])),
        }
        for k in &g.keys {
            out.extend_from_slice(&q(&[b"  ", &k.key, b": ", &k.presence, b" ", &k.typ]));
            if let Some(one) = &k.one_of {
                out.extend_from_slice(&q(&[b" one-of ", one]));
            }
            if let Some(min) = &k.min {
                out.extend_from_slice(&q(&[b" min ", min]));
            }
            if let Some(max) = &k.max {
                out.extend_from_slice(&q(&[b" max ", max]));
            }
            if let Some(d) = &k.default {
                out.extend_from_slice(&q(&[b" default ", &schema_value(d)]));
            }
            out.push(b'\n');
            if !k.description.is_empty() {
                for l in k.description.split(|&c| c == b'\n') {
                    out.extend_from_slice(&q(&[b"    ", l, b"\n"]));
                }
            }
        }
    }
    emit(&out, sink)
}

fn owner_table(ns: &[u8], lbl: &[u8]) -> Vec<u8> {
    q(&[
        b"usage: ",
        lbl,
        b" <subcommand> [args...]\nsubcommands:\n",
        b"  load [--json]         show effective configuration for ",
        ns,
        b"\n",
        b"  get <key>             read one configuration value for ",
        ns,
        b"\n",
        b"  set <key> <value>     validate and write one configuration value for ",
        ns,
        b"\n",
        b"  unset <key>           remove one configuration value for ",
        ns,
        b"\n",
        b"  schema [--json]       show configuration schema for ",
        ns,
        b"\n",
    ])
}

fn owner_section(ns: &[u8], lbl: &[u8], sub: &[u8]) -> Option<Vec<u8>> {
    Some(match sub {
        b"load" => q(&[b"usage: ", lbl, b" load [--json]\nshow effective configuration entries for ", ns, b" (workspace configuration overrides schema defaults)\n"]),
        b"get" => q(&[b"usage: ", lbl, b" get <key>\nread one configuration value for ", ns, b" using its local key name\n"]),
        b"set" => q(&[b"usage: ", lbl, b" set <key> <value>\nvalidate and write one configuration value for ", ns, b" to the workspace configuration\n"]),
        b"unset" => q(&[b"usage: ", lbl, b" unset <key>\nremove one configuration value for ", ns, b" from the workspace configuration\n"]),
        b"schema" => q(&[b"usage: ", lbl, b" schema [--json]\nshow declared configuration schema keys, types, defaults, and descriptions for ", ns, b"\n"]),
        _ => return None,
    })
}

fn owner_help(ns: &[u8], lbl: &[u8], sub: &[u8], sink: &mut Output) -> i32 {
    if sub.is_empty() {
        return emit(&owner_table(ns, lbl), sink);
    }
    match owner_section(ns, lbl, sub) {
        Some(t) => emit(&t, sink),
        None => say(
            1,
            &q(&[
                lbl,
                b": error: unknown subcommand '",
                sub,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        ),
    }
}

/// The module config verb's table for ctx <module> help config: the owner's subcommands and
/// the help form that reads one section.
pub fn module_table(ns: &[u8], lbl: &[u8]) -> Vec<u8> {
    let mut t = b"\n".to_vec();
    t.extend_from_slice(&owner_table(ns, lbl));
    t.extend_from_slice(&q(&[b"\ndetail: ctx ", ns, b" help config <subcommand>\n"]));
    t
}

/// One module config subcommand's section: its header, a blank line, and the owner's section.
pub fn module_section(ns: &[u8], lbl: &[u8], sub: &[u8]) -> Option<Vec<u8>> {
    let summary: &[u8] = match sub {
        b"load" => b"show effective configuration",
        b"get" => b"read one configuration value",
        b"set" => b"validate and write one configuration value",
        b"unset" => b"remove one configuration value",
        b"schema" => b"show configuration schema",
        _ => return None,
    };
    let body = owner_section(ns, lbl, sub)?;
    let mut t = q(&[b"ctx ", ns, b" config ", sub, b": ", summary, b"\n\n"]);
    t.extend_from_slice(&body);
    Some(t)
}

/// The local key a get, set, or unset names: its refusal line when it is an option, names its
/// namespace, or breaks the key shape.
fn local(lbl: &[u8], k: &[u8]) -> Result<(), Fail> {
    let why: &[&[u8]] = if k.starts_with(b"-") {
        &[b"unknown option '", k, b"'"]
    } else if k.contains(&b'.') {
        &[b"use local key name without namespace prefix: '", k, b"'"]
    } else if !local_key(k) {
        &[b"malformed key '", k, b"'"]
    } else {
        return Ok(());
    };
    Err(Fail::line(
        1,
        q(&[lbl, b": error: ", &why.concat(), b" (ERR_INVALID_ARGUMENT)"]),
    ))
}

/// An argument refusal under the verb's label.
fn arg_refuse(lbl: &[u8], m: &[u8], sink: &mut Output) -> i32 {
    say(
        1,
        &q(&[lbl, b": error: ", m, b" (ERR_INVALID_ARGUMENT)"]),
        sink,
    )
}

/// `--help` or `-h`, the layer's one help form.
fn is_help(a: &[u8]) -> bool {
    matches!(
        flags::classify(a),
        flags::Kind::Flag {
            name: b"help",
            value: None
        } | flags::Kind::Short(b"-h")
    )
}

/// The --json flag alone, else the refusal of the first other argument.
fn json_only(lbl: &[u8], args: &[Vec<u8>], sink: &mut Output) -> Result<bool, i32> {
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => {
                return Err(say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown argument '",
                        s,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                ));
            }
            Ok(flags::Item::Word(w)) => {
                return Err(say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown argument '",
                        w,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                ));
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return Err(say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown argument '",
                        raw,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                ));
            }
        }
    }
    Ok(json)
}

/// config_owner_verb <ns> <label> <validator> [args...]: the owner config verb over local key
/// names; the validator storage hands the store config hook in, which the core decides before a
/// set or an unset writes. Every form decides in the core over the place the caller hands in.
pub fn owner_at(
    inputs: &Inputs,
    ns: &[u8],
    lbl: &[u8],
    validator: &[u8],
    args: &[Vec<u8>],
    sink: &mut Output,
) -> i32 {
    let Some((sub, rest)) = args.split_first() else {
        return owner_help(ns, lbl, b"", sink);
    };
    if is_help(sub) {
        if let Some(x) = rest.first() {
            return say(
                1,
                &q(&[
                    lbl,
                    b": error: unexpected argument '",
                    x,
                    b"' (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
        }
        return owner_help(ns, lbl, b"", sink);
    }
    if let [h] = rest {
        if is_help(h) {
            return owner_help(ns, lbl, sub, sink);
        }
    }
    match sub.as_slice() {
        b"load" => match json_only(lbl, rest, sink) {
            Ok(json) => run_load(lbl, inputs, ns, json, true, sink),
            Err(rc) => rc,
        },
        b"schema" => match json_only(lbl, rest, sink) {
            Ok(json) => run_schema(lbl, inputs, ns, json, sink),
            Err(rc) => rc,
        },
        b"get" => {
            let [k] = rest else {
                return arg_refuse(lbl, b"get takes one local key name", sink);
            };
            if let Err(f) = local(lbl, k) {
                return f.print(sink);
            }
            print_get(lbl, inputs, &q(&[ns, b".", k]), sink)
        }
        b"set" | b"unset" => {
            let unset = sub == b"unset";
            let (k, v): (&[u8], &[u8]) = match (unset, rest) {
                (false, [k, v]) => (k, v),
                (true, [k]) => (k, b""),
                (false, _) => return arg_refuse(lbl, b"set takes <key> and <value>", sink),
                (true, _) => return arg_refuse(lbl, b"unset takes one local key name", sink),
            };
            if let Err(f) = local(lbl, k) {
                return f.print(sink);
            }
            let job = Job::ConfigWrite(ctx_core::job::ConfigWrite {
                caller: Caller::default(),
                place: place(inputs),
                namespace: ns.to_vec(),
                key: k.to_vec(),
                value: if unset { None } else { Some(v.to_vec()) },
                hook: validator == b"storage",
            });
            run_write(lbl, inputs, &job, sink)
        }
        _ => say(
            1,
            &q(&[
                lbl,
                b": error: unknown subcommand '",
                sub,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        ),
    }
}

const CONFIG_HELP: &[u8] = b"ctx config: inspect effective workspace configuration and declared schemas (read only)

usage:
  ctx config load [--module=<ns>] [--json]  assemble effective workspace configuration; unset keys without defaults are omitted
  ctx config get <ns>.<key>                 read one effective configuration value by <namespace>.<key>
  ctx config schema [<ns>] [--json]         show declared configuration schemas across core and modules
  ctx config help [<sub-verb>]              show this summary or one sub-verb's detail

notes:
  ctx config is read only; change settings through their owning verbs:
  ctx store config, ctx search config, ctx run config, ctx extension, or ctx <module> config
";

fn verb_help(v: &[u8]) -> Option<&'static [u8]> {
    Some(match v {
        b"load" => b"usage: ctx config load [--module=<ns>] [--json]
assembles effective workspace configuration from declared schemas and the workspace configuration; unset keys without defaults are omitted and extension and catalog declarations are excluded
--module=<ns>: limit output to one configuration namespace
--json: emit one compact JSON object on stdout
exit codes: 0 assembled (warnings for undeclared or legacy keys print on stderr without failing); 1 bad flag, unknown namespace, or malformed schema; 2 unreadable configuration or schema
",
        b"get" => b"usage: ctx config get <namespace>.<key>
reads one effective configuration value from the workspace configuration or its schema default; extension declarations are managed by ctx extension list, and catalog declarations by ctx extension catalog list
exit codes: 0 value printed; 1 unknown namespace, unknown key, unset key without default, or package.*, extension.*, or another catalog.* query; 2 unreadable configuration
",
        b"schema" => b"usage: ctx config schema [<namespace>] [--json]
shows declared configuration schemas, types, bounds, defaults, and descriptions across core and discovered modules
--json: emit one compact JSON object on stdout
exit codes: 0 schemas printed; 1 bad flag, unknown namespace, or malformed schema; 2 unreadable schema
",
        b"help" => b"usage: ctx config help [<sub-verb>]
prints the ctx config command summary or detail for one sub-verb (load, get, schema, help)
exit codes: 0 help printed; 1 unknown sub-verb or extra argument
",
        _ => return None,
    })
}

fn ctx_err(m: &[u8], sink: &mut Output) -> i32 {
    say(1, &q(&[b"ctx: ", m]), sink)
}

/// ctx config: the read only verb over the drawer the edge handed in.
pub fn verb(inputs: &Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let first = args.first().map(Vec::as_slice).unwrap_or_default();
    if first.is_empty() || is_help(first) {
        if args.len() > 1 {
            return ctx_err(
                &q(&[
                    b"config: ",
                    first,
                    b" takes no argument; ctx config help <sub-verb> prints one sub-verb's detail",
                ]),
                sink,
            );
        }
        return emit(CONFIG_HELP, sink);
    }
    match first {
        b"help" => {
            return match &args[1..] {
                [] => emit(CONFIG_HELP, sink),
                [h] if is_help(h) => emit(verb_help(b"help").unwrap_or_default(), sink),
                [v] => match verb_help(v) {
                    Some(t) => emit(t, sink),
                    None => ctx_err(
                        &q(&[
                            b"config help: unknown sub-verb '",
                            v,
                            b"' (load, get, schema, or help)",
                        ]),
                        sink,
                    ),
                },
                _ => ctx_err(b"config help: takes at most one sub-verb name", sink),
            };
        }
        b"set" | b"unset" => {
            return ctx_err(
                &q(&[
                    b"config ",
                    first,
                    b": ctx config is read only; use the owning domain verb: ctx store config, ctx search config, ctx extension, or ctx <module> config",
                ]),
                sink,
            );
        }
        b"load" | b"get" | b"schema" => {}
        _ => {
            return ctx_err(
                &q(&[
                    b"config: unknown sub-verb: ",
                    first,
                    b" (ctx config load, ctx config get, ctx config schema, or ctx config help)",
                ]),
                sink,
            )
        }
    }
    let rest = &args[1..];
    if let [h] = rest {
        if is_help(h) {
            return emit(verb_help(first).unwrap_or_default(), sink);
        }
    }
    const LBL: &[u8] = b"ctx config";
    match first {
        b"load" => {
            let (mut module, mut json) = (Vec::new(), false);
            const FLAGS: &[flags::Flag] = &[flags::value(b"module"), flags::word(b"json")];
            let mut rd = flags::Reader::new(FLAGS, rest);
            while let Some(item) = rd.next_item() {
                match item {
                    Ok(flags::Item::Flag {
                        name: b"module",
                        value: Some(m),
                        ..
                    }) => {
                        if m.is_empty() {
                            return ctx_err(b"config load: --module= names no namespace", sink);
                        }
                        module = m.to_vec();
                    }
                    Ok(flags::Item::Flag {
                        name: b"json",
                        value: None,
                        ..
                    }) => json = true,
                    Ok(flags::Item::Short(s)) => {
                        return ctx_err(
                            &q(&[
                                b"config load: unknown option '",
                                s,
                                b"' (ctx config load [--module=<ns>] [--json])",
                            ]),
                            sink,
                        );
                    }
                    Ok(flags::Item::Word(w)) => {
                        return ctx_err(
                            &q(&[
                                b"config load: unexpected argument '",
                                w,
                                b"' (ctx config load [--module=<ns>] [--json])",
                            ]),
                            sink,
                        );
                    }
                    Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                        return ctx_err(
                            &q(&[
                                b"config load: unknown option '",
                                raw,
                                b"' (ctx config load [--module=<ns>] [--json])",
                            ]),
                            sink,
                        );
                    }
                }
            }
            run_load(LBL, inputs, &module, json, false, sink)
        }
        b"get" => match rest {
            [k] if k.starts_with(b"-") => ctx_err(
                &q(&[
                    b"config get: unknown option '",
                    k,
                    b"' (ctx config get <namespace>.<key>)",
                ]),
                sink,
            ),
            [k] => print_get(LBL, inputs, k, sink),
            _ => ctx_err(b"config get: usage: ctx config get <namespace>.<key>", sink),
        },
        _ => schema_args(LBL, inputs, rest, sink),
    }
}

/// cfg_assembly_schema's arguments: one namespace and --json.
fn schema_args(lbl: &[u8], inputs: &Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let (mut ns, mut json): (&[u8], bool) = (b"", false);
    const FLAGS: &[flags::Flag] = &[flags::word(b"json")];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(s)) => {
                return say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown option '",
                        s,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                );
            }
            Ok(flags::Item::Word(w)) => {
                if !ns.is_empty() {
                    return say(
                        1,
                        &q(&[
                            lbl,
                            b": error: unexpected argument '",
                            w,
                            b"' (ERR_INVALID_ARGUMENT)",
                        ]),
                        sink,
                    );
                }
                ns = w;
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown option '",
                        raw,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                );
            }
        }
    }
    run_schema(lbl, inputs, ns, json, sink)
}

/// The setting check's refusal, its line unprinted; none when the value passes.
///
/// # Errors
///
/// `Some` carries the refusal: a malformed value, an unreadable schema, an unknown key, or a
/// value that breaks its declared type and constraints.
pub fn setting_problem(file: &[u8], key: &[u8], val: &[u8], lbl: &[u8]) -> Option<Fail> {
    if let Err(f) = writer::plain(lbl, &q(&[b"the value of '", key, b"'"]), val) {
        return Some(f);
    }
    let keys = match schema::parse_file(file, lbl) {
        Ok(k) => k,
        Err(f) => return Some(f),
    };
    let Some(k) = keys.iter().find(|k| k.key == key) else {
        return Some(Fail::line(
            1,
            q(&[
                lbl,
                b": error: unknown configuration key '",
                key,
                b"' (ERR_SCHEMA_VIOLATION)",
            ]),
        ));
    };
    schema::check(k, val).map(|(why, code)| {
        Fail::line(
            1,
            q(&[
                lbl,
                b": error: key '",
                key,
                b"': ",
                &why,
                b" (",
                code.as_bytes(),
                b")",
            ]),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{config_get, driver_from};
    use crate::inputs::ConfigText;

    fn text(b: &[u8]) -> ConfigText {
        ConfigText::Text(b.to_vec())
    }

    #[test]
    fn a_value_read_from_the_edges_text_answers_the_same_twice() {
        // the first non-empty value wins, so an empty value is passed over and the later one lands
        let config = text(b"record.what:\nrecord.what: later\n");
        assert_eq!(
            config_get(&config, b"record.what"),
            Ok(Some(b"later".to_vec()))
        );
        assert_eq!(
            config_get(&config, b"record.what"),
            config_get(&config, b"record.what")
        );
        // a quoted value keeps its bytes, an absent key is no value
        let quoted = text(b"search.mode: \"quoted value\"\n");
        assert_eq!(
            config_get(&quoted, b"search.mode"),
            Ok(Some(b"quoted value".to_vec()))
        );
        assert_eq!(config_get(&quoted, b"search.other"), Ok(None));
        // an absent file is no value, an unreadable one its line
        assert_eq!(config_get(&ConfigText::Absent, b"search.mode"), Ok(None));
        let line = b"config: error: unreadable (ERR_STORAGE_READ)".to_vec();
        assert_eq!(
            config_get(&ConfigText::Unreadable(line.clone()), b"search.mode"),
            Err(line)
        );
    }

    #[test]
    fn a_malformed_quote_names_its_line_and_answers_the_same_twice() {
        let config = text(b"a.first: 1\nsearch.mode: \"open\n");
        let one = config_get(&config, b"search.mode");
        assert_eq!(one, config_get(&config, b"search.mode"));
        assert_eq!(
            one,
            Err(b"config: error: malformed quoted value for key 'search.mode' at line 2 (ERR_INVALID_ARGUMENT)".to_vec())
        );
    }

    #[test]
    fn the_driver_precedence_reads_the_configuration_before_the_legacy_file() {
        let config = text(b"storage.driver: alt\nsession.storage.driver: other\n");
        let legacy = text(b"storage.driver: posix\n");
        assert_eq!(driver_from(&config, &legacy), Some(b"alt".to_vec()));
        assert_eq!(driver_from(&config, &legacy), driver_from(&config, &legacy));
        // storage.driver before session.storage.driver inside one text
        assert_eq!(
            driver_from(
                &text(b"session.storage.driver: other\nstorage.driver: alt\n"),
                &ConfigText::Absent
            ),
            Some(b"alt".to_vec())
        );
        // the legacy file answers only when the configuration names no driver
        assert_eq!(
            driver_from(&text(b"other.key: 1\n"), &legacy),
            Some(b"posix".to_vec())
        );
        assert_eq!(
            driver_from(&ConfigText::Absent, &legacy),
            Some(b"posix".to_vec())
        );
        assert_eq!(driver_from(&ConfigText::Absent, &ConfigText::Absent), None);
    }
}
