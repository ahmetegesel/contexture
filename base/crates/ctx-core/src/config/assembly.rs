//! The configuration family's discovery and decisions over data: the schemas of the builtin
//! namespaces, the storage core's, the drivers', and the modules' read as workspace files the
//! loop answers, the configuration text's warnings in file order, and the effective entries.
//! Nothing here reads a file, the clock, or the environment; a file's text is a lack the loop
//! answers.

use std::collections::HashSet;

use crate::contract::{Bytes, Data, FileAnswer, Lacked, ResolverAnswer};
use crate::job::{ConfigGet, ConfigLoad, ConfigSchema, ConfigWrite};
use crate::text::is_space;

use super::schema::{self, Key};
use super::text::{self, Line};
use super::{
    ConfigEntry, ConfigKeyRow, ConfigKind, ConfigPlace, ConfigSchemaGroup, ConfigSource,
    ConfigWarning, PlainFault,
};

/// Why a decision stopped before its plan: a piece it lacks, or a refusal it returns instead.
pub enum Stop {
    Lack(Lacked),
    Refuse(Box<ConfigKind>),
}

impl Stop {
    /// The refusal, boxed so a decision's Result stays small on the stack.
    pub fn refuse(kind: ConfigKind) -> Stop {
        Stop::Refuse(Box::new(kind))
    }
}

pub type Step<T> = Result<T, Stop>;

fn q(parts: &[&[u8]]) -> Vec<u8> {
    crate::text::q_join(parts)
}

/// One workspace file's answer, asking the loop for it when the data holds none.
fn file<'a>(data: &'a Data, path: &[u8]) -> Step<&'a FileAnswer> {
    match data.file(path) {
        Some(answer) => Ok(answer),
        None => Err(Stop::Lack(Lacked::File {
            path: path.to_vec(),
        })),
    }
}

/// The drawer's path for a leaf, relative to the workspace root.
fn at(place: &ConfigPlace, leaf: &[u8]) -> Vec<u8> {
    q(&[&place.drawer, b"/", leaf])
}

/// A schema file's text: absent when the folder holds none, refused when it cannot be read or
/// holds a NUL byte, parsed when it is there.
fn schema_text(data: &Data, path: &[u8], scope: Option<&[u8]>) -> Step<Option<Vec<u8>>> {
    let scope = scope.map(<[u8]>::to_vec);
    match file(data, path)? {
        FileAnswer::Absent => Ok(None),
        FileAnswer::Unreadable => Err(Stop::refuse(ConfigKind::SchemaUnreadable { scope })),
        FileAnswer::Text(b) => {
            if b.contains(&0) {
                Err(Stop::refuse(ConfigKind::SchemaNul { scope }))
            } else {
                Ok(Some(b.clone()))
            }
        }
    }
}

/// The keys a schema text declares, a malformed body refused with its scope.
fn schema_keys(text: &[u8], scope: Option<&[u8]>) -> Step<Vec<Key>> {
    schema::parse(text).map_err(|kind| {
        Stop::refuse(ConfigKind::Schema {
            scope: scope.map(<[u8]>::to_vec),
            kind,
        })
    })
}

/// The configuration file's text: absent when the drawer holds none, the fixed configuration
/// refusals for a file that cannot be served, text otherwise.
fn config_text(data: &Data, place: &ConfigPlace) -> Step<Option<Vec<u8>>> {
    let path = at(place, b"config");
    match file(data, &path)? {
        FileAnswer::Absent => Ok(None),
        FileAnswer::Unreadable => Err(Stop::refuse(ConfigKind::ConfigUnreadable)),
        FileAnswer::Text(b) => {
            if b.contains(&0) {
                Err(Stop::refuse(ConfigKind::ConfigNul))
            } else if std::str::from_utf8(b).is_err() {
                Err(Stop::refuse(ConfigKind::ConfigNotUtf8))
            } else {
                Ok(Some(b.clone()))
            }
        }
    }
}

/// Whether the legacy storage configuration is there at all: an unreadable one counts, as the
/// deprecation warning does not need its text.
fn legacy_present(data: &Data, place: &ConfigPlace) -> Step<bool> {
    let path = at(place, b"storage.conf");
    Ok(!matches!(file(data, &path)?, FileAnswer::Absent))
}

/// One configuration record's fields with its trailing carriage return read away.
fn record_lines(b: &[u8]) -> Vec<&[u8]> {
    text::records(b)
        .into_iter()
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .collect()
}

