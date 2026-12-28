//! The format 2 step of ctx migrate: the unit module's own records, the store's declarations
//! and records (details among them), the ideas, the rhythm files, and each unit's last stamp
//! converted by `ctx_core::unit_records::convert` and landed through the shared record path
//! under the migration's freeze held as a value. The dry run prints the conversion counts with
//! every drop named, the renames listed, the modules declaring nothing named, and writes
//! nothing. The backup holds every old unit state and every old rhythm file before any write;
//! per-unit checkpoints let a killed run resume at the next unit. Old documents and old rhythm
//! files are removed only after the format switch, the backup holding them.

use std::collections::BTreeMap;

use ctx_core::contract::{Key, Write};
use ctx_core::store_rule::key::seg_ok;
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

/// The builtin unit module's data declaration as the binary ships it: the record key pattern
/// `<unit...>` admitting a unit's own record and its nested records.
const UNIT_DATA: &[u8] = include_bytes!("../../../../.contexture/modules/unit/data");
/// The rhythm module's data declaration as the binary ships it.
const RHYTHM_DATA: &[u8] = include_bytes!("../../../../.contexture/modules/rhythm/data");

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

/// The conversion preview and the cleanup facts the plan carries for the records step.
pub(crate) struct RecordsPlan {
    pub(crate) converted: Migrated,
    pub(crate) unit_counts: BTreeMap<Vec<u8>, UnitRecordCounts>,
    pub(crate) old_unit_keys: Vec<Vec<u8>>,
    pub(crate) old_store_keys: Vec<Vec<u8>>,
    pub(crate) old_idea_keys: Vec<Vec<u8>>,
    pub(crate) old_rhythm_paths: Vec<Vec<u8>>,
    pub(crate) left_rhythms: Vec<Vec<u8>>,
    pub(crate) undeclared_modules: Vec<Vec<u8>>,
    pub(crate) cleanup_old_docs: usize,
    pub(crate) cleanup_old_rhythms: usize,
}

impl RecordsPlan {
    pub(crate) fn cleanup_needed(&self) -> bool {
        self.cleanup_old_docs > 0 || self.cleanup_old_rhythms > 0
    }

