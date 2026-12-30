//! The format 2 step of ctx migrate: the unit module's own records, the store's declarations
//! and records (details among them), the ideas, the rhythm files, and each unit's last stamp
//! converted by `ctx_core::unit_records::convert` and landed through the shared record path
//! under the migration's freeze held as a value. At record format 2 the record decides: an old
//! document whose record stands (the unit record for old unit documents, `_decl/<name>` for old
//! store declarations) is a leftover and never a source, and a new-format record carrying
//! `_version` is never a source. The dry run prints the conversion counts with every drop named,
//! the renames listed, the modules declaring nothing named, and every standing old document
//! named; the run names each standing old document too, and neither writes. The backup holds
//! every old unit state and every old rhythm file before any write; per-unit checkpoints let a
//! killed run resume at the next unit. Old documents and old rhythm files are removed only
//! after the format switch, and only where this run's backup holds them byte equal; every other
//! is left in place and named.

use std::collections::{BTreeMap, BTreeSet};

use ctx_core::contract::{Key, Write};
use ctx_core::store_rule::key::{key_admits_for, reserved_area, seg_ok};
use ctx_core::store_rule::KeyFacts;
use ctx_core::unit_records::convert::{
    convert_workspace, ConvertError, Counts, DroppedCounts, Migrated, OldArtifact, OldLane,
    OldRhythmFile, OldUnit, RhythmOwner, TakenNames, WorkspaceInput, IDEAS_NS, RHYTHM_NS, STORE_NS,
    UNIT_NS,
};
use ctx_loop::land::encode;
use ctx_loop::store::Store;

use crate::discovery::is_builtin;
use crate::inputs::App;
use crate::listing::Drawer;
use crate::stream::{Output, To};

use super::{
    env_bytes, is_dir, is_file, mkdir_p, names, os_bytes, path_of, q, remove_tree, State, Step,
    INVALID, TEST_STOP, WRITE,
};

/// One plan or cleanup line on standard output, the answer stream.
fn line(b: &[u8], sink: &mut Output) {
    let mut out = b.to_vec();
    out.push(b'\n');
    sink.put(To::Out, &out);
}

/// One builtin module data declaration as the binary ships it.
fn payload_data(rel: &[u8]) -> Option<&'static [u8]> {
    crate::init::payload_text(rel)
}

/// One unit's migrated record counts by container, for the dry run's per-unit lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UnitRecordCounts {
    pub(crate) units: u64,
    pub(crate) scopes: u64,
    pub(crate) findings: u64,
    pub(crate) entries: u64,
    pub(crate) lanes: u64,
    pub(crate) lane_journals: u64,
}

/// One module's data an uninstalled extension left kept: the namespace, the extension that kept
/// it and the version it kept, the data format the kept record carries, and the keys its kept
/// declaration holds in place. The migration names it and writes nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeptData {
    pub(crate) module: Vec<u8>,
    pub(crate) package: Vec<u8>,
    pub(crate) version: Vec<u8>,
    pub(crate) format: Option<Vec<u8>>,
    pub(crate) keys: usize,
}

/// The conversion preview and the cleanup facts the plan carries for the records step.
pub(crate) struct RecordsPlan {
    pub(crate) converted: Migrated,
    pub(crate) unit_counts: BTreeMap<Vec<u8>, UnitRecordCounts>,
    /// every old unit document key present at plan time, sources and standing leftovers alike
    /// (backed up and considered by cleanup)
    pub(crate) old_unit_keys: Vec<Vec<u8>>,
    /// every old store key gathered as old data present at plan time (old declarations,
    /// standing declarations left in place, and old-format records); a new-format record
    /// carrying `_version` is never gathered
    pub(crate) old_store_keys: Vec<Vec<u8>>,
    /// the old idea keys that are sources to convert (new-format record files are never sources)
    pub(crate) old_idea_keys: Vec<Vec<u8>>,
    /// old unit document keys whose unit record stands: leftovers, never sources
    pub(crate) standing_unit_keys: Vec<Vec<u8>>,
    /// old store declaration keys whose `_decl/<name>` record stands: leftovers, never sources
    pub(crate) standing_store_keys: Vec<Vec<u8>>,
    pub(crate) old_rhythm_paths: Vec<Vec<u8>>,
    pub(crate) left_rhythms: Vec<Vec<u8>>,
    /// old rhythm files that are sources to convert at this run
    pub(crate) old_rhythm_sources: usize,
    pub(crate) undeclared_modules: Vec<Vec<u8>>,
    pub(crate) kept_data: Vec<KeptData>,
    pub(crate) cleanup_old_docs: usize,
    pub(crate) cleanup_old_rhythms: usize,
}

impl RecordsPlan {
    pub(crate) fn cleanup_needed(&self) -> bool {
        self.cleanup_old_docs > 0 || self.cleanup_old_rhythms > 0
    }

    pub(crate) fn has_old_data(&self) -> bool {
        self.old_unit_keys.len() > self.standing_unit_keys.len()
            || self.old_store_keys.len() > self.standing_store_keys.len()
            || !self.old_idea_keys.is_empty()
            || self.old_rhythm_sources > 0
            || !self.undeclared_modules.is_empty()
    }
}

/// Whether a unit key's rest names one of the old document artifacts.
fn old_unit_rest(rest: &[u8]) -> bool {
    matches!(rest, b"state" | b"backlog" | b"knowledge" | b"journal")
        || (rest.starts_with(b"lanes/")
            && (rest.ends_with(b"/recipe")
                || rest.ends_with(b"/journal")
                || rest.ends_with(b"/report")))
}

/// Whether stored bytes are a record at the new format: the record grammar parses them and they
/// carry the mechanical `_change` word and a positive `_version`. An old-format document that
/// merely holds a `_version:` line inside a block is never mistaken for a current record.
fn is_current_record(bytes: &[u8]) -> bool {
    crate::hooks::is_migrated_record(bytes)
}

/// The standing record key `_decl/<name>` of an old store declaration `containers/<name>`, when
/// the old key is a declaration.
fn decl_record_key(old_key: &[u8]) -> Option<Vec<u8>> {
    let name = old_key.strip_prefix(b"containers/")?;
    if name.is_empty() {
        return None;
    }
    Some(q(&[b"_decl/", name]))
}

/// Split old unit document keys at format 2 into sources to convert and standing leftovers whose
/// unit's record stands.
fn split_unit_old_keys(
    keys: &[Vec<u8>],
    standing_units: &BTreeSet<Vec<u8>>,
) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let mut sources = Vec::new();
    let mut standing = Vec::new();
    for key in keys {
        let unit = key.split(|&c| c == b'/').next().unwrap_or(key);
        if standing_units.contains(unit) {
            standing.push(key.clone());
        } else {
            sources.push(key.clone());
        }
    }
    (sources, standing)
}

/// Split old store declaration keys at format 2 into sources to convert and standing leftovers
/// whose `_decl/<name>` record stands.
fn split_store_decl_keys(
    keys: &[Vec<u8>],
    standing_decls: &BTreeSet<Vec<u8>>,
) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let mut sources = Vec::new();
    let mut standing = Vec::new();
    for key in keys {
        if standing_decls.contains(key) {
            standing.push(key.clone());
        } else {
            sources.push(key.clone());
        }
    }
    (sources, standing)
}

/// The units whose bare record record key `<unit>` is present in the unit store, asked in one
/// batched read.
fn unit_records_present(
    store: &Store,
    units: &[Vec<u8>],
    sink: &mut Output,
) -> Result<BTreeSet<Vec<u8>>, i32> {
    let refs: Vec<&[u8]> = units.iter().map(Vec::as_slice).collect();
    let found = match store.get_many(&refs) {
        Ok(v) => v,
        Err(f) => return Err(super::relay(b"cannot check the unit records", &f, sink)),
    };
    Ok(units
        .iter()
        .zip(found)
        .filter_map(|(u, v)| v.map(|_| u.clone()))
        .collect())
}

/// The declaration keys `_decl/...` present in the store namespace, asked in one batched read
/// on the shared record path that admits the reserved area.
fn decl_records_present(
    store: &Store,
    keys: &[Vec<u8>],
    sink: &mut Output,
) -> Result<BTreeSet<Vec<u8>>, i32> {
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let found = match store.record_get_many(&refs) {
        Ok(v) => v,
        Err(f) => {
            return Err(super::relay(
                b"cannot check the declaration records",
                &f,
                sink,
            ))
        }
    };
    Ok(keys
        .iter()
        .zip(found)
        .filter_map(|(k, v)| v.map(|_| k.clone()))
        .collect())
}

/// At record format 2, drop from the conversion's records every key where a new-format record
/// already stands: a record that stands is never overwritten by the conversion, the
/// declarations the conversion always rebuilds among them. Only a key whose stored bytes are
/// still an old document is landed.
fn retain_unstanding_records(
    app: &App,
    help: bool,
    converted: &mut Migrated,
    sink: &mut Output,
) -> Result<(), i32> {
    let mut by_ns: BTreeMap<Vec<u8>, Vec<Vec<u8>>> = BTreeMap::new();
    for r in &converted.records {
        by_ns
            .entry(r.namespace.clone())
            .or_default()
            .push(r.key.clone());
    }
    let mut standing: BTreeSet<(Vec<u8>, Vec<u8>)> = BTreeSet::new();
    for (ns, keys) in by_ns {
        let store = Store::open(&app.opened, &app.edge, &ns).with_help(help);
        let mut ordinary: Vec<&[u8]> = Vec::new();
        let mut reserved_keys: Vec<&[u8]> = Vec::new();
        for k in &keys {
            if reserved(k) {
                reserved_keys.push(k);
            } else {
                ordinary.push(k);
            }
        }
        if !ordinary.is_empty() {
            let found = match store.get_many(&ordinary) {
                Ok(v) => v,
                Err(f) => return Err(super::relay(b"cannot check the standing records", &f, sink)),
            };
            for (k, v) in ordinary.iter().zip(found) {
                if v.as_deref().is_some_and(is_current_record) {
                    standing.insert((ns.clone(), k.to_vec()));
                }
            }
        }
        if !reserved_keys.is_empty() {
            let found = match store.record_get_many(&reserved_keys) {
                Ok(v) => v,
                Err(f) => return Err(super::relay(b"cannot check the standing records", &f, sink)),
            };
            for (k, v) in reserved_keys.iter().zip(found) {
                if v.as_deref().is_some_and(is_current_record) {
                    standing.insert((ns.clone(), k.to_vec()));
                }
            }
        }
    }
    converted
        .records
        .retain(|r| !standing.contains(&(r.namespace.clone(), r.key.clone())));
    Ok(())
}

fn reserved(key: &[u8]) -> bool {
    key == b"_decl" || key.starts_with(b"_decl/") || key == b"_trace" || key.starts_with(b"_trace/")
}

/// The universal clock's RFC 3339 UTC reading with six fractional digits, the birth time of
/// declarations and the conversion clock the declarations take.
fn now_stamp() -> Vec<u8> {
    ctx_storage::sys::universal_clock().0
}