fn local_key(k: &[u8]) -> bool {
    k.first().is_some_and(u8::is_ascii_lowercase)
        && k.iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

fn name_ok(name: &[u8]) -> bool {
    let word = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.first().is_some_and(word) && name.iter().all(|c| word(c) || b"._-".contains(c))
}

fn dir_name_ok(name: &[u8]) -> bool {
    name.first() != Some(&b'.') && !name.iter().any(|&c| is_space(c)) && name_ok(name)
}

fn is_builtin(name: &[u8]) -> bool {
    matches!(name, b"unit" | b"run" | b"lane" | b"rhythm" | b"store")
}

/// The engine's reserved module names, the static words and the unit module's verbs.
fn reserved_has(name: &[u8]) -> bool {
    const STATIC: &[&[u8]] = &[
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
    ];
    const UNIT: &[&[u8]] = &[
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
        b"refresh",
        b"refs",
        b"refs-to",
        b"reopen",
        b"search",
        b"stamp",
        b"task",
        b"transfer",
    ];
    STATIC.contains(&name) || UNIT.contains(&name)
}

fn reserved_ns(name: &[u8]) -> bool {
    reserved_has(name) || name == b"storage"
}

/// One declared key of one namespace, with the alias the namespace's module was installed under.
pub struct Row {
    pub ns: Bytes,
    pub key: Key,
    pub alias: Bytes,
    pub pkg: Bytes,
}

fn rows(ns: &[u8], keys: Vec<Key>, alias: (Bytes, Bytes)) -> Vec<Row> {
    keys.into_iter()
        .map(|k| Row {
            ns: ns.to_vec(),
            key: k,
            alias: alias.0.clone(),
            pkg: alias.1.clone(),
        })
        .collect()
}

fn sorted(mut names: Vec<Bytes>) -> Vec<Bytes> {
    names.sort();
    names
}

/// The installed driver names in the old glob's leaf order: each name's `config` path is the sort
/// key, so `a-b` comes before `a` as `a-b/config` sorts before `a/config`.
fn sorted_drivers(mut names: Vec<Bytes>) -> Vec<Bytes> {
    names.sort_by_cached_key(|n| q(&[n, b"/config"]));
    names
}

/// cfg_module_dir_valid: a workspace or extension module folder (a manifestless one included)
/// whose name may be a configuration namespace.
fn module_dir_valid(place: &ConfigPlace, name: &[u8]) -> bool {
    if !dir_name_ok(name) {
        return false;
    }
    if place.modules.iter().any(|m| m == name) {
        return !reserved_ns(name) || is_builtin(name);
    }
    place.extension_modules.iter().any(|m| m == name) && !is_builtin(name) && !reserved_ns(name)
}

/// cfg_alias_of: the original name and the package of an extension module installed under
/// another name, from the first install record naming it; empty when none does.
fn alias_of(place: &ConfigPlace, data: &Data, name: &[u8]) -> Step<(Bytes, Bytes)> {
    for f in sorted(place.state_names.clone()) {
        if f.first() == Some(&b'.') || !f.ends_with(b".files") {
            continue;
        }
        let p = at(place, &q(&[b"extensions/.state/", &f]));
        let text = match file(data, &p)? {
            FileAnswer::Text(b) => b.clone(),
            FileAnswer::Absent | FileAnswer::Unreadable => continue,
        };
        let lines = record_lines(&text);
        let orig = lines.iter().find_map(|l| match text::fields(l).as_slice() {
            [b"module", n, o] if *n == name && *o != name => Some(o.to_vec()),
            _ => None,
        });
        let Some(orig) = orig else { continue };
        let pkg = lines
            .iter()
            .find_map(|l| {
                let w = text::fields(l);
                (w.first() == Some(&&b"package"[..]))
                    .then(|| w.get(1).map(|p| p.to_vec()).unwrap_or_default())
            })
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| f.strip_suffix(b".files").unwrap_or(&f).to_vec());
        return Ok((orig, pkg));
    }
    Ok((Vec::new(), Vec::new()))
}

/// cfg_storage_schema_rows: the storage core's schema, then the posix driver's and each
/// installed driver package's at the extension root, a key colliding with one before refused.
fn storage_keys(place: &ConfigPlace, data: &Data) -> Step<Vec<Key>> {
    let mut keys = Vec::new();
    for p in [
        at(place, b"storage/config"),
        b"base/.contexture/storage/config".to_vec(),
    ] {
        if let Some(text) = schema_text(data, &p, None)? {
            keys = schema_keys(&text, None)?;
            break;
        }
    }
    let mut drivers = vec![b"posix".to_vec()];
    drivers.extend(
        sorted_drivers(place.driver_dirs.clone())
            .into_iter()
            .filter(|d| d.as_slice() != b"posix"),
    );
    let mut seen: Vec<Bytes> = Vec::new();
    for drv in drivers {
        if seen.contains(&drv) {
            continue;
        }
        seen.push(drv.clone());
        let p = if drv.as_slice() == b"posix" {
            at(place, b"storage/drivers/posix/config")
        } else {
            at(
                place,
                &q(&[b"extensions/storage/drivers/", &drv, b"/config"]),
            )
        };
        let Some(text) = schema_text(data, &p, Some(&drv))? else {
            continue;
        };
        for k in schema_keys(&text, Some(&drv))? {
            if keys.iter().any(|x| x.key == k.key) {
                return Err(Stop::refuse(ConfigKind::DriverCollision {
                    driver: drv,
                    key: k.key,
                }));
            }
            keys.push(k);
        }
    }
    Ok(keys)
}