    pub(crate) fn has_old_data(&self) -> bool {
        !self.old_unit_keys.is_empty()
            || !self.old_store_keys.is_empty()
            || !self.old_idea_keys.is_empty()
            || self.old_rhythm_paths.len() > self.left_rhythms.len()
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

/// Every old rhythm file the drawer holds: the workspace's flat `.contexture/rhythms` files and
/// the installed `.contexture/extensions/rhythms` files with their resolved owner. A workspace
/// file already holding a migrated record (`name:`) is skipped on a resumed run. A workspace or
/// extension file without a `@rhythm` header is no rhythm: it is named for the dry run and left in
/// place, never counted for the cleanup. A converted workspace rhythm file is rewritten in place
/// by the record landing and needs no removal, so only the extension rhythm files with a header
/// are counted for the cleanup here.
fn gather_rhythms(d: &Drawer) -> Rhythms {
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
        let rel = q(&[b".contexture/extensions/rhythms/", &name]);
        paths.push(rel.clone());
        if !has_rhythm_header(&bytes) {
            left.push(rel);
            continue;
        }
        ext_cleanup = ext_cleanup.saturating_add(1);
        let owner = match extension_owner(d, &name) {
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

/// One unit's old artifacts as stored today, and its old keys.
fn gather_units(
    app: &App,
    store: &Store,
    keys: &super::Keys,
    sink: &mut Output,
) -> Result<GatheredUnits, i32> {
    let mut units: Vec<(Vec<u8>, OldUnit)> = Vec::new();
    let mut old_keys: Vec<Vec<u8>> = Vec::new();
    for unit in &keys.units {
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
/// with their keys and bytes.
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

/// The old store declarations (`containers/<name>` keys) and records, plus every old key.
fn gather_store(app: &App, help: bool, sink: &mut Output) -> Result<GatheredStore, i32> {
    let (all, keys) = gather_namespace(app, b"store", None, help, sink)?;
    let mut declarations = Vec::new();
    let mut records = Vec::new();
    for art in all {
        if art.key.starts_with(b"containers/") {
            declarations.push(art);
        } else {
            records.push(art);
        }
    }
    Ok((declarations, records, keys))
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

/// The dry run's records plan: gather and convert the old shapes when the drawer is still at
/// format 1 (or the records step was not stamped), scan what cleanup will remove, and count the
/// modules declaring nothing.
pub(crate) fn plan_records(
    d: &Drawer,
    app: &App,
    store: &Store,
    keys: &super::Keys,
    format: u64,
    help: bool,
    sink: &mut Output,
) -> Result<RecordsPlan, i32> {
    let rhythms = gather_rhythms(d);
    let old_rhythm_paths = rhythms.paths;
    let left_rhythms = rhythms.left;
    let cleanup_old_rhythms = rhythms.cleanup;
    let undeclared = undeclared_modules(d);
    let pre_unit = if format >= 2 {
        old_unit_keys_in_store(app, help)
    } else {
        Vec::new()
    };
    let pre_store_decls = if format >= 2 {
        old_store_decl_keys(app, help)
    } else {
        Vec::new()
    };
    // Format 2 is written by the switch after the conversion, except a shell-era step's own
    // stamp; a format 2 drawer with no old shape left is already converted.
    let convert_now = format < 2
        || !pre_unit.is_empty()
        || !pre_store_decls.is_empty()
        || !rhythms.files.is_empty();
    let mut converted = Migrated::default();
    let old_unit_keys: Vec<Vec<u8>>;
    let old_store_keys: Vec<Vec<u8>>;
    let mut old_idea_keys = Vec::new();

    if convert_now {
        let (units, unit_keys) = gather_units(app, store, keys, sink)?;
        old_unit_keys = unit_keys;
        let (store_declarations, store_records, store_keys) = gather_store(app, help, sink)?;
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
    } else {
        // The records are already converted: cleanup only needs to know what old documents and
        // old declarations still stand.
        old_unit_keys = pre_unit;
        old_store_keys = pre_store_decls;
    }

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
        old_rhythm_paths,
        left_rhythms,
        undeclared_modules: undeclared,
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

/// Back up every old unit document, store declaration and record, idea, rhythm file, and the
/// builtin module data files the records step replaces, under the migration's backup folder
/// before any write or removal.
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
    for rel in [
        b".contexture/modules/unit/data".as_slice(),
        b".contexture/modules/rhythm/data".as_slice(),
    ] {
        let from = q(&[&d.root, b"/", rel]);
        let Some(bytes) = read_file(&from) else {
            continue;
        };
        let at = q(&[
            dir,
            b"/modules/",
            rel.strip_prefix(b".contexture/modules/").unwrap_or(rel),
        ]);
        if !ensure_parent(&at) || std::fs::write(path_of(&at), &bytes).is_err() {
            return Err(super::refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &from, b"' up"]),
                sink,
            ));
        }
    }
    Ok(())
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
    if let Err(rc) = write_module_data(b".contexture/modules/unit/data", UNIT_DATA, d, sink) {
        return rc;
    }
    if let Err(rc) = write_module_data(b".contexture/modules/rhythm/data", RHYTHM_DATA, d, sink) {
        return rc;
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

/// Remove the old unit documents, the old store declaration keys, the old installed rhythm
/// files, and the old workspace rhythm files that converted to no rhythm, only after the switch;
/// the backup holds them. Leaves the migrated records standing.
pub(crate) fn cleanup_old(d: &Drawer, app: &App, token: Option<&[u8]>, sink: &mut Output) -> i32 {
    let frozen = token.map(|t| t.to_vec());
    let unit_store = Store::open(&app.opened, &app.edge, UNIT_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let store_ns = Store::open(&app.opened, &app.edge, STORE_NS)
        .with_help(false)
        .with_freeze(frozen.clone());
    let mut old_docs = 0usize;
    let unit_keys = match unit_store.list(b"") {
        Ok(keys) => keys,
        Err(f) => return super::relay(b"cannot list the unit records for cleanup", &f, sink),
    };
    let unit_old: Vec<Vec<u8>> = unit_keys
        .into_iter()
        .filter(|k| super::key_split(k).is_some_and(|(_, rest)| old_unit_rest(&rest)))
        .collect();
    if let Err(rc) = delete_batch(
        &unit_store,
        &unit_old,
        b"cannot remove the old unit documents",
        sink,
    ) {
        return rc;
    }
    old_docs += unit_old.len();
    let store_keys = match store_ns.list(b"") {
        Ok(keys) => keys,
        Err(f) => return super::relay(b"cannot list the store records for cleanup", &f, sink),
    };
    let decl_old: Vec<Vec<u8>> = store_keys
        .into_iter()
        .filter(|k| k.starts_with(b"containers/") && !reserved(k))
        .collect();
    if let Err(rc) = delete_batch(
        &store_ns,
        &decl_old,
        b"cannot remove the old store declarations",
        sink,
    ) {
        return rc;
    }
    old_docs += decl_old.len();

    let mut old_rhythms = 0usize;
    let ext_dir = q(&[&d.dir, b"/extensions/rhythms"]);
    let mut kept_ext = false;
    if is_dir(&ext_dir) {
        for (at, bytes) in flat_files(&ext_dir) {
            if !has_rhythm_header(&bytes) {
                kept_ext = true;
                continue;
            }
            if std::fs::remove_file(path_of(&at)).is_err() {
                return super::refuse_now(2, WRITE, &q(&[b"cannot remove '", &at, b"'"]), sink);
            }
            old_rhythms += 1;
        }
        if !kept_ext {
            let _ = remove_tree(&ext_dir);
        }
    }
    let ws_dir = q(&[&d.dir, b"/rhythms"]);
    for (at, bytes) in flat_files(&ws_dir) {
        if bytes.starts_with(b"name:") || !has_rhythm_header(&bytes) {
            continue;
        }
        if std::fs::remove_file(path_of(&at)).is_err() {
            return super::refuse_now(2, WRITE, &q(&[b"cannot remove '", &at, b"'"]), sink);
        }
        old_rhythms += 1;
    }
    line(
        &q(&[
            b"  records-cleanup: removed ",
            old_docs.to_string().as_bytes(),
            b" old documents and ",
            old_rhythms.to_string().as_bytes(),
            b" old rhythm files after the switch; the backup holds them",
        ]),
        sink,
    );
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
    use super::undeclared_modules;
    use crate::listing::Drawer;
    use ctx_storage::sys::{os_bytes, q};
    use std::path::Path;

    fn put(at: &Path, body: &str) {
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(at, body).expect("write");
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
}
