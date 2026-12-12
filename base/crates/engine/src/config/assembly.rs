//! Schema discovery (the core search and storage schemas, the drivers' and the modules'), the
//! assembly of the effective configuration (load, get, schema), the owner config verb over one
//! namespace, and the read only ctx config verb.

use std::collections::HashSet;
use std::io::Write;

use ctx_core::config::{ConfigEntry, ConfigPlace, ConfigSchemaGroup, ConfigSource, ConfigWarning};
use ctx_core::contract::{Answer, RefusalKind};
use ctx_core::job::{Caller, ConfigGet, ConfigLoad, ConfigSchema, Job};
use ctx_storage::conf::{line, parse_val, records, Line};
use ctx_storage::datafile::awk_fields;
use ctx_storage::flags;
use ctx_storage::sys::{glob_names, is_dir, is_file, names, path_of, q, readable};

use super::schema::{self, jq, schema_value, Key};
use super::{emit, root_dir, say, state_files, writer};
use crate::discovery::{is_builtin, name_ok, space, Reserved};
use crate::fail::Fail;
use crate::inputs::{ConfigText, Inputs};
use crate::unit_verbs::wire::{self, Ran};

/// One declared key of one namespace, with the alias the namespace's module was installed under.
#[expect(
    dead_code,
    reason = "the read verbs answer from the core; the set and unset lane parses these rows for their keys until it moves"
)]
pub struct Row {
    pub ns: Vec<u8>,
    pub k: Key,
    pub alias: Vec<u8>,
    pub pkg: Vec<u8>,
}

fn rows(ns: &[u8], keys: Vec<Key>, alias: &(Vec<u8>, Vec<u8>)) -> Vec<Row> {
    keys.into_iter()
        .map(|k| Row {
            ns: ns.to_vec(),
            k,
            alias: alias.0.clone(),
            pkg: alias.1.clone(),
        })
        .collect()
}

/// The configuration namespaces a module may not take: the engine's reserved module names, and
/// storage, the storage core's own namespace.
fn reserved_ns(r: &Reserved, name: &[u8]) -> bool {
    r.has(name) || name == b"storage"
}

fn dir_name_ok(name: &[u8]) -> bool {
    name.first() != Some(&b'.') && !name.iter().any(|&c| space(c)) && name_ok(name)
}

/// The folders a glob `<dir>/*/` lists, in byte order.
fn folders(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && is_dir(&q(&[dir, b"/", n])))
        .collect();
    v.sort();
    v
}

/// cfg_module_dir_valid: a workspace or extension module folder (a manifestless one included)
/// whose name may be a configuration namespace.
fn module_dir_valid(ctx: &[u8], r: &Reserved, name: &[u8]) -> bool {
    if !dir_name_ok(name) {
        return false;
    }
    if is_dir(&q(&[ctx, b"/modules/", name])) {
        return !reserved_ns(r, name) || is_builtin(name);
    }
    is_dir(&q(&[ctx, b"/extensions/modules/", name])) && !is_builtin(name) && !reserved_ns(r, name)
}