/// The module config schemas of the whole namespace, in module name order, extension modules
/// under the alias their first install record names.
fn module_keys(place: &ConfigPlace, data: &Data) -> Step<Vec<Row>> {
    let mut ws: Vec<Bytes> = Vec::new();
    let mut files: Vec<(Bytes, bool)> = Vec::new();
    for n in sorted(place.modules.clone()) {
        if !dir_name_ok(&n) || (reserved_ns(&n) && !is_builtin(&n)) {
            continue;
        }
        files.push((n.clone(), false));
        ws.push(n);
    }
    for n in sorted(place.extension_modules.clone()) {
        if !dir_name_ok(&n) || ws.contains(&n) || is_builtin(&n) || reserved_ns(&n) {
            continue;
        }
        files.push((n, true));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::new();
    for (name, ext) in files {
        let p = if ext {
            at(place, &q(&[b"extensions/modules/", &name, b"/config"]))
        } else {
            at(place, &q(&[b"modules/", &name, b"/config"]))
        };
        let Some(text) = schema_text(data, &p, Some(&name))? else {
            continue;
        };
        let alias = if ext {
            alias_of(place, data, &name)?
        } else {
            (Vec::new(), Vec::new())
        };
        out.extend(rows(&name, schema_keys(&text, Some(&name))?, alias));
    }
    Ok(out)
}

/// One module namespace's schema.
fn module_ns(place: &ConfigPlace, data: &Data, ns: &[u8]) -> Step<Vec<Row>> {
    if !module_dir_valid(place, ns) {
        return Err(Stop::refuse(ConfigKind::UnknownNamespace {
            namespace: ns.to_vec(),
        }));
    }
    let ws = at(place, &q(&[b"modules/", ns, b"/config"]));
    if let Some(text) = schema_text(data, &ws, Some(ns))? {
        return Ok(rows(
            ns,
            schema_keys(&text, Some(ns))?,
            (Vec::new(), Vec::new()),
        ));
    }
    if !place.modules.iter().any(|m| m == ns) {
        let ex = at(place, &q(&[b"extensions/modules/", ns, b"/config"]));
        if let Some(text) = schema_text(data, &ex, Some(ns))? {
            let alias = alias_of(place, data, ns)?;
            return Ok(rows(ns, schema_keys(&text, Some(ns))?, alias));
        }
    }
    Ok(Vec::new())
}

/// Every declared key of the namespace, or of all of them when ns is empty (search, run, record,
/// storage, catalog, then the modules by name).
fn discover(place: &ConfigPlace, data: &Data, ns: &[u8]) -> Step<Vec<Row>> {
    let none = (Vec::new(), Vec::new());
    match ns {
        b"" => {}
        b"search" | b"run" | b"record" => {
            let text = schema::builtin(ns, &place.official).unwrap_or_default();
            return Ok(rows(ns, schema_keys(&text, Some(ns))?, none));
        }
        b"storage" => return Ok(rows(b"storage", storage_keys(place, data)?, none)),
        b"catalog" => {
            let text = schema::catalog(&place.official);
            return Ok(rows(
                b"catalog",
                schema_keys(&text, Some(b"catalog"))?,
                none,
            ));
        }
        _ => return module_ns(place, data, ns),
    }
    let mut all = Vec::new();
    for name in [&b"search"[..], b"run", b"record"] {
        let text = schema::builtin(name, &place.official).unwrap_or_default();
        all.extend(rows(name, schema_keys(&text, Some(name))?, none.clone()));
    }
    all.extend(rows(b"storage", storage_keys(place, data)?, none.clone()));
    let catalog = schema::catalog(&place.official);
    all.extend(rows(
        b"catalog",
        schema_keys(&catalog, Some(b"catalog"))?,
        none,
    ));
    all.extend(module_keys(place, data)?);
    Ok(all)
}

/// The configuration text's entries in file order, first non empty value of a key winning, and
/// the warnings the reader passes over in the order it meets them.
fn entries(text: Option<&[u8]>) -> (Vec<(Bytes, Bytes)>, Vec<ConfigWarning>) {
    let mut out: Vec<(Bytes, Bytes)> = Vec::new();
    let mut warnings = Vec::new();
    let Some(content) = text else {
        return (out, warnings);
    };
    for (i, raw) in text::records(content).iter().enumerate() {
        let n = i + 1;
        match text::line(raw) {
            Line::Skip => {}
            Line::Malformed => warnings.push(ConfigWarning::MalformedLine { line: n }),
            Line::Entry(b"", _) => warnings.push(ConfigWarning::EmptyKey { line: n }),
            Line::Entry(k, rest) => match text::parse_val(rest) {
                None => warnings.push(ConfigWarning::MalformedQuotedValue {
                    key: k.to_vec(),
                    line: n,
                }),
                Some(v) if !v.is_empty() && !out.iter().any(|(x, _)| x == k) => {
                    out.push((k.to_vec(), v))
                }
                Some(_) => {}
            },
        }
    }
    (out, warnings)
}

/// One key's first non empty value in the configuration text, a malformed quoted value on a
/// line of the key refused.
fn config_value(text: Option<&[u8]>, key: &[u8]) -> Step<Option<Bytes>> {
    let Some(content) = text else {
        return Ok(None);
    };
    for (i, raw) in text::records(content).iter().enumerate() {
        let Line::Entry(k, rest) = text::line(raw) else {
            continue;
        };
        if k != key {
            continue;
        }
        let Some(v) = text::parse_val(rest) else {
            return Err(Stop::refuse(ConfigKind::ConfigMalformedQuoted {
                key: key.to_vec(),
                line: i + 1,
            }));
        };
        if !v.is_empty() {
            return Ok(Some(v));
        }
    }
    Ok(None)
}

/// load: the effective value of every declared key of the module's namespace, or of every
/// namespace, the workspace configuration over the schema's default, with the warnings in the
/// order today's reader makes them.
///
/// # Errors
///
/// The lack of a file not yet answered, or the refusal that stops the assembly.
pub fn loaded(job: &ConfigLoad, data: &Data) -> Step<(Vec<ConfigEntry>, Vec<ConfigWarning>)> {
    let place = &job.place;
    let rows = discover(place, data, &job.module)?;
    let text = config_text(data, place)?;
    let (set, mut warnings) = entries(text.as_deref());
    if let Some((k, _)) = set.iter().find(|(k, _)| k.starts_with(b"package.")) {
        return Err(Stop::refuse(ConfigKind::LoadPackageRetired {
            key: k.clone(),
            warnings,
        }));
    }
    if !job.owner
        && (job.module.is_empty() || job.module.as_slice() == b"storage")
        && legacy_present(data, place)?
    {
        warnings.push(ConfigWarning::LegacyStorage);
    }
    let decl: HashSet<Vec<u8>> = rows.iter().map(|r| q(&[&r.ns, b".", &r.key.key])).collect();
    for (k, _) in &set {
        // catalog.<name> lines are declarations the extension verbs read, like extension ones
        if k.starts_with(b"extension.") || k.starts_with(b"catalog.") {
            continue;
        }
        let is_legacy = k.starts_with(b"session.storage.");
        if job.owner || !job.module.is_empty() {
            if !job.module.is_empty() {
                let ns_of = k
                    .iter()
                    .rposition(|&c| c == b'.')
                    .map_or(&b""[..], |i| &k[..i]);
                if ns_of == job.module.as_slice() && !decl.contains(k) {
                    warnings.push(ConfigWarning::UndeclaredKey { key: k.clone() });
                }
            }
            if !job.owner && job.module.as_slice() == b"storage" && is_legacy {
                warnings.push(ConfigWarning::LegacyKey { key: k.clone() });
            }
        } else if is_legacy {
            warnings.push(ConfigWarning::LegacyKey { key: k.clone() });
        } else if !decl.contains(k) {
            warnings.push(ConfigWarning::UndeclaredKey { key: k.clone() });
        }
    }
    let mut entries = Vec::new();
    for r in &rows {
        let full = q(&[&r.ns, b".", &r.key.key]);
        let (value, source) = match (
            set.iter()
                .find(|(k, _)| *k == full && !k.starts_with(b"extension.")),
            &r.key.default,
        ) {
            (Some((_, v)), _) => (v.clone(), ConfigSource::Config),
            (None, Some(d)) => (d.clone(), ConfigSource::Default),
            (None, None) => continue,
        };
        entries.push(ConfigEntry {
            ns: r.ns.clone(),
            key: r.key.key.clone(),
            full_key: full,
            alias: (!r.alias.is_empty()).then(|| r.alias.clone()),
            value,
            typ: r.key.typ.clone(),
            source,
        });
    }
    Ok((entries, warnings))
}

/// get: one key's effective value, the schema's default when the configuration does not set it.
///
/// # Errors
///
/// The lack of a file not yet answered, or the refusal that stops the read.
pub fn got(job: &ConfigGet, data: &Data) -> Step<Bytes> {
    let key = &job.key;
    if key.starts_with(b"package.") {
        return Err(Stop::refuse(ConfigKind::GetPackageRetired));
    }
    if key.starts_with(b"extension.") {
        return Err(Stop::refuse(ConfigKind::GetExtensionManaged));
    }
    if key.starts_with(b"catalog.") && key.as_slice() != b"catalog.official" {
        return Err(Stop::refuse(ConfigKind::GetCatalogManaged));
    }
    let Some(dot) = key.iter().rposition(|&c| c == b'.') else {
        return Err(Stop::refuse(ConfigKind::GetNeedsDot { key: key.clone() }));
    };
    let (ns, k) = (&key[..dot], &key[dot + 1..]);
    if ns.is_empty() || !local_key(k) {
        return Err(Stop::refuse(ConfigKind::GetMalformed { key: key.clone() }));
    }
    let rows = discover(&job.place, data, ns)?;
    let Some(row) = rows.into_iter().find(|r| r.key.key == k) else {
        return Err(Stop::refuse(ConfigKind::GetUnknownKey { key: key.clone() }));
    };
    let text = config_text(data, &job.place)?;
    match config_value(text.as_deref(), key) {
        Ok(Some(v)) => Ok(v),
        Err(stop) => Err(stop),
        Ok(None) => row
            .key
            .default
            .ok_or(Stop::refuse(ConfigKind::GetUnset { key: key.clone() })),
    }
}

/// schema: the declared schemas by namespace in discovery order.
///
/// # Errors
///
/// The lack of a file not yet answered, or the refusal that stops the discovery.
pub fn listed(job: &ConfigSchema, data: &Data) -> Step<Vec<ConfigSchemaGroup>> {
    let rows = discover(&job.place, data, &job.ns)?;
    let mut groups: Vec<ConfigSchemaGroup> = Vec::new();
    for r in &rows {
        let row = ConfigKeyRow {
            key: r.key.key.clone(),
            full_key: q(&[&r.ns, b".", &r.key.key]),
            presence: r.key.presence.clone(),
            typ: r.key.typ.clone(),
            one_of: (!r.key.one_of.is_empty()).then(|| r.key.one_of.clone()),
            min: (!r.key.min.is_empty()).then(|| r.key.min.clone()),
            max: (!r.key.max.is_empty()).then(|| r.key.max.clone()),
            default: r.key.default.clone(),
            description: r.key.desc.clone(),
        };
        match groups.iter_mut().find(|g| g.ns == r.ns) {
            Some(g) => g.keys.push(row),
            None => groups.push(ConfigSchemaGroup {
                ns: r.ns.clone(),
                alias: (!r.alias.is_empty()).then(|| r.alias.clone()),
                pkg: (!r.pkg.is_empty()).then(|| r.pkg.clone()),
                keys: vec![row],
            }),
        }
    }
    Ok(groups)
}

/// The configuration file's workspace-relative path under the drawer.
pub fn config_path(place: &ConfigPlace) -> Bytes {
    at(place, b"config")
}

/// The configuration file's answer, asking the loop for it when the data holds none.
fn config_answer<'a>(data: &'a Data, place: &ConfigPlace) -> Step<&'a FileAnswer> {
    file(data, &config_path(place))
}