/// One regular file under a folder, its full path and bytes, sorted by file name.
fn flat_files(dir: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let Ok(entries) = std::fs::read_dir(path_of(dir)) else {
        return Vec::new();
    };
    let mut found: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for entry in entries.flatten() {
        let name = os_bytes(&entry.file_name());
        if name.first() == Some(&b'.') {
            continue;
        }
        let at = q(&[dir, b"/", &name]);
        let Ok(meta) = std::fs::symlink_metadata(path_of(&at)) else {
            continue;
        };
        if !meta.file_type().is_file() {
            continue;
        }
        let bytes = std::fs::read(path_of(&at)).unwrap_or_default();
        found.push((at, bytes));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// One anchored text holds a `@rhythm ` header at column 0.
fn has_rhythm_header(text: &[u8]) -> bool {
    text.split(|&c| c == b'\n').any(|line| {
        line.strip_suffix(b"\r")
            .unwrap_or(line)
            .starts_with(b"@rhythm ")
    })
}

/// The extension that owns an installed rhythm file, read from the install records under
/// `.contexture/extensions/.state/<pkg>.files`; none when no record lists it.
fn extension_owner(d: &Drawer, file_name: &[u8]) -> Option<Vec<u8>> {
    let state = q(&[&d.dir, b"/extensions/.state"]);
    let Ok(entries) = std::fs::read_dir(path_of(&state)) else {
        return None;
    };
    let mut pkgs: Vec<Vec<u8>> = entries
        .flatten()
        .map(|e| os_bytes(&e.file_name()))
        .filter(|n| n.ends_with(b".files"))
        .collect();
    pkgs.sort();
    let needle_a = q(&[b".contexture/extensions/rhythms/", file_name]);
    let needle_b = q(&[b"rhythms/", file_name]);
    for pkg in pkgs {
        let body = std::fs::read(path_of(&q(&[&state, b"/", &pkg]))).unwrap_or_default();
        for raw in ctx_storage::datafile::records(&body) {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            if line.ends_with(&needle_a) || line.ends_with(&needle_b) {
                let name = pkg.strip_suffix(b".files").unwrap_or(&pkg);
                return Some(name.to_vec());
            }
        }
    }
    None
}

struct Rhythms {
    files: Vec<OldRhythmFile>,
    paths: Vec<Vec<u8>>,
    left: Vec<Vec<u8>>,
    cleanup: usize,
}

/// Whether an installed extension's record carries a data-format line: an extension installed
/// with the current installer (its module declares a data format) already wrote its rhythm
/// records, so at format 2 its shipped rhythm files are current payload; an old extension source
/// reinstalled by the format 0 step carries none and leaves old-format rhythm files for the next
/// migration.
fn installed_record_has_format(d: &Drawer, ext: &[u8]) -> bool {
    let at = q(&[&d.dir, b"/extensions/.state/", ext, b".files"]);
    let Ok(body) = std::fs::read(path_of(&at)) else {
        return false;
    };
    for raw in ctx_storage::datafile::records(&body) {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let f: Vec<&[u8]> = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty())
            .collect();
        if f.len() == 3 && f[0] == b"data-format" {
            return true;
        }
    }
    false
}

/// Every old rhythm file the drawer holds: the workspace's flat `.contexture/rhythms` files and
/// the installed `.contexture/extensions/rhythms` files with their resolved owner. A workspace
/// file already holding a migrated record (`name:`) is skipped. A workspace or extension file
/// without a `@rhythm` header is no rhythm: it is named for the dry run and left in place, never
/// counted for the cleanup. A converted workspace rhythm file is rewritten in place by the record
/// landing and needs no removal, so only the extension rhythm files with a header are counted for
/// the cleanup here. At record format 2 a fresh run skips an installed extension's shipped rhythm
/// file whose extension record carries a data format line and whose rhythm record already stands,
/// since both its install wrote. Any other extension rhythm file whose rhythm record already
/// stands is a leftover, never a source: it is not converted but is still backed and counted for
/// the cleanup, as on a migration state resuming past the switch.
fn gather_rhythms(d: &Drawer, format: u64, resuming: bool) -> Rhythms {
    let mut files: Vec<OldRhythmFile> = Vec::new();
    let mut paths: Vec<Vec<u8>> = Vec::new();
    let mut left: Vec<Vec<u8>> = Vec::new();
    let ws_dir = q(&[&d.dir, b"/rhythms"]);
    for (at, bytes) in flat_files(&ws_dir) {
        if bytes.starts_with(b"name:") {
            continue;
        }
        let name = at.rsplit(|&c| c == b'/').next().unwrap_or(&at).to_vec();
        let rel = q(&[b".contexture/rhythms/", &name]);
        paths.push(rel.clone());
        if !has_rhythm_header(&bytes) {
            left.push(rel);
            continue;
        }
        files.push(OldRhythmFile {
            path: rel,
            text: bytes,
            owner: RhythmOwner::Workspace,
        });
    }
    let mut ext_cleanup = 0usize;
    let ext_dir = q(&[&d.dir, b"/extensions/rhythms"]);
    for (at, bytes) in flat_files(&ext_dir) {
        let name = at.rsplit(|&c| c == b'/').next().unwrap_or(&at).to_vec();
        let owner = extension_owner(d, &name);
        let record_stands = owner
            .as_ref()
            .is_some_and(|ext| is_file(&q(&[&d.root, b"/.contexture/rhythms/", ext, b"/", &name])));
        if format >= 2
            && !resuming
            && record_stands
            && owner
                .as_ref()
                .is_some_and(|ext| installed_record_has_format(d, ext))
        {
            // an extension installed at format 2 already wrote its rhythm records and ships
            // these files as current payload, not as old documents
            continue;
        }
        let rel = q(&[b".contexture/extensions/rhythms/", &name]);
        paths.push(rel.clone());
        if !has_rhythm_header(&bytes) {
            left.push(rel);
            continue;
        }
        ext_cleanup = ext_cleanup.saturating_add(1);
        if format >= 2 && record_stands {
            // an old document whose rhythm record stands is a leftover, never a source
            continue;
        }
        let owner = match owner {
            Some(ext) => RhythmOwner::Extension(ext),
            None => RhythmOwner::Unowned,
        };
        files.push(OldRhythmFile {
            path: rel,
            text: bytes,
            owner,
        });
    }
    left.sort();
    Rhythms {
        files,
        paths,
        left,
        cleanup: ext_cleanup,
    }
}

type GatheredUnits = (Vec<(Vec<u8>, OldUnit)>, Vec<Vec<u8>>);

/// One unit's old artifacts as stored today, and its old keys, skipping at format 2 the units
/// whose unit record stands (their old documents are standing leftovers, never sources).
fn gather_units(
    app: &App,
    store: &Store,
    keys: &super::Keys,
    standing_units: &BTreeSet<Vec<u8>>,
    sink: &mut Output,
) -> Result<GatheredUnits, i32> {
    let mut units: Vec<(Vec<u8>, OldUnit)> = Vec::new();
    let mut old_keys: Vec<Vec<u8>> = Vec::new();
    for unit in &keys.units {
        if standing_units.contains(unit) {
            continue;
        }
        let mut old = OldUnit::default();
        let mut lanes: BTreeMap<Vec<u8>, OldLane> = BTreeMap::new();
        let mut any = false;
        for key in keys.by_unit.get(unit).into_iter().flatten() {
            let Some((_, rest)) = super::key_split(key) else {
                continue;
            };
            if !old_unit_rest(&rest) {
                continue;
            }
            let Some(raw) = read_key(store, key, b"cannot read '", sink)? else {
                continue;
            };
            // The same pointer rewrite the pointer-rewrite step lands rewrites old references
            // before the conversion reads them, so a run that does both converts the rewritten
            // references.
            let (bytes, _) = super::rewrite_text(&raw, unit, app);
            any = true;
            old_keys.push(key.clone());
            match rest.as_slice() {
                b"state" => old.state = bytes,
                b"backlog" => old.backlog = bytes,
                b"knowledge" => old.knowledge = bytes,
                b"journal" => old.journal = bytes,
                _ => {
                    let inner = rest.strip_prefix(b"lanes/").unwrap_or(&rest);
                    for artifact in [
                        b"recipe".as_slice(),
                        b"journal".as_slice(),
                        b"report".as_slice(),
                    ] {
                        let suffix = q(&[b"/", artifact]);
                        if let Some(lane) = inner.strip_suffix(suffix.as_slice()) {
                            if lane.is_empty() {
                                continue;
                            }
                            let entry = lanes.entry(lane.to_vec()).or_default();
                            if entry.name.is_empty() {
                                entry.name = lane.to_vec();
                            }
                            match artifact {
                                b"recipe" => entry.recipe = Some(bytes),
                                b"journal" => entry.journal = Some(bytes),
                                b"report" => entry.report = Some(bytes),
                                _ => {}
                            }
                            break;
                        }
                    }
                }
            }
        }
        if !any {
            continue;
        }
        old.lanes = lanes.into_values().collect();
        units.push((unit.clone(), old));
    }
    Ok((units, old_keys))
}

fn read_key(
    store: &Store,
    key: &[u8],
    what: &[u8],
    sink: &mut Output,
) -> Result<Option<Vec<u8>>, i32> {
    match store.get(key) {
        Ok(v) => Ok(v),
        Err(f) => {
            let label = q(&[what, key, b"'"]);
            Err(super::relay(&label, &f, sink))
        }
    }
}

/// One namespace's old records (everything but the reserved areas and the given declarations),
/// with their keys and bytes. A new-format record carrying `_version` is a current record, never
/// a source, and is skipped.
fn gather_namespace(
    app: &App,
    ns: &[u8],
    decl_prefix: Option<&[u8]>,
    help: bool,
    sink: &mut Output,
) -> Result<(Vec<OldArtifact>, Vec<Vec<u8>>), i32> {
    let store = Store::open(&app.opened, &app.edge, ns).with_help(help);
    let keys = match store.list(b"") {
        Ok(k) => k,
        Err(f) => {
            let label = q(&[b"cannot list the old records of namespace '", ns, b"'"]);
            return Err(super::relay(&label, &f, sink));
        }
    };
    let mut out = Vec::new();
    let mut all_keys = Vec::new();
    for key in keys {
        if reserved(&key) {
            continue;
        }
        if let Some(prefix) = decl_prefix {
            if key.starts_with(prefix) {
                continue;
            }
        }
        let Some(bytes) = read_key(&store, &key, b"cannot read '", sink)? else {
            continue;
        };
        if is_current_record(&bytes) {
            continue;
        }
        all_keys.push(key.clone());
        out.push(OldArtifact { key, bytes });
    }
    Ok((out, all_keys))
}

/// Whether a namespace's module data file stands in the drawer: a workspace module first, then
/// an installed extension module. A namespace no module declares is not read or landed.
fn namespace_present(d: &Drawer, ns: &[u8]) -> bool {
    is_file(&q(&[&d.dir, b"/modules/", ns, b"/data"]))
        || is_file(&q(&[&d.dir, b"/extensions/modules/", ns, b"/data"]))
}

type GatheredStore = (Vec<OldArtifact>, Vec<OldArtifact>, Vec<Vec<u8>>);

/// The old store declarations (`containers/<name>` keys) and records, plus every old key
/// present. A new-format record carrying `_version` is never a source; at format 2 a declaration
/// whose `_decl/<name>` record stands is a standing leftover, kept in the old keys for the backup
/// and cleanup but never converted.
fn gather_store(
    app: &App,
    format: u64,
    standing_decls: &BTreeSet<Vec<u8>>,
    help: bool,
    sink: &mut Output,
) -> Result<GatheredStore, i32> {
    let store = Store::open(&app.opened, &app.edge, STORE_NS).with_help(help);
    let keys = match store.list(b"") {
        Ok(k) => k,
        Err(f) => {
            return Err(super::relay(
                b"cannot list the old records of namespace 'store'",
                &f,
                sink,
            ))
        }
    };
    let mut declarations = Vec::new();
    let mut records = Vec::new();
    let mut all_keys = Vec::new();
    for key in keys {
        if reserved(&key) {
            continue;
        }
        let Some(bytes) = read_key(&store, &key, b"cannot read '", sink)? else {
            continue;
        };
        if is_current_record(&bytes) {
            continue;
        }
        all_keys.push(key.clone());
        if key.starts_with(b"containers/") {
            if format >= 2 && standing_decls.contains(&key) {
                continue;
            }
            declarations.push(OldArtifact { key, bytes });
        } else {
            records.push(OldArtifact { key, bytes });
        }
    }
    Ok((declarations, records, all_keys))
}

/// The module names the live extension install records name: every `.files` record under
/// `.contexture/extensions/.state` carries one `module <installed> <original>` line per module.
fn installed_extension_modules(d: &Drawer) -> Vec<Vec<u8>> {
    let state = q(&[&d.dir, b"/extensions/.state"]);
    let mut found: Vec<Vec<u8>> = Vec::new();
    for n in names(&state).unwrap_or_default() {
        if !n.ends_with(b".files") {
            continue;
        }
        let at = q(&[&state, b"/", &n]);
        if !is_file(&at) {
            continue;
        }
        let Ok(bytes) = std::fs::read(path_of(&at)) else {
            continue;
        };
        for raw in bytes.split(|&c| c == b'\n') {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            let fields: Vec<&[u8]> = line
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|f| !f.is_empty())
                .collect();
            if fields.len() >= 3 && fields[0] == b"module" {
                found.push(fields[1].to_vec());
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The modules that hold data and declare nothing: a workspace or installed module folder
/// without a data declaration (or declarations folder) whose conventional data root
/// `.contexture/<module>` holds at least one file. ctx's own builtin modules are exempt: the
/// migration writes their declarations itself. An extension module folder whose extension no
/// live install record names is an uninstalled extension's leftover (the Windows format 0
/// policy leaves the shipped shell extensions uninstalled with their data kept and their law
/// part beside it), so its kept data is not an installed module's undeclared data.
fn undeclared_modules(d: &Drawer) -> Vec<Vec<u8>> {
    let mut found: Vec<Vec<u8>> = Vec::new();
    let installed = installed_extension_modules(d);
    let roots: [(&[u8], bool); 2] = [
        (&q(&[&d.dir, b"/modules"]), true),
        (&q(&[&d.dir, b"/extensions/modules"]), false),
    ];
    for (root, workspace_root) in roots {
        let Ok(entries) = std::fs::read_dir(path_of(root)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = os_bytes(&entry.file_name());
            if name.is_empty() || name.first() == Some(&b'.') || !seg_ok(&name) {
                continue;
            }
            if workspace_root && is_builtin(&name) {
                continue;
            }
            if !workspace_root && !installed.iter().any(|m| m == &name) {
                continue;
            }
            let folder = q(&[root, b"/", &name]);
            if !is_dir(&folder) {
                continue;
            }
            if is_file(&q(&[&folder, b"/data"])) {
                continue;
            }
            let decl = q(&[&folder, b"/declarations"]);
            if is_dir(&decl) && !names(&decl).unwrap_or_default().is_empty() {
                continue;
            }
            let data_root = q(&[&d.dir, b"/", &name]);
            if !is_dir(&data_root) {
                continue;
            }
            let mut holds = false;
            let mut stack = vec![data_root];
            while let Some(dir) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(path_of(&dir)) else {
                    continue;
                };
                for e in rd.flatten() {
                    let at = q(&[&dir, b"/", &os_bytes(&e.file_name())]);
                    let Ok(meta) = std::fs::symlink_metadata(path_of(&at)) else {
                        continue;
                    };
                    if meta.file_type().is_dir() {
                        stack.push(at);
                    } else if meta.file_type().is_file() {
                        holds = true;
                        break;
                    }
                }
                if holds {
                    break;
                }
            }
            if holds {
                found.push(name);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

fn origin_field(lines: &[&[u8]], key: &[u8]) -> Vec<u8> {
    for raw in lines {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let f: Vec<&[u8]> = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty())
            .collect();
        if f.len() == 2 && f[0] == key {
            return f[1].to_vec();
        }
    }
    Vec::new()
}

fn origin_format(lines: &[&[u8]], ns: &[u8]) -> Option<Vec<u8>> {
    for raw in lines {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let f: Vec<&[u8]> = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty())
            .collect();
        if f.len() == 3 && f[0] == b"data-format" && f[1] == ns {
            return Some(f[2].to_vec());
        }
    }
    None
}

fn kept_key(raw: &ctx_storage::datafile::RawFacts, rel: &[u8]) -> Option<Vec<u8>> {
    let key = if raw.suffix.is_empty() {
        rel
    } else if rel.len() > raw.suffix.len() && rel.ends_with(&raw.suffix) {
        &rel[..rel.len() - raw.suffix.len()]
    } else {
        return None;
    };
    (!key.is_empty()).then(|| key.to_vec())
}

fn count_keys_under(
    dir: &[u8],
    root: &[u8],
    raw: &ctx_storage::datafile::RawFacts,
    facts: &KeyFacts,
    top: bool,
    out: &mut BTreeSet<Vec<u8>>,
) {
    let Ok(entries) = std::fs::read_dir(path_of(dir)) else {
        return;
    };
    let lead = q(&[root, b"/"]);
    for entry in entries.flatten() {
        let name = os_bytes(&entry.file_name());
        if top && reserved_area(&name).is_some() {
            continue;
        }
        let at = q(&[dir, b"/", &name]);
        let Ok(meta) = std::fs::symlink_metadata(path_of(&at)) else {
            continue;
        };
        if meta.file_type().is_dir() {
            count_keys_under(&at, root, raw, facts, false, out);
        } else if meta.file_type().is_file() {
            let Some(rel) = at.strip_prefix(lead.as_slice()) else {
                continue;
            };
            let Some(key) = kept_key(raw, rel) else {
                continue;
            };
            if key_admits_for(facts, &key, false).is_ok() {
                out.insert(key);
            }
        }
    }
}

/// The keys one kept declaration holds in place, counted over its declared root with the
/// reserved `_decl` and `_trace` areas skipped and the same key rule the driver's listing uses.
fn count_kept_keys(ws: &[u8], decl: &[u8], ns: &[u8]) -> usize {
    let raw = ctx_storage::datafile::raw_facts(decl, ns, false, false);
    if raw.root.is_empty()
        || raw.root.first() == Some(&b'/')
        || raw.root.split(|&c| c == b'/').any(|s| s == b"..")
    {
        return 0;
    }
    let facts = KeyFacts {
        suffix: raw.suffix.clone(),
        pattern: raw.keypat.clone(),
    };
    let mut keys: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut roots: Vec<Vec<u8>> = vec![q(&[ws, b"/", &raw.root])];
    if !raw.fallback.is_empty()
        && raw.fallback.first() != Some(&b'/')
        && !raw.fallback.split(|&c| c == b'/').any(|s| s == b"..")
    {
        roots.push(q(&[ws, b"/", &raw.fallback]));
    }
    for root in roots {
        count_keys_under(&root, &root, &raw, &facts, true, &mut keys);
    }
    keys.len()
}

/// The modules an uninstalled extension left kept: each retained namespace with a data
/// declaration the live module roots do not shadow, its origin's extension and version, the
/// data format its kept record carries, and the keys its declaration holds in place.
fn kept_data_modules(d: &Drawer) -> Vec<KeptData> {
    let retained = q(&[&d.dir, b"/extensions/.state/retained"]);
    let Ok(entries) = std::fs::read_dir(path_of(&retained)) else {
        return Vec::new();
    };
    let modules = q(&[&d.dir, b"/modules"]);
    let ext_modules = q(&[&d.dir, b"/extensions/modules"]);
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let ns = os_bytes(&entry.file_name());
        if ns.is_empty() || ns.first() == Some(&b'.') || !seg_ok(&ns) {
            continue;
        }
        let dir = q(&[&retained, b"/", &ns]);
        if !is_dir(&dir) {
            continue;
        }
        let data = q(&[&dir, b"/data"]);
        if !is_file(&data) {
            continue;
        }
        if is_file(&q(&[&modules, b"/", &ns, b"/data"]))
            || is_file(&q(&[&ext_modules, b"/", &ns, b"/data"]))
        {
            continue;
        }
        let decl = read_file(&data).unwrap_or_default();
        let origin = read_file(&q(&[&dir, b"/origin"])).unwrap_or_default();
        let lines = ctx_storage::datafile::records(&origin);
        out.push(KeptData {
            module: ns.clone(),
            package: origin_field(&lines, b"package"),
            version: origin_field(&lines, b"version"),
            format: origin_format(&lines, &ns),
            keys: count_kept_keys(&d.root, &decl, &ns),
        });
    }
    out.sort_by(|a, b| a.module.cmp(&b.module));
    out
}

fn kept_data_line(k: &KeptData) -> Vec<u8> {
    let keys = if k.keys == 1 {
        b"1 key".to_vec()
    } else {
        q(&[k.keys.to_string().as_bytes(), b" keys"])
    };
    let name: &[u8] = if k.package.is_empty() {
        &k.module
    } else {
        &k.package
    };
    let mut line = q(&[
        b"  kept data of an uninstalled extension: ",
        &k.module,
        b" holds ",
        &keys,
    ]);
    if k.package.is_empty() {
        line.extend_from_slice(b", left kept by an uninstalled extension");
    } else {
        line.extend_from_slice(b", kept by ");
        line.extend_from_slice(&k.package);
        if !k.version.is_empty() {
            line.push(b' ');
            line.extend_from_slice(&k.version);
        }
    }
    if k.format.as_deref() == Some(&b"2"[..]) {
        line.extend_from_slice(b"; converted at data format 2; nothing owed");
        return line;
    }
    line.extend_from_slice(
        b"; it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install ",
    );
    line.extend_from_slice(name);
    line.extend_from_slice(b" by name (ctx extension install ");
    line.extend_from_slice(name);
    line.extend_from_slice(b"), then convert it with ctx migrate");
    line
}

/// The dry run's and the run's naming line for every module an uninstalled extension left kept,
/// one line each; the migration writes nothing of them, so the line names the catalog route that
/// converts them, or says converted at data format 2 with nothing owed.
pub(crate) fn print_kept_data(kept: &[KeptData], sink: &mut Output) {
    for k in kept {
        line(&kept_data_line(k), sink);
    }
}

/// The dry run's records plan: gather and convert the source old shapes when the drawer is still
/// at format 1 or source old documents remain, scan what cleanup will consider, count the
/// modules declaring nothing, and name the data an uninstalled extension left kept. At record
/// format 2 the record decides: an old document whose record stands (the unit record `<unit>`
/// for old unit documents, `_decl/<name>` for old store declaration keys) is a leftover and
/// never a source, and a new-format record carrying `_version` is never a source.
#[expect(
    clippy::too_many_arguments,
    reason = "the records planner takes the drawer, app, store, keys, format, help mode, resume flag, and sink it prints"
)]
pub(crate) fn plan_records(
    d: &Drawer,
    app: &App,
    store: &Store,
    keys: &super::Keys,
    format: u64,
    help: bool,
    resuming: bool,
    sink: &mut Output,
) -> Result<RecordsPlan, i32> {
    let rhythms = gather_rhythms(d, format, resuming);
    let old_rhythm_sources = rhythms.files.len();
    let old_rhythm_paths = rhythms.paths;
    let left_rhythms = rhythms.left;
    let cleanup_old_rhythms = rhythms.cleanup;
    let undeclared = undeclared_modules(d);
    let kept_data = kept_data_modules(d);
    let pre_unit_all = if format >= 2 {
        old_unit_keys_in_store(app, help)
    } else {
        Vec::new()
    };
    let pre_store_decls_all = if format >= 2 {
        old_store_decl_keys(app, help)
    } else {
        Vec::new()
    };
    // At format 2 the record decides: an old unit document whose unit record stands and an old
    // store declaration whose `_decl/<name>` record stands are standing leftovers, never sources.
    let (pre_unit_sources, standing_unit_keys) = if format >= 2 {
        let mut units: Vec<Vec<u8>> = pre_unit_all
            .iter()
            .filter_map(|k| k.split(|&c| c == b'/').next().map(<[u8]>::to_vec))
            .collect();
        units.sort();
        units.dedup();
        let standing_units = unit_records_present(store, &units, sink)?;
        split_unit_old_keys(&pre_unit_all, &standing_units)
    } else {
        (Vec::new(), Vec::new())
    };
    let (pre_store_sources, standing_store_keys) = if format >= 2 {
        let store_ns = Store::open(&app.opened, &app.edge, STORE_NS).with_help(help);
        let mut decl_keys: Vec<Vec<u8>> = pre_store_decls_all
            .iter()
            .filter_map(|k| decl_record_key(k))
            .collect();
        decl_keys.sort();
        decl_keys.dedup();
        let present = decl_records_present(&store_ns, &decl_keys, sink)?;
        let standing_old: BTreeSet<Vec<u8>> = pre_store_decls_all
            .iter()
            .filter(|k| decl_record_key(k).is_some_and(|dk| present.contains(&dk)))
            .cloned()
            .collect();
        split_store_decl_keys(&pre_store_decls_all, &standing_old)
    } else {
        (Vec::new(), Vec::new())
    };
    // Format 2 is written by the switch after the conversion, except a shell-era step's own
    // stamp; a format 2 drawer with no source old shape left is already converted, its standing
    // old documents left for the cleanup alone.
    let convert_now = format < 2
        || !pre_unit_sources.is_empty()
        || !pre_store_sources.is_empty()
        || !rhythms.files.is_empty();
    let mut converted = Migrated::default();
    let old_unit_keys: Vec<Vec<u8>>;
    let old_store_keys: Vec<Vec<u8>>;
    let mut old_idea_keys = Vec::new();

    if convert_now {
        let standing_units: BTreeSet<Vec<u8>> = if format >= 2 {
            standing_unit_keys
                .iter()
                .filter_map(|k| k.split(|&c| c == b'/').next().map(<[u8]>::to_vec))
                .collect()
        } else {
            BTreeSet::new()
        };
        let standing_decls: BTreeSet<Vec<u8>> = standing_store_keys.iter().cloned().collect();
        let (units, unit_keys) = gather_units(app, store, keys, &standing_units, sink)?;
        old_unit_keys = if format >= 2 {
            pre_unit_all.clone()
        } else {
            unit_keys
        };
        let (store_declarations, store_records, store_keys) =
            gather_store(app, format, &standing_decls, help, sink)?;
        old_store_keys = store_keys;
        let ideas_present = namespace_present(d, b"ideas");
        let (ideas, idea_keys) = if ideas_present {
            gather_namespace(app, b"ideas", None, help, sink)?
        } else {
            (Vec::new(), Vec::new())
        };
        old_idea_keys = idea_keys;
        let input = WorkspaceInput {
            now: now_stamp(),
            units,
            store_declarations,
            store_records,
            ideas,
            ideas_present,
            rhythms: rhythms.files,
            taken: TakenNames::default(),
        };
        converted = convert_workspace(&input).map_err(|e| {
            let (code, msg) = match e {
                ConvertError::MalformedRhythmFile { path } => (
                    INVALID,
                    q(&[
                        b"the rhythm file '",
                        &path,
                        b"' is malformed; fix its @rhythm text, then retry",
                    ]),
                ),
                ConvertError::MalformedDeclaration { key } => (
                    INVALID,
                    q(&[
                        b"the declaration stored at '",
                        &key,
                        b"' cannot be converted; fix it, then retry",
                    ]),
                ),
                ConvertError::MalformedRecord { key } => (
                    INVALID,
                    q(&[
                        b"the record stored at '",
                        &key,
                        b"' cannot be converted; fix it, then retry",
                    ]),
                ),
            };
            super::refuse_now(1, code, &msg, sink)
        })?;
        if format >= 2 {
            retain_unstanding_records(app, help, &mut converted, sink)?;
        }
    } else {
        // The records are already converted: cleanup only needs to know what old documents and
        // old declarations still stand; every one of them is a standing leftover here.
        old_unit_keys = pre_unit_all;
        old_store_keys = pre_store_decls_all;
    }

    let mut standing_unit_keys = standing_unit_keys;
    let mut standing_store_keys = standing_store_keys;
    standing_unit_keys.sort();
    standing_store_keys.sort();
    let cleanup_old_docs = old_unit_keys.len()
        + old_store_keys
            .iter()
            .filter(|k| k.starts_with(b"containers/"))
            .count();
    let unit_counts = unit_record_counts(&converted);
    Ok(RecordsPlan {
        converted,
        unit_counts,
        old_unit_keys,
        old_store_keys,
        old_idea_keys,
        standing_unit_keys,
        standing_store_keys,
        old_rhythm_paths,
        left_rhythms,
        old_rhythm_sources,
        undeclared_modules: undeclared,
        kept_data,
        cleanup_old_docs,
        cleanup_old_rhythms,
    })
}

fn old_store_decl_keys(app: &App, help: bool) -> Vec<Vec<u8>> {
    let store = Store::open(&app.opened, &app.edge, b"store").with_help(help);
    match store.list(b"") {
        Ok(keys) => keys
            .into_iter()
            .filter(|k| k.starts_with(b"containers/") && !reserved(k))
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn old_unit_keys_in_store(app: &App, help: bool) -> Vec<Vec<u8>> {
    let store = Store::open(&app.opened, &app.edge, b"unit").with_help(help);
    let mut out = Vec::new();
    if let Ok(keys) = store.list(b"") {
        for key in keys {
            let Some((_, rest)) = super::key_split(&key) else {
                continue;
            };
            if old_unit_rest(&rest) {
                out.push(key);
            }
        }
    }
    out
}

fn listing_names(names: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, n) in names.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(n);
    }
    out
}

fn map_phrase(label: &[u8], map: &BTreeMap<Vec<u8>, u64>) -> Vec<u8> {
    let mut out = if label.is_empty() {
        Vec::new()
    } else {
        q(&[label, b" "])
    };
    if map.is_empty() {
        out.extend_from_slice(b"none");
        return out;
    }
    for (i, (k, v)) in map.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(k);
        out.extend_from_slice(b" ");
        out.extend_from_slice(v.to_string().as_bytes());
    }
    out
}

fn unit_record_counts(converted: &Migrated) -> BTreeMap<Vec<u8>, UnitRecordCounts> {
    let mut out: BTreeMap<Vec<u8>, UnitRecordCounts> = BTreeMap::new();
    for r in &converted.records {
        if r.namespace != UNIT_NS || reserved(&r.key) {
            continue;
        }
        let mut segs = r.key.split(|&c| c == b'/');
        let Some(unit) = segs.next() else {
            continue;
        };
        let rest: Vec<&[u8]> = segs.collect();
        let entry = out.entry(unit.to_vec()).or_default();
        match rest.as_slice() {
            [] => entry.units = entry.units.saturating_add(1),
            [b"scope", _] => entry.scopes = entry.scopes.saturating_add(1),
            [b"finding", _] => entry.findings = entry.findings.saturating_add(1),
            [b"entry", _] => entry.entries = entry.entries.saturating_add(1),
            [b"lane", _] => entry.lanes = entry.lanes.saturating_add(1),
            [b"lane", _, b"journal", _] => {
                entry.lane_journals = entry.lane_journals.saturating_add(1);
            }
            _ => {}
        }
    }
    out
}

/// The dry run's counts of the records step, held against step one's census, with every drop
/// named and every rename listed.
pub(crate) fn print_records_plan(p: &RecordsPlan, sink: &mut Output) {
    let c: &Counts = &p.converted.counts;
    let d: &DroppedCounts = &p.converted.dropped;
    sink.put(
        To::Out,
        b"  step records-2: convert the unit module's records, store declarations and records, ideas, rhythm files, and unit stamps to format 2\n",
    );
    line(
        &q(&[
            b"    units: ",
            c.units.to_string().as_bytes(),
            b" (active ",
            c.units_active.to_string().as_bytes(),
            b", closed ",
            c.units_closed.to_string().as_bytes(),
            b"); unit declarations ",
            c.unit_declarations.to_string().as_bytes(),
            b" (workspace-wide)",
        ]),
        sink,
    );
    line(
        b"    per unit record counts (sorted by unit; declarations stand workspace-wide):",
        sink,
    );
    for (unit, n) in &p.unit_counts {
        let tally = c.original.by_unit.get(unit).cloned().unwrap_or_default();
        line(
            &q(&[
                b"      ",
                unit,
                b": unit ",
                n.units.to_string().as_bytes(),
                b", scope ",
                n.scopes.to_string().as_bytes(),
                b", finding ",
                n.findings.to_string().as_bytes(),
                b", entry ",
                n.entries.to_string().as_bytes(),
                b", lane ",
                n.lanes.to_string().as_bytes(),
                b", lane journal ",
                n.lane_journals.to_string().as_bytes(),
                b", original ",
                tally.pieces.to_string().as_bytes(),
                b" lines in ",
                tally.records.to_string().as_bytes(),
                b" records",
            ]),
            sink,
        );
    }
    line(
        &q(&[
            b"    tasks: ",
            c.tasks.to_string().as_bytes(),
            b" (todo ",
            c.tasks_todo.to_string().as_bytes(),
            b", in progress ",
            c.tasks_in_progress.to_string().as_bytes(),
            b", done ",
            c.tasks_done.to_string().as_bytes(),
            b"); scopes concluded ",
            c.scopes_concluded.to_string().as_bytes(),
            b", dropped ",
            c.scopes_dropped.to_string().as_bytes(),
        ]),
        sink,
    );
    line(
        &q(&[
            b"    findings: ",
            c.findings.to_string().as_bytes(),
            b" (supersedes links ",
            c.supersedes_links.to_string().as_bytes(),
            b")",
        ]),
        sink,
    );
    line(
        &q(&[
            b"    entries: ",
            c.entries.to_string().as_bytes(),
            b" (live ",
            c.entries_live.to_string().as_bytes(),
            b", closed ",
            c.entries_closed.to_string().as_bytes(),
            b"); period markers dropped: ",
            c.period_markers_unit_journal.to_string().as_bytes(),
            b" unit journal, ",
            c.period_markers_lane_journal.to_string().as_bytes(),
            b" lane journal (",
            c.period_markers().to_string().as_bytes(),
            b" total)",
        ]),
        sink,
    );
    line(
        &q(&[
            b"    anchor lines with text kept: unit ",
            c.anchor_text_unit.to_string().as_bytes(),
            b", lane ",
            c.anchor_text_lane.to_string().as_bytes(),
            b"; anchor-following blocks kept as lane journal records: ",
            c.anchor_blocks_lane.to_string().as_bytes(),
        ]),
        sink,
    );
    line(
        &q(&[
            b"    lanes: ",
            c.lanes.to_string().as_bytes(),
            b" (recipes ",
            c.lane_recipes.to_string().as_bytes(),
            b", journals ",
            c.lane_journals.to_string().as_bytes(),
            b", reports ",
            c.lane_reports.to_string().as_bytes(),
            b"); lane entries: ",
            c.lane_entries.to_string().as_bytes(),
            b" (live ",
            c.lane_entries_live.to_string().as_bytes(),
            b", closed ",
            c.lane_entries_closed.to_string().as_bytes(),
            b"); lane anchors dropped ",
            c.lane_anchors.to_string().as_bytes(),
        ]),
        sink,
    );
    let mut store_line = q(&[
        b"    store: declarations ",
        c.store_declarations.to_string().as_bytes(),
        b" (",
    ]);
    store_line.extend_from_slice(&map_phrase(b"", &c.store_declarations_by_name));
    store_line.extend_from_slice(b"); records ");
    store_line.extend_from_slice(c.store_records.to_string().as_bytes());
    store_line.extend_from_slice(b", details ");
    store_line.extend_from_slice(c.details.to_string().as_bytes());
    store_line.extend_from_slice(b" (");
    store_line.extend_from_slice(&map_phrase(b"", &c.store_records_by_container));
    store_line.extend_from_slice(b")");
    line(&store_line, sink);
    let mut idea_line = q(&[b"    ideas: ", c.ideas.to_string().as_bytes(), b" ("]);
    idea_line.extend_from_slice(&map_phrase(b"", &c.ideas_by_status));
    idea_line.extend_from_slice(b"); idea declarations ");
    idea_line.extend_from_slice(c.idea_declarations.to_string().as_bytes());
    line(&idea_line, sink);
    line(
        &q(&[
            b"    rhythms: files ",
            c.rhythm_files_total.to_string().as_bytes(),
            b", converted ",
            c.rhythm_files_converted.to_string().as_bytes(),
            b"; rhythm declarations ",
            c.rhythm_declarations.to_string().as_bytes(),
            b"; dropped rhythm files: unowned ",
            d.rhythm_files_unowned.to_string().as_bytes(),
            b", duplicate ",
            d.duplicate_rhythms.to_string().as_bytes(),
            b"; left in place without @rhythm header ",
            p.left_rhythms.len().to_string().as_bytes(),
        ]),
        sink,
    );
    let mut left_line = q(&[
        b"    rhythm files left in place (no @rhythm header): ",
        p.left_rhythms.len().to_string().as_bytes(),
        b" (",
    ]);
    if p.left_rhythms.is_empty() {
        left_line.extend_from_slice(b"none");
    } else {
        left_line.extend_from_slice(&listing_names(&p.left_rhythms));
    }
    left_line.extend_from_slice(b")");
    line(&left_line, sink);
    line(
        &q(&[
            b"    stamps: carried ",
            c.stamps_carried.to_string().as_bytes(),
            b", failed ",
            c.stamps_failed.to_string().as_bytes(),
        ]),
        sink,
    );
    line(
        &q(&[
            b"    renames: ",
            p.converted.renames.len().to_string().as_bytes(),
        ]),
        sink,
    );
    for r in &p.converted.renames {
        let unit: &[u8] = if r.unit.is_empty() { b"-" } else { &r.unit };
        line(
            &q(&[
                b"      ",
                &r.namespace,
                b" ",
                unit,
                b" ",
                &r.kind,
                b": ",
                &r.old,
                b" -> ",
                &r.new,
            ]),
            sink,
        );
    }
    line(
        &q(&[
            b"    dropped: current anchors ",
            d.unit_current_anchors.to_string().as_bytes(),
            b", period markers unit ",
            d.period_markers_unit_journal.to_string().as_bytes(),
            b", period markers lane ",
            d.period_markers_lane_journal.to_string().as_bytes(),
            b", rhythm files unowned ",
            d.rhythm_files_unowned.to_string().as_bytes(),
            b", duplicate rhythms ",
            d.duplicate_rhythms.to_string().as_bytes(),
            b" (total ",
            d.total().to_string().as_bytes(),
            b")",
        ]),
        sink,
    );
    let count_kind = |kind: &[u8]| -> String {
        c.original
            .by_kind
            .get(kind)
            .copied()
            .unwrap_or(0)
            .to_string()
    };
    let o = &c.original;
    line(
        &q(&[
            b"    original kept: ",
            o.pieces.to_string().as_bytes(),
            b" lines in ",
            o.records.to_string().as_bytes(),
            b" records (unit ",
            count_kind(b"unit").as_bytes(),
            b", scope ",
            count_kind(b"scope").as_bytes(),
            b", finding ",
            count_kind(b"finding").as_bytes(),
            b", entry ",
            count_kind(b"entry").as_bytes(),
            b", lane ",
            count_kind(b"lane").as_bytes(),
            b", lane journal ",
            count_kind(b"journal").as_bytes(),
            b"; store declaration lines ",
            o.store_declaration_lines.to_string().as_bytes(),
            b", retired ids ",
            o.store_retired_ids.to_string().as_bytes(),
            b")",
        ]),
        sink,
    );
    line(
        &q(&[
            b"    warnings: ",
            p.converted.warnings.len().to_string().as_bytes(),
        ]),
        sink,
    );
    for w in &p.converted.warnings {
        line(&q(&[b"      ", &w.text()]), sink);
    }
    let mut modules = q(&[b"    modules declaring nothing: "]);
    if p.undeclared_modules.is_empty() {
        modules.extend_from_slice(b"none");
    } else {
        modules.extend_from_slice(p.undeclared_modules.len().to_string().as_bytes());
        modules.extend_from_slice(b" (");
        modules.extend_from_slice(&listing_names(&p.undeclared_modules));
        modules.extend_from_slice(b")");
    }
    line(&modules, sink);
}

pub(crate) fn print_cleanup_plan(p: &RecordsPlan, sink: &mut Output) {
    line(
        &q(&[
            b"  step records-cleanup: remove ",
            p.cleanup_old_docs.to_string().as_bytes(),
            b" old documents and ",
            p.cleanup_old_rhythms.to_string().as_bytes(),
            b" old rhythm files after the format switch; the backup holds them",
        ]),
        sink,
    );
}

/// The run's refusal while a module holds data and declares nothing.
pub(crate) fn undeclared_refusal(modules: &[Vec<u8>], sink: &mut Output) -> i32 {
    let msg = if modules.len() == 1 {
        q(&[
            b"module '",
            &modules[0],
            b"' holds data and declares nothing; add its data declaration, then retry",
        ])
    } else {
        let mut list = Vec::new();
        for (i, m) in modules.iter().enumerate() {
            if i > 0 {
                list.extend_from_slice(b", ");
            }
            list.extend_from_slice(b"'");
            list.extend_from_slice(m);
            list.extend_from_slice(b"'");
        }
        q(&[
            b"modules ",
            &list,
            b" hold data and declare nothing; add their data declarations, then retry",
        ])
    };
    super::refuse_now(1, INVALID, &msg, sink)
}

fn ensure_parent(at: &[u8]) -> bool {
    if let Some(parent) = at
        .iter()
        .rposition(|&c| c == b'/')
        .map(|i| at[..i].to_vec())
    {
        if !mkdir_p(&parent) {
            return false;
        }
    }
    true
}

fn read_file(path: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(path_of(path)).ok()
}

/// Back up every old unit document, store declaration and record, idea, rhythm file, and every
/// existing payload text the record migration replaces (the core law source, the builtin modules'
/// files, the storage schema, and the onboarding text), under the migration's backup folder before
/// any write or removal.
pub(crate) fn backup_records(
    d: &Drawer,
    app: &App,
    p: &RecordsPlan,
    dir: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    for (ns, keys) in [
        (b"unit".as_slice(), &p.old_unit_keys),
        (b"store".as_slice(), &p.old_store_keys),
        (b"ideas".as_slice(), &p.old_idea_keys),
    ] {
        let store = Store::open(&app.opened, &app.edge, ns).with_help(false);
        for key in keys {
            let Some(bytes) = read_key(&store, key, b"cannot read '", sink)? else {
                continue;
            };
            let at = q(&[dir, b"/records/", ns, b"/", key]);
            if !ensure_parent(&at) || std::fs::write(path_of(&at), &bytes).is_err() {
                return Err(super::refuse_now(
                    2,
                    WRITE,
                    &q(&[b"cannot back '", key, b"' up"]),
                    sink,
                ));
            }
        }
    }
    for rel in &p.old_rhythm_paths {
        let from = q(&[&d.root, b"/", rel]);
        let Some(bytes) = read_file(&from) else {
            continue;
        };
        let rel_inside = rel.strip_prefix(b".contexture/").unwrap_or(rel);
        let at = q(&[dir, b"/old-rhythms/", rel_inside]);
        if !ensure_parent(&at) || std::fs::write(path_of(&at), &bytes).is_err() {
            return Err(super::refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &from, b"' up"]),
                sink,
            ));
        }
    }
    backup_payload(d, dir, sink)?;
    Ok(())
}