/// cfg_discover_module_configs: each module's config schema by namespace, a workspace module
/// shadowing an extension module of its name even with no config of its own; the flag marks an
/// extension module's.
fn module_configs(ctx: &[u8], r: &Reserved) -> Vec<(Vec<u8>, Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut ws: HashSet<Vec<u8>> = HashSet::new();
    let wsd = q(&[ctx, b"/modules"]);
    for n in folders(&wsd) {
        if !dir_name_ok(&n) || (reserved_ns(r, &n) && !is_builtin(&n)) {
            continue;
        }
        let f = q(&[&wsd, b"/", &n, b"/config"]);
        if is_file(&f) {
            out.push((n.clone(), f, false));
        }
        ws.insert(n);
    }
    let exd = q(&[ctx, b"/extensions/modules"]);
    for n in folders(&exd) {
        if !dir_name_ok(&n) || ws.contains(&n) || is_builtin(&n) || reserved_ns(r, &n) {
            continue;
        }
        let f = q(&[&exd, b"/", &n, b"/config"]);
        if is_file(&f) {
            out.push((n, f, true));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// cfg_alias_of: the original name and the package of an extension module installed under
/// another name, from the first install record naming it; empty when none does.
fn alias_of(ctx: &[u8], name: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let dir = q(&[ctx, b"/extensions/.state"]);
    for f in state_files(&dir) {
        if !readable(&f) {
            continue;
        }
        let b = std::fs::read(path_of(&f)).unwrap_or_default();
        let lines = super::record_lines(&b);
        let orig = lines.iter().find_map(|l| match awk_fields(l).as_slice() {
            [b"module", n, o] if *n == name && *o != name => Some(o.to_vec()),
            _ => None,
        });
        let Some(orig) = orig else { continue };
        let pkg = lines.iter().find_map(|l| {
            let w = awk_fields(l);
            (w.first() == Some(&&b"package"[..]))
                .then(|| w.get(1).map(|p| p.to_vec()).unwrap_or_default())
        });
        let pkg = match pkg {
            Some(p) if !p.is_empty() => p,
            _ => {
                let base = f.rsplit(|&c| c == b'/').next().unwrap_or_default();
                base.strip_suffix(b".files").unwrap_or(base).to_vec()
            }
        };
        return (orig, pkg);
    }
    (Vec::new(), Vec::new())
}

/// cfg_storage_schema_rows: the storage core's schema, then the posix driver's and each
/// installed driver package's at the extension root, a key colliding with one before refused.
fn storage_keys(ctx: &[u8], lbl: &[u8]) -> Result<Vec<Key>, Fail> {
    let root = root_dir(ctx);
    let core = [
        q(&[ctx, b"/storage/config"]),
        q(&[&root, b"/base/.contexture/storage/config"]),
    ]
    .into_iter()
    .find(|f| is_file(f));
    let mut keys = match core {
        Some(f) => schema::parse_file(&f, lbl)?,
        None => Vec::new(),
    };
    let ext = q(&[ctx, b"/extensions/storage/drivers"]);
    let mut files = vec![(
        b"posix".to_vec(),
        q(&[ctx, b"/storage/drivers/posix/config"]),
    )];
    files.extend(
        glob_names(&ext, b"config")
            .into_iter()
            .filter(|d| d != b"posix")
            .map(|d| {
                let f = q(&[&ext, b"/", &d, b"/config"]);
                (d, f)
            }),
    );
    let mut seen: Vec<Vec<u8>> = Vec::new();
    for (drv, f) in files {
        if !is_file(&f) || seen.contains(&drv) {
            continue;
        }
        seen.push(drv.clone());
        for k in schema::parse_file(&f, &q(&[lbl, b" (", &drv, b")"]))? {
            if keys.iter().any(|x| x.key == k.key) {
                return Err(Fail::line(
                    1,
                    q(&[
                        lbl,
                        b": error: driver '",
                        &drv,
                        b"' config key 'storage.",
                        &k.key,
                        b"' collides with an existing storage key (ERR_INVALID_ARGUMENT)",
                    ]),
                ));
            }
            keys.push(k);
        }
    }
    Ok(keys)
}

/// cfg_discover_schemas: every declared key of the namespace, or of all of them when ns is
/// empty (search, storage, then the modules by name).
///
/// # Errors
///
/// The refusal line and its exit code: an unknown namespace, an unreadable schema, or a driver
/// key colliding with one already declared.
pub fn discover(ctx: &[u8], ns: &[u8], lbl: &[u8]) -> Result<Vec<Row>, Fail> {
    let none = (Vec::new(), Vec::new());
    let search = || {
        schema::parse_text(&builtin_text(b"search"), &q(&[lbl, b" (search)"]))
            .map(|k| rows(b"search", k, &none))
    };
    let run = || {
        schema::parse_text(&builtin_text(b"run"), &q(&[lbl, b" (run)"]))
            .map(|k| rows(b"run", k, &none))
    };
    let record = || {
        schema::parse_text(&builtin_text(b"record"), &q(&[lbl, b" (record)"]))
            .map(|k| rows(b"record", k, &none))
    };
    let catalog = || {
        schema::parse_text(&builtin_text(b"catalog"), &q(&[lbl, b" (catalog)"]))
            .map(|k| rows(b"catalog", k, &none))
    };
    match ns {
        b"" => {}
        b"search" => return search(),
        b"run" => return run(),
        b"record" => return record(),
        b"storage" => return storage_keys(ctx, lbl).map(|k| rows(b"storage", k, &none)),
        b"catalog" => return catalog(),
        _ => {
            let r = Reserved::load();
            if !module_dir_valid(ctx, &r, ns) {
                return Err(Fail::line(
                    1,
                    q(&[
                        lbl,
                        b": error: unknown configuration namespace '",
                        ns,
                        b"' (ERR_ENTITY_NOT_FOUND)",
                    ]),
                ));
            }
            let ws = q(&[ctx, b"/modules/", ns]);
            let ex = q(&[ctx, b"/extensions/modules/", ns, b"/config"]);
            let (f, alias) = if is_file(&q(&[&ws, b"/config"])) {
                (q(&[&ws, b"/config"]), none.clone())
            } else if !is_dir(&ws) && is_file(&ex) {
                (ex, alias_of(ctx, ns))
            } else {
                return Ok(Vec::new());
            };
            return schema::parse_file(&f, &q(&[lbl, b" (", ns, b")"]))
                .map(|k| rows(ns, k, &alias));
        }
    }
    let mut all = search()?;
    all.extend(run()?);
    all.extend(record()?);
    all.extend(rows(b"storage", storage_keys(ctx, lbl)?, &none));
    all.extend(catalog()?);
    let r = Reserved::load();
    for (m, f, ext) in module_configs(ctx, &r) {
        let alias = if ext { alias_of(ctx, &m) } else { none.clone() };
        let keys = schema::parse_file(&f, &q(&[lbl, b" (", &m, b")"]))?;
        all.extend(rows(&m, keys, &alias));
    }
    Ok(all)
}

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

/// The configuration's place and the raw folder listings the configuration's jobs carry.
fn place(inputs: &Inputs) -> ConfigPlace {
    let drawer = &inputs.drawer;
    ConfigPlace {
        drawer: drawer_rel(&inputs.root, drawer),
        official: super::official_catalog(),
        modules: folders_of(&q(&[drawer, b"/modules"])),
        extension_modules: folders_of(&q(&[drawer, b"/extensions/modules"])),
        driver_dirs: names_of(&q(&[drawer, b"/extensions/storage/drivers"])),
        state_names: names_of(&q(&[drawer, b"/extensions/.state"])),
    }
}

/// The builtin schema text the core carries, as the set and unset path's discovery parses it.
fn builtin_text(ns: &[u8]) -> Vec<u8> {
    ctx_core::config::schema::builtin(ns, &super::official_catalog()).unwrap_or_default()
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
fn refused(lbl: &[u8], r: &ctx_core::contract::Refusal) -> i32 {
    let kind = match &r.kind {
        RefusalKind::Config { kind } => Some(kind),
        _ => None,
    };
    if let Some(k) = kind {
        for w in k.warnings() {
            let _ = std::io::stderr().write_all(&warning_line(lbl, w));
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
    let _ = std::io::stderr().write_all(&line);
    match kind {
        // today's malformed quoted value ends with the code word of an argument fault but rc 2
        Some(ctx_core::config::ConfigKind::ConfigMalformedQuoted { .. }) => 2,
        _ => ctx_record::refusal::exit_class(r),
    }
}

/// One configuration job through the pure core and the shared loop. The read family takes no
/// turn, so no signal cleanup is armed: today's read forms arm none.
fn ran(inputs: &Inputs, job: &Job, lbl: &[u8]) -> Result<Answer, i32> {
    match wire::job_with(inputs, job, false) {
        Ran::Answered { answer, .. } => Ok(*answer),
        Ran::Refused(r) => Err(refused(lbl, &r)),
        Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            Err(rc)
        }
    }
}

/// ctx config load's answer: the effective entries, text or JSON, the warnings already out.
fn print_entries(entries: &[ConfigEntry], json: bool) -> i32 {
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
    emit(&out)
}

/// cfg_assembly_load: the effective value of every declared key of the module's namespace, or of
/// every namespace, the workspace configuration over the schema's default. The core decides and
/// the loop reads; this function makes today's warning order and bytes.
pub fn run_load(lbl: &[u8], inputs: &Inputs, module: &[u8], json: bool, owner: bool) -> i32 {
    let job = Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place: place(inputs),
        module: module.to_vec(),
        owner,
    });
    match ran(inputs, &job, lbl) {
        Ok(Answer::ConfigLoaded { entries, warnings }) => {
            for w in &warnings {
                let _ = std::io::stderr().write_all(&warning_line(lbl, w));
            }
            print_entries(&entries, json)
        }
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
        ),
        Err(rc) => rc,
    }
}

fn local_key(k: &[u8]) -> bool {
    k.first().is_some_and(u8::is_ascii_lowercase)
        && k.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// cfg_assembly_get: one key's effective value, or the refusal line and its exit code.
fn get(lbl: &[u8], ctx: &[u8], text: &ConfigText, key: &[u8]) -> Result<Vec<u8>, Fail> {
    if key.starts_with(b"package.") {
        return Err(Fail::line(1, q(&[lbl, b": error: 'package.' is retired by the extension rename; run 'ctx migrate' to rewrite package.<name> lines as extension.<name> (ERR_INVALID_ARGUMENT)"])));
    }
    if key.starts_with(b"extension.") {
        return Err(Fail::line(1, q(&[lbl, b": error: extension declarations are managed by 'ctx extension list' (ERR_INVALID_ARGUMENT)"])));
    }
    if key.starts_with(b"catalog.") && key != b"catalog.official" {
        return Err(Fail::line(1, q(&[lbl, b": error: catalog declarations are managed by 'ctx extension catalog list' (ERR_INVALID_ARGUMENT)"])));
    }
    let Some(dot) = key.iter().rposition(|&c| c == b'.') else {
        return Err(Fail::line(
            1,
            q(&[
                lbl,
                b": error: expected <namespace>.<key>, got '",
                key,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
        ));
    };
    let (ns, k) = (&key[..dot], &key[dot + 1..]);
    if ns.is_empty() || !local_key(k) {
        return Err(Fail::line(
            1,
            q(&[
                lbl,
                b": error: malformed configuration key '",
                key,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
        ));
    }
    let rows = discover(ctx, ns, lbl)?;
    let Some(row) = rows.into_iter().find(|r| r.k.key == k) else {
        return Err(Fail::line(
            1,
            q(&[
                lbl,
                b": error: unknown configuration key '",
                key,
                b"' (ERR_SCHEMA_VIOLATION)",
            ]),
        ));
    };
    match config_get(text, key) {
        Ok(Some(v)) => Ok(v),
        Err(l) => Err(Fail::line(2, l)),
        Ok(None) => row.k.default.ok_or_else(|| {
            Fail::line(
                1,
                q(&[
                    lbl,
                    b": error: configuration key '",
                    key,
                    b"' is not set (ERR_ENTITY_NOT_FOUND)",
                ]),
            )
        }),
    }
}

/// The effective value of a key, silently, as the store config hook reads the one in force: the
/// configuration text the command's edge handed in, so the hook gathers nothing a second time.
pub fn get_value(ctx: &[u8], text: &ConfigText, key: &[u8]) -> Option<Vec<u8>> {
    get(b"ctx store config", ctx, text, key).ok()
}

fn print_get(lbl: &[u8], inputs: &Inputs, key: &[u8]) -> i32 {
    let job = Job::ConfigGet(ConfigGet {
        caller: Caller::default(),
        place: place(inputs),
        key: key.to_vec(),
    });
    match ran(inputs, &job, lbl) {
        Ok(Answer::ConfigGot { value }) => emit(&q(&[&value, b"\n"])),
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
        ),
        Err(rc) => rc,
    }
}

/// cfg_assembly_schema: the declared schemas, by namespace in discovery order. The core decides
/// and the loop reads; this function makes today's text or JSON.
pub fn run_schema(lbl: &[u8], inputs: &Inputs, ns: &[u8], json: bool) -> i32 {
    let job = Job::ConfigSchema(ConfigSchema {
        caller: Caller::default(),
        place: place(inputs),
        ns: ns.to_vec(),
    });
    match ran(inputs, &job, lbl) {
        Ok(Answer::ConfigSchemas { groups }) => print_groups(&groups, json),
        Ok(_) => say(
            2,
            &q(&[
                lbl,
                b": error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)",
            ]),
        ),
        Err(rc) => rc,
    }
}

/// The schema groups' answer: text or one compact JSON object, as today's form made them.
fn print_groups(groups: &[ConfigSchemaGroup], json: bool) -> i32 {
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
        return emit(&out);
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
    emit(&out)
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

fn owner_help(ns: &[u8], lbl: &[u8], sub: &[u8]) -> i32 {
    if sub.is_empty() {
        return emit(&owner_table(ns, lbl));
    }
    match owner_section(ns, lbl, sub) {
        Some(t) => emit(&t),
        None => say(
            1,
            &q(&[
                lbl,
                b": error: unknown subcommand '",
                sub,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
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
fn json_only(lbl: &[u8], args: &[Vec<u8>]) -> Result<bool, i32> {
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
                ));
            }
        }
    }
    Ok(json)
}

/// config_owner_verb <ns> <label> <validator> [args...]: the owner config verb over local key
/// names; the validator storage runs the store config hook before a set or an unset writes. The
/// read forms decide in the core over the place the caller hands in; the writer stays here.
pub fn owner_at(inputs: &Inputs, ns: &[u8], lbl: &[u8], validator: &[u8], args: &[Vec<u8>]) -> i32 {
    let Some((sub, rest)) = args.split_first() else {
        return owner_help(ns, lbl, b"");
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
            );
        }
        return owner_help(ns, lbl, b"");
    }
    if let [h] = rest {
        if is_help(h) {
            return owner_help(ns, lbl, sub);
        }
    }
    let ctx = inputs.drawer.clone();
    let refuse = |m: &[u8]| say(1, &q(&[lbl, b": error: ", m, b" (ERR_INVALID_ARGUMENT)"]));
    match sub.as_slice() {
        b"load" => match json_only(lbl, rest) {
            Ok(json) => run_load(lbl, inputs, ns, json, true),
            Err(rc) => rc,
        },
        b"schema" => match json_only(lbl, rest) {
            Ok(json) => run_schema(lbl, inputs, ns, json),
            Err(rc) => rc,
        },
        b"get" => {
            let [k] = rest else {
                return refuse(b"get takes one local key name");
            };
            if let Err(f) = local(lbl, k) {
                return f.print();
            }
            print_get(lbl, inputs, &q(&[ns, b".", k]))
        }
        b"set" | b"unset" => {
            let unset = sub == b"unset";
            let (k, v): (&[u8], &[u8]) = match (unset, rest) {
                (false, [k, v]) => (k, v),
                (true, [k]) => (k, b""),
                (false, _) => return refuse(b"set takes <key> and <value>"),
                (true, _) => return refuse(b"unset takes one local key name"),
            };
            if let Err(f) = local(lbl, k) {
                return f.print();
            }
            let rows = match discover(&ctx, ns, lbl) {
                Ok(r) => r,
                Err(f) => return f.print(),
            };
            let Some(row) = rows.into_iter().find(|r| r.k.key == k) else {
                return say(
                    1,
                    &q(&[
                        lbl,
                        b": error: unknown configuration key '",
                        k,
                        b"' (ERR_SCHEMA_VIOLATION)",
                    ]),
                );
            };
            if unset && row.k.presence == b"required" {
                return say(
                    1,
                    &q(&[
                        lbl,
                        b": error: cannot unset required configuration key '",
                        k,
                        b"' (ERR_SCHEMA_VIOLATION)",
                    ]),
                );
            }
            if !unset {
                if let Some((why, code)) = schema::check(&row.k, v) {
                    return say(
                        1,
                        &q(&[
                            lbl,
                            b": error: key '",
                            k,
                            b"': ",
                            &why,
                            b" (",
                            code.as_bytes(),
                            b")",
                        ]),
                    );
                }
            }
            let dangling = if validator == b"storage" {
                match super::storage::hook(unset, k, v, &ctx, &inputs.config.text) {
                    Ok(d) => d,
                    Err(rc) => return rc,
                }
            } else {
                None
            };
            let key = q(&[ns, b".", k]);
            let mode = if unset {
                writer::Mode::Unset
            } else {
                writer::Mode::Set(v)
            };
            let rc = writer::write(&ctx, &key, mode);
            if rc != 0 {
                return rc;
            }
            if let Some(old) = dangling {
                say(
                    0,
                    &q(&[
                        b"notice: storage.driver named '",
                        &old,
                        b"', which resolves nothing, so it is unset and the record reads from ",
                        &super::effective_driver(&ctx),
                        b" again",
                    ]),
                );
            }
            0
        }
        _ => say(
            1,
            &q(&[
                lbl,
                b": error: unknown subcommand '",
                sub,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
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

fn ctx_err(m: &[u8]) -> i32 {
    say(1, &q(&[b"ctx: ", m]))
}

/// ctx config: the read only verb over the drawer the edge handed in.
pub fn verb(inputs: &Inputs, args: &[Vec<u8>]) -> i32 {
    let first = args.first().map(Vec::as_slice).unwrap_or_default();
    if first.is_empty() || is_help(first) {
        if args.len() > 1 {
            return ctx_err(&q(&[
                b"config: ",
                first,
                b" takes no argument; ctx config help <sub-verb> prints one sub-verb's detail",
            ]));
        }
        return emit(CONFIG_HELP);
    }
    match first {
        b"help" => {
            return match &args[1..] {
                [] => emit(CONFIG_HELP),
                [h] if is_help(h) => emit(verb_help(b"help").unwrap_or_default()),
                [v] => match verb_help(v) {
                    Some(t) => emit(t),
                    None => ctx_err(&q(&[
                        b"config help: unknown sub-verb '",
                        v,
                        b"' (load, get, schema, or help)",
                    ])),
                },
                _ => ctx_err(b"config help: takes at most one sub-verb name"),
            };
        }
        b"set" | b"unset" => {
            return ctx_err(&q(&[b"config ", first, b": ctx config is read only; use the owning domain verb: ctx store config, ctx search config, ctx extension, or ctx <module> config"]));
        }
        b"load" | b"get" | b"schema" => {}
        _ => {
            return ctx_err(&q(&[
                b"config: unknown sub-verb: ",
                first,
                b" (ctx config load, ctx config get, ctx config schema, or ctx config help)",
            ]))
        }
    }
    let rest = &args[1..];
    if let [h] = rest {
        if is_help(h) {
            return emit(verb_help(first).unwrap_or_default());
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
                            return ctx_err(b"config load: --module= names no namespace");
                        }
                        module = m.to_vec();
                    }
                    Ok(flags::Item::Flag {
                        name: b"json",
                        value: None,
                        ..
                    }) => json = true,
                    Ok(flags::Item::Short(s)) => {
                        return ctx_err(&q(&[
                            b"config load: unknown option '",
                            s,
                            b"' (ctx config load [--module=<ns>] [--json])",
                        ]));
                    }
                    Ok(flags::Item::Word(w)) => {
                        return ctx_err(&q(&[
                            b"config load: unexpected argument '",
                            w,
                            b"' (ctx config load [--module=<ns>] [--json])",
                        ]));
                    }
                    Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                        return ctx_err(&q(&[
                            b"config load: unknown option '",
                            raw,
                            b"' (ctx config load [--module=<ns>] [--json])",
                        ]));
                    }
                }
            }
            run_load(LBL, inputs, &module, json, false)
        }
        b"get" => match rest {
            [k] if k.starts_with(b"-") => ctx_err(&q(&[
                b"config get: unknown option '",
                k,
                b"' (ctx config get <namespace>.<key>)",
            ])),
            [k] => print_get(LBL, inputs, k),
            _ => ctx_err(b"config get: usage: ctx config get <namespace>.<key>"),
        },
        _ => schema_args(LBL, inputs, rest),
    }
}

/// cfg_assembly_schema's arguments: one namespace and --json.
fn schema_args(lbl: &[u8], inputs: &Inputs, args: &[Vec<u8>]) -> i32 {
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
                );
            }
        }
    }
    run_schema(lbl, inputs, ns, json)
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