/// The text of the configuration answer a hook reads leniently: an unreadable or absent file is
/// no text, never a refusal, as today's hook read the edge's value.
fn lenient(answer: &FileAnswer) -> Option<&[u8]> {
    match answer {
        FileAnswer::Text(b) => Some(b),
        FileAnswer::Absent | FileAnswer::Unreadable => None,
    }
}

/// One key's first non-empty value in a text, a malformed quoted value on a line of the key
/// reading as no value, as today's hook's silent reader took it.
fn lookup(text: Option<&[u8]>, key: &[u8]) -> Option<Bytes> {
    let content = text?;
    for raw in text::records(content) {
        let Line::Entry(k, rest) = text::line(raw) else {
            continue;
        };
        if k != key {
            continue;
        }
        let v = text::parse_val(rest)?;
        if !v.is_empty() {
            return Some(v);
        }
    }
    None
}

/// The value a hook's key holds in force, read as today's silent reader read it: a line of the
/// key with a valid value, no such line (the schema's default then stands), or a line or file
/// whose value cannot be read, which is no value and no absence.
enum InForce {
    Value(Bytes),
    Absent,
    Unreadable,
}

/// The configuration's value in force for a key, the schema default standing only for a validly
/// absent line: a malformed quoted value and a file the edge could not read are unreadable.
fn value_in_force(answer: &FileAnswer, key: &[u8]) -> InForce {
    match answer {
        FileAnswer::Absent => InForce::Absent,
        FileAnswer::Unreadable => InForce::Unreadable,
        FileAnswer::Text(content) => {
            for raw in text::records(content) {
                let Line::Entry(k, rest) = text::line(raw) else {
                    continue;
                };
                if k != key {
                    continue;
                }
                let Some(v) = text::parse_val(rest) else {
                    return InForce::Unreadable;
                };
                if !v.is_empty() {
                    return InForce::Value(v);
                }
            }
            InForce::Absent
        }
    }
}

