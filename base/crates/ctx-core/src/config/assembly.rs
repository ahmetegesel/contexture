//! The configuration family's discovery and decisions over data: the schemas of the builtin
//! namespaces, the storage core's, the drivers', and the modules' read as workspace files the
//! loop answers, the configuration text's warnings in file order, and the effective entries.
//! Nothing here reads a file, the clock, or the environment; a file's text is a lack the loop
//! answers.

use std::collections::HashSet;

use crate::contract::{Bytes, Data, FileAnswer, Lacked};
use crate::job::{ConfigGet, ConfigLoad, ConfigSchema};
use crate::text::is_space;

use super::schema::{self, Key};
use super::text::{self, Line};
use super::{
    ConfigEntry, ConfigKeyRow, ConfigKind, ConfigPlace, ConfigSchemaGroup, ConfigSource,
    ConfigWarning,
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
        sorted(place.driver_dirs.clone())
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