/// Copy every payload text that stands in the workspace into `<backup>/payload/`, relative to the
/// workspace root, before any step replaces it; a payload text the workspace does not hold yet
/// (the rhythm module's data file in a pre-format-2 drawer, for one) is created, not replaced, and
/// has nothing to back up. Answers how many payload texts were backed up.
pub(crate) fn backup_payload(d: &Drawer, dir: &[u8], sink: &mut Output) -> Result<usize, i32> {
    let mut copied = 0usize;
    for (rel, _) in crate::init::payload_texts() {
        let at = q(&[b".contexture/", rel]);
        let from = q(&[&d.root, b"/", &at]);
        let Some(bytes) = read_file(&from) else {
            continue;
        };
        let to = q(&[dir, b"/payload/", &at]);
        if !ensure_parent(&to) || std::fs::write(path_of(&to), &bytes).is_err() {
            return Err(super::refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &at, b"' up"]),
                sink,
            ));
        }
        copied += 1;
    }
    Ok(copied)
}

fn write_module_data(rel: &[u8], bytes: &[u8], d: &Drawer, sink: &mut Output) -> Result<(), i32> {
    let at = q(&[&d.root, b"/", rel]);
    if !ensure_parent(&at) || std::fs::write(path_of(&at), bytes).is_err() {
        return Err(super::refuse_now(
            2,
            WRITE,
            &q(&[b"cannot write '", &at, b"'"]),
            sink,
        ));
    }
    Ok(())
}