/// The configured driver over the two texts, in the reader's precedence: the drawer's
/// configuration, then its legacy storage.conf, storage.driver before session.storage.driver in
/// each; none when neither names one.
fn driver_from_texts(config: Option<&[u8]>, legacy: Option<&[u8]>) -> Option<Bytes> {
    for text in [config, legacy] {
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Some(v) = lookup(text, key) {
                return Some(v);
            }
        }
    }
    None
}

/// The plain fault of the writer's rule: a carriage return, then a newline, then invalid UTF-8.
fn plain_fault(v: &[u8]) -> Option<PlainFault> {
    if v.contains(&b'\r') {
        Some(PlainFault::CarriageReturn)
    } else if v.contains(&b'\n') {
        Some(PlainFault::Newline)
    } else if std::str::from_utf8(v).is_err() {
        Some(PlainFault::NotUtf8)
    } else {
        None
    }
}

/// The writer's key and value checks over the full `<namespace>.<key>`: the key cannot be empty,
/// carries no plain fault, and breaks no shape rule; a set's value cannot be empty and carries no
/// plain fault. Today's order, as the writer ran them.
fn write_checks(full: &[u8], value: Option<&[u8]>) -> Step<()> {
    if full.is_empty() {
        return Err(Stop::refuse(ConfigKind::WriteKeyEmpty {
            key: full.to_vec(),
        }));
    }
    if let Some(fault) = plain_fault(full) {
        return Err(Stop::refuse(ConfigKind::WriteKeyPlain {
            key: full.to_vec(),
            fault,
        }));
    }
    if full.iter().any(|c| b" \t\x0b\x0c:=#".contains(c)) {
        return Err(Stop::refuse(ConfigKind::WriteKeyMalformed {
            key: full.to_vec(),
        }));
    }
    if let Some(v) = value {
        if v.is_empty() {
            return Err(Stop::refuse(ConfigKind::WriteValueEmpty {
                key: full.to_vec(),
            }));
        }
        if let Some(fault) = plain_fault(v) {
            return Err(Stop::refuse(ConfigKind::WriteValuePlain {
                key: full.to_vec(),
                fault,
            }));
        }
    }
    Ok(())
}

/// The configuration's lines with the key's lines replaced by one (in the first one's place,
/// else appended) or removed; none when an unset finds no line of the key. The last line keeps
/// a missing newline when it is an untouched one: the writer's own rewrite, moved whole.
fn rewrite_text(content: &[u8], key: &[u8], new: Option<&[u8]>) -> Option<Bytes> {
    let no_nl = content.last().is_some_and(|&c| c != b'\n');
    let mut out: Vec<(Bytes, bool)> = Vec::new();
    let (mut found, mut done) = (false, false);
    for raw in text::records(content) {
        if let Line::Entry(k, _) = text::line(raw) {
            if k == key {
                found = true;
                if let (Some(l), false) = (new, done) {
                    out.push((l.to_vec(), true));
                    done = true;
                }
                continue;
            }
        }
        out.push((raw.to_vec(), false));
    }
    match new {
        None if !found => return None,
        Some(l) if !done => out.push((l.to_vec(), true)),
        _ => {}
    }
    let last = out.len().saturating_sub(1);
    let mut b = Vec::with_capacity(content.len() + 64);
    for (j, (l, modded)) in out.into_iter().enumerate() {
        b.extend_from_slice(&l);
        if !(j == last && no_nl && !modded) {
            b.push(b'\n');
        }
    }
    Some(b)
}