fn land_batch(
    store: &Store,
    records: &[&ctx_core::unit_records::convert::MigratedRecord],
    what: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    if records.is_empty() {
        return Ok(());
    }
    let writes: Vec<Write> = records
        .iter()
        .map(|r| Write::Put {
            key: Key::new(r.key.clone()),
            value: r.bytes.clone(),
        })
        .collect();
    let refs: Vec<&Write> = writes.iter().collect();
    let batch = match encode(&refs) {
        Ok(b) => b,
        Err(_) => {
            return Err(super::refuse_now(
                2,
                INVALID,
                &q(&[b"cannot encode the batch for ", what]),
                sink,
            ))
        }
    };
    if let Err(f) = store.record_batch(&batch) {
        return Err(super::relay(what, &f, sink));
    }
    Ok(())
}

/// Land every converted record through the shared record path under the freeze's value, one
/// all-or-nothing batch per unit with a checkpoint stamped after each batch, then the store,
/// ideas, and rhythm namespaces with their own checkpoints. No traces are written.
pub(crate) fn run_records(
    d: &Drawer,
    app: &App,
    plan: &RecordsPlan,
    state: &State,
    token: Option<&[u8]>,
    sink: &mut Output,
) -> i32 {
    let frozen = token.map(|t| t.to_vec());
    // The new unit and rhythm data declarations stand before their records are written; the
    // old unit and rhythm data files are held by the backup.
    for rel in [
        b"modules/unit/data".as_slice(),
        b"modules/rhythm/data".as_slice(),
    ] {
        let Some(bytes) = payload_data(rel) else {
            return super::refuse_now(
                2,
                INVALID,
                &q(&[b"the payload text '", rel, b"' is absent"]),
                sink,
            );
        };
        if let Err(rc) = write_module_data(&q(&[b".contexture/", rel]), bytes, d, sink) {
            return rc;
        }
    }
    let ideas_present = namespace_present(d, IDEAS_NS);
    let unit_store = Store::open(&app.opened, &app.edge, UNIT_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let store_ns = Store::open(&app.opened, &app.edge, STORE_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let ideas_ns = Store::open(&app.opened, &app.edge, IDEAS_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let rhythm_ns = Store::open(&app.opened, &app.edge, RHYTHM_NS)
        .with_help(false)
        .with_freeze(frozen.clone());

    let mut decls: Vec<&ctx_core::unit_records::convert::MigratedRecord> = Vec::new();
    let mut unit_groups: BTreeMap<Vec<u8>, Vec<&ctx_core::unit_records::convert::MigratedRecord>> =
        BTreeMap::new();
    let mut store_records: Vec<&ctx_core::unit_records::convert::MigratedRecord> = Vec::new();
    let mut idea_records: Vec<&ctx_core::unit_records::convert::MigratedRecord> = Vec::new();
    let mut rhythm_records: Vec<&ctx_core::unit_records::convert::MigratedRecord> = Vec::new();
    for r in &plan.converted.records {
        match r.namespace.as_slice() {
            ns if ns == UNIT_NS => {
                if reserved(&r.key) {
                    decls.push(r);
                } else {
                    let unit = r
                        .key
                        .iter()
                        .position(|&c| c == b'/')
                        .map_or(r.key.clone(), |i| r.key[..i].to_vec());
                    unit_groups.entry(unit).or_default().push(r);
                }
            }
            ns if ns == STORE_NS => store_records.push(r),
            ns if ns == IDEAS_NS => {
                if ideas_present {
                    idea_records.push(r);
                }
            }
            ns if ns == RHYTHM_NS => rhythm_records.push(r),
            _ => {}
        }
    }

    let mut landed = 0usize;
    if !state.unit_stamped(Step::Records, b"@decl") {
        if let Err(rc) = land_batch(
            &unit_store,
            &decls,
            b"cannot land the unit declarations",
            sink,
        ) {
            return rc;
        }
        landed += decls.len();
        state.unit_stamp(Step::Records, b"@decl");
    }
    for (unit, records) in &unit_groups {
        if state.unit_stamped(Step::Records, unit) {
            continue;
        }
        let what = q(&[b"cannot land the migrated records of unit '", unit, b"'"]);
        if let Err(rc) = land_batch(&unit_store, records, &what, sink) {
            return rc;
        }
        landed += records.len();
        if !state.unit_stamp(Step::Records, unit) {
            super::warn(
                &q(&[
                    b"the checkpoint of unit '",
                    unit,
                    b"' cannot be written; a rerun repeats its batch",
                ]),
                sink,
            );
        }
        if env_bytes(TEST_STOP) == q(&[b"records-2-unit:", unit]) {
            sink.put(
                To::Err,
                &q(&[
                    b"ctx migrate: error: stopped between units by CTX_MIGRATE_TEST_STOP after the records-2 checkpoint of '",
                    unit,
                    b"' (ERR_INVALID_ARGUMENT)\n",
                ]),
            );
            return 1;
        }
    }
    for (ns, store, records, stamp) in [
        (STORE_NS, &store_ns, &store_records, b"@store".as_slice()),
        (IDEAS_NS, &ideas_ns, &idea_records, b"@ideas".as_slice()),
        (
            RHYTHM_NS,
            &rhythm_ns,
            &rhythm_records,
            b"@rhythm".as_slice(),
        ),
    ] {
        if ns == IDEAS_NS && !ideas_present {
            continue;
        }
        if state.unit_stamped(Step::Records, stamp) {
            continue;
        }
        let what = q(&[b"cannot land the migrated records of namespace '", ns, b"'"]);
        if let Err(rc) = land_batch(store, records, &what, sink) {
            return rc;
        }
        landed += records.len();
        if !state.unit_stamp(Step::Records, stamp) {
            super::warn(
                &q(&[
                    b"the checkpoint of namespace '",
                    ns,
                    b"' cannot be written; a rerun repeats its batch",
                ]),
                sink,
            );
        }
    }
    line(
        &q(&[
            b"  records-2: ",
            landed.to_string().as_bytes(),
            b" records landed through the record path, no traces",
        ]),
        sink,
    );
    0
}

fn delete_batch(
    store: &Store,
    keys: &[Vec<u8>],
    what: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    if keys.is_empty() {
        return Ok(());
    }
    let writes: Vec<Write> = keys
        .iter()
        .map(|k| Write::Delete {
            key: Key::new(k.clone()),
        })
        .collect();
    let refs: Vec<&Write> = writes.iter().collect();
    let batch = match encode(&refs) {
        Ok(b) => b,
        Err(_) => {
            return Err(super::refuse_now(
                2,
                INVALID,
                &q(&[b"cannot encode the cleanup batch for ", what]),
                sink,
            ))
        }
    };
    if let Err(f) = store.record_batch(&batch) {
        return Err(super::relay(what, &f, sink));
    }
    Ok(())
}

/// The dry run's and the run's line naming one standing old document: its record stands, it is
/// not a source, and the records step leaves it in place for the cleanup.
fn standing_old_document_line(key: &[u8], store: bool) -> Vec<u8> {
    let mut out = b"old document ".to_vec();
    if store {
        out.extend_from_slice(b"store ");
    }
    out.extend_from_slice(key);
    out.extend_from_slice(b": its record stands; it is not a source; left in place\n");
    out
}

/// Print one line for every standing old document: old unit documents whose unit record stands
/// and old store declarations whose `_decl/<name>` record stands.
pub(crate) fn print_standing_documents(p: &RecordsPlan, sink: &mut Output) {
    for key in &p.standing_unit_keys {
        sink.put(To::Out, &standing_old_document_line(key, false));
    }
    for key in &p.standing_store_keys {
        sink.put(To::Out, &standing_old_document_line(key, true));
    }
}

/// What cleanup does with one old document: remove it only when its record stands and the run's
/// own backup holds it byte equal; leave every other in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanupChoice {
    Remove,
    LeaveStandingNoCopy,
    LeaveNoRecord,
}

fn cleanup_choice(stands: bool, backup_holds_equal: bool) -> CleanupChoice {
    if !stands {
        CleanupChoice::LeaveNoRecord
    } else if backup_holds_equal {
        CleanupChoice::Remove
    } else {
        CleanupChoice::LeaveStandingNoCopy
    }
}

/// Whether the run's own backup copy holds the old document byte equal; a missing copy holds no
/// bytes and never matches.
fn backup_holds_equal(backup_copy: Option<&[u8]>, current: &[u8]) -> bool {
    backup_copy == Some(current)
}

fn left_reason(choice: CleanupChoice) -> &'static [u8] {
    match choice {
        CleanupChoice::LeaveNoRecord => {
            b"its record does not stand and the backup holds no byte-equal copy"
        }
        CleanupChoice::Remove | CleanupChoice::LeaveStandingNoCopy => {
            b"its record stands and the backup holds no byte-equal copy"
        }
    }
}

fn cleanup_left_document_line(key: &[u8], store: bool, reason: &[u8]) -> Vec<u8> {
    let mut out = b"records-cleanup: left old document ".to_vec();
    if store {
        out.extend_from_slice(b"store ");
    }
    out.extend_from_slice(key);
    out.extend_from_slice(b" in place: ");
    out.extend_from_slice(reason);
    out.push(b'\n');
    out
}

fn cleanup_left_rhythm_line(rel: &[u8]) -> Vec<u8> {
    q(&[
        b"records-cleanup: left old rhythm file ",
        rel,
        b" in place: the backup holds no byte-equal copy\n",
    ])
}

fn read_backup_file(backup: &[u8], rel: &[u8]) -> Option<Vec<u8>> {
    read_file(&q(&[backup, rel]))
}

/// Remove the old unit documents, the old store declaration keys, and the old rhythm files only
/// after the switch, and only where this run's own backup holds a byte-equal copy; every other
/// old document is left in place and named. Leaves the migrated records standing.
pub(crate) fn cleanup_old(
    d: &Drawer,
    app: &App,
    plan: &RecordsPlan,
    backup: &[u8],
    token: Option<&[u8]>,
    sink: &mut Output,
) -> i32 {
    let frozen = token.map(|t| t.to_vec());
    let unit_store = Store::open(&app.opened, &app.edge, UNIT_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let store_ns = Store::open(&app.opened, &app.edge, STORE_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let mut old_docs = 0usize;
    let mut left_lines: Vec<Vec<u8>> = Vec::new();

    let unit_keys = match unit_store.list(b"") {
        Ok(keys) => keys,
        Err(f) => return super::relay(b"cannot list the unit records for cleanup", &f, sink),
    };
    let unit_old: Vec<Vec<u8>> = unit_keys
        .into_iter()
        .filter(|k| super::key_split(k).is_some_and(|(_, rest)| old_unit_rest(&rest)))
        .collect();
    if !unit_old.is_empty() {
        let mut units: Vec<Vec<u8>> = unit_old
            .iter()
            .filter_map(|k| k.split(|&c| c == b'/').next().map(<[u8]>::to_vec))
            .collect();
        units.sort();
        units.dedup();
        let standing_units = match unit_records_present(&unit_store, &units, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let refs: Vec<&[u8]> = unit_old.iter().map(Vec::as_slice).collect();
        let currents = match unit_store.get_many(&refs) {
            Ok(v) => v,
            Err(f) => {
                return super::relay(b"cannot read the old unit documents for cleanup", &f, sink)
            }
        };
        let mut remove = Vec::new();
        for (key, current) in unit_old.iter().zip(currents) {
            let Some(current) = current else {
                continue;
            };
            let unit = key.split(|&c| c == b'/').next().unwrap_or(key);
            let stands = standing_units.contains(unit);
            let backed = read_backup_file(backup, &q(&[b"/records/unit/", key]));
            match cleanup_choice(stands, backup_holds_equal(backed.as_deref(), &current)) {
                CleanupChoice::Remove => remove.push(key.clone()),
                other => {
                    left_lines.push(cleanup_left_document_line(key, false, left_reason(other)))
                }
            }
        }
        if let Err(rc) = delete_batch(
            &unit_store,
            &remove,
            b"cannot remove the old unit documents",
            sink,
        ) {
            return rc;
        }
        old_docs += remove.len();
    }

    let store_keys = match store_ns.list(b"") {
        Ok(keys) => keys,
        Err(f) => return super::relay(b"cannot list the store records for cleanup", &f, sink),
    };
    let decl_old: Vec<Vec<u8>> = store_keys
        .into_iter()
        .filter(|k| k.starts_with(b"containers/") && !reserved(k))
        .collect();
    if !decl_old.is_empty() {
        let mut decl_keys: Vec<Vec<u8>> =
            decl_old.iter().filter_map(|k| decl_record_key(k)).collect();
        decl_keys.sort();
        decl_keys.dedup();
        let present = match decl_records_present(&store_ns, &decl_keys, sink) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let refs: Vec<&[u8]> = decl_old.iter().map(Vec::as_slice).collect();
        let currents = match store_ns.get_many(&refs) {
            Ok(v) => v,
            Err(f) => {
                return super::relay(
                    b"cannot read the old store declarations for cleanup",
                    &f,
                    sink,
                )
            }
        };
        let mut remove = Vec::new();
        for (key, current) in decl_old.iter().zip(currents) {
            let Some(current) = current else {
                continue;
            };
            let stands = decl_record_key(key).is_some_and(|dk| present.contains(&dk));
            let backed = read_backup_file(backup, &q(&[b"/records/store/", key]));
            match cleanup_choice(stands, backup_holds_equal(backed.as_deref(), &current)) {
                CleanupChoice::Remove => remove.push(key.clone()),
                other => left_lines.push(cleanup_left_document_line(key, true, left_reason(other))),
            }
        }
        if let Err(rc) = delete_batch(
            &store_ns,
            &remove,
            b"cannot remove the old store declarations",
            sink,
        ) {
            return rc;
        }
        old_docs += remove.len();
    }

    let mut old_rhythms = 0usize;
    for rel in &plan.old_rhythm_paths {
        let at = q(&[&d.root, b"/", rel]);
        let Some(bytes) = read_file(&at) else {
            continue;
        };
        let workspace = rel.starts_with(b".contexture/rhythms/");
        if workspace && bytes.starts_with(b"name:") {
            continue;
        }
        if !has_rhythm_header(&bytes) {
            continue;
        }
        let inside = rel.strip_prefix(b".contexture/").unwrap_or(rel);
        let backed = read_backup_file(backup, &q(&[b"/old-rhythms/", inside]));
        if backup_holds_equal(backed.as_deref(), &bytes) {
            if std::fs::remove_file(path_of(&at)).is_err() {
                return super::refuse_now(2, WRITE, &q(&[b"cannot remove '", &at, b"'"]), sink);
            }
            old_rhythms += 1;
        } else {
            left_lines.push(cleanup_left_rhythm_line(rel));
        }
    }
    let ext_dir = q(&[&d.dir, b"/extensions/rhythms"]);
    if is_dir(&ext_dir) {
        let remaining = std::fs::read_dir(path_of(&ext_dir))
            .map(|it| it.flatten().count())
            .unwrap_or(1);
        if remaining == 0 {
            let _ = remove_tree(&ext_dir);
        }
    }
    let mut summary = q(&[
        b"  records-cleanup: removed ",
        old_docs.to_string().as_bytes(),
        b" old documents and ",
        old_rhythms.to_string().as_bytes(),
        b" old rhythm files after the switch; the backup holds them",
    ]);
    if !left_lines.is_empty() {
        summary.extend_from_slice(b"; left ");
        summary.extend_from_slice(left_lines.len().to_string().as_bytes());
        summary.extend_from_slice(b" in place");
    }
    summary.push(b'\n');
    sink.put(To::Out, &summary);
    for l in &left_lines {
        sink.put(To::Out, l);
    }
    0
}

/// The records plan's summary for the backup manifest.
pub(crate) fn backup_counts(p: &RecordsPlan) -> (usize, usize) {
    (
        p.old_unit_keys.len() + p.old_store_keys.len() + p.old_idea_keys.len(),
        p.old_rhythm_paths.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::{
        backup_holds_equal, backup_records, cleanup_choice, cleanup_left_document_line,
        cleanup_left_rhythm_line, decl_record_key, gather_rhythms, is_current_record,
        kept_data_line, kept_data_modules, left_reason, print_standing_documents,
        split_store_decl_keys, split_unit_old_keys, standing_old_document_line, undeclared_modules,
        CleanupChoice, KeptData, RecordsPlan,
    };
    use crate::listing::Drawer;
    use crate::stream::Output;
    use ctx_storage::sys::{os_bytes, q};
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    fn put(at: &Path, body: &str) {
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(at, body).expect("write");
    }

    #[test]
    fn kept_data_of_an_uninstalled_extension_names_the_module_its_key_count_and_conversion() {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-kept-data-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        put(
            &root.join(".contexture/extensions/.state/retained/docs/data"),
            "root: .contexture/docs\nsuffix: .md\nkey: <repo>/<path...>\n",
        );
        put(
            &root.join(".contexture/extensions/.state/retained/docs/origin"),
            "package docs-discipline\nversion 1.15.1\nmodule docs docs\ndata-format docs 1\n",
        );
        for i in 1..=12 {
            put(
                &root.join(format!(".contexture/docs/workspace/doc-{i:02}.md")),
                &format!("@doc capability doc-{i:02}\n"),
            );
        }
        // The reserved areas and a file outside the suffix are no keys of the declaration.
        put(
            &root.join(".contexture/docs/_decl/doc.md"),
            "a declaration record\n",
        );
        put(
            &root.join(".contexture/docs/workspace/notes.txt"),
            "not a key\n",
        );
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        let kept = kept_data_modules(&drawer);
        assert_eq!(
            kept,
            vec![KeptData {
                module: b"docs".to_vec(),
                package: b"docs-discipline".to_vec(),
                version: b"1.15.1".to_vec(),
                format: Some(b"1".to_vec()),
                keys: 12,
            }]
        );
        let line = String::from_utf8(kept_data_line(&kept[0])).expect("utf8");
        assert_eq!(
            line,
            "  kept data of an uninstalled extension: docs holds 12 keys, kept by docs-discipline 1.15.1; it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then convert it with ctx migrate"
        );
        let positions: Vec<usize> = [
            "move the official catalog pin to the new release's tag",
            "ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>",
            "then ctx extension catalog update official",
            "install docs-discipline by name (ctx extension install docs-discipline)",
            "then convert it with ctx migrate",
        ]
        .iter()
        .map(|act| line.find(act).expect("route act"))
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "route act order");
        // A live module data file of the same namespace shadows the kept declaration.
        put(
            &root.join(".contexture/extensions/modules/docs/data"),
            "root: .contexture/docs\n",
        );
        assert!(kept_data_modules(&drawer).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kept_data_at_data_format_two_says_converted_and_nothing_owed() {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-kept-data-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        put(
            &root.join(".contexture/extensions/.state/retained/docs/data"),
            "root: .contexture/docs\nsuffix: .md\nkey: <repo>/<path...>\n",
        );
        put(
            &root.join(".contexture/extensions/.state/retained/docs/origin"),
            "package docs-discipline\nversion 1.16.1\nmodule docs docs\ndata-format docs 2\n",
        );
        for i in 1..=428 {
            put(
                &root.join(format!(".contexture/docs/workspace/doc-{i:03}.md")),
                &format!("@doc capability doc-{i:03}\n"),
            );
        }
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        let kept = kept_data_modules(&drawer);
        assert_eq!(
            kept,
            vec![KeptData {
                module: b"docs".to_vec(),
                package: b"docs-discipline".to_vec(),
                version: b"1.16.1".to_vec(),
                format: Some(b"2".to_vec()),
                keys: 428,
            }]
        );
        let converted = String::from_utf8(kept_data_line(&kept[0])).expect("utf8");
        assert_eq!(
            converted,
            "  kept data of an uninstalled extension: docs holds 428 keys, kept by docs-discipline 1.16.1; converted at data format 2; nothing owed"
        );
        assert!(!converted.contains("unconverted"));
        assert!(!converted.contains("ctx extension install"));
        assert!(!converted.contains("ctx migrate"));
        // A kept record with no data-format line stays unconverted and names the route in order.
        put(
            &root.join(".contexture/extensions/.state/retained/docs/origin"),
            "package docs-discipline\nversion 1.15.1\nmodule docs docs\n",
        );
        let kept = kept_data_modules(&drawer);
        assert_eq!(kept[0].format, None);
        let route = String::from_utf8(kept_data_line(&kept[0])).expect("utf8");
        assert_eq!(
            route,
            "  kept data of an uninstalled extension: docs holds 428 keys, kept by docs-discipline 1.15.1; it stays unconverted; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then convert it with ctx migrate"
        );
        let positions: Vec<usize> = [
            "move the official catalog pin to the new release's tag",
            "ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>",
            "then ctx extension catalog update official",
            "install docs-discipline by name (ctx extension install docs-discipline)",
            "then convert it with ctx migrate",
        ]
        .iter()
        .map(|act| route.find(act).expect("route act"))
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "route act order");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rhythm_files_of_extensions_are_current_payload_at_format_two_unless_a_migration_resumes() {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-kept-rhythm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        put(
            &root.join(".contexture/extensions/rhythms/work.md"),
            "@rhythm work\n  use when: a work request arrives\n  activation: auto\n  1. OPEN: begin\n",
        );
        put(
            &root.join(".contexture/extensions/.state/suite.files"),
            "package suite\nversion 1.0.0\ndata-format suite 1\nmodule suite suite\nfile rw-r--r-- 0:1 .contexture/extensions/rhythms/work.md\n",
        );
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        assert_eq!(gather_rhythms(&drawer, 1, false).files.len(), 1);
        // At format 2 a fresh run still gathers an old file with no rhythm record; a file whose
        // installed extension already has its rhythm record is current payload and skipped.
        assert_eq!(gather_rhythms(&drawer, 2, false).files.len(), 1);
        put(
            &root.join(".contexture/rhythms/suite/work.md"),
            "name: \"work\"\n",
        );
        assert_eq!(gather_rhythms(&drawer, 2, false).files.len(), 0);
        let resumed = gather_rhythms(&drawer, 2, true);
        // At record format 2 an old rhythm file whose record stands is a leftover, never a
        // source, even on a resumed run; the cleanup still counts it for its backup check.
        assert_eq!(resumed.files.len(), 0);
        assert_eq!(resumed.cleanup, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn payload_backup_copies_every_existing_payload_text_and_leaves_overlays_and_own_modules_alone()
    {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-payload-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut expected: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        for (rel, _) in crate::init::payload_texts() {
            // A pre-format-2 drawer carries no rhythm module data file: it is created, not replaced.
            if rel == b"modules/rhythm/data" {
                continue;
            }
            let old = q(&[b"old bytes of ", rel]);
            let at = q(&[b".contexture/", rel]);
            put(
                &root.join(String::from_utf8(at.clone()).expect("utf8")),
                std::str::from_utf8(&old).expect("utf8"),
            );
            expected.push((at, old));
        }
        let overlay = b"@append @laws\n  overlay-rule: a workspace rule\n";
        let own_module = b"# summary: the notes module\n# version: 0.1.0\n";
        put(
            &root.join("AGENTS.workspace.md"),
            std::str::from_utf8(overlay).expect("utf8"),
        );
        put(
            &root.join(".contexture/modules/notes/module"),
            std::str::from_utf8(own_module).expect("utf8"),
        );
        put(&root.join(".contexture/config"), "record.format: 1\n");
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        let backup = q(&[&drawer.dir, b"/backups/migrate-test"]);
        let plan = RecordsPlan {
            converted: Default::default(),
            unit_counts: BTreeMap::new(),
            old_unit_keys: Vec::new(),
            old_store_keys: Vec::new(),
            old_idea_keys: Vec::new(),
            standing_unit_keys: Vec::new(),
            standing_store_keys: Vec::new(),
            old_rhythm_paths: Vec::new(),
            left_rhythms: Vec::new(),
            old_rhythm_sources: 0,
            undeclared_modules: Vec::new(),
            kept_data: Vec::new(),
            cleanup_old_docs: 0,
            cleanup_old_rhythms: 0,
        };
        let mut sink = Output::capture();
        let app = crate::inputs::app(&drawer);
        backup_records(&drawer, &app, &plan, &backup, &mut sink).expect("payload backups");
        for (at, old) in &expected {
            let kept = q(&[&backup, b"/payload/", at]);
            let kept = PathBuf::from(String::from_utf8(kept).expect("utf8"));
            assert_eq!(std::fs::read(kept).expect("backup bytes"), *old);
        }
        for absent in [
            b"/payload/.contexture/modules/rhythm/data".as_slice(),
            b"/payload/AGENTS.workspace.md".as_slice(),
            b"/payload/.contexture/modules/notes/module".as_slice(),
            b"/payload/.contexture/config".as_slice(),
        ] {
            let at = PathBuf::from(String::from_utf8(q(&[&backup, absent])).expect("utf8"));
            assert!(!at.exists());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kept_data_of_an_uninstalled_extension_is_not_an_undeclared_module_but_an_installed_one_is() {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-undeclared-extension-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The Windows format 0 policy leaves a shipped shell extension uninstalled with its data
        // kept: its data root holds a file, its module folder keeps its law part, and no live
        // install record names the module.
        put(
            &root.join(".contexture/docs/probe/probe.md"),
            "A doc kept across the migration.\n",
        );
        put(
            &root.join(".contexture/extensions/modules/docs/laws"),
            "a law part left beside the kept data\n",
        );
        put(
            &root.join(".contexture/extensions/.state/retained/docs/data"),
            "root: .contexture/docs\n",
        );
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        assert!(undeclared_modules(&drawer).is_empty());
        // A live install record naming the module makes the same data an installed module's
        // undeclared data, and it refuses as before.
        put(
            &root.join(".contexture/extensions/.state/docs-discipline.files"),
            "package docs-discipline\nversion 1.13.0\nkind feature\nmodule docs docs\n",
        );
        assert_eq!(undeclared_modules(&drawer), vec![b"docs".to_vec()]);
        // A workspace module holding data and declaring nothing still refuses as before.
        put(
            &root.join(".contexture/modules/notes/module"),
            "# summary: the notes module\n",
        );
        put(
            &root.join(".contexture/notes/one.md"),
            "an undeclared record\n",
        );
        assert_eq!(
            undeclared_modules(&drawer),
            vec![b"docs".to_vec(), b"notes".to_vec()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn standing_old_documents_are_leftovers_never_sources_and_new_records_are_never_sources() {
        // A unit record stands for u; w has no unit record, so its old state is a source.
        let keys = vec![
            b"u/state".to_vec(),
            b"u/journal".to_vec(),
            b"u/lanes/work/recipe".to_vec(),
            b"w/state".to_vec(),
        ];
        let mut standing_units = BTreeSet::new();
        standing_units.insert(b"u".to_vec());
        let (sources, standing) = split_unit_old_keys(&keys, &standing_units);
        assert_eq!(sources, vec![b"w/state".to_vec()]);
        assert_eq!(
            standing,
            vec![
                b"u/state".to_vec(),
                b"u/journal".to_vec(),
                b"u/lanes/work/recipe".to_vec()
            ]
        );
        // A _decl/<name> record stands for containers/detail; containers/memo has none.
        assert_eq!(
            decl_record_key(b"containers/detail"),
            Some(b"_decl/detail".to_vec())
        );
        assert_eq!(decl_record_key(b"detail/one"), None);
        let decl_keys = vec![b"containers/detail".to_vec(), b"containers/memo".to_vec()];
        let mut standing_decls = BTreeSet::new();
        standing_decls.insert(b"containers/detail".to_vec());
        let (sources, standing) = split_store_decl_keys(&decl_keys, &standing_decls);
        assert_eq!(sources, vec![b"containers/memo".to_vec()]);
        assert_eq!(standing, vec![b"containers/detail".to_vec()]);
        // A new-format record carrying _version is never a source; an old document whose block
        // holds a _version: line is still an old document.
        let current =
            b"statement: \"a fact\"\nstatus: \"stands\"\n_change: \"not_said\"\n_version: \"2\"\n";
        assert!(is_current_record(current));
        let old = b"@state\n```text\n_version: \"1\"\n_change: \"not_said\"\n```\n";
        assert!(!is_current_record(old));
    }

    #[test]
    fn cleanup_removes_only_backed_equal_old_documents_and_names_the_rest() {
        assert_eq!(cleanup_choice(true, true), CleanupChoice::Remove);
        assert_eq!(
            cleanup_choice(true, false),
            CleanupChoice::LeaveStandingNoCopy
        );
        assert_eq!(cleanup_choice(false, true), CleanupChoice::LeaveNoRecord);
        assert!(backup_holds_equal(Some(b"old bytes"), b"old bytes"));
        assert!(!backup_holds_equal(Some(b"old bytes"), b"new bytes"));
        assert!(!backup_holds_equal(None, b"old bytes"));
        assert_eq!(
            String::from_utf8(standing_old_document_line(b"active-recency/state", false))
                .expect("utf8"),
            "old document active-recency/state: its record stands; it is not a source; left in place\n"
        );
        assert_eq!(
            String::from_utf8(standing_old_document_line(b"containers/detail", true))
                .expect("utf8"),
            "old document store containers/detail: its record stands; it is not a source; left in place\n"
        );
        assert_eq!(
            String::from_utf8(cleanup_left_document_line(
                b"active-recency/state",
                false,
                left_reason(cleanup_choice(true, false)),
            ))
            .expect("utf8"),
            "records-cleanup: left old document active-recency/state in place: its record stands and the backup holds no byte-equal copy\n"
        );
        assert_eq!(
            String::from_utf8(cleanup_left_document_line(
                b"containers/detail",
                true,
                left_reason(cleanup_choice(true, false)),
            ))
            .expect("utf8"),
            "records-cleanup: left old document store containers/detail in place: its record stands and the backup holds no byte-equal copy\n"
        );
        assert_eq!(
            String::from_utf8(cleanup_left_rhythm_line(
                b".contexture/extensions/rhythms/work.md"
            ))
            .expect("utf8"),
            "records-cleanup: left old rhythm file .contexture/extensions/rhythms/work.md in place: the backup holds no byte-equal copy\n"
        );
        let plan = RecordsPlan {
            converted: Default::default(),
            unit_counts: BTreeMap::new(),
            old_unit_keys: vec![b"active-recency/state".to_vec()],
            old_store_keys: vec![b"containers/detail".to_vec()],
            old_idea_keys: Vec::new(),
            standing_unit_keys: vec![b"active-recency/state".to_vec()],
            standing_store_keys: vec![b"containers/detail".to_vec()],
            old_rhythm_paths: Vec::new(),
            left_rhythms: Vec::new(),
            old_rhythm_sources: 0,
            undeclared_modules: Vec::new(),
            kept_data: Vec::new(),
            cleanup_old_docs: 2,
            cleanup_old_rhythms: 0,
        };
        let mut sink = Output::capture();
        print_standing_documents(&plan, &mut sink);
        assert_eq!(
            String::from_utf8(sink.out_text().to_vec()).expect("utf8"),
            "old document active-recency/state: its record stands; it is not a source; left in place\nold document store containers/detail: its record stands; it is not a source; left in place\n"
        );
        // Standing leftovers alone ask for the cleanup, never for the records step.
        assert!(!plan.has_old_data());
        assert!(plan.cleanup_needed());
        let mut with_source = plan;
        with_source.old_unit_keys.push(b"w/state".to_vec());
        assert!(with_source.has_old_data());
    }
}