/// The configuration text the write reads strictly: absent is no text, an unreadable file, a NUL
/// byte, and bytes that are not UTF-8 are the fixed configuration refusals, as today's writer's
/// reader took them.
fn strict_text(answer: &FileAnswer) -> Step<Option<&[u8]>> {
    match answer {
        FileAnswer::Absent => Ok(None),
        FileAnswer::Unreadable => Err(Stop::refuse(ConfigKind::ConfigUnreadable)),
        FileAnswer::Text(b) => {
            if b.contains(&0) {
                Err(Stop::refuse(ConfigKind::ConfigNul))
            } else if std::str::from_utf8(b).is_err() {
                Err(Stop::refuse(ConfigKind::ConfigNotUtf8))
            } else {
                Ok(Some(b))
            }
        }
    }
}

/// One resolver answer's values, asked when the data holds none.
fn resolved<'a>(data: &'a Data, driver: &[u8]) -> Step<&'a ResolverAnswer> {
    data.resolved(driver).ok_or_else(|| {
        Stop::Lack(Lacked::Resolved {
            driver: driver.to_vec(),
        })
    })
}

fn move_state(data: &Data) -> Step<&ResolverAnswer> {
    data.move_state().ok_or(Stop::Lack(Lacked::MoveState))
}

fn declarations(data: &Data) -> Step<&ResolverAnswer> {
    data.declarations().ok_or(Stop::Lack(Lacked::Declarations))
}

fn driver_keys<'a>(data: &'a Data, driver: &[u8], namespace: &[u8]) -> Step<&'a ResolverAnswer> {
    data.driver_keys(driver, namespace).ok_or_else(|| {
        Stop::Lack(Lacked::DriverKeys {
            driver: driver.to_vec(),
            namespace: namespace.to_vec(),
        })
    })
}

/// The configured driver, the legacy file read beside the configuration.
fn effective_driver(place: &ConfigPlace, data: &Data, config: Option<&[u8]>) -> Step<Bytes> {
    let answer = file(data, &at(place, b"storage.conf"))?;
    let legacy = lenient(answer);
    Ok(driver_from_texts(config, legacy).unwrap_or_else(|| b"posix".to_vec()))
}

/// The driver whose config, at the extension root, declares the key; none when none does. A
/// driver config that is absent, unreadable, or malformed declares nothing, as today's test.
fn key_driver(data: &Data, place: &ConfigPlace, key: &[u8]) -> Step<Option<Bytes>> {
    for drv in sorted_drivers(place.driver_dirs.clone()) {
        if drv.as_slice() == b"posix" {
            continue;
        }
        let p = at(
            place,
            &q(&[b"extensions/storage/drivers/", &drv, b"/config"]),
        );
        let text = match file(data, &p)? {
            FileAnswer::Text(b) => b.clone(),
            FileAnswer::Absent | FileAnswer::Unreadable => continue,
        };
        if schema::parse(&text).is_ok_and(|ks| ks.iter().any(|k| k.key == key)) {
            return Ok(Some(drv));
        }
    }
    Ok(None)
}

/// One install record's three fields, each the first line that names it.
type RecordFields<'a> = (Option<&'a [u8]>, Option<&'a [u8]>, Option<&'a [u8]>);

/// The installed package whose record names the driver, else the placeholder.
fn driver_pkg(data: &Data, place: &ConfigPlace, drv: &[u8]) -> Step<Bytes> {
    for f in sorted(place.state_names.clone()) {
        if f.first() == Some(&b'.') || !f.ends_with(b".files") {
            continue;
        }
        let p = at(place, &q(&[b"extensions/.state/", &f]));
        let text = match file(data, &p)? {
            FileAnswer::Text(b) => b.clone(),
            FileAnswer::Absent | FileAnswer::Unreadable => continue,
        };
        let (mut pkg, mut kind, mut driver): RecordFields<'_> = (None, None, None);
        for l in record_lines(&text) {
            match text::fields(l).as_slice() {
                [b"package", x] => pkg = pkg.or(Some(*x)),
                [b"kind", x] => kind = kind.or(Some(*x)),
                [b"driver", x] => driver = driver.or(Some(*x)),
                _ => {}
            }
        }
        if kind.is_some_and(|k| k == b"driver") && driver.is_some_and(|d| d == drv) {
            if let Some(p) = pkg.filter(|p| !p.is_empty()) {
                return Ok(p.to_vec());
            }
        }
    }
    Ok(b"<extension>".to_vec())
}

/// Whether the bytes hold the needle whole.
fn holds(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// The store config hook's verdict over the resolver answers already asked: None when the write
/// lands plainly, Some(old driver) when an unset of a driver that resolves nothing lands and its
/// notice follows, else the refusal that stops the write.
fn storage_hook(
    job: &ConfigWrite,
    data: &Data,
    row: &Row,
    config: &FileAnswer,
) -> Step<Option<Bytes>> {
    let place = &job.place;
    let text = lenient(config);
    let unset = job.value.is_none();
    if job.key.as_slice() == b"driver" {
        if unset {
            let old = effective_driver(place, data, text)?;
            if resolved(data, &old)?.code != 0 {
                return Ok(Some(old));
            }
        }
        return Err(Stop::refuse(ConfigKind::HookDriverManaged));
    }
    let Some(drv) = key_driver(data, place, &job.key)? else {
        return Ok(None);
    };
    let full = q(&[b"storage.", &job.key]);
    let current = value_in_force(config, &full);
    if unset && !matches!(&current, InForce::Value(_)) {
        return Ok(None);
    }
    if let Some(v) = job.value.as_deref() {
        let effective = match &current {
            InForce::Value(current) => Some(current.clone()),
            InForce::Absent => row.key.default.clone(),
            InForce::Unreadable => None,
        };
        if effective.as_deref() == Some(v) {
            return Ok(None);
        }
    }
    let state = move_state(data)?;
    if state.code == 0 && state.out.starts_with(b"held") {
        return Err(Stop::refuse(ConfigKind::HookMoveHeld));
    }
    let list = declarations(data)?;
    if list.code != 0 {
        return Err(Stop::refuse(ConfigKind::HookListingFailed { driver: drv }));
    }
    for raw in text::records(&list.out) {
        let ns = raw.split(|&c| c == b'\t').next().unwrap_or_default();
        if ns.is_empty() {
            continue;
        }
        let keys = driver_keys(data, &drv, ns)?;
        if keys.code != 0 {
            return Err(Stop::refuse(ConfigKind::HookNamespaceFailed {
                namespace: ns.to_vec(),
                driver: drv,
            }));
        }
        if holds(&keys.out, br#""keys":[]"#) {
            continue;
        }
        if holds(&keys.out, br#""keys":["#) {
            let pkg = driver_pkg(data, place, &drv)?;
            return Err(Stop::refuse(ConfigKind::HookHoldsData {
                key: job.key.clone(),
                driver: drv,
                pkg,
            }));
        }
        return Err(Stop::refuse(ConfigKind::HookNamespaceNoKeys {
            namespace: ns.to_vec(),
            driver: drv,
        }));
    }
    Ok(None)
}

/// A set or unset's plan and the driver an unset left dangling for the app's notice.
pub struct Written {
    pub plan: crate::contract::Plan,
    pub dangling: Option<Bytes>,
}

/// A configuration set or unset: the namespace's schema decides the key, the value checks its
/// declaration, the storage hook asks its answers, and the configuration file's whole new text
/// is the plan. An unset of a key the file does not hold plans no write.
///
/// # Errors
///
/// The lack of a file or a resolver answer not yet given, or the refusal that stops the write.
pub fn written(job: &ConfigWrite, data: &Data) -> Step<Written> {
    let place = &job.place;
    let rows = discover(place, data, &job.namespace)?;
    let Some(row) = rows.into_iter().find(|r| r.key.key == job.key) else {
        return Err(Stop::refuse(ConfigKind::WriteUnknownKey {
            key: job.key.clone(),
        }));
    };
    let unset = job.value.is_none();
    if unset && row.key.presence.as_slice() == b"required" {
        return Err(Stop::refuse(ConfigKind::WriteRequiredUnset {
            key: job.key.clone(),
        }));
    }
    if let Some(v) = &job.value {
        if let Some((fault, code)) = schema::validate(&row.key, v) {
            let kind = if code == crate::contract::ERR_INVALID_ARGUMENT {
                ConfigKind::WriteValueInvalid {
                    key: job.key.clone(),
                    fault,
                }
            } else {
                ConfigKind::WriteValueSchema {
                    key: job.key.clone(),
                    fault,
                }
            };
            return Err(Stop::refuse(kind));
        }
    }
    let answer = config_answer(data, place)?;
    let dangling = if job.hook {
        storage_hook(job, data, &row, answer)?
    } else {
        None
    };
    let full = q(&[&job.namespace, b".", &job.key]);
    write_checks(&full, job.value.as_deref())?;
    let content = strict_text(answer)?;
    let plan = match &job.value {
        Some(v) => {
            let line = q(&[&full, b": ", &schema::line_value(v)]);
            let body = match content {
                Some(c) => rewrite_text(c, &full, Some(&line)).unwrap_or_default(),
                None => q(&[&line, b"\n"]),
            };
            crate::contract::Plan::write(vec![crate::contract::Write::File {
                path: config_path(place),
                text: body,
            }])
        }
        None => match content.and_then(|c| rewrite_text(c, &full, None)) {
            Some(body) => crate::contract::Plan::write(vec![crate::contract::Write::File {
                path: config_path(place),
                text: body,
            }]),
            None => crate::contract::Plan::read(),
        },
    };
    Ok(Written { plan, dangling })
}
