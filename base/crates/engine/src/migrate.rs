//! ctx migrate: the workspace format migration. It reads the drawer's record format and the
//! ctx version that stamped it, plans the steps (a shell-era drawer's format 0 step, the
//! record's root move, the pointer rewrite, the records conversion, the extension data formats,
//! the format stamp, and the old-document cleanup, in that order), prints every step's changes,
//! and on a run holds the storage layer's moving freeze with its token, backs the changed data
//! up, runs the steps, and stamps each one so an interrupted run resumes from the last
//! stamped step. The record format step seeds this binary's own payload texts (the core law
//! source, the builtin modules' files, the storage schema, and the onboarding text) through ctx
//! init's one seed function, replaces contexture's own root loaders with this binary's loader and
//! stages it for a foreign AGENTS.md, and composes the law layer before it writes the format
//! stamp. An
//! upgrade hook runs under the held freeze and hands its record writes back on standard output;
//! the migration lands each list through the shared record door before it stamps the module's
//! number. A drawer newer than this ctx is refused by the drawer lookup,
//! naming the ctx that wrote it; a shell-era drawer on the last in-drawer release (the v0.89
//! line) is accepted by the format 0 step, and an older one is refused naming its release's
//! Updating guide.

use std::ffi::OsString;
use std::process::{Command, Stdio};

use ctx_record::store::Store;
use ctx_storage::conf::{self, Line};
use ctx_storage::flags;
use ctx_storage::sys::{
    copy_file, copy_tree, decode_path, env_bytes, is_dir, is_file, local_time, logical,
    long_path_refusal, lstat, mkdir_p, names, os_bytes, path_of, placed, q, remove_tree,
    searchable,
};

use crate::discovery::{is_builtin, name_ok};
use crate::listing::Drawer;
use crate::refuse;
use crate::stream::{Output, To};

mod records;
mod upgrade;

/// The ctx version every format stamp records.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const FORMAT_KEY: &[u8] = b"record.format";
const WRITTEN_KEY: &[u8] = b"record.written-by";

/// The unit record's roots as the builtin declaration names them: the current root and the
/// deprecated fallback. The plan reads both so a unit held in both is refused before any move.
const UNITS_ROOT: &[u8] = b".contexture/units";
const FALLBACK_ROOT: &[u8] = b".contexture/sessions";

/// The shell era engine entry, the drawer shape's format 0 marker. The exact line stands as a
/// machine-text census row: the plan and refusals name the runtime without repeating the path.
const ENTRY: &[u8] = b".contexture/ctx";
const ENTRY_EXE: &[u8] = b".contexture/ctx.exe";
const CATALOG: &[u8] = b".contexture/catalog";

/// The runtime copies a v0.89 line drawer carries, relative to its root: the in-drawer engine,
/// the storage core with its five placed names, the core law source and the four builtin module
/// folders (the unit data program among them), ONBOARDING, and the vendored catalog copy. The
/// config library, the installer and the uninstaller the older task list names left the payload
/// before v0.89, so the v0.89 archive is the list's source.
const RUNTIME: &[&[u8]] = &[
    ENTRY,
    ENTRY_EXE,
    b".contexture/storage",
    b".contexture/laws",
    b".contexture/ONBOARDING.md",
    b".contexture/modules/unit",
    b".contexture/modules/lane",
    b".contexture/modules/rhythm",
    b".contexture/modules/store",
    CATALOG,
];

/// The five extensions the v0.89 line's official catalog ships: their sources refresh to the
/// official catalog at the drawer's release tag, while a path source stays as the workspace
/// declared it.
const SHIPPED: &[&[u8]] = &[
    b"docs-discipline",
    b"ast-doc-graph",
    b"git",
    b"starter-rhythms",
    b"toolchain-filters",
];

/// The two tokens a shell era workspace module's config verb carries: the sourced library and
/// the function it calls. The native engine retired both; the port is the '# config: owner'
/// manifest line that MODULE_CONFIG_DECLARED names.
const CONFIG_LIB: &[u8] = b"config-lib";
const CONFIG_OWNER: &[u8] = b"config_owner_verb";

const LF_FILE: &[u8] = b".gitattributes";
const SHELL_MARKER: &[u8] = b"shell-era";
const SKIP_HOOKS: &str = "CTX_MIGRATE_REINSTALL";
const TEST_STOP: &str = "CTX_MIGRATE_TEST_STOP";

const USAGE: &[u8] = b"usage: ctx migrate [--dry-run]

Migrates the workspace's record to this ctx's format: a shell-era drawer's format 0 step
(the last in-drawer release, the v0.89 line, is accepted), the runtime anchor step (a current
drawer whose runtime entries are links that still resolve but are not the anchor shape, the
seven as absolute links of their own, takes the one absolute link `.contexture/runtime` and the
seven entries relative to it, record.format staying 1; a drawer whose seven relative links hang
on a missing or dangling anchor still reads and writes its record, since the core file driver is
called in process, but this verb refuses before the plan naming the one re-point, because the
freeze it holds and the hooks it runs start through the placed storage tools), the
record's root move (every unit still in the storage layer's deprecated root moves whole), the
pointer rewrite (every REF and REFS value in an old form becomes its full address), and the
format stamp (record.format 1 and the writing ctx version). The format 0 step backs the runtime
copies up and removes them, rewrites the package lines as extension lines and refreshes the
shipped extensions' sources to the official catalog at the drawer's release tag, reinstalls the
installed extensions from their sources with their data kept and leaves an unmet one
uninstalled with its data kept and named (on Windows the five shipped shell extensions are among
those left uninstalled, their data kept and named, since the Windows host does not carry them),
rewrites the root loaders and the staged loader to ctx
compose, seeds the LF block once through ctx init's function, and recomposes. An older drawer is
refused, naming its release's Updating guide. A current drawer's installed modules are compared
too: a module whose manifest's '# data-format: <n>' is higher than its install record's line runs
its '# hook: upgrade <program>' after the backup, under the module's own tag and folder, and the
record takes the new number; a lower number refuses naming both, and a rise with no upgrade hook
refuses. The record's steps run in this order: records-2 (convert the unit module's records and
the old rhythm files), extension-data-format (run each module's upgrade hook under the held
freeze, land the record lists the hook returns on standard output in the private door's wire
form through the shared record door with the freeze token as a value, then stamp the module's
number), record-format (seed the binary's own payload texts, the core law source, the builtin
modules' files, the storage schema, and the onboarding text, compose the law layer, write
record.format 2 and the writing ctx version, and replace every root loader that is contexture's
own, AGENTS.md and regular root copies such as CLAUDE.md or GEMINI.md whose first line is the
contexture loader, with this ctx's loader, backing the old bytes up under the backup's root/
folder; symbolic links stay as they are; a foreign AGENTS.md is kept untouched and this ctx's
loader is staged at .contexture/tmp/AGENTS.loader.md as ctx init does; a workspace at record
format 2 whose loader is still old is put right by this step; the dry run and the run name each
loader file and what becomes of it), and records-cleanup (remove the old documents, old
rhythm files, and old extension data after the switch only where that run's backup holds them byte
equal, leaving and naming every other; the backup holds what it removes). At record format 2 an
old document whose record stands (a unit's old documents beside the unit record, or a store
containers/<name> declaration beside its _decl/<name> record) is a leftover, never a source: the
dry run and the run name it on an old document <unit or key> line saying its record stands, it is
not a source, and it is left in place. A refused landing leaves the step unstamped and record.format 1, so a rerun
resumes. A rerun refused at the storage freeze prints the resolver's own reason and says to run
ctx migrate again. A workspace module outside the four builtins is kept untouched; one whose config script
sources config-lib for config_owner_verb refuses the plan, naming the '# config: owner' port,
until it is ported or disabled by name. On a run it holds the storage layer's moving freeze (an
upgrade hook format holds it too), backs the changed data up, runs the steps, and stamps each
completed step, so an interrupted run resumes from its last stamped step. A drawer newer than
this ctx refuses, naming the ctx that wrote it. A format 0 run closes with the scoped renormalize command that stages the covered paths
for the team commit; the migration never touches the git index.

options:
  --dry-run    print the plan and each step's changes, writing nothing
  --help, -h   print this usage message and exit
";

const INVALID: &[u8] = b"ERR_INVALID_ARGUMENT";
const WRITE: &[u8] = b"ERR_STORAGE_WRITE";
const UNSUPPORTED: &[u8] = b"ERR_CAPABILITY_UNSUPPORTED";
const TRANSITION: &[u8] = b"ERR_INVALID_TRANSITION";

/// A step of the migration, in run order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    RuntimeAnchor,
    RootMove,
    PointerRewrite,
    FormatZero,
    Records,
    ExtensionFormats,
    RecordFormat,
    Cleanup,
}

impl Step {
    fn id(self) -> &'static [u8] {
        match self {
            Step::RuntimeAnchor => b"runtime-anchor",
            Step::RootMove => b"root-move",
            Step::PointerRewrite => b"pointer-rewrite",
            Step::FormatZero => b"format-0",
            Step::Records => b"records-2",
            Step::RecordFormat => b"record-format",
            Step::Cleanup => b"records-cleanup",
            Step::ExtensionFormats => b"extension-data-format",
        }
    }
}

/// One artifact holding an old pointer, as the plan found it.
struct Held {
    unit: Vec<u8>,
    key: Vec<u8>,
    count: usize,
}

/// A drawer's parsed version header: the numeric parts and its `vX.Y.Z` text.
#[derive(Clone, PartialEq, Eq)]
struct Ver {
    major: u64,
    minor: u64,
    patch: u64,
    text: Vec<u8>,
}

/// One installed extension as the format 0 step will handle it.
struct Ext {
    name: Vec<u8>,
    version: Vec<u8>,
    /// the install record's kind: feature or driver
    kind: Vec<u8>,
    /// the line source the workspace keeps after the step, empty when no source is known
    final_source: Vec<u8>,
    /// the local folder to reinstall from, when the source is a folder or the vendored catalog
    local: Option<Vec<u8>>,
}

/// One declared extension line the plan read, extension or the retired package form.
struct Decl {
    name: Vec<u8>,
    value: Vec<u8>,
}

/// The LF block's plan: seed the bytes, or the file already holds it whole.
enum Lf {
    Seed,
    Whole,
}

/// The official catalog's shape after the workspace's catalog.official line is read: a GitHub
/// repository and folder, a local folder, or the binary's default repository. A git URL address
/// falls back to the default, since its catalog cannot carry ./ entries and the extension source
/// grammar has no URL plus subfolder form.
#[derive(Clone, PartialEq, Eq)]
enum Official {
    GitHub(Vec<u8>),
    Folder(Vec<u8>),
}

/// The shell era step's plan: the accepted version and every change it will make.
struct Shell {
    version: Vec<u8>,
    official: Official,
    loaders: Vec<Vec<u8>>,
    package_lines: Vec<Decl>,
    declared: Vec<Decl>,
    ext: Vec<Ext>,
    lf: Lf,
    runtime: Vec<Vec<u8>>,
    catalog_keep: bool,
    /// the workspace modules outside the four builtins the step keeps untouched
    workspace: Vec<Vec<u8>>,
}

/// One installed module whose data format the manifest and the install record disagree on: a
/// higher manifest number runs the module's upgrade hook after the backup, a missing record line
/// only writes the number the manifest declares.
struct ExtFormat {
    /// the installed extension's record file
    file: Vec<u8>,
    /// the installed module name and folder
    module: Vec<u8>,
    recorded: Option<Vec<u8>>,
    declared: Vec<u8>,
    upgrade: bool,
}

/// The plan: the units seen, the units in the deprecated root, the artifacts to rewrite, the
/// stamped version found, the steps in order, and the shell era step's detail.
struct Plan {
    units: Vec<Vec<u8>>,
    root_units: Vec<Vec<u8>>,
    both_roots: Vec<Vec<u8>>,
    rewrites: Vec<Held>,
    format: u64,
    written: Option<Vec<u8>>,
    steps: Vec<Step>,
    shell: Option<Shell>,
    formats: Vec<ExtFormat>,
    records: Option<records::RecordsPlan>,
    loaders: Option<LoaderPlan>,
}

/// What the record-format step does with one loader file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoaderAction {
    Replace,
    Current,
    Foreign,
    Symlink,
    Create,
}

/// One loader file the record-format step names in the dry run and acts on when needed.
struct LoaderEntry {
    /// the path relative to the workspace root
    rel: Vec<u8>,
    /// the file's full path
    at: Vec<u8>,
    action: LoaderAction,
    /// a symbolic link's target text when the entry is a link
    target: Option<Vec<u8>>,
}

/// The record-format step's loader work: every root loader copy, AGENTS.md by ctx init's
/// disposition, and the staged loader. Only replacements, a created AGENTS.md, and staging the
/// loader for a foreign AGENTS.md carry work; current bytes, symlinks, and a foreign AGENTS.md
/// itself are kept.
struct LoaderPlan {
    entries: Vec<LoaderEntry>,
    /// a foreign AGENTS.md with no staged loader yet, so this step writes it at the staged path
    stage_create: bool,
}

impl LoaderPlan {
    fn has_work(&self) -> bool {
        self.stage_create
            || self
                .entries
                .iter()
                .any(|e| matches!(e.action, LoaderAction::Replace | LoaderAction::Create))
    }
}

impl Plan {
    fn has_record_steps(&self) -> bool {
        self.steps.iter().any(|s| {
            matches!(
                s,
                Step::RootMove | Step::PointerRewrite | Step::Records | Step::Cleanup
            )
        })
    }
}

/// One refusal line, printed, and its exit code.
fn refuse_now(rc: i32, code: &[u8], msg: &[u8], sink: &mut Output) -> i32 {
    sink.put(To::Err, &refuse::line(b"ctx migrate", Some(code), msg));
    rc
}

/// A storage refusal relayed under the migration's label, its code kept.
fn relay(what: &[u8], f: &ctx_record::store::Fail, sink: &mut Output) -> i32 {
    let line = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    let line = line
        .strip_prefix(b"driver-resolver: ERROR: ")
        .unwrap_or(line);
    let mut out = q(&[b"ctx migrate: error: ", what, b": ", line]);
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    sink.put(To::Err, &out);
    f.rc
}

fn warn(msg: &[u8], sink: &mut Output) {
    sink.put(To::Err, &q(&[b"ctx migrate: note: ", msg, b"\n"]));
}

pub fn main(
    d: &Drawer,
    app: &crate::inputs::App,
    format: u64,
    args: &[OsString],
    sink: &mut Output,
) -> i32 {
    // The freeze's pass is a value handed to the migration's resolver child alone, never an
    // inherited environment token; clear any ambient one so no child sees it.
    std::env::remove_var("CTX_STORAGE_MOVE");
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let (mut dry, mut help) = (false, false);
    for one in &a {
        match flags::classify(one) {
            flags::Kind::Flag {
                name: b"dry-run",
                value: None,
            } if !dry => dry = true,
            flags::Kind::Flag {
                name: b"help",
                value: None,
            }
            | flags::Kind::Short(b"-h")
                if !help =>
            {
                help = true
            }
            _ => {
                return refuse_now(
                    1,
                    INVALID,
                    &q(&[
                        b"unknown argument '",
                        one,
                        b"' (ctx migrate takes --dry-run)",
                    ]),
                    sink,
                )
            }
        }
    }
    if help {
        if a.len() > 1 {
            return refuse_now(1, INVALID, b"help is ctx migrate --help alone", sink);
        }
        sink.put(To::Out, USAGE);
        return 0;
    }
    let state = State::new(d);
    if let Some(line) = long_path_refusal(b"the workspace", &d.root) {
        return refuse_now(1, INVALID, &line, sink);
    }
    if let Some(line) = long_path_refusal(b"the runtime anchor", &crate::anchor::anchor_at(&d.dir))
    {
        return refuse_now(1, INVALID, &line, sink);
    }
    if let Some(line) = long_path_refusal(b"the migration's state", &state.dir) {
        return refuse_now(1, INVALID, &line, sink);
    }
    if let Some(line) = long_path_refusal(b"the migration's backup", &backup_root(d)) {
        return refuse_now(1, INVALID, &line, sink);
    }
    if format == 0 || state.pending() {
        shell_era(d, app, dry, &state, sink)
    } else {
        // The one re-point is the unix link shape's remedy: record reads and writes need no
        // anchor, since the core file driver is called in process, but the freeze and hooks this
        // verb starts through the placed entries do; on Windows the entries are plain files that
        // hold their own bytes, so a missing anchor leaves those started tools able to run and
        // the plan runs without the anchor step rather than refusing.
        #[cfg(unix)]
        if let Some(line) = crate::anchor::repair_line(&d.dir) {
            return refuse_now(2, b"ERR_DRIVER_NOT_FOUND", &line, sink);
        }
        #[cfg(not(unix))]
        let _ = crate::anchor::repair_line(&d.dir);
        current(d, app, dry, &state, sink)
    }
}

/// A unit-scoped view of the record's keys.
struct Keys {
    units: Vec<Vec<u8>>,
    by_unit: std::collections::BTreeMap<Vec<u8>, Vec<Vec<u8>>>,
}

fn key_split(key: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let slash = key.iter().position(|&c| c == b'/')?;
    if slash == 0 || slash + 1 >= key.len() {
        return None;
    }
    Some((key[..slash].to_vec(), key[slash + 1..].to_vec()))
}

fn refs_artifact(rest: &[u8]) -> bool {
    matches!(rest, b"backlog" | b"knowledge" | b"journal")
        || (rest.starts_with(b"lanes/")
            && (rest.ends_with(b"/recipe")
                || rest.ends_with(b"/journal")
                || rest.ends_with(b"/report")))
}

fn collect_keys(store: &Store, sink: &mut Output) -> Result<Keys, i32> {
    let keys = match store.list(b"") {
        Ok(k) => k,
        Err(f) => return Err(relay(b"cannot list the record's keys", &f, sink)),
    };
    let mut units: Vec<Vec<u8>> = Vec::new();
    let mut by_unit: std::collections::BTreeMap<Vec<u8>, Vec<Vec<u8>>> =
        std::collections::BTreeMap::new();
    for key in keys {
        let Some((unit, rest)) = key_split(&key) else {
            continue;
        };
        if !ctx_record::engine::ident_valid(&unit) {
            continue;
        }
        if rest == b"state" && !units.iter().any(|u| u == &unit) {
            units.push(unit.clone());
        }
        by_unit.entry(unit).or_default().push(key);
    }
    units.sort();
    Ok(Keys { units, by_unit })
}

/// Whether the last read was served from the namespace's deprecated fallback root.
fn from_fallback(store: &Store) -> bool {
    store
        .notice
        .borrow()
        .windows(b"deprecated fallback root".len())
        .any(|w| w == b"deprecated fallback root")
}

/// The drawer's configuration value for the given key, none when absent or unreadable.
fn config_value(dir: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    conf::get_file(&q(&[dir, b"/config"]), key).ok().flatten()
}

/// Whether a unit folder stands in the current root and in the deprecated fallback root. The
/// builtin unit declaration names both; a driver that maps its roots elsewhere still reports a
/// fallback read through the store notice below.
fn root_presence(root: &[u8], unit: &[u8]) -> (bool, bool) {
    (
        is_dir(&q(&[root, b"/", UNITS_ROOT, b"/", unit])),
        is_dir(&q(&[root, b"/", FALLBACK_ROOT, b"/", unit])),
    )
}

fn number(v: &[u8]) -> Option<u64> {
    if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(v).ok()?.parse().ok()
}

/// The `# data-format:` line and the upgrade hook presence of an installed module's manifest,
/// read leniently for a module whose manifest carries a retired hook point; None when the file
/// cannot be read.
fn module_data_format(mf: &[u8]) -> Option<(Vec<u8>, bool)> {
    let body = std::fs::read(path_of(mf)).ok()?;
    let mut format = Vec::new();
    let mut has_upgrade = false;
    for raw in body.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(rest) = line.strip_prefix(b"# data-format:") {
            format = rest.trim_ascii().to_vec();
        }
        if let Some(rest) = line.strip_prefix(b"# hook:") {
            let words: Vec<&[u8]> = rest
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|w| !w.is_empty())
                .collect();
            if words.first().copied() == Some(b"upgrade".as_slice()) {
                has_upgrade = true;
            }
        }
    }
    Some((format, has_upgrade))
}

/// The data root of an installed extension module, read from its module data file relative to
/// the workspace root; None when the module ships no data file or names a root outside it.
fn installed_module_root(d: &Drawer, module: &[u8]) -> Option<Vec<u8>> {
    let data = q(&[&d.dir, b"/extensions/modules/", module, b"/data"]);
    let bytes = std::fs::read(path_of(&data)).ok()?;
    let facts = ctx_storage::datafile::raw_facts(&bytes, module, false, false);
    if facts.root.is_empty()
        || facts.root.first() == Some(&b'/')
        || facts.root.split(|&c| c == b'/').any(|s| s == b"..")
    {
        return None;
    }
    Some(facts.root)
}

/// Whether an installed extension module declares containers: declaration files shipped in its
/// module folder, or declaration records installed in its namespace's `_decl` reserved area.
fn installed_module_declares(d: &Drawer, module: &[u8], root: &[u8]) -> bool {
    let shipped = q(&[&d.dir, b"/extensions/modules/", module, b"/declarations"]);
    if is_dir(&shipped) && !names(&shipped).unwrap_or_default().is_empty() {
        return true;
    }
    let installed = q(&[&d.root, b"/", root, b"/_decl"]);
    is_dir(&installed) && !names(&installed).unwrap_or_default().is_empty()
}

/// Whether an installed extension module's data root holds whole documents beyond the reserved
/// `_decl` and `_trace` areas: any regular file anywhere else below the root.
fn installed_module_holds_documents(d: &Drawer, root: &[u8]) -> bool {
    let base = q(&[&d.root, b"/", root]);
    if !is_dir(&base) {
        return false;
    }
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(path_of(&dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = os_bytes(&entry.file_name());
            if dir == base && (name == b"_decl" || name == b"_trace") {
                continue;
            }
            let at = q(&[&dir, b"/", &name]);
            let Ok(meta) = std::fs::symlink_metadata(path_of(&at)) else {
                continue;
            };
            if meta.file_type().is_dir() {
                stack.push(at);
            } else if meta.file_type().is_file() {
                return true;
            }
        }
    }
    false
}

/// Whether an installed extension module holds whole documents while its installed version
/// declares no containers for them: declarations neither shipped in its module folder nor
/// installed in its namespace's `_decl` area.
fn installed_module_undeclared_documents(d: &Drawer, module: &[u8]) -> bool {
    let Some(root) = installed_module_root(d, module) else {
        return false;
    };
    !installed_module_declares(d, module, &root) && installed_module_holds_documents(d, &root)
}

/// The refusal of an installed extension module holding whole documents with no container
/// declarations: one line naming the extension and the one catalog route that brings its new
/// version in order, the official catalog pin moved to the new release's tag first, the install
/// by name after it, then a retry.
fn undeclared_container_refusal(ext: &[u8], sink: &mut Output) -> i32 {
    refuse_now(
        1,
        TRANSITION,
        &q(&[
            b"extension '",
            ext,
            b"' holds data as whole documents and its installed version declares no containers for them; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install ",
            ext,
            b" by name (ctx extension install ",
            ext,
            b"), then retry",
        ]),
        sink,
    )
}

/// The installed modules whose manifest's `# data-format:` differs from their install record's
/// line: a higher number is the upgrade step, a lower one refuses before any write, and a record
/// with no line takes the number the manifest declares. A shell-era drawer's extensions are
/// reinstalled by the format 0 step, whose fresh records carry the current numbers, so this reads
/// a current-format drawer alone. At format 1, an installed extension module that holds whole
/// documents and declares no containers refuses before any write, on the dry run and the run
/// alike, so a module whose installed version stays at its recorded data format is not passed
/// over in silence; a format 0 drawer takes its machine step first and a format 2 drawer is
/// already migrated.
fn plan_formats(d: &Drawer, sink: &mut Output) -> Result<Vec<ExtFormat>, i32> {
    let mut out = Vec::new();
    let record_format = ctx_storage::drawer::format(&d.dir).unwrap_or(1);
    for ext in installed_names(d) {
        let file = q(&[&d.dir, b"/extensions/.state/", &ext, b".files"]);
        let body = match std::fs::read(path_of(&file)) {
            Ok(body) => body,
            Err(_) => {
                return Err(refuse_now(
                    2,
                    b"ERR_STORAGE_READ",
                    &q(&[
                        b"the install record of '",
                        &ext,
                        b"' cannot be read; reinstall or repair the extension, then retry",
                    ]),
                    sink,
                ))
            }
        };
        let mut recorded: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut modules: Vec<Vec<u8>> = Vec::new();
        for raw in body.split(|&c| c == b'\n') {
            let line = raw.strip_suffix(b"\r").unwrap_or(raw);
            let f: Vec<&[u8]> = line
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|w| !w.is_empty())
                .collect();
            if f.len() == 3 && f[0] == b"module" {
                if !modules.iter().any(|m| m == f[1]) {
                    modules.push(f[1].to_vec());
                }
            } else if f.len() == 3 && f[0] == b"data-format" {
                recorded.push((f[1].to_vec(), f[2].to_vec()));
            }
        }
        for module in modules {
            let mf = q(&[&d.dir, b"/extensions/modules/", &module, b"/module"]);
            let (declared, has_upgrade) = match crate::discovery::manifest(&mf) {
                Ok(m) => (
                    m.data_format,
                    m.hooks.iter().any(|h| h.point == b"upgrade"),
                ),
                Err(e) if e
                    .windows(b"is not a hook point".len())
                    .any(|w| w == b"is not a hook point") =>
                {
                    // An installed module from before the record's hook points may still carry a
                    // retired hook name; the migration reads only its data format line here.
                    match module_data_format(&mf) {
                        Some(v) => v,
                        None => {
                            return Err(refuse_now(
                                2,
                                b"ERR_STORAGE_READ",
                                &q(&[
                                    b"the installed module '",
                                    &module,
                                    b"' of extension '",
                                    &ext,
                                    b"' cannot be read (absent, unreadable, or malformed); reinstall the extension or repair its module file, then retry",
                                ]), sink))
                        }
                    }
                }
                Err(_) => {
                    return Err(refuse_now(
                        2,
                        b"ERR_STORAGE_READ",
                        &q(&[
                            b"the installed module '",
                            &module,
                            b"' of extension '",
                            &ext,
                            b"' cannot be read (absent, unreadable, or malformed); reinstall the extension or repair its module file, then retry",
                        ]), sink))
                }
            };
            if record_format < 2 && installed_module_undeclared_documents(d, &module) {
                return Err(undeclared_container_refusal(&ext, sink));
            }
            if declared.is_empty() {
                continue;
            }
            let old = recorded
                .iter()
                .find(|(name, _)| name == &module)
                .map(|(_, n)| n.clone());
            let Some(new) = number(&declared) else {
                return Err(refuse_now(
                    2,
                    b"ERR_STORAGE_READ",
                    &q(&[
                        b"the installed module '",
                        &module,
                        b"' of extension '",
                        &ext,
                        b"' declares data format '",
                        &declared,
                        b"', which this ctx cannot compare; repair the module file, then retry",
                    ]),
                    sink,
                ));
            };
            let Some(held) = &old else {
                out.push(ExtFormat {
                    file: file.clone(),
                    module,
                    recorded: None,
                    declared,
                    upgrade: false,
                });
                continue;
            };
            let Some(current) = number(held) else {
                return Err(refuse_now(
                    2,
                    b"ERR_STORAGE_READ",
                    &q(&[
                        b"the install record of '",
                        &ext,
                        b"' holds a malformed data-format '",
                        held,
                        b"' for module '",
                        &module,
                        b"'",
                    ]),
                    sink,
                ));
            };
            if new < current {
                return Err(refuse_now(
                    1,
                    TRANSITION,
                    &q(&[
                        b"module '",
                        &module,
                        b"' declares data format ",
                        &declared,
                        b" but its install record reads ",
                        held,
                        b"; a data format never goes down (restore the number or raise it)",
                    ]),
                    sink,
                ));
            }
            if new == current {
                continue;
            }
            if !has_upgrade {
                return Err(refuse_now(
                    1,
                    TRANSITION,
                    &q(&[
                        b"module '",
                        &module,
                        b"' declares data format ",
                        &declared,
                        b" but its install record reads ",
                        held,
                        b", and it carries no '# hook: upgrade' line; declare the hook or restore the number",
                    ]), sink));
            }
            out.push(ExtFormat {
                file: file.clone(),
                module,
                recorded: old,
                declared,
                upgrade: true,
            });
        }
    }
    Ok(out)
}

/// The refusal message when the workspace's configured storage driver is an installed driver
/// extension's: one line naming the extension, its driver, and the way out (the record moved back
/// to the file driver by the ctx that installed the extension, before the update).
fn driver_extension_refusal(ext: &[u8], driver: &[u8]) -> Vec<u8> {
    q(&[
        b"the record is kept in the driver extension '",
        ext,
        b"' (driver '",
        driver,
        b"'); move it back to the file driver with the ctx that installed it (ctx extension uninstall ",
        ext,
        b"), before the update",
    ])
}

/// The installed driver extension whose driver name is the workspace's configured effective
/// storage driver, with that driver name; None when the configured driver is not an installed
/// driver extension's.
fn configured_driver_extension(d: &Drawer) -> Option<(Vec<u8>, Vec<u8>)> {
    let driver = crate::config::effective_driver(&d.dir);
    if driver.is_empty() || driver == b"posix" {
        return None;
    }
    let state = q(&[&d.dir, b"/extensions/.state"]);
    for f in crate::install_state::state_records(&state) {
        let rec = crate::install_state::rec_file(&f);
        let field = |k: &[u8]| {
            rec.iter()
                .find(|r| r.f.len() == 2 && r.f[0] == k)
                .map(|r| r.f[1].clone())
                .unwrap_or_default()
        };
        if field(b"kind") != b"driver" || field(b"driver") != driver {
            continue;
        }
        let pkg = field(b"package");
        let pkg = if pkg.is_empty() {
            f.rsplit(|&c| c == b'/')
                .next()
                .unwrap_or_default()
                .strip_suffix(b".files")
                .unwrap_or_default()
                .to_vec()
        } else {
            pkg
        };
        if !pkg.is_empty() {
            return Some((pkg, driver));
        }
    }
    None
}

/// Refuse the plan, the dry run and the run alike, when the configured storage driver is an
/// installed driver extension's, before any step, freeze, or write.
fn configured_driver_extension_refusal(d: &Drawer, sink: &mut Output) -> Result<(), i32> {
    let Some((ext, driver)) = configured_driver_extension(d) else {
        return Ok(());
    };
    Err(refuse_now(
        1,
        TRANSITION,
        &driver_extension_refusal(&ext, &driver),
        sink,
    ))
}

fn plan(
    store: &Store,
    d: &Drawer,
    app: &crate::inputs::App,
    state: &State,
    dry: bool,
    sink: &mut Output,
) -> Result<Plan, i32> {
    configured_driver_extension_refusal(d, sink)?;
    let keys = collect_keys(store, sink)?;
    let mut root_units: Vec<Vec<u8>> = Vec::new();
    let mut both_roots: Vec<Vec<u8>> = Vec::new();
    let mut rewrites: Vec<Held> = Vec::new();
    for unit in &keys.units {
        let (in_root, in_fallback) = root_presence(&d.root, unit);
        if in_fallback && !root_units.iter().any(|u| u == unit) {
            root_units.push(unit.clone());
        }
        if in_root && in_fallback && !both_roots.iter().any(|u| u == unit) {
            both_roots.push(unit.clone());
        }
        store.notice.borrow_mut().clear();
        match store.get(&q(&[unit, b"/state"])) {
            Ok(Some(_)) => {
                if from_fallback(store) && !root_units.iter().any(|u| u == unit) {
                    root_units.push(unit.clone());
                }
            }
            Ok(None) => {}
            Err(f) => {
                return Err(relay(
                    &q(&[b"cannot read the state of unit '", unit, b"'"]),
                    &f,
                    sink,
                ))
            }
        }
        for key in keys.by_unit.get(unit).into_iter().flatten() {
            let Some((_, rest)) = key_split(key) else {
                continue;
            };
            if !refs_artifact(&rest) {
                continue;
            }
            store.notice.borrow_mut().clear();
            let bytes = match store.get(key) {
                Ok(Some(bytes)) => bytes,
                Ok(None) => continue,
                Err(f) => return Err(relay(&q(&[b"cannot read '", key, b"'"]), &f, sink)),
            };
            if from_fallback(store) && !root_units.iter().any(|u| u == unit) {
                root_units.push(unit.clone());
            }
            let (_, count) = rewrite_text(&bytes, unit, app);
            if count > 0 {
                rewrites.push(Held {
                    unit: unit.clone(),
                    key: key.clone(),
                    count,
                });
            }
        }
    }
    let format = ctx_storage::drawer::format(&d.dir).unwrap_or(1);
    let written = config_value(&d.dir, WRITTEN_KEY);
    let mut steps: Vec<Step> = Vec::new();
    // The anchor shape is the drawer's runtime, never its record: a current drawer whose runtime
    // still holds a link layout that is not the anchor (the seven as absolute links, or an anchor
    // missing beside them) normalizes here, and record.format stays 1, so no format change is read
    // or refused. A runtime of plain files runs as it stands, a shell era drawer reaches the shape
    // through its format-0 reseed, and a Windows drawer takes it with v0.91.0's init and migrate.
    if cfg!(unix)
        && format != 0
        && !state.pending()
        && crate::anchor::link_shaped(&d.dir)
        && !crate::anchor::anchored(&d.dir)
    {
        steps.push(Step::RuntimeAnchor);
    }
    if !root_units.is_empty() {
        steps.push(Step::RootMove);
    }
    if !rewrites.is_empty() {
        steps.push(Step::PointerRewrite);
    }
    let shell = if format == 0 || state.pending() {
        let shell = plan_shell(d, state, sink)?;
        if state.stamped(Step::FormatZero).is_none() {
            steps.push(Step::FormatZero);
        }
        Some(shell)
    } else {
        None
    };
    let records_plan = if shell.is_none() {
        Some(records::plan_records(
            d,
            app,
            store,
            &keys,
            format,
            dry,
            state.exists(),
            sink,
        )?)
    } else {
        None
    };
    let formats = if shell.is_none() {
        plan_formats(d, sink)?
    } else {
        Vec::new()
    };
    let loaders = if shell.is_none() {
        Some(plan_loaders(d, sink)?)
    } else {
        None
    };
    if shell.is_none() {
        if format < 2
            || (state.stamped(Step::Records).is_none()
                && records_plan.as_ref().is_some_and(|r| r.has_old_data()))
        {
            steps.push(Step::Records);
        }
        if !formats.is_empty() {
            steps.push(Step::ExtensionFormats);
        }
        if record_format_step_wanted(d, loaders.as_ref()) {
            steps.push(Step::RecordFormat);
        }
        if records_plan
            .as_ref()
            .is_some_and(records::RecordsPlan::cleanup_needed)
        {
            steps.push(Step::Cleanup);
        }
    }
    Ok(Plan {
        units: keys.units,
        root_units,
        both_roots,
        rewrites,
        format,
        written,
        steps,
        shell,
        formats,
        records: records_plan,
        loaders,
    })
}

/// The shell era plan when the drawer's storage runtime cannot run: the version acceptance and
/// the format 0 step alone, with no units read. The format 0 step writes the machine runtime, so
/// the record steps (the deprecated root move and the pointer rewrite) are planned by the next
/// invocation. A stamped format 0 step with no runnable runtime refuses, since the record steps
/// cannot run and the step cannot silently close the drawer.
fn plan_shell_only(d: &Drawer, state: &State, sink: &mut Output) -> Result<Plan, i32> {
    configured_driver_extension_refusal(d, sink)?;
    let shell = plan_shell(d, state, sink)?;
    let format = ctx_storage::drawer::format(&d.dir).unwrap_or(0);
    let written = config_value(&d.dir, WRITTEN_KEY);
    let mut steps = Vec::new();
    if state.stamped(Step::FormatZero).is_none() {
        steps.push(Step::FormatZero);
    } else {
        return Err(refuse_now(
            2,
            b"ERR_DRIVER_NOT_FOUND",
            b"the format 0 step is stamped but the drawer's storage runtime is not runnable, so the record steps cannot be planned; reinstall the machine ctx (the drawer's seven entries) and run ctx migrate again", sink));
    }
    Ok(Plan {
        units: Vec::new(),
        root_units: Vec::new(),
        both_roots: Vec::new(),
        rewrites: Vec::new(),
        format,
        written,
        steps,
        shell: Some(shell),
        formats: Vec::new(),
        records: None,
        loaders: None,
    })
}

fn listing(units: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(u);
    }
    out
}

fn written_phrase(written: Option<&[u8]>) -> Vec<u8> {
    match written {
        Some(v) if !v.is_empty() => q(&[b"written by ctx ", v]),
        _ => b"written by no ctx yet".to_vec(),
    }
}

fn print_renormalize(sink: &mut Output) {
    sink.put(
        To::Out,
        b"\nctx migrate: stage the covered paths alone for the team commit (git 2.26 or later):\n  git ls-files -z -- .contexture AGENTS.md AGENTS.workspace.md AGENTS.local.md CLAUDE.md GEMINI.md | git add --renormalize --pathspec-from-file=- --pathspec-file-nul\n",
    );
}

/// The format 0 plan's promise about the installed extensions, as the run will keep it: on
/// Windows the five shipped shell extensions are left uninstalled with their data kept and named
/// (WINDOWS_EXTENSIONS_OUT), so the preview names that outcome instead of promising a reinstall
/// the run will not do.
fn extensions_promise(windows: bool) -> &'static [u8] {
    if windows {
        b" (data kept; an unmet need leaves one uninstalled with its data kept and named; the five shipped shell extensions are left uninstalled with their data kept and named, since the Windows host does not carry them)"
    } else {
        b" (data kept; an unmet need leaves one uninstalled with its data kept and named)"
    }
}

fn print_plan(p: &Plan, sink: &mut Output) {
    if let Some(shell) = &p.shell {
        sink.put(
            To::Out,
            &q(&[
                b"ctx migrate: plan (shell-era drawer ",
                &shell.version,
                b", record format ",
                p.format.to_string().as_bytes(),
                b", ",
                &written_phrase(p.written.as_deref()),
                b")\n",
            ]),
        );
    } else {
        sink.put(
            To::Out,
            &q(&[
                b"ctx migrate: plan (record.format ",
                p.format.to_string().as_bytes(),
                b", ",
                &written_phrase(p.written.as_deref()),
                b")\n",
            ]),
        );
    }
    for step in &p.steps {
        match step {
            Step::RuntimeAnchor => {
                sink.put(
                    To::Out,
                    b"  step runtime-anchor: link .contexture/runtime to this binary, the one absolute link, and the seven storage and data entries through it, relative to the anchor; record.format stays 1\n",
                );
            }
            Step::RootMove => {
                let mut line = q(&[
                    b"  step root-move: check ",
                    p.units.len().to_string().as_bytes(),
                    b" units; ",
                    p.root_units.len().to_string().as_bytes(),
                    b" in the deprecated root (",
                ]);
                line.extend_from_slice(&listing(&p.root_units));
                line.extend_from_slice(b"); ");
                if p.both_roots.is_empty() {
                    line.extend_from_slice(
                        b"a unit held in both roots refuses the run and moves nothing",
                    );
                } else {
                    line.extend_from_slice(&q(&[
                        b"a unit held in both roots (",
                        &listing(&p.both_roots),
                        b") refuses the run and moves nothing",
                    ]));
                }
                line.push(b'\n');
                sink.put(To::Out, &line);
            }
            Step::PointerRewrite => {
                let values: usize = p.rewrites.iter().map(|h| h.count).sum();
                let mut line = q(&[
                    b"  step pointer-rewrite: ",
                    values.to_string().as_bytes(),
                    b" old pointer",
                    if values == 1 { &b""[..] } else { &b"s"[..] },
                    b" in ",
                    p.rewrites.len().to_string().as_bytes(),
                    b" artifacts (",
                ]);
                for (i, h) in p.rewrites.iter().enumerate() {
                    if i > 0 {
                        line.extend_from_slice(b", ");
                    }
                    line.extend_from_slice(&q(&[
                        &h.unit,
                        b"/",
                        h.key
                            .strip_prefix(&q(&[&h.unit, b"/"])[..])
                            .unwrap_or(&h.key),
                        b": ",
                        h.count.to_string().as_bytes(),
                    ]));
                }
                line.extend_from_slice(b")\n");
                sink.put(To::Out, &line);
            }
            Step::FormatZero => {
                let Some(shell) = &p.shell else { continue };
                sink.put(
                    To::Out,
                    &q(&[
                        b"  step format-0: accept the last in-drawer release (",
                        &shell.version,
                        b")\n",
                    ]),
                );
                sink.put(
                    To::Out,
                    &q(&[if shell.catalog_keep {
                        &b"    runtime: back up the runtime copies (the in-drawer engine and its placed names, the core law source, the four builtin module folders, the storage core, ONBOARDING; the workspace catalog kept)\n"[..]
                    } else {
                        &b"    runtime: back up and remove the runtime copies (the in-drawer engine and its placed names, the core law source, the four builtin module folders, the storage core, ONBOARDING and the vendored catalog)\n"[..]
                    }]),
                );
                sink.put(
                    To::Out,
                    &q(&[
                        b"    package lines: ",
                        shell.package_lines.len().to_string().as_bytes(),
                        b" rewritten as extension lines; the shipped extensions' sources refreshed to the official catalog at ",
                        &shell.version,
                        b"\n",
                    ]),
                );
                let mut ext = q(&[
                    b"    extensions: ",
                    shell.ext.len().to_string().as_bytes(),
                    b" installed reinstalled from their sources",
                ]);
                if !shell.ext.is_empty() {
                    ext.extend_from_slice(b": ");
                    for (i, e) in shell.ext.iter().enumerate() {
                        if i > 0 {
                            ext.extend_from_slice(b", ");
                        }
                        ext.extend_from_slice(&e.name);
                    }
                }
                ext.extend_from_slice(extensions_promise(cfg!(windows)));
                ext.push(b'\n');
                sink.put(To::Out, &ext);
                let mut ws = q(&[
                    b"    workspace: ",
                    shell.workspace.len().to_string().as_bytes(),
                    b" module",
                    if shell.workspace.len() == 1 {
                        &b""[..]
                    } else {
                        &b"s"[..]
                    },
                    b" kept",
                ]);
                if !shell.workspace.is_empty() {
                    ws.extend_from_slice(b": ");
                    for (i, m) in shell.workspace.iter().enumerate() {
                        if i > 0 {
                            ws.extend_from_slice(b", ");
                        }
                        ws.extend_from_slice(m);
                    }
                }
                ws.push(b'\n');
                sink.put(To::Out, &ws);
                sink.put(
                    To::Out,
                    &q(&[
                        b"    loaders: ",
                        shell.loaders.len().to_string().as_bytes(),
                        b" rewritten to ctx compose\n",
                    ]),
                );
                sink.put(
                    To::Out,
                    match shell.lf {
                        Lf::Seed => {
                            b"    LF block: seed once, last, in the file's own line ending\n"
                        }
                        Lf::Whole => {
                            b"    LF block: already whole; the other lines stay byte for byte\n"
                        }
                    },
                );
                sink.put(
                    To::Out,
                    &q(&[
                        b"    record-format: write record.format 2 and record.written-by ctx ",
                        VERSION.as_bytes(),
                        b"\n",
                    ]),
                );
                sink.put(
                    To::Out,
                    b"    recompose: the law layer after the runtime is reseeded\n",
                );
            }
            Step::Records => {
                if let Some(rec) = &p.records {
                    records::print_records_plan(rec, sink);
                }
            }
            Step::RecordFormat => {
                sink.put(
                    To::Out,
                    &q(&[
                        b"  step record-format: write record.format 2 and record.written-by ctx ",
                        VERSION.as_bytes(),
                        b" (now ",
                        &written_phrase(p.written.as_deref()),
                        b"); seed the payload's core law source, builtin modules' files, storage schema, and onboarding text from this ctx; recompose the law layer\n",
                    ]),
                );
                if let Some(lp) = &p.loaders {
                    print_loaders_plan(lp, sink);
                }
            }
            Step::Cleanup => {
                if let Some(rec) = &p.records {
                    records::print_cleanup_plan(rec, sink);
                }
            }
            Step::ExtensionFormats => {
                let upgrades = p.formats.iter().filter(|f| f.upgrade).count();
                sink.put(
                    To::Out,
                    &q(&[
                        b"  step extension-data-format: ",
                        p.formats.len().to_string().as_bytes(),
                        b" module",
                        if p.formats.len() == 1 {
                            &b""[..]
                        } else {
                            &b"s"[..]
                        },
                        b" (",
                        upgrades.to_string().as_bytes(),
                        b" upgrade",
                        if upgrades == 1 { &b""[..] } else { &b"s"[..] },
                        b")\n",
                    ]),
                );
                for f in &p.formats {
                    match &f.recorded {
                        Some(old) if f.upgrade => sink.put(
                            To::Out,
                            &q(&[
                                b"    ",
                                &f.module,
                                b": data format ",
                                old,
                                b" -> ",
                                &f.declared,
                                b", its '# hook: upgrade' runs under the held freeze and its returned record lists land\n",
                            ]),
                        ),
                        Some(_) => {}
                        None => sink.put(
                            To::Out,
                            &q(&[
                                b"    ",
                                &f.module,
                                b": data format ",
                                &f.declared,
                                b" (its record line is written)\n",
                            ]),
                        ),
                    }
                }
            }
        }
    }
    if let Some(rec) = &p.records {
        records::print_standing_documents(rec, sink);
        records::print_kept_data(&rec.kept_data, sink);
    }
}

/// The one refusal a both-roots unit takes before any move; the store's own promote refusal
/// keeps the same words and code for a driver whose roots the plan cannot see.
fn both_refusal(units: &[Vec<u8>], sink: &mut Output) -> i32 {
    let unit = units.first().map(Vec::as_slice).unwrap_or_default();
    refuse_now(
        1,
        b"ERR_ENTITY_EXISTS",
        &q(&[
            b"key prefix '",
            unit,
            b"/' is held in both roots of namespace 'unit'",
        ]),
        sink,
    )
}

/// The current-format or resumed run's plan and dry run.
fn current(
    d: &Drawer,
    app: &crate::inputs::App,
    dry: bool,
    state: &State,
    sink: &mut Output,
) -> i32 {
    let store = Store::open(&app.opened, &app.edge, b"unit").with_help(dry);
    let planned = plan(&store, d, app, state, dry, sink);
    let p = match planned {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    print_plan(&p, sink);
    if dry {
        for f in &p.formats {
            if !f.upgrade {
                continue;
            }
            let nd = q(&[&d.dir, b"/extensions/modules/", &f.module]);
            let rc = crate::hooks::run_upgrade_preview(d, &f.module, &nd, sink);
            if rc != 0 {
                warn(
                    &q(&[
                        b"the upgrade hook of module '",
                        &f.module,
                        b"' failed in the dry-run preview (rc ",
                        rc.to_string().as_bytes(),
                        b"); the run stops there",
                    ]),
                    sink,
                );
            }
        }
        if p.steps.is_empty() {
            sink.put(To::Out, b"dry run: nothing to migrate, nothing written\n");
        } else {
            sink.put(
                To::Out,
                format!(
                    "dry run: {} step{}, nothing written\n",
                    p.steps.len(),
                    if p.steps.len() == 1 { "" } else { "s" }
                )
                .as_bytes(),
            );
        }
        return 0;
    }
    run(d, app, &store, p, sink)
}

/// The shell era drawer's plan and dry run.
fn shell_era(
    d: &Drawer,
    app: &crate::inputs::App,
    dry: bool,
    state: &State,
    sink: &mut Output,
) -> i32 {
    let store = Store::open(&app.opened, &app.edge, b"unit").with_help(dry);
    // A transplanted drawer can carry its runtime entries as plain files holding the target
    // text (a unix drawer carried through git with core.symlinks false), so no storage child
    // runs before the format 0 step reseeds the machine runtime. The format 0 step plans alone
    // then, and the next invocation plans the record steps through the runtime it wrote.
    let deferred = resolver(d).is_none();
    let planned = if deferred {
        plan_shell_only(d, state, sink)
    } else {
        plan(&store, d, app, state, dry, sink)
    };
    let p = match planned {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if deferred {
        warn(b"the drawer's storage runtime is not runnable on this host (the transplanted shape); the format 0 step reseeds the machine runtime, and the record steps (the root move and the pointer rewrite) run on the next invocation", sink);
    }
    print_plan(&p, sink);
    if dry {
        if p.steps.is_empty() {
            sink.put(To::Out, b"dry run: nothing to migrate, nothing written\n");
        } else {
            sink.put(
                To::Out,
                format!(
                    "dry run: {} step{}, nothing written\n",
                    p.steps.len(),
                    if p.steps.len() == 1 { "" } else { "s" }
                )
                .as_bytes(),
            );
        }
        return 0;
    }
    run(d, app, &store, p, sink)
}

// ---------------------------------------------------------------------------------------------
// The format 0 step: the acceptance, the runtime copies, the extension lines and the loaders.

/// The first line's `# contexture vX.Y.Z` header, or none when the file or the shape lacks it.
fn header_version(path: &[u8]) -> Result<Option<Ver>, Vec<u8>> {
    let Ok(bytes) = std::fs::read(path_of(path)) else {
        return Ok(None);
    };
    parse_header(&bytes)
}

fn parse_header(bytes: &[u8]) -> Result<Option<Ver>, Vec<u8>> {
    let first = bytes.split(|&c| c == b'\n').next().unwrap_or_default();
    let first = first.strip_suffix(b"\r").unwrap_or(first);
    let Some(rest) = first.strip_prefix(b"# contexture ") else {
        return Ok(None);
    };
    let token = rest.split(|&c| c == b':').next().unwrap_or_default();
    let Some(num) = token.strip_prefix(b"v") else {
        return Err(q(&[b"the version header '", first, b"' lacks its v"]));
    };
    let parts: Vec<&[u8]> = num.split(|&c| c == b'.').collect();
    if parts.len() != 3 {
        return Err(q(&[
            b"the version header '",
            first,
            b"' is not v<major>.<minor>.<patch>",
        ]));
    }
    let parse = |p: &[u8]| std::str::from_utf8(p).ok()?.parse::<u64>().ok();
    let (Some(major), Some(minor), Some(patch)) =
        (parse(parts[0]), parse(parts[1]), parse(parts[2]))
    else {
        return Err(q(&[
            b"the version header '",
            first,
            b"' is not v<major>.<minor>.<patch>",
        ]));
    };
    Ok(Some(Ver {
        major,
        minor,
        patch,
        text: q(&[
            b"v",
            major.to_string().as_bytes(),
            b".",
            minor.to_string().as_bytes(),
            b".",
            patch.to_string().as_bytes(),
        ]),
    }))
}

/// The loader the drawer carries: the root AGENTS.md when it is a contexture loader, else the
/// staged loader an install preserving a foreign AGENTS.md wrote.
fn loader_path(d: &Drawer) -> Option<(Vec<u8>, Ver)> {
    for p in [
        q(&[&d.root, b"/AGENTS.md"]),
        q(&[&d.root, b"/.contexture/tmp/AGENTS.loader.md"]),
    ] {
        if let Ok(Some(v)) = header_version(&p) {
            return Some((p, v));
        }
    }
    None
}

fn accept_shell_version(d: &Drawer, sink: &mut Output) -> Result<Vec<u8>, i32> {
    let Some((loader, load)) = loader_path(d) else {
        return Err(refuse_now(
            1,
            TRANSITION,
            b"cannot read the loader's version header: a format 0 drawer carries the v0.89 line's loader at AGENTS.md or the staged .contexture/tmp/AGENTS.loader.md", sink));
    };
    let core = q(&[&d.dir, b"/laws/core.md"]);
    let law = match header_version(&core) {
        Ok(Some(v)) => v,
        Ok(None) => {
            return Err(refuse_now(
                1,
                TRANSITION,
                b"cannot read the core law source's version header: .contexture/laws/core.md is missing or holds no '# contexture v' first line", sink))
        }
        Err(e) => return Err(refuse_now(1, TRANSITION, &e, sink)),
    };
    if load.major != law.major || load.minor != law.minor || load.patch != law.patch {
        let root_prefix = q(&[&d.root, b"/"]);
        let rel_loader = loader
            .strip_prefix(root_prefix.as_slice())
            .unwrap_or(&loader);
        return Err(refuse_now(
            1,
            TRANSITION,
            &q(&[
                b"the loader ",
                rel_loader,
                b" says ",
                &load.text,
                b" and the core law source says ",
                &law.text,
                b"; repair the drawer's version headers, then retry",
            ]),
            sink,
        ));
    }
    if load.major == 0 && load.minor == 89 {
        return Ok(load.text);
    }
    let older = load.major == 0 && load.minor < 89;
    let why = if older {
        q(&[
            b"the drawer is contexture ",
            &load.text,
            b"; the format 0 step accepts only the last in-drawer release (the v0.89 line): update it through the ",
            &load.text,
            b" Updating guide (docs/adoption.md#updating at ",
            &load.text,
            b") first",
        ])
    } else {
        q(&[
            b"the drawer is contexture ",
            &load.text,
            b", newer than the last in-drawer release (the v0.89 line); its own Updating guide (docs/adoption.md#updating at ",
            &load.text,
            b") covers it",
        ])
    };
    Err(refuse_now(1, UNSUPPORTED, &why, sink))
}

/// Whether bytes open with a contexture loader's first line: `# contexture v`, not the composed
/// law layer that opens with the same shape.
fn is_loader_bytes(bytes: &[u8]) -> bool {
    let first = bytes.split(|&c| c == b'\n').next().unwrap_or_default();
    let first = first.strip_suffix(b"\r").unwrap_or(first);
    first.starts_with(b"# contexture v")
        && !first
            .windows(b"generated law layer".len())
            .any(|w| w == b"generated law layer")
}

/// Whether a file's first line is a contexture loader, not the composed law layer that opens
/// with the same `# contexture v` shape.
fn is_loader(at: &[u8]) -> bool {
    let Ok(bytes) = std::fs::read(path_of(at)) else {
        return false;
    };
    is_loader_bytes(&bytes)
}

/// The staged loader path: where ctx init and this step put the loader when AGENTS.md is foreign.
const STAGED_LOADER: &[u8] = b".contexture/tmp/AGENTS.loader.md";

/// A symbolic link's target text, byte for byte, or none when it cannot be read.
fn loader_link_target(at: &[u8]) -> Option<Vec<u8>> {
    std::fs::read_link(path_of(at))
        .ok()
        .map(|p| os_bytes(p.as_os_str()))
}

fn loader_entry(
    root: &[u8],
    rel: &[u8],
    action: LoaderAction,
    target: Option<Vec<u8>>,
) -> LoaderEntry {
    LoaderEntry {
        rel: rel.to_vec(),
        at: q(&[root, b"/", rel]),
        action,
        target,
    }
}

/// The record-format step's loader plan: AGENTS.md by ctx init's disposition, every regular root
/// copy whose first line is a contexture loader, symbolic links kept as they are, and the staged
/// loader. The one disposition function keeps foreign handling identical to ctx init.
fn plan_loaders(d: &Drawer, sink: &mut Output) -> Result<LoaderPlan, i32> {
    let loader = crate::init::machine_loader();
    let mut entries: Vec<LoaderEntry> = Vec::new();
    let agents = q(&[&d.root, b"/AGENTS.md"]);
    let disp = match crate::init::disposition(&d.root) {
        Ok(disp) => disp,
        Err(msg) => return Err(refuse_now(1, INVALID, &msg, sink)),
    };
    match disp {
        crate::init::Disp::Install => {
            entries.push(loader_entry(
                &d.root,
                b"AGENTS.md",
                LoaderAction::Create,
                None,
            ));
        }
        crate::init::Disp::Replace => {
            let bytes = std::fs::read(path_of(&agents)).unwrap_or_default();
            let action = if bytes == loader {
                LoaderAction::Current
            } else {
                LoaderAction::Replace
            };
            entries.push(loader_entry(&d.root, b"AGENTS.md", action, None));
        }
        crate::init::Disp::Preserve => {
            let target = if lstat(&agents)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false)
            {
                loader_link_target(&agents)
            } else {
                None
            };
            entries.push(loader_entry(
                &d.root,
                b"AGENTS.md",
                LoaderAction::Foreign,
                target,
            ));
        }
    }
    let mut copies: Vec<LoaderEntry> = Vec::new();
    for name in names(&d.root).unwrap_or_default() {
        if name == b"AGENTS.md" || name == b"AGENTS.generated.md" {
            continue;
        }
        let at = q(&[&d.root, b"/", &name]);
        let Some(meta) = lstat(&at) else { continue };
        if meta.file_type().is_file() {
            let Ok(bytes) = std::fs::read(path_of(&at)) else {
                continue;
            };
            if !is_loader_bytes(&bytes) {
                continue;
            }
            let action = if bytes == loader {
                LoaderAction::Current
            } else {
                LoaderAction::Replace
            };
            copies.push(LoaderEntry {
                rel: name,
                at,
                action,
                target: None,
            });
        } else if meta.file_type().is_symlink() {
            let Ok(bytes) = std::fs::read(path_of(&at)) else {
                continue;
            };
            if !is_loader_bytes(&bytes) {
                continue;
            }
            let target = loader_link_target(&at);
            copies.push(LoaderEntry {
                rel: name,
                at,
                action: LoaderAction::Symlink,
                target,
            });
        }
    }
    copies.sort_by(|a, b| a.rel.cmp(&b.rel));
    entries.extend(copies);
    let staged = q(&[&d.root, b"/", STAGED_LOADER]);
    let mut stage_create = false;
    if let Some(meta) = lstat(&staged) {
        if meta.file_type().is_file() {
            let bytes = std::fs::read(path_of(&staged)).unwrap_or_default();
            if bytes == loader {
                entries.push(loader_entry(
                    &d.root,
                    STAGED_LOADER,
                    LoaderAction::Current,
                    None,
                ));
            } else if is_loader_bytes(&bytes) || disp == crate::init::Disp::Preserve {
                entries.push(loader_entry(
                    &d.root,
                    STAGED_LOADER,
                    LoaderAction::Replace,
                    None,
                ));
            }
        }
    } else if disp == crate::init::Disp::Preserve {
        stage_create = true;
    }
    Ok(LoaderPlan {
        entries,
        stage_create,
    })
}

/// The dry run's loader lines under step record-format: one line per loader file found, saying
/// what becomes of it.
fn print_loaders_plan(lp: &LoaderPlan, sink: &mut Output) {
    sink.put(To::Out, b"    loaders:\n");
    for e in &lp.entries {
        let line = match e.action {
            LoaderAction::Replace => q(&[
                b"      ",
                &e.rel,
                b": replace the old contexture loader with this ctx's loader (backed up under root/)\n",
            ]),
            LoaderAction::Current => q(&[
                b"      ",
                &e.rel,
                b": kept, already this ctx's loader\n",
            ]),
            LoaderAction::Foreign => match &e.target {
                Some(t) => q(&[
                    b"      ",
                    &e.rel,
                    b": symlink to ",
                    t,
                    b"; kept as it is; stage this ctx's loader at .contexture/tmp/AGENTS.loader.md\n",
                ]),
                None => q(&[
                    b"      ",
                    &e.rel,
                    b": kept, not a contexture loader; stage this ctx's loader at .contexture/tmp/AGENTS.loader.md\n",
                ]),
            },
            LoaderAction::Symlink => match &e.target {
                Some(t) => q(&[
                    b"      ",
                    &e.rel,
                    b": symlink to ",
                    t,
                    b"; kept as it is (follows ",
                    t,
                    b")\n",
                ]),
                None => q(&[b"      ", &e.rel, b": symlink; kept as it is\n"]),
            },
            LoaderAction::Create => q(&[
                b"      ",
                &e.rel,
                b": missing; write this ctx's loader there\n",
            ]),
        };
        sink.put(To::Out, &line);
    }
}

/// The run's one loader line under record-format: what the step did to the loader files.
fn loader_run_line(lp: &LoaderPlan) -> Vec<u8> {
    let mut replaced: Vec<Vec<u8>> = Vec::new();
    let mut created: Vec<Vec<u8>> = Vec::new();
    let mut kept: Vec<Vec<u8>> = Vec::new();
    let mut foreign = false;
    for e in &lp.entries {
        match e.action {
            LoaderAction::Replace => replaced.push(e.rel.clone()),
            LoaderAction::Create => created.push(e.rel.clone()),
            LoaderAction::Foreign => foreign = true,
            LoaderAction::Current | LoaderAction::Symlink => kept.push(e.rel.clone()),
        }
    }
    let mut b = b"  loaders: ".to_vec();
    if replaced.is_empty() {
        b.extend_from_slice(b"none replaced");
    } else {
        b.extend_from_slice(b"replaced ");
        b.extend_from_slice(&listing(&replaced));
        b.extend_from_slice(b"; backed up ");
        b.extend_from_slice(replaced.len().to_string().as_bytes());
        b.extend_from_slice(b" under root/");
    }
    if foreign {
        let staged_replaced = replaced.iter().any(|r| r == STAGED_LOADER);
        let staged_current = kept.iter().any(|r| r == STAGED_LOADER);
        if replaced.is_empty() {
            b.extend_from_slice(b"; kept AGENTS.md as a foreign loader");
            if lp.stage_create || staged_replaced {
                b.extend_from_slice(b"; staged .contexture/tmp/AGENTS.loader.md");
            } else if staged_current {
                b.extend_from_slice(b"; .contexture/tmp/AGENTS.loader.md already current");
            }
        } else if lp.stage_create || staged_replaced {
            b.extend_from_slice(b"; staged the contexture loader at .contexture/tmp/AGENTS.loader.md for a foreign AGENTS.md");
        } else if staged_current {
            b.extend_from_slice(b"; kept AGENTS.md as a foreign loader; .contexture/tmp/AGENTS.loader.md already current");
        } else {
            b.extend_from_slice(b"; kept AGENTS.md as a foreign loader");
        }
    }
    if !created.is_empty() {
        b.extend_from_slice(b"; wrote ");
        b.extend_from_slice(&listing(&created));
    }
    let kept_others: Vec<Vec<u8>> = kept
        .into_iter()
        .filter(|r| !(foreign && r.as_slice() == STAGED_LOADER))
        .collect();
    if !kept_others.is_empty() {
        b.extend_from_slice(b"; kept ");
        b.extend_from_slice(&listing(&kept_others));
        b.extend_from_slice(b" unchanged");
    }
    b.push(b'\n');
    b
}

/// Write this ctx's loader at one path, leaving the bytes alone when they already equal it so a
/// rerun after a kill inside the step ends whole.
fn write_loader(at: &[u8], rel: &[u8], loader: &[u8], sink: &mut Output) -> Result<(), i32> {
    if let Ok(bytes) = std::fs::read(path_of(at)) {
        if bytes == loader {
            return Ok(());
        }
    }
    if !ensure_parent(at) || std::fs::write(path_of(at), loader).is_err() {
        return Err(refuse_now(
            2,
            WRITE,
            &q(&[b"cannot write the loader '", rel, b"'"]),
            sink,
        ));
    }
    Ok(())
}

/// Apply the loader plan: replace old contexture loaders, create a missing AGENTS.md, and stage
/// the loader for a foreign AGENTS.md. Idempotent: equal bytes are left alone.
fn apply_loaders(d: &Drawer, lp: &LoaderPlan, sink: &mut Output) -> Result<(), i32> {
    let loader = crate::init::machine_loader();
    for e in &lp.entries {
        match e.action {
            LoaderAction::Replace | LoaderAction::Create => {
                write_loader(&e.at, &e.rel, loader, sink)?;
            }
            LoaderAction::Foreign => {
                if lp.stage_create {
                    let at = q(&[&d.root, b"/", STAGED_LOADER]);
                    write_loader(&at, STAGED_LOADER, loader, sink)?;
                }
            }
            LoaderAction::Current | LoaderAction::Symlink => {}
        }
    }
    Ok(())
}

/// Back the old bytes of every loader file the record-format step replaces up under the backup's
/// `root/` folder, relative to the workspace root.
fn backup_loaders(lp: &LoaderPlan, dir: &[u8], sink: &mut Output) -> Result<(), i32> {
    for e in &lp.entries {
        if e.action != LoaderAction::Replace || !is_file(&e.at) {
            continue;
        }
        let to = q(&[dir, b"/root/", &e.rel]);
        if !ensure_parent(&to) || !copy_file(&e.at, &to) {
            return Err(refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &e.rel, b"' up"]),
                sink,
            ));
        }
    }
    Ok(())
}

/// Whether the plan schedules record-format: the format stamp or writing ctx is stale, or loader
/// work remains even at record format 2 written by this ctx.
fn record_format_step_wanted(d: &Drawer, loaders: Option<&LoaderPlan>) -> bool {
    let format_ok = config_value(&d.dir, FORMAT_KEY).as_deref() == Some(b"2");
    let written = config_value(&d.dir, WRITTEN_KEY);
    !format_ok
        || written.as_deref() != Some(VERSION.as_bytes())
        || loaders.is_some_and(LoaderPlan::has_work)
}

/// The regular root files whose first line is a contexture loader, and the staged loader.
fn loader_files(d: &Drawer) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for n in names(&d.root).unwrap_or_default() {
        if n == b"AGENTS.generated.md" {
            continue;
        }
        let at = q(&[&d.root, b"/", &n]);
        let Some(m) = lstat(&at) else { continue };
        if !m.file_type().is_file() {
            continue;
        }
        if is_loader(&at) {
            out.push(at);
        }
    }
    let staged = q(&[&d.root, b"/.contexture/tmp/AGENTS.loader.md"]);
    if is_file(&staged) {
        if let Ok(Some(_)) = header_version(&staged) {
            if !out.iter().any(|p| p == &staged) {
                out.push(staged);
            }
        }
    }
    out.sort();
    out
}

/// The workspace configuration's bytes, none when absent, or a refusal before any write.
fn config_body(d: &Drawer, sink: &mut Output) -> Result<Option<Vec<u8>>, i32> {
    match conf::text(&q(&[&d.dir, b"/config"])) {
        None => Ok(None),
        Some(Ok(body)) => Ok(Some(body)),
        Some(Err(line)) => {
            let msg = line.strip_prefix(b"config: error: ").unwrap_or(line);
            let msg = msg.strip_suffix(b" (ERR_STORAGE_READ)").unwrap_or(msg);
            Err(refuse_now(2, b"ERR_STORAGE_READ", msg, sink))
        }
    }
}

/// Every extension, retired package and catalog line the step reads must parse; a malformed
/// line refuses before the runtime is removed, rather than being skipped and leaving an
/// extension without its source.
fn validate_lines(body: Option<&[u8]>, sink: &mut Output) -> Result<(), i32> {
    let Some(body) = body else {
        return Ok(());
    };
    for raw in conf::records(body) {
        let Line::Entry(k, rest) = conf::line(raw) else {
            continue;
        };
        if !(k.starts_with(b"extension.")
            || k.starts_with(b"package.")
            || k.starts_with(b"catalog."))
        {
            continue;
        }
        if conf::parse_val(rest).is_none() {
            return Err(refuse_now(
                1,
                INVALID,
                &q(&[
                    b"the line '",
                    k,
                    b"' is malformed; repair its quoted value, then retry",
                ]),
                sink,
            ));
        }
    }
    Ok(())
}

/// The parsed extension and retired package lines of a configuration already validated.
fn declared_lines(body: Option<&[u8]>) -> (Vec<Decl>, Vec<Decl>) {
    let Some(body) = body else {
        return (Vec::new(), Vec::new());
    };
    let mut ext = Vec::new();
    let mut pkg = Vec::new();
    for raw in conf::records(body) {
        let Line::Entry(k, rest) = conf::line(raw) else {
            continue;
        };
        let Some(value) = conf::parse_val(rest) else {
            continue;
        };
        if let Some(name) = k.strip_prefix(b"extension.") {
            if !name.is_empty() {
                ext.push(Decl {
                    name: name.to_vec(),
                    value,
                });
            }
        } else if let Some(name) = k.strip_prefix(b"package.") {
            if !name.is_empty() {
                pkg.push(Decl {
                    name: name.to_vec(),
                    value,
                });
            }
        }
    }
    (ext, pkg)
}

/// The installed extensions, from their install record files.
fn installed_names(d: &Drawer) -> Vec<Vec<u8>> {
    let state = q(&[&d.dir, b"/extensions/.state"]);
    let mut out: Vec<Vec<u8>> = names(&state)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files"))
        .filter_map(|n| n.strip_suffix(b".files").map(|x| x.to_vec()))
        .collect();
    out.sort();
    out
}

fn record_version(d: &Drawer, name: &[u8]) -> Vec<u8> {
    record_line(d, name, b"version ").unwrap_or_else(|| b"unknown".to_vec())
}

fn record_kind(d: &Drawer, name: &[u8]) -> Vec<u8> {
    record_line(d, name, b"kind ").unwrap_or_else(|| b"feature".to_vec())
}

fn record_token(body: &[u8], prefix: &[u8]) -> Option<Vec<u8>> {
    for line in body.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some(v) = line.strip_prefix(prefix) {
            return Some(v.to_vec());
        }
    }
    None
}

fn record_line(d: &Drawer, name: &[u8], prefix: &[u8]) -> Option<Vec<u8>> {
    let rec = q(&[&d.dir, b"/extensions/.state/", name, b".files"]);
    let body = std::fs::read(path_of(&rec)).ok()?;
    record_token(&body, prefix)
}

/// A source token and the rest of the value after it, its leading blank kept in the rest.
fn split_source(value: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let v = value.trim_ascii_start();
    if v.first() == Some(&b'"') || v.first() == Some(&b'\'') {
        let quote = v[0];
        if let Some(end) = v[1..].iter().position(|&c| c == quote) {
            return (v[1..1 + end].to_vec(), v[2 + end..].to_vec());
        }
    }
    let end = v
        .iter()
        .position(|&c| c == b' ' || c == b'\t')
        .unwrap_or(v.len());
    (v[..end].to_vec(), v[end..].to_vec())
}

/// The fixed source grammar's path forms: a leading dot, a leading slash, or a drive letter.
fn path_source(token: &[u8]) -> bool {
    token.first() == Some(&b'.')
        || token.first() == Some(&b'/')
        || (token.len() >= 3
            && token[0].is_ascii_alphabetic()
            && token[1] == b':'
            && (token[2] == b'/' || token[2] == b'\\'))
}

/// One source token read from the configuration: the token in the one path spelling, so a
/// backslash form on Windows compares and installs as the folder the CLI would enter, and the
/// rest (pin, ref, aliases) as written.
fn source_token(value: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (token, rest) = split_source(value);
    (decode_path(&token), rest)
}

fn shipped(name: &[u8]) -> bool {
    SHIPPED.contains(&name)
}

/// The repository base of an official catalog address: its trailing ref stripped.
fn strip_ref(addr: &[u8]) -> Vec<u8> {
    match addr.iter().rposition(|&c| c == b'@') {
        Some(i) => addr[..i].to_vec(),
        None => addr.to_vec(),
    }
}

fn git_url(addr: &[u8]) -> bool {
    addr.windows(3).any(|w| w == b"://")
        || addr
            .iter()
            .position(|&c| c == b':')
            .is_some_and(|i| !addr[..i].contains(&b'/'))
}

/// The official catalog's shape, the workspace's catalog.official line first: the contract's
/// official catalog is configuration, so a workspace that points it at a mirror or a folder
/// keeps the shipped extensions' sources at that address. A value of none means no official
/// catalog, so the vendored copy stays the workspace's own and the five point into it. An absent
/// line is the binary's default repository, its release ref stripped.
fn official_base(d: &Drawer) -> Official {
    let Some(value) = config_value(&d.dir, b"catalog.official") else {
        return Official::GitHub(strip_ref(&crate::config::official_catalog()));
    };
    if value == b"none" {
        return Official::Folder(q(&[b"./", CATALOG]));
    }
    let (token, _) = source_token(&value);
    if token.is_empty() {
        return Official::GitHub(strip_ref(&crate::config::official_catalog()));
    }
    if path_source(&token) {
        let base = token.strip_suffix(b"/").unwrap_or(&token).to_vec();
        return Official::Folder(base);
    }
    if git_url(&token) {
        return Official::GitHub(strip_ref(&crate::config::official_catalog()));
    }
    Official::GitHub(strip_ref(&token))
}

/// The shipped extension's source at the drawer's release tag, in the official catalog's shape.
fn official_source(official: &Official, name: &[u8], version: &[u8]) -> Vec<u8> {
    match official {
        Official::GitHub(base) => q(&[base, b"/", name, b"@", version]),
        Official::Folder(base) => q(&[base, b"/", name]),
    }
}

/// The vendored catalog's folder for one name, as a workspace relative source.
fn vendored_folder(d: &Drawer, name: &[u8]) -> Option<Vec<u8>> {
    let at = q(&[&d.root, b"/", CATALOG, b"/", name]);
    if is_dir(&at) {
        Some(q(&[b"./", CATALOG, b"/", name]))
    } else {
        None
    }
}

/// The catalog folder a prior attempt backed up, when the live one is already gone: an in-step
/// resume after the vendored copy was removed still reinstalls offline from the backup.
fn backup_catalog(state: &State) -> Option<Vec<u8>> {
    let at = q(&[&state.backup()?, b"/runtime/", CATALOG]);
    is_dir(&at).then_some(at)
}

/// The folder to reinstall one extension from: the live vendored catalog, else the backup's.
fn local_folder(d: &Drawer, state: &State, name: &[u8]) -> Option<Vec<u8>> {
    vendored_folder(d, name).or_else(|| {
        let at = q(&[&backup_catalog(state)?, b"/", name]);
        is_dir(&at).then_some(at)
    })
}

/// One configuration path source as a path the plan can read: a rooted token (a leading slash, or
/// a drive letter with its separator, in the one spelling) stands on its own, and a relative one
/// sits under the workspace root. A drive official catalog is what makes the comparison right on
/// Windows, where an absolute folder source decodes to `C:/...`.
fn source_at(root: &[u8], token: &[u8]) -> Vec<u8> {
    let rooted = token.first() == Some(&b'/')
        || (token.len() >= 3
            && token[0].is_ascii_alphabetic()
            && token[1] == b':'
            && token[2] == b'/');
    if rooted {
        logical(token)
    } else {
        logical(&q(&[root, b"/", token]))
    }
}

/// Whether the vendored catalog folder holds a workspace's own catalog additions, which the
/// format 0 step keeps: a `catalog.<name>` line pointing at the folder (the official line
/// included, its path read lexically), a catalog file naming anything beyond the five shipped
/// entries, an extra folder, or an official catalog turned off, which leaves the vendored copy
/// as the workspace's own.
fn catalog_kept(d: &Drawer, body: Option<&[u8]>, official: &Official) -> bool {
    let target = logical(&q(&[&d.root, b"/", CATALOG]));
    if let Official::Folder(base) = official {
        if source_at(&d.root, base) == target {
            return true;
        }
    }
    if let Some(body) = body {
        for raw in conf::records(body) {
            let Line::Entry(k, rest) = conf::line(raw) else {
                continue;
            };
            if !(k.starts_with(b"catalog.")
                || k.starts_with(b"extension.")
                || k.starts_with(b"package."))
            {
                continue;
            }
            let Some(value) = conf::parse_val(rest) else {
                continue;
            };
            let (token, _) = source_token(&value);
            if !path_source(&token) {
                continue;
            }
            let at = source_at(&d.root, &token);
            if !is_dir(&at) {
                continue;
            }
            if at == target
                || at
                    .strip_prefix(target.as_slice())
                    .is_some_and(|r| r.first() == Some(&b'/'))
            {
                return true;
            }
        }
    }
    let at = q(&[&d.root, b"/", CATALOG]);
    if !is_dir(&at) {
        return false;
    }
    let list = q(&[&at, b"/catalog"]);
    let Ok(body) = std::fs::read(path_of(&list)) else {
        return true;
    };
    for raw in body.split(|&c| c == b'\n') {
        let line = raw.trim_ascii();
        if line.is_empty() || line.first() == Some(&b'#') {
            continue;
        }
        let mut words = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty());
        let Some(name) = words.next() else {
            continue;
        };
        if !shipped(name) {
            return true;
        }
        let Some(source) = words.next() else {
            return true;
        };
        if source != &q(&[b"./", name])[..] {
            return true;
        }
    }
    names(&at)
        .unwrap_or_default()
        .into_iter()
        .any(|n| n != b"catalog" && !shipped(&n))
}

/// Every regular file under a module's scripts folder, relative to that folder, sorted.
fn script_files(dir: &[u8], rel: &[u8], out: &mut Vec<Vec<u8>>) {
    let Ok(entries) = std::fs::read_dir(path_of(dir)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = os_bytes(&entry.file_name());
        if name.first() == Some(&b'.') {
            continue;
        }
        let at = q(&[dir, b"/", &name]);
        let mine = if rel.is_empty() {
            name.clone()
        } else {
            q(&[rel, b"/", &name])
        };
        let Ok(meta) = std::fs::symlink_metadata(path_of(&at)) else {
            continue;
        };
        if meta.file_type().is_dir() {
            script_files(&at, &mine, out);
        } else if meta.file_type().is_file() {
            out.push(mine);
        }
    }
}

/// The workspace module scan: the folders the step keeps, and the unported ones with the script
/// that sources config-lib for config_owner_verb.
struct WorkspaceScan {
    kept: Vec<Vec<u8>>,
    unported: Vec<(Vec<u8>, Vec<u8>)>,
}

/// The workspace modules the format 0 step keeps, and the ones whose config script still sources
/// config-lib for config_owner_verb. A folder whose name breaks the module name rule is already
/// disabled by name and stays out, as discovery skips it.
fn scan_workspace(d: &Drawer) -> WorkspaceScan {
    let root = q(&[&d.dir, b"/modules"]);
    let Ok(entries) = std::fs::read_dir(path_of(&root)) else {
        return WorkspaceScan {
            kept: Vec::new(),
            unported: Vec::new(),
        };
    };
    let mut names: Vec<Vec<u8>> = entries
        .flatten()
        .map(|e| os_bytes(&e.file_name()))
        .filter(|n| name_ok(n) && !is_builtin(n))
        .collect();
    names.sort();
    let (mut kept, mut unported) = (Vec::new(), Vec::new());
    for name in names {
        let md = q(&[&root, b"/", &name]);
        if !is_dir(&md) {
            continue;
        }
        let mut files = Vec::new();
        script_files(&q(&[&md, b"/scripts"]), b"", &mut files);
        files.sort();
        let mut found = None;
        for rel in &files {
            let Ok(bytes) = std::fs::read(path_of(&q(&[&md, b"/scripts/", rel]))) else {
                continue;
            };
            let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
            if has(CONFIG_LIB) && has(CONFIG_OWNER) {
                found = Some(q(&[b"scripts/", rel]));
                break;
            }
        }
        match found {
            Some(script) => unported.push((name, script)),
            None => kept.push(name),
        }
    }
    WorkspaceScan { kept, unported }
}

/// The shell era step's plan, read only: the accepted version, the loaders, the extension
/// lines, the install record's extensions, the LF state and the runtime copies present.
fn plan_shell(d: &Drawer, state: &State, sink: &mut Output) -> Result<Shell, i32> {
    // The shell-era marker stands from the step's first act, so a resumed run takes the version
    // from it and does not re-read the headers: the reseed rewrites the core law source before the
    // loaders, and that intermediate state (loader v0.89.1, core v0.90.0) must resume. Only a
    // drawer with no marker goes through the header acceptance.
    let version = match state.shell_version() {
        Some(v) => v,
        None => accept_shell_version(d, sink)?,
    };
    let WorkspaceScan {
        kept: workspace,
        unported,
    } = scan_workspace(d);
    if let Some((module, script)) = unported.first() {
        return Err(refuse_now(
            1,
            TRANSITION,
            &q(&[
                b"the workspace module '",
                module,
                b"' carries '",
                script,
                b"', which sources config-lib for config_owner_verb; the native engine has no config-lib: keep its config schema, declare '# config: owner' in its manifest, and delete the script verb, or disable it by name: move its folder out of the modules root (or rename it outside the module name rule), then retry",
            ]), sink));
    }
    let loaders = loader_files(d);
    let body = config_body(d, sink)?;
    validate_lines(body.as_deref(), sink)?;
    let (declared, package_lines) = declared_lines(body.as_deref());
    let official = official_base(d);
    let mut ext = Vec::new();
    for name in installed_names(d) {
        let declared_value = declared
            .iter()
            .find(|x| x.name == name)
            .map(|x| x.value.clone())
            .or_else(|| {
                package_lines
                    .iter()
                    .find(|x| x.name == name)
                    .map(|x| x.value.clone())
            });
        let (final_source, local) = match declared_value {
            Some(value) => {
                let (token, _) = source_token(&value);
                if path_source(&token) {
                    (token.clone(), Some(token))
                } else if shipped(&name) {
                    let final_source = official_source(&official, &name, &version);
                    let local = if path_source(&final_source) {
                        Some(final_source.clone())
                    } else {
                        local_folder(d, state, &name)
                    };
                    (final_source, local)
                } else {
                    (token.clone(), local_folder(d, state, &name))
                }
            }
            None => {
                if shipped(&name) {
                    let final_source = official_source(&official, &name, &version);
                    let local = if path_source(&final_source) {
                        Some(final_source.clone())
                    } else {
                        local_folder(d, state, &name)
                    };
                    (final_source, local)
                } else {
                    (Vec::new(), local_folder(d, state, &name))
                }
            }
        };
        ext.push(Ext {
            version: record_version(d, &name),
            kind: record_kind(d, &name),
            name,
            final_source,
            local,
        });
    }
    let lf = match crate::init::seed_lf(&q(&[&d.root, b"/", LF_FILE])) {
        Ok(Some(_)) => Lf::Seed,
        Ok(None) => Lf::Whole,
        Err(1) => {
            return Err(refuse_now(
                1,
                INVALID,
                b".gitattributes holds the LF block's begin line without its end line; repair the file, then retry", sink))
        }
        Err(_) => {
            return Err(refuse_now(
                2,
                b"ERR_STORAGE_READ",
                b".gitattributes cannot be read or is not a regular file; repair it, then retry", sink))
        }
    };
    let runtime = RUNTIME
        .iter()
        .filter(|rel| lstat(&q(&[&d.root, b"/", **rel])).is_some())
        .map(|rel| (**rel).to_vec())
        .collect();
    let catalog_keep = catalog_kept(d, body.as_deref(), &official);
    Ok(Shell {
        version,
        official,
        loaders,
        package_lines,
        declared,
        ext,
        lf,
        runtime,
        catalog_keep,
        workspace,
    })
}

// ---------------------------------------------------------------------------------------------
// The run, the backup, the freeze and the stamps.

/// The steps' resume stamps under the drawer's scratch.
struct State {
    dir: Vec<u8>,
}

impl State {
    fn new(d: &Drawer) -> State {
        State {
            dir: q(&[&d.root, b"/.contexture/tmp/migrate/state"]),
        }
    }

    fn exists(&self) -> bool {
        is_dir(&self.dir)
    }

    fn marker(&self) -> Vec<u8> {
        q(&[&self.dir, b"/", SHELL_MARKER])
    }

    fn pending(&self) -> bool {
        is_file(&self.marker())
    }

    fn begin_shell(&self, version: &[u8]) -> bool {
        mkdir_p(&self.dir) && std::fs::write(path_of(&self.marker()), q(&[version, b"\n"])).is_ok()
    }

    fn shell_version(&self) -> Option<Vec<u8>> {
        std::fs::read(path_of(&self.marker()))
            .ok()
            .map(|b| b.trim_ascii().to_vec())
            .filter(|b| !b.is_empty())
    }

    fn stamp(&self, step: Step) -> bool {
        let steps = q(&[&self.dir, b"/steps"]);
        if !mkdir_p(&steps) {
            return false;
        }
        let body = q(&[
            b"ctx ",
            VERSION.as_bytes(),
            b" ",
            &local_time("%Y-%m-%dT%H:%M:%S"),
            b"\n",
        ]);
        std::fs::write(path_of(&q(&[&steps, b"/", step.id()])), body).is_ok()
    }

    fn stamped(&self, step: Step) -> Option<Vec<u8>> {
        std::fs::read(path_of(&q(&[&self.dir, b"/steps/", step.id()])))
            .ok()
            .map(|b| b.trim_ascii().to_vec())
    }

    /// One unit's checkpoint inside a step, so a killed run resumes at the next unit.
    fn unit_stamp(&self, step: Step, unit: &[u8]) -> bool {
        let at = q(&[&self.dir, b"/unit-steps/", step.id(), b"/", unit]);
        if !mkdir_p(&q(&[&self.dir, b"/unit-steps/", step.id()])) {
            return false;
        }
        let body = q(&[
            b"ctx ",
            VERSION.as_bytes(),
            b" ",
            &local_time("%Y-%m-%dT%H:%M:%S"),
            b"\n",
        ]);
        std::fs::write(path_of(&at), body).is_ok()
    }

    fn unit_stamped(&self, step: Step, unit: &[u8]) -> bool {
        is_file(&q(&[&self.dir, b"/unit-steps/", step.id(), b"/", unit]))
    }

    fn backup(&self) -> Option<Vec<u8>> {
        std::fs::read(path_of(&q(&[&self.dir, b"/backup"])))
            .ok()
            .map(|b| b.trim_ascii().to_vec())
            .filter(|b| !b.is_empty())
    }

    fn set_backup(&self, path: &[u8]) {
        if mkdir_p(&self.dir) {
            let _ = std::fs::write(path_of(&q(&[&self.dir, b"/backup"])), q(&[path, b"\n"]));
        }
    }

    fn clear(&self) {
        let _ = remove_tree(&self.dir);
    }
}

/// The storage layer's moving freeze, held with this run's pid as its token, and released on
/// every exit. A killed run leaves a stale marker the next take reports and clears.
struct Freeze {
    resolver: Vec<u8>,
    root: Vec<u8>,
    pid: Vec<u8>,
    held: bool,
}

fn resolver(d: &Drawer) -> Option<Vec<u8>> {
    [
        placed(&q(&[&d.dir, b"/storage/scripts/driver-resolver"])),
        placed(&q(&[
            &d.root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|p| is_file(p) && searchable(p))
}

fn core(
    root: &[u8],
    resolver: &[u8],
    args: &[&[u8]],
    token: Option<&[u8]>,
) -> std::io::Result<std::process::Output> {
    let mut c = Command::new(path_of(resolver));
    for a in args {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("CTX_STORE_WORKSPACE", path_of(root))
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match token {
        Some(t) => {
            c.env("CTX_STORAGE_MOVE", path_of(t));
        }
        None => {
            c.env_remove("CTX_STORAGE_MOVE");
        }
    }
    ctx_storage::entry::child(&mut c);
    c.output()
}

/// The freeze state line: free, held <target>, or stale <target>.
fn freeze_state(root: &[u8], resolver: &[u8]) -> Option<Vec<u8>> {
    let out = core(root, resolver, &[b"move-state"], None).ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        out.stdout
            .split(|&c| c == b'\n')
            .next()
            .unwrap_or_default()
            .trim_ascii()
            .to_vec(),
    )
}

impl Freeze {
    fn take(d: &Drawer, configured: &[u8], sink: &mut Output) -> Result<Freeze, i32> {
        let Some(resolver) = resolver(d) else {
            return Err(refuse_now(
                2,
                b"ERR_DRIVER_NOT_FOUND",
                b"the storage core resolver is not installed, so the move's freeze cannot be held",
                sink,
            ));
        };
        let pid = std::process::id().to_string().into_bytes();
        let flag = q(&[b"--driver=", configured]);
        let out = match core(
            &d.root,
            &resolver,
            &[&flag, b"move-freeze", &pid, configured],
            None,
        ) {
            Ok(o) => o,
            Err(e) => {
                return Err(refuse_now(
                    2,
                    WRITE,
                    &q(&[
                        b"the storage freeze cannot be taken: ",
                        e.to_string().as_bytes(),
                    ]),
                    sink,
                ))
            }
        };
        if !out.status.success() {
            return Err(relay_resolver(
                &out.stderr,
                b"the storage freeze cannot be taken",
                sink,
            ));
        }
        if !out.stderr.is_empty() {
            sink.put(To::Err, &out.stderr);
        }
        Ok(Freeze {
            resolver,
            root: d.root.clone(),
            pid,
            held: true,
        })
    }

    /// The freeze's pass token as a value: handed to the resolver child by the one store that
    /// carries it, never placed in the process environment or a hook's or installer's child.
    fn token(&self) -> &[u8] {
        &self.pid
    }

    fn release(&mut self, sink: &mut Output) -> bool {
        if !self.held {
            return true;
        }
        let ok = match core(
            &self.root,
            &self.resolver,
            &[b"move-release", &self.pid],
            None,
        ) {
            Ok(o) if o.status.success() => true,
            Ok(o) => {
                if !o.stderr.is_empty() {
                    sink.put(To::Err, &o.stderr);
                }
                false
            }
            Err(e) => {
                warn(
                    &q(&[
                        b"the storage freeze cannot be released: ",
                        e.to_string().as_bytes(),
                    ]),
                    sink,
                );
                false
            }
        };
        if ok {
            self.held = false;
        }
        ok
    }
}

impl Freeze {
    /// The release a dropped freeze makes on its own: no sink is at hand, so a failure leaves
    /// the dead marker for the next run and prints nothing.
    fn release_quiet(&mut self) {
        if !self.held {
            return;
        }
        if let Ok(o) = core(
            &self.root,
            &self.resolver,
            &[b"move-release", &self.pid],
            None,
        ) {
            if o.status.success() {
                self.held = false;
            }
        }
    }
}

impl Drop for Freeze {
    fn drop(&mut self) {
        if self.held {
            self.release_quiet();
        }
    }
}

/// The resolver's own error reason and its trailing code, read from its stderr: the line marked
/// `driver-resolver: ERROR: `, else the first line that is not a `driver-resolver: notice: `
/// line, else the first line. A leading notice line is never reported as the reason when a real
/// failure line stands after it.
fn resolver_error(stderr: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let lines: Vec<&[u8]> = stderr
        .split(|&c| c == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .filter(|l| !l.is_empty())
        .collect();
    let chosen = lines
        .iter()
        .find(|l| l.starts_with(b"driver-resolver: ERROR: "))
        .or_else(|| {
            lines
                .iter()
                .find(|l| !l.starts_with(b"driver-resolver: notice: "))
        })
        .or_else(|| lines.first())
        .copied()
        .unwrap_or_default();
    let body = chosen
        .strip_prefix(b"driver-resolver: ERROR: ")
        .or_else(|| chosen.strip_prefix(b"driver-resolver: notice: "))
        .unwrap_or(chosen);
    if body.last() == Some(&b')') {
        if let Some(open) = body.iter().rposition(|&c| c == b'(') {
            if open >= 2
                && body[open - 1] == b' '
                && body[open + 1..body.len() - 1].starts_with(b"ERR_")
            {
                return (
                    body[..open - 1].to_vec(),
                    body[open + 1..body.len() - 1].to_vec(),
                );
            }
        }
    }
    (body.to_vec(), b"ERR_STORAGE_LOCKED".to_vec())
}

/// A resolver refusal's own error reason relayed under the migration's label, its code kept,
/// with the instruction to run ctx migrate again.
fn relay_resolver(stderr: &[u8], what: &[u8], sink: &mut Output) -> i32 {
    let (reason, code) = resolver_error(stderr);
    sink.put(
        To::Err,
        &q(&[
            b"ctx migrate: error: ",
            what,
            b": ",
            &reason,
            b"; run ctx migrate again (",
            &code,
            b")\n",
        ]),
    );
    2
}

/// The run's backup folder: the drawer's backups root, the local stamp and this run's pid. One
/// source for the path the guard reads and the folder the run writes, so the path past the
/// child-start limit refuses before the plan prints.
fn backup_root(d: &Drawer) -> Vec<u8> {
    let stamp = q(&[
        &local_time("%Y%m%d-%H%M%S"),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    q(&[&d.root, b"/.contexture/backups/migrate-", &stamp])
}

/// The parent folder of one backup copy, made when absent; the native write census reads one
/// line for the migration's three copy kinds.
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

fn backup(
    d: &Drawer,
    app: &crate::inputs::App,
    store: &Store,
    state: &State,
    p: &Plan,
    sink: &mut Output,
) -> Result<Vec<u8>, i32> {
    if let Some(prev) = state.backup() {
        if is_dir(&prev) {
            return Ok(prev);
        }
    }
    let dir = backup_root(d);
    if !mkdir_p(&dir) {
        return Err(refuse_now(
            2,
            WRITE,
            b"cannot create the migration's backup folder",
            sink,
        ));
    }
    let mut manifest = q(&[
        b"ctx migrate backup\nctx: ",
        VERSION.as_bytes(),
        b"\nrecord.format: ",
        p.format.to_string().as_bytes(),
        b"\nwritten-by: ",
    ]);
    match &p.written {
        Some(v) => manifest.extend_from_slice(v),
        None => manifest.extend_from_slice(b"none"),
    }
    if let Some(shell) = &p.shell {
        manifest.extend_from_slice(b"\nshell: ");
        manifest.extend_from_slice(&shell.version);
        manifest.extend_from_slice(b"\nruntime: ");
        manifest.extend_from_slice(shell.runtime.len().to_string().as_bytes());
    }
    if let Some(rec) = &p.records {
        let (docs, rhythms) = records::backup_counts(rec);
        manifest.extend_from_slice(b"\nrecords: ");
        manifest.extend_from_slice(docs.to_string().as_bytes());
        manifest.extend_from_slice(b"\nrhythms: ");
        manifest.extend_from_slice(rhythms.to_string().as_bytes());
    }
    manifest.extend_from_slice(b"\nsteps:");
    for step in &p.steps {
        manifest.extend_from_slice(b" ");
        manifest.extend_from_slice(step.id());
    }
    for f in &p.formats {
        if f.upgrade {
            manifest.extend_from_slice(&q(&[
                b"\nextension: ",
                &f.module,
                b" data-format ",
                f.recorded.as_deref().unwrap_or(b""),
                b" -> ",
                &f.declared,
            ]));
        }
    }
    manifest.push(b'\n');
    if std::fs::write(path_of(&q(&[&dir, b"/MANIFEST"])), manifest).is_err() {
        return Err(refuse_now(
            2,
            WRITE,
            b"cannot write the migration's backup manifest",
            sink,
        ));
    }
    let conf = q(&[&d.dir, b"/config"]);
    if is_file(&conf) {
        let bytes = std::fs::read(path_of(&conf)).unwrap_or_default();
        if std::fs::write(path_of(&q(&[&dir, b"/config.before"])), bytes).is_err() {
            return Err(refuse_now(
                2,
                WRITE,
                b"cannot back the workspace configuration up",
                sink,
            ));
        }
    }
    for f in &p.formats {
        if !f.upgrade {
            continue;
        }
        let at = q(&[&dir, b"/extensions/", &f.module]);
        backup_namespace(app, &f.module, &at, sink)?;
    }
    if let Some(shell) = &p.shell {
        let rt = q(&[&dir, b"/runtime"]);
        if !is_dir(&rt) {
            if !mkdir_p(&rt) {
                return Err(refuse_now(
                    2,
                    WRITE,
                    b"cannot create the runtime backup folder",
                    sink,
                ));
            }
            for rel in &shell.runtime {
                let rel = rel.as_slice();
                let from = q(&[&d.root, b"/", rel]);
                let to = q(&[&rt, b"/", rel]);
                if !ensure_parent(&to) {
                    return Err(refuse_now(2, WRITE, b"cannot create a backup folder", sink));
                }
                if !copy_tree(&from, &to) {
                    return Err(refuse_now(
                        2,
                        WRITE,
                        &q(&[b"cannot back '", rel, b"' up"]),
                        sink,
                    ));
                }
            }
        }
        for at in shell
            .loaders
            .iter()
            .chain(std::iter::once(&q(&[&d.root, b"/", LF_FILE])))
        {
            if !is_file(at) {
                continue;
            }
            let rel = at
                .strip_prefix(q(&[&d.root, b"/"]).as_slice())
                .unwrap_or(at);
            let to = q(&[&dir, b"/root/", rel]);
            if !ensure_parent(&to) {
                return Err(refuse_now(2, WRITE, b"cannot create a backup folder", sink));
            }
            if !copy_file(at, &to) {
                return Err(refuse_now(
                    2,
                    WRITE,
                    &q(&[b"cannot back '", rel, b"' up"]),
                    sink,
                ));
            }
        }
    }
    for h in &p.rewrites {
        let Ok(Some(bytes)) = store.get(&h.key) else {
            return Err(refuse_now(
                2,
                b"ERR_STORAGE_READ",
                &q(&[b"cannot read '", &h.key, b"' for the backup"]),
                sink,
            ));
        };
        let rel = q(&[b"/files/", &h.key, b".md"]);
        let at = q(&[&dir, rel.as_slice()]);
        if !ensure_parent(&at) {
            return Err(refuse_now(2, WRITE, b"cannot create a backup folder", sink));
        }
        if std::fs::write(path_of(&at), &bytes).is_err() {
            return Err(refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &h.key, b"' up"]),
                sink,
            ));
        }
    }
    if let Some(lp) = &p.loaders {
        backup_loaders(lp, &dir, sink)?;
    }
    if let Some(rec) = &p.records {
        records::backup_records(d, app, rec, &dir, sink)?;
    }
    state.set_backup(&dir);
    Ok(dir)
}

fn run(d: &Drawer, app: &crate::inputs::App, store: &Store, p: Plan, sink: &mut Output) -> i32 {
    if !p.both_roots.is_empty() {
        return both_refusal(&p.both_roots, sink);
    }
    if let Some(rec) = &p.records {
        if !rec.undeclared_modules.is_empty() {
            return records::undeclared_refusal(&rec.undeclared_modules, sink);
        }
    }
    let state = State::new(d);
    let resuming = state.exists();
    sink.put(
        To::Out,
        format!(
            "ctx migrate: {} step{}{}\n",
            p.steps.len(),
            if p.steps.len() == 1 { "" } else { "s" },
            if resuming {
                ", resuming from the last stamped step"
            } else {
                ""
            }
        )
        .as_bytes(),
    );
    if resuming {
        for step in [
            Step::RuntimeAnchor,
            Step::RootMove,
            Step::PointerRewrite,
            Step::FormatZero,
            Step::Records,
            Step::ExtensionFormats,
            Step::RecordFormat,
            Step::Cleanup,
        ] {
            if let Some(stamp) = state.stamped(step) {
                sink.put(
                    To::Out,
                    &q(&[
                        b"resume: ",
                        step.id(),
                        b" already stamped at ",
                        &stamp,
                        b"\n",
                    ]),
                );
            }
        }
    }
    let configured = conf::driver(&d.dir).unwrap_or_else(|| b"posix".to_vec());
    let freeze_line = resolver(d).and_then(|r| freeze_state(&d.root, &r));
    if let Some(line) = &freeze_line {
        if line.starts_with(b"held") {
            return refuse_now(
                2,
                b"ERR_STORAGE_LOCKED",
                &q(&[
                    b"the storage layer is being moved by a live holder (",
                    line,
                    b"); retry after that move ends",
                ]),
                sink,
            );
        }
        if line.starts_with(b"stale") {
            warn(
                &q(&[
                    b"a dead holder left the storage freeze (",
                    line,
                    b"); the take clears it and the run resumes",
                ]),
                sink,
            );
        }
    }
    // A transplanted drawer has no runnable storage core before the format 0 step; the freeze is
    // taken inside that step right after the reseed, when a resolver stands.
    let late_freeze = p.shell.is_some() && resolver(d).is_none();
    let mut freeze = if late_freeze {
        None
    } else if p.has_record_steps()
        || p.formats.iter().any(|f| f.upgrade)
        || freeze_line
            .as_deref()
            .is_some_and(|l| l.starts_with(b"stale"))
    {
        match Freeze::take(d, &configured, sink) {
            Ok(f) => Some(f),
            Err(rc) => return rc,
        }
    } else {
        None
    };
    if freeze.is_some() {
        sink.put(
            To::Out,
            &q(&[
                b"ctx migrate: storage freeze taken with driver '",
                &configured,
                b"'\n",
            ]),
        );
    }
    let frozen_store = match &freeze {
        Some(f) => store.with_freeze(Some(f.token().to_vec())),
        None => store.with_freeze(None),
    };
    if p.steps.is_empty() {
        let format_zero_stamped = resuming && state.stamped(Step::FormatZero).is_some();
        if resuming {
            state.clear();
        }
        if let Some(mut f) = freeze {
            f.release(sink);
        }
        sink.put(
            To::Out,
            &q(&[
                b"ctx migrate: nothing left to migrate; record.format 2, written by ctx ",
                VERSION.as_bytes(),
                b"\nmigrated: 0\n",
            ]),
        );
        if format_zero_stamped {
            print_renormalize(sink);
        }
        return 0;
    }
    let backup_dir = match backup(d, app, store, &state, &p, sink) {
        Ok(b) => b,
        Err(rc) => {
            if let Some(mut f) = freeze {
                let _ = f.release(sink);
            }
            return rc;
        }
    };
    sink.put(To::Out, &q(&[b"ctx migrate: backup ", &backup_dir, b"\n"]));
    if let Some(rec) = &p.records {
        records::print_standing_documents(rec, sink);
    }
    let mut done_now = 0;
    let format_zero_ran = p.steps.contains(&Step::FormatZero);
    for step in &p.steps {
        if state.stamped(*step).is_some() {
            continue;
        }
        let outcome = match step {
            Step::RuntimeAnchor => match crate::anchor::write_running(&d.dir) {
                Ok(()) => 0,
                Err(rc) => {
                    sink.put(
                        To::Err,
                        b"ctx migrate: error: stopped at runtime-anchor; the steps stamped before it stay stamped, so a rerun resumes from it\n",
                    );
                    rc
                }
            },
            Step::RootMove => root_move(&frozen_store, &p, sink),
            Step::PointerRewrite => pointer_rewrite(d, app, &frozen_store, &p, sink),
            Step::FormatZero => {
                // The format 0 step's extension reinstalls write their own records through the
                // shared store, which carries no migration freeze token; release the freeze
                // before the step so those writes land, and nothing after this step writes under
                // the freeze in a shell-era plan.
                if let Some(f) = freeze.as_mut() {
                    if !f.release(sink) {
                        warn(
                            b"the storage freeze could not be released; the next run clears the dead marker",
                            sink,
                        );
                    }
                }
                format_zero(d, app, &p, &backup_dir, &state, sink)
            }
            Step::Records => {
                let token = freeze.as_ref().map(|f| f.token().to_vec());
                match &p.records {
                    Some(rec) => records::run_records(d, app, rec, &state, token.as_deref(), sink),
                    None => 0,
                }
            }
            Step::RecordFormat => {
                let seeded = record_payload(d, sink);
                if seeded != 0 {
                    seeded
                } else {
                    let wrote = record_format(d, &p, sink);
                    if wrote == 0 {
                        sink.put(
                            To::Out,
                            b"  record-format payload: core law source, builtin modules, storage schema, and onboarding text seeded from this ctx; law layer composed\n",
                        );
                    }
                    wrote
                }
            }
            Step::Cleanup => {
                let token = freeze.as_ref().map(|f| f.token().to_vec());
                match &p.records {
                    Some(rec) => {
                        records::cleanup_old(d, app, rec, &backup_dir, token.as_deref(), sink)
                    }
                    None => 0,
                }
            }
            Step::ExtensionFormats => {
                let token = freeze.as_ref().map(|f| f.token().to_vec());
                extension_formats(d, app, &p, &backup_dir, token.as_deref(), sink)
            }
        };
        if outcome != 0 {
            if let Some(mut f) = freeze {
                f.release(sink);
            }
            return outcome;
        }
        if state.stamp(*step) {
            sink.put(To::Out, &q(&[b"step ", step.id(), b": done; stamped\n"]));
        } else {
            warn(
                &q(&[
                    b"the step stamp of ",
                    step.id(),
                    b" cannot be written; a rerun repeats the step, which is safe",
                ]),
                sink,
            );
        }
        done_now += 1;
        if env_bytes(TEST_STOP) == step.id() {
            sink.put(
                To::Err,
                b"ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n",
            );
            if let Some(mut f) = freeze {
                f.release(sink);
            }
            return 1;
        }
    }
    let format_zero_done = format_zero_ran || state.stamped(Step::FormatZero).is_some();
    state.clear();
    if let Some(mut f) = freeze {
        if !f.release(sink) {
            warn(
                b"the storage freeze could not be released; the next run clears the dead marker",
                sink,
            );
        }
    }
    sink.put(
        To::Out,
        &q(&[
            b"migrated: ",
            done_now.to_string().as_bytes(),
            b" step",
            if done_now == 1 { b"" } else { b"s" },
            b"; record.format 2, written by ctx ",
            VERSION.as_bytes(),
            b"\n",
        ]),
    );
    if format_zero_done {
        print_renormalize(sink);
    }
    0
}

fn root_move(store: &Store, p: &Plan, sink: &mut Output) -> i32 {
    if !p.both_roots.is_empty() {
        return both_refusal(&p.both_roots, sink);
    }
    let mut moved = 0usize;
    for unit in &p.units {
        let prefix = q(&[unit, b"/"]);
        match store.promote(&prefix) {
            Ok(answer) => {
                if answer
                    .windows(b"\"state\":\"moved\"".len())
                    .any(|w| w == b"\"state\":\"moved\"")
                {
                    moved += 1;
                }
            }
            Err(f) => {
                return relay(
                    &q(&[b"the root move of unit '", unit, b"' refused"]),
                    &f,
                    sink,
                )
            }
        }
    }
    sink.put(
        To::Out,
        &q(&[
            b"  root-move: ",
            p.units.len().to_string().as_bytes(),
            b" units checked, ",
            moved.to_string().as_bytes(),
            b" moved out of the deprecated root\n",
        ]),
    );
    0
}

fn pointer_rewrite(
    _d: &Drawer,
    app: &crate::inputs::App,
    store: &Store,
    p: &Plan,
    sink: &mut Output,
) -> i32 {
    let mut values = 0usize;
    for h in &p.rewrites {
        let Ok(Some(bytes)) = store.get(&h.key) else {
            return refuse_now(
                2,
                b"ERR_STORAGE_READ",
                &q(&[b"cannot read '", &h.key, b"' to rewrite its pointers"]),
                sink,
            );
        };
        let (after, count) = rewrite_text(&bytes, &h.unit, app);
        if count > 0 {
            if let Err(f) = store.put(&h.key, &after) {
                return relay(&q(&[b"cannot write '", &h.key, b"' rewritten"]), &f, sink);
            }
            values += count;
        }
    }
    sink.put(
        To::Out,
        &q(&[
            b"  pointer-rewrite: ",
            values.to_string().as_bytes(),
            b" pointer",
            if values == 1 { &b""[..] } else { &b"s"[..] },
            b" rewritten in ",
            p.rewrites.len().to_string().as_bytes(),
            b" artifacts\n",
        ]),
    );
    0
}

fn write_key(d: &Drawer, key: &[u8], value: &[u8], sink: &mut Output) -> Result<(), i32> {
    write_raw(d, key, value, sink)
}

fn write_raw(d: &Drawer, key: &[u8], value: &[u8], sink: &mut Output) -> Result<(), i32> {
    match crate::config::writer::apply(
        &d.dir,
        key,
        crate::config::writer::Mode::Raw(value),
        ctx_storage::LOCK_WAIT,
    ) {
        Ok(()) => Ok(()),
        Err(f) => Err(refuse_now(
            f.rc,
            if f.rc == 2 { WRITE } else { INVALID },
            &q(&[b"cannot write '", key, b"' in the workspace configuration"]),
            sink,
        )),
    }
}

fn unset_key(d: &Drawer, key: &[u8], sink: &mut Output) -> Result<(), i32> {
    match crate::config::writer::apply(
        &d.dir,
        key,
        crate::config::writer::Mode::Unset,
        ctx_storage::LOCK_WAIT,
    ) {
        Ok(()) => Ok(()),
        Err(f) => Err(refuse_now(
            f.rc,
            if f.rc == 2 { WRITE } else { INVALID },
            &q(&[
                b"cannot remove '",
                key,
                b"' from the workspace configuration",
            ]),
            sink,
        )),
    }
}

/// The record migration's payload arrival: seed this binary's own payload texts through ctx
/// init's one seed function, then compose the law layer. The format stamp is written only after
/// both succeed, so a failed seed or composition leaves record.format 1 and the step unstamped
/// for a rerun.
fn record_payload(d: &Drawer, sink: &mut Output) -> i32 {
    if let Err(rc) = crate::init::seed_payload(&d.dir) {
        return refuse_now(
            rc,
            WRITE,
            b"cannot seed the payload's core law source, builtin modules, storage schema, and onboarding text",
            sink,
        );
    }
    let mut composed = Output::capture();
    if crate::compose::embedded_in(&q(&[&d.dir, b"/laws"]), &mut composed) != 0 {
        let err = composed.err_text().to_vec();
        if !err.is_empty() {
            sink.put(To::Err, &err);
        }
        return refuse_now(
            2,
            WRITE,
            b"the law layer did not recompose after the payload seed; the backup and the step marker stand, so a rerun resumes",
            sink,
        );
    }
    0
}

fn record_format(d: &Drawer, p: &Plan, sink: &mut Output) -> i32 {
    if let Some(lp) = &p.loaders {
        if let Err(rc) = apply_loaders(d, lp, sink) {
            return rc;
        }
    }
    if let Err(rc) = write_key(d, WRITTEN_KEY, VERSION.as_bytes(), sink) {
        return rc;
    }
    if let Err(rc) = write_key(d, FORMAT_KEY, b"2", sink) {
        return rc;
    }
    sink.put(
        To::Out,
        &q(&[
            b"  record-format: record.format 2 and record.written-by ctx ",
            VERSION.as_bytes(),
            b" (was ",
            &written_phrase(p.written.as_deref()),
            b")\n",
        ]),
    );
    if let Some(lp) = &p.loaders {
        if !lp.entries.is_empty() {
            sink.put(To::Out, &loader_run_line(lp));
        }
    }
    0
}

/// One install record's `data-format <module> <n>` line set to the new number, the other lines
/// byte for byte; a record with no line for the module gains one.
fn stamp_record(file: &[u8], module: &[u8], n: &[u8], sink: &mut Output) -> Result<(), i32> {
    let Ok(body) = std::fs::read(path_of(file)) else {
        return Err(refuse_now(
            2,
            b"ERR_STORAGE_READ",
            &q(&[
                b"cannot read the install record '",
                file,
                b"' to stamp its data format",
            ]),
            sink,
        ));
    };
    let mut out = Vec::new();
    let mut done = false;
    for raw in body.split_inclusive(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\n").unwrap_or(raw);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let f: Vec<&[u8]> = line
            .split(|&c| c == b' ' || c == b'\t')
            .filter(|w| !w.is_empty())
            .collect();
        if f.len() == 3 && f[0] == b"data-format" && f[1] == module {
            out.extend_from_slice(&q(&[b"data-format ", module, b" ", n, b"\n"]));
            done = true;
        } else {
            out.extend_from_slice(raw);
        }
    }
    if !done {
        out.extend_from_slice(&q(&[b"data-format ", module, b" ", n, b"\n"]));
    }
    let tmp = q(&[file, b".tmp"]);
    if std::fs::write(path_of(&tmp), &out).is_err()
        || ctx_storage::sys::replace(&tmp, file).is_err()
    {
        return Err(refuse_now(
            2,
            WRITE,
            &q(&[b"cannot write the install record '", file, b"'"]),
            sink,
        ));
    }
    Ok(())
}

/// One module's namespace written whole under the backup: every key and its raw value, the
/// relative path under the module's folder. A list or read failure stops before the hook.
fn backup_namespace(
    app: &crate::inputs::App,
    module: &[u8],
    dir: &[u8],
    sink: &mut Output,
) -> Result<(), i32> {
    let store = Store::open(&app.opened, &app.edge, module).with_help(false);
    let keys = match store.list(b"") {
        Ok(k) => k,
        Err(f) => {
            return Err(relay(
                &q(&[b"cannot list the keys of module '", module, b"'"]),
                &f,
                sink,
            ))
        }
    };
    let mut wrote = false;
    for key in keys {
        if key.is_empty() {
            continue;
        }
        let value = match store.get(&key) {
            Ok(Some(v)) => v,
            Ok(None) => continue,
            Err(f) => {
                return Err(relay(
                    &q(&[b"cannot read '", &key, b"' for the extension backup"]),
                    &f,
                    sink,
                ))
            }
        };
        let at = q(&[dir, b"/", &key]);
        if !ensure_parent(&at) {
            return Err(refuse_now(
                2,
                WRITE,
                b"cannot create a folder for the extension backup",
                sink,
            ));
        }
        if std::fs::write(path_of(&at), &value).is_err() {
            return Err(refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &key, b"' up"]),
                sink,
            ));
        }
        wrote = true;
    }
    if !wrote && !is_dir(dir) && !mkdir_p(dir) {
        return Err(refuse_now(
            2,
            WRITE,
            b"cannot create the extension backup folder",
            sink,
        ));
    }
    Ok(())
}

/// The extension data format step: each module's upgrade hook runs once its namespace is backed
/// up, under its own installed name and folder, and a failure stops the run before the record
/// takes the number, so the next run repeats it. A record with no line for a declaring module
/// only writes the number, no hook.
fn extension_formats(
    d: &Drawer,
    app: &crate::inputs::App,
    p: &Plan,
    backup_dir: &[u8],
    token: Option<&[u8]>,
    sink: &mut Output,
) -> i32 {
    for f in &p.formats {
        if !f.upgrade {
            if let Err(rc) = stamp_record(&f.file, &f.module, &f.declared, sink) {
                return rc;
            }
            sink.put(
                To::Out,
                &q(&[
                    b"  extension-data-format: ",
                    &f.module,
                    b" recorded at ",
                    &f.declared,
                    b"\n",
                ]),
            );
            continue;
        }
        let old = f.recorded.clone().unwrap_or_default();
        sink.put(
            To::Out,
            &q(&[
                b"  extension-data-format: ",
                &f.module,
                b" data format ",
                &old,
                b" -> ",
                &f.declared,
                b"; its upgrade hook runs after the backup under ",
                backup_dir,
                b"/extensions/",
                &f.module,
                b"\n",
            ]),
        );
        let nd = q(&[&d.dir, b"/extensions/modules/", &f.module]);
        let (rc, stdout) = crate::hooks::run_upgrade_capture(d, &f.module, &nd, sink);
        if rc != 0 {
            return refuse_now(
                1,
                TRANSITION,
                &q(&[
                    b"the upgrade hook of module '",
                    &f.module,
                    b"' failed (rc ",
                    rc.to_string().as_bytes(),
                    b"); its data is backed up under ",
                    backup_dir,
                    b"/extensions/",
                    &f.module,
                    b", and the step is not stamped, so a rerun resumes",
                ]),
                sink,
            );
        }
        let lists = match upgrade::land_lists(d, app, &f.module, token, &stdout, sink) {
            Ok(n) => n,
            Err(rc) => return rc,
        };
        if let Err(rc) = stamp_record(&f.file, &f.module, &f.declared, sink) {
            return rc;
        }
        sink.put(
            To::Out,
            &q(&[
                b"  extension-data-format: ",
                &f.module,
                b" upgraded to ",
                &f.declared,
                b"; the record reads ",
                &f.declared,
                b"; ",
                lists.to_string().as_bytes(),
                b" record list",
                if lists == 1 { &b""[..] } else { &b"s"[..] },
                b" landed\n",
            ]),
        );
    }
    0
}

/// The format 0 step: accept the last in-drawer release, back the runtime copies up and remove
/// them in favor of the machine payload's texts and links, refresh the extension lines, reinstall
/// the installed extensions without their old hooks, seed the LF block, stamp the format, rewrite
/// the loaders to ctx compose, and recompose.
fn format_zero(
    d: &Drawer,
    app: &crate::inputs::App,
    p: &Plan,
    backup_dir: &[u8],
    state: &State,
    sink: &mut Output,
) -> i32 {
    let Some(shell) = &p.shell else {
        return refuse_now(2, UNSUPPORTED, b"the format 0 step has no plan", sink);
    };
    if !state.begin_shell(&shell.version) {
        warn(
            b"the shell-era resume marker cannot be written; a rerun repeats the step",
            sink,
        );
    }
    // The runtime copies: the catalog stays until the reinstalls have read it.
    let mut removed = 0usize;
    for rel in &shell.runtime {
        if rel.as_slice() == CATALOG {
            continue;
        }
        let rel = rel.as_slice();
        let at = q(&[&d.root, b"/", rel]);
        if lstat(&at).is_some() {
            if !remove_tree(&at) {
                return refuse_now(
                    2,
                    WRITE,
                    &q(&[b"cannot remove the runtime copy '", rel, b"'"]),
                    sink,
                );
            }
            removed += 1;
        }
    }
    if let Err(rc) = crate::init::reseed(&d.dir) {
        return refuse_now(
            rc,
            WRITE,
            b"cannot seed the machine payload's law source, modules, storage schema, onboarding text and links", sink);
    }
    // The extension reinstalls write their own records through the shared store, which carries
    // no migration freeze token, so no freeze is held inside the format 0 step.
    let rc = (|| -> i32 {
        sink.put(
            To::Out,
            &q(&[
                b"  format-0 runtime: ",
                removed.to_string().as_bytes(),
                b" copies backed up under ",
                backup_dir,
                b"/runtime; ",
                if shell.catalog_keep {
                    b"the copies removed and the workspace catalog kept; "
                } else {
                    b"the copies and the vendored catalog removed; "
                },
                b"the machine payload's texts and links reseeded\n",
            ]),
        );
        let mut ws = q(&[
            b"  format-0 workspace: ",
            shell.workspace.len().to_string().as_bytes(),
            b" module",
            if shell.workspace.len() == 1 {
                &b""[..]
            } else {
                &b"s"[..]
            },
            b" kept",
        ]);
        if !shell.workspace.is_empty() {
            ws.extend_from_slice(b": ");
            for (i, m) in shell.workspace.iter().enumerate() {
                if i > 0 {
                    ws.extend_from_slice(b", ");
                }
                ws.extend_from_slice(m);
            }
        }
        ws.push(b'\n');
        sink.put(To::Out, &ws);
        if env_bytes(TEST_STOP) == b"format-0-mid" {
            sink.put(
            To::Err,
            b"ctx migrate: error: stopped inside the format 0 step by CTX_MIGRATE_TEST_STOP (ERR_INVALID_ARGUMENT)\n",
        );
            return 1;
        }
        if let Err(rc) = rewrite_extension_lines(d, shell, sink) {
            return rc;
        }
        sink.put(
        To::Out,
        &q(&[
            b"  format-0 package lines: ",
            shell.package_lines.len().to_string().as_bytes(),
            b" rewritten as extension lines; the shipped sources refreshed to the official catalog at ",
            &shell.version,
            b"\n",
        ]),
    );
        let reinstalled = reinstall(d, app, shell, sink);
        if reinstalled != 0 {
            return reinstalled;
        }
        if !shell.catalog_keep {
            let at = q(&[&d.root, b"/", CATALOG]);
            if lstat(&at).is_some() && !remove_tree(&at) {
                return refuse_now(2, WRITE, b"cannot remove the vendored catalog copy", sink);
            }
        }
        if env_bytes(TEST_STOP) == b"format-0-catalog" {
            sink.put(
            To::Err,
            b"ctx migrate: error: stopped after the vendored catalog removal by CTX_MIGRATE_TEST_STOP (ERR_INVALID_ARGUMENT)\n",
        );
            return 1;
        }
        let lf = q(&[&d.root, b"/", LF_FILE]);
        match crate::init::seed_lf(&lf) {
        Ok(Some(bytes)) => {
            if std::fs::write(path_of(&lf), bytes).is_err() {
                return refuse_now(2, WRITE, b"cannot write .gitattributes", sink);
            }
            sink.put(To::Out, b"  format-0 LF block: seeded once, last\n");
        }
        Ok(None) => sink.put(
            To::Out,
            b"  format-0 LF block: already whole; the other lines stay byte for byte\n",
        ),
        Err(1) => {
            return refuse_now(
                1,
                INVALID,
                b".gitattributes holds the LF block's begin line without its end line; repair the file, then retry", sink)
        }
        Err(_) => {
            return refuse_now(
                2,
                b"ERR_STORAGE_READ",
                b".gitattributes cannot be read or is not a regular file; repair it, then retry", sink)
        }
    }
        let stamped = record_format(d, p, sink);
        if stamped != 0 {
            return stamped;
        }
        for at in &shell.loaders {
            if std::fs::write(path_of(at), crate::init::machine_loader()).is_err() {
                return refuse_now(
                    2,
                    WRITE,
                    &q(&[b"cannot rewrite the loader '", at, b"' to ctx compose"]),
                    sink,
                );
            }
        }
        sink.put(
            To::Out,
            &q(&[
                b"  format-0 loaders: ",
                shell.loaders.len().to_string().as_bytes(),
                b" rewritten to ctx compose\n",
            ]),
        );
        if crate::compose::embedded_in(&q(&[&d.dir, b"/laws"]), sink) != 0 {
            return refuse_now(
            2,
            WRITE,
            b"the law layer did not recompose after the migration; the backup and the step marker stand, so a rerun resumes", sink);
        }
        sink.put(To::Out, b"  format-0 recompose: the law layer is current\n");
        0
    })();
    rc
}

/// The value one extension line keeps: the source, quoted when it holds a blank, then the rest.
fn line_value(source: &[u8], rest: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if source.iter().any(|&c| c == b' ' || c == b'\t') {
        out.extend_from_slice(b"\"");
        out.extend_from_slice(source);
        out.extend_from_slice(b"\"");
    } else {
        out.extend_from_slice(source);
    }
    out.extend_from_slice(rest);
    out
}

/// Sets one extension line's source, keeping its pin, ref and aliases; no line is added for a
/// name with no source.
fn set_source(d: &Drawer, name: &[u8], source: &[u8], sink: &mut Output) -> Result<(), i32> {
    let key = q(&[b"extension.", name]);
    let rest = config_value(&d.dir, &key)
        .map(|v| split_source(&v).1)
        .unwrap_or_default();
    write_raw(d, &key, &line_value(source, &rest), sink)
}

/// Rewrites the retired package lines and refreshes the shipped extension lines to the official
/// catalog at the drawer's release tag; a path source stays as the workspace declared it.
fn rewrite_extension_lines(d: &Drawer, shell: &Shell, sink: &mut Output) -> Result<(), i32> {
    for pkg in &shell.package_lines {
        let (token, rest) = source_token(&pkg.value);
        let final_source = if shipped(&pkg.name) && !path_source(&token) {
            official_source(&shell.official, &pkg.name, &shell.version)
        } else {
            token
        };
        let key = q(&[b"extension.", &pkg.name]);
        write_raw(d, &key, &line_value(&final_source, &rest), sink)?;
        unset_key(d, &q(&[b"package.", &pkg.name]), sink)?;
    }
    for decl in &shell.declared {
        let (token, _) = source_token(&decl.value);
        if shipped(&decl.name) && !path_source(&token) {
            set_source(
                d,
                &decl.name,
                &official_source(&shell.official, &decl.name, &shell.version),
                sink,
            )?;
        }
    }
    for e in &shell.ext {
        if e.final_source.is_empty() {
            continue;
        }
        set_source(d, &e.name, &e.final_source, sink)?;
    }
    Ok(())
}

/// Reinstalls each installed extension from its source without its old hooks, keeping its data;
/// an unmet need leaves it uninstalled with its data kept and named.
fn reinstall(d: &Drawer, app: &crate::inputs::App, shell: &Shell, sink: &mut Output) -> i32 {
    let mut edge = app.edge.clone();
    edge.help = false;
    let quiet = crate::inputs::App {
        opened: app.opened.clone(),
        edge,
        ctx_bin: app.ctx_bin.clone(),
    };
    let app = &quiet;
    std::env::set_var(SKIP_HOOKS, "1");
    let mut done = 0usize;
    let mut unmet = 0usize;
    let mut out_of_scope = 0usize;
    for e in &shell.ext {
        if e.kind == b"driver" {
            sink.put(
                To::Out,
                &q(&[
                    b"  format-0 extension ",
                    &e.name,
                    b": left installed; a driver extension is not reinstalled under the migration's freeze\n",
                ]),
            );
            continue;
        }
        // The five the v0.89 line's official catalog ships are shell extensions, and the Windows
        // host does not carry them (WINDOWS_EXTENSIONS_OUT): their data stays under the uninstall's
        // keep answer and the line names the decision, rather than reinstalling a verb no host
        // here runs.
        if cfg!(windows) && shipped(&e.name) {
            std::env::set_var("CTX_PACKAGE_DATA", "keep");
            let arg = OsString::from(String::from_utf8_lossy(&e.name).into_owned());
            let urc = crate::package::uninstall::main(&d.root, app, &[arg], sink);
            std::env::remove_var("CTX_PACKAGE_DATA");
            if urc != 0 {
                std::env::remove_var(SKIP_HOOKS);
                return urc;
            }
            if let Err(rc) = set_source(d, &e.name, &e.final_source, sink) {
                std::env::remove_var(SKIP_HOOKS);
                return rc;
            }
            sink.put(
                To::Out,
                &q(&[
                    b"  format-0 extension ",
                    &e.name,
                    b" at ",
                    &e.version,
                    b": left uninstalled, its data kept: the shipped shell extension is out of scope on Windows (WINDOWS_EXTENSIONS_OUT)\n",
                ]),
            );
            out_of_scope += 1;
            continue;
        }
        if e.final_source.is_empty() {
            sink.put(
                To::Out,
                &q(&[
                    b"  format-0 extension ",
                    &e.name,
                    b": left installed; no extension line records a source to reinstall from\n",
                ]),
            );
            continue;
        }
        let install_source = e.local.clone().unwrap_or_else(|| e.final_source.clone());
        // The line carries the final source before the install, so a kill inside the reinstall
        // leaves a valid line; the install reads its local source argument, never the line.
        if let Err(rc) = set_source(d, &e.name, &e.final_source, sink) {
            std::env::remove_var(SKIP_HOOKS);
            return rc;
        }
        let rc = crate::package::verbs::main(
            d,
            app,
            &[b"install".to_vec(), install_source.clone()],
            sink,
        );
        if rc == 3 {
            std::env::set_var("CTX_PACKAGE_DATA", "keep");
            let arg = OsString::from(String::from_utf8_lossy(&e.name).into_owned());
            let urc = crate::package::uninstall::main(&d.root, app, &[arg], sink);
            std::env::remove_var("CTX_PACKAGE_DATA");
            if urc != 0 {
                std::env::remove_var(SKIP_HOOKS);
                return urc;
            }
            if let Err(rc) = set_source(d, &e.name, &e.final_source, sink) {
                std::env::remove_var(SKIP_HOOKS);
                return rc;
            }
            sink.put(
                To::Out,
                &q(&[
                    b"  format-0 extension ",
                    &e.name,
                    b" at ",
                    &e.version,
                    b": left uninstalled, its data kept: an unmet need\n",
                ]),
            );
            unmet += 1;
            continue;
        }
        if rc != 0 {
            let _ = set_source(d, &e.name, &e.final_source, sink);
            std::env::remove_var(SKIP_HOOKS);
            return rc;
        }
        if let Err(rc) = set_source(d, &e.name, &e.final_source, sink) {
            std::env::remove_var(SKIP_HOOKS);
            return rc;
        }
        sink.put(
            To::Out,
            &q(&[
                b"  format-0 extension ",
                &e.name,
                b" at ",
                &e.version,
                b": reinstalled from its source, data kept\n",
            ]),
        );
        done += 1;
    }
    std::env::remove_var(SKIP_HOOKS);
    let mut line = q(&[
        b"  format-0 extensions: ",
        done.to_string().as_bytes(),
        b" reinstalled, ",
        unmet.to_string().as_bytes(),
        b" left uninstalled for an unmet need",
    ]);
    if out_of_scope > 0 {
        line.extend_from_slice(&q(&[
            b", ",
            out_of_scope.to_string().as_bytes(),
            b" left uninstalled out of scope on Windows (their data kept)",
        ]));
    }
    if shell.ext.len() == done + unmet + out_of_scope {
        line.push(b'\n');
    } else {
        line.extend_from_slice(b", the rest left installed and named\n");
    }
    sink.put(To::Out, &line);
    0
}

/// The migration's one token rewrite: every REF and REFS value in an old form becomes its full
/// address, the rest of the line byte for byte. The token class table is the write check's own
/// suggestion, so a write's suggestion and the migration's rewrite name the same address.
fn rewrite_text(bytes: &[u8], unit: &[u8], app: &crate::inputs::App) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(bytes.len());
    let mut count = 0usize;
    let mut start = 0usize;
    while start < bytes.len() {
        let end = bytes[start..]
            .iter()
            .position(|&c| c == b'\n')
            .map(|i| start + i + 1)
            .unwrap_or(bytes.len());
        let line = &bytes[start..end];
        let (rewritten, n) = rewrite_line(line, unit, app);
        out.extend_from_slice(&rewritten);
        count += n;
        start = end;
    }
    (out, count)
}

fn rewrite_line(line: &[u8], unit: &[u8], app: &crate::inputs::App) -> (Vec<u8>, usize) {
    let (body, ending) = match line.strip_suffix(b"\n") {
        Some(b) => match b.strip_suffix(b"\r") {
            Some(x) => (x, &line[x.len()..]),
            None => (b, &line[b.len()..]),
        },
        None => (line, &line[line.len()..]),
    };
    if let Some(v) = body.strip_prefix(b"  REF:") {
        return rewrite_value(body, b"  REF:".len(), v, unit, app, ending);
    }
    if let Some(v) = body.strip_prefix(b"  REFS:") {
        return rewrite_refs(body, b"  REFS:".len(), v, unit, app, ending);
    }
    (line.to_vec(), 0)
}

/// A REF value: the whole trimmed value is one token, perhaps quoted; a value with prose or a
/// placeholder stays as it stands, as the shell's NOTE move is not ported here.
fn rewrite_value(
    body: &[u8],
    at: usize,
    value: &[u8],
    unit: &[u8],
    app: &crate::inputs::App,
    ending: &[u8],
) -> (Vec<u8>, usize) {
    let lead = value.len() - value.trim_ascii_start().len();
    let v = value.trim_ascii_start();
    let v = v.trim_ascii_end();
    if v.is_empty() || v.iter().any(|&c| c == b' ' || c == b'\t') {
        return (q(&[body, ending]), 0);
    }
    let (quoted, token) = match (v.first(), v.last()) {
        (Some(b'"'), Some(b'"')) if v.len() >= 2 => (true, &v[1..v.len() - 1]),
        _ => (false, v),
    };
    if token.is_empty() {
        return (q(&[body, ending]), 0);
    }
    let Some(full) = crate::unit_verbs::refs_wire::suggest(app, token, unit) else {
        return (q(&[body, ending]), 0);
    };
    if full == token {
        return (q(&[body, ending]), 0);
    }
    let start = at + lead;
    let end = start + v.len();
    let replacement = if quoted {
        q(&[b"\"", &full, b"\""])
    } else {
        full
    };
    let mut out = body[..start].to_vec();
    out.extend_from_slice(&replacement);
    out.extend_from_slice(&body[end..]);
    out.extend_from_slice(ending);
    (out, 1)
}

/// A REFS value: an optional bracket, comma separated items; each item's first token is
/// rewritten and the rest of the item kept.
fn rewrite_refs(
    body: &[u8],
    at: usize,
    value: &[u8],
    unit: &[u8],
    app: &crate::inputs::App,
    ending: &[u8],
) -> (Vec<u8>, usize) {
    let lead = value.len() - value.trim_ascii_start().len();
    let mut v = value.trim_ascii_start();
    let mut tail = &value[value.len()..];
    let bracketed = v.first() == Some(&b'[');
    if bracketed {
        let Some(close) = v.iter().rposition(|&c| c == b']') else {
            return (q(&[body, ending]), 0);
        };
        tail = &v[close..];
        v = &v[1..close];
    }
    let base = at + lead + usize::from(bracketed);
    let mut out = body[..base].to_vec();
    let mut count = 0usize;
    let mut pos = 0usize;
    let mut first = true;
    while pos <= v.len() {
        let end = v[pos..]
            .iter()
            .position(|&c| c == b',')
            .map(|i| pos + i)
            .unwrap_or(v.len());
        let item = &v[pos..end];
        if !first {
            out.push(b',');
        }
        first = false;
        let item_lead = item.len() - item.trim_ascii_start().len();
        let item_trim = item.trim_ascii();
        let token_len = item_trim
            .iter()
            .position(|&c| c == b' ' || c == b'\t')
            .unwrap_or(item_trim.len());
        let token = &item_trim[..token_len];
        let replaced = if token.is_empty() {
            None
        } else {
            crate::unit_verbs::refs_wire::suggest(app, token, unit)
                .filter(|full| full.as_slice() != token)
        };
        match replaced {
            Some(full) => {
                out.extend_from_slice(&item[..item_lead]);
                out.extend_from_slice(&full);
                out.extend_from_slice(&item[item_lead + token_len..]);
                count += 1;
            }
            None => out.extend_from_slice(item),
        }
        if end == v.len() {
            break;
        }
        pos = end + 1;
    }
    out.extend_from_slice(tail);
    out.extend_from_slice(ending);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::{
        apply_loaders, backup_loaders, configured_driver_extension,
        configured_driver_extension_refusal, driver_extension_refusal, extensions_promise,
        installed_module_undeclared_documents, line_value, loader_run_line, official_source,
        parse_header, path_source, plan_loaders, print_loaders_plan, record_format_step_wanted,
        record_payload, record_token, relay_resolver, resolver_error, rewrite_text, source_at,
        source_token, split_source, undeclared_container_refusal, LoaderAction, Official, Step,
        USAGE,
    };

    #[test]
    fn the_undeclared_container_refusal_names_the_one_catalog_route_with_the_pin_move_first() {
        let mut sink = crate::stream::Output::capture();
        assert_eq!(
            undeclared_container_refusal(b"docs-discipline", &mut sink),
            1
        );
        let err = String::from_utf8_lossy(sink.err_text()).into_owned();
        assert_eq!(
            err,
            "ctx migrate: error: extension 'docs-discipline' holds data as whole documents and its installed version declares no containers for them; move the official catalog pin to the new release's tag (ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>, then ctx extension catalog update official), install docs-discipline by name (ctx extension install docs-discipline), then retry (ERR_INVALID_TRANSITION)\n"
        );
        let positions: Vec<usize> = [
            "move the official catalog pin to the new release's tag",
            "ctx extension catalog add official ahmetegesel/contexture/extensions@v<new>",
            "then ctx extension catalog update official",
            "install docs-discipline by name (ctx extension install docs-discipline)",
            "then retry",
        ]
        .iter()
        .map(|act| err.find(act).expect("route act"))
        .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "route act order");
        assert!(!err.contains("<new-release-tree>"));
        assert!(!err.contains("extensions/docs-discipline@v<new>"));
        assert!(!err.contains("source"));
    }

    #[test]
    fn the_record_payload_seeds_the_release_texts_and_composes_leaving_overlays_and_own_modules() {
        use crate::listing::Drawer;
        use crate::stream::Output;
        use ctx_storage::sys::{os_bytes, q};
        use std::ffi::OsString;
        use std::path::{Path, PathBuf};

        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-record-payload-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, body: &[u8]| {
            let at = root.join(rel);
            if let Some(parent) = at.parent() {
                std::fs::create_dir_all(parent).expect("parent");
            }
            std::fs::write(at, body).expect("write");
        };
        let old_core = String::from_utf8(
            crate::init::payload_text(b"laws/core.md")
                .expect("core payload")
                .to_vec(),
        )
        .expect("utf8")
        .replace("ctx unit scope begin", "ctx unit task add");
        assert!(old_core.contains("ctx unit task add"));
        put(".contexture/laws/core.md", old_core.as_bytes());
        put(".contexture/ONBOARDING.md", b"old onboarding bytes\n");
        let overlay = b"@append @laws\n  workspace-stays: a workspace rule\n";
        let local = b"@append @laws\n  local-stays: a local rule\n";
        let own_module = b"# summary: the notes module\n# version: 0.1.0\n";
        let own_laws = b"@append @laws\n  notes-stays: the notes module law\n";
        put("AGENTS.workspace.md", overlay);
        put("AGENTS.local.md", local);
        put(".contexture/modules/notes/module", own_module);
        put(".contexture/modules/notes/laws", own_laws);
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        let mut sink = Output::capture();
        assert_eq!(
            record_payload(&drawer, &mut sink),
            0,
            "{}",
            String::from_utf8_lossy(sink.err_text())
        );
        for (rel, body) in crate::init::payload_texts() {
            let at = PathBuf::from(String::from_utf8(q(&[&drawer.dir, b"/", rel])).expect("utf8"));
            assert_eq!(std::fs::read(&at).expect("payload text"), body, "{:?}", rel);
        }
        assert_eq!(
            std::fs::read(root.join("AGENTS.workspace.md")).expect("overlay"),
            overlay
        );
        assert_eq!(
            std::fs::read(root.join("AGENTS.local.md")).expect("local"),
            local
        );
        assert_eq!(
            std::fs::read(root.join(".contexture/modules/notes/module")).expect("own module"),
            own_module
        );
        assert_eq!(
            std::fs::read(root.join(".contexture/modules/notes/laws")).expect("own laws"),
            own_laws
        );
        let layer =
            String::from_utf8(std::fs::read(root.join("AGENTS.generated.md")).expect("layer"))
                .expect("utf8");
        assert!(layer.contains("ctx unit scope begin"));
        assert!(!layer.contains("ctx unit task add"));
        assert!(layer.contains("notes-stays: the notes module law"));
        let laws = q(&[&drawer.dir, b"/laws"]);
        let mut check = Output::capture();
        assert_eq!(
            crate::compose::main(&laws, &[OsString::from("--check")], &mut check),
            0,
            "{}",
            String::from_utf8_lossy(check.err_text())
        );
        // A law layer that cannot compose refuses the payload arrival and leaves no fresh layer.
        std::fs::remove_file(root.join("AGENTS.generated.md")).expect("remove layer");
        put(
            "AGENTS.workspace.md",
            b"@append @laws\n  source-of-truth: duplicate slug\n",
        );
        let mut refused = Output::capture();
        assert_eq!(record_payload(&drawer, &mut refused), 2);
        assert!(String::from_utf8_lossy(refused.err_text()).contains("duplicate law slug"));
        assert!(!root.join("AGENTS.generated.md").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_configured_driver_extension_refuses_migrate_naming_the_way_out() {
        use crate::listing::Drawer;
        use crate::stream::Output;
        use ctx_storage::sys::{os_bytes, q};
        use std::path::Path;

        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-driver-off-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, body: &str| {
            let at = root.join(rel);
            if let Some(parent) = at.parent() {
                std::fs::create_dir_all(parent).expect("parent");
            }
            std::fs::write(at, body).expect("write");
        };
        put(
            ".contexture/config",
            "record.format: 2\nstorage.driver: twin\n",
        );
        put(
            ".contexture/extensions/.state/twin-pkg.files",
            "package twin-pkg\nversion 1.0.0\nkind driver\ndriver twin\nformat 1\n",
        );
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        assert_eq!(
            configured_driver_extension(&drawer),
            Some((b"twin-pkg".to_vec(), b"twin".to_vec()))
        );
        assert_eq!(
            String::from_utf8_lossy(&driver_extension_refusal(b"twin-pkg", b"twin")),
            "the record is kept in the driver extension 'twin-pkg' (driver 'twin'); move it back to the file driver with the ctx that installed it (ctx extension uninstall twin-pkg), before the update"
        );
        let mut sink = Output::capture();
        assert_eq!(
            configured_driver_extension_refusal(&drawer, &mut sink),
            Err(1)
        );
        assert_eq!(
            String::from_utf8_lossy(sink.err_text()),
            "ctx migrate: error: the record is kept in the driver extension 'twin-pkg' (driver 'twin'); move it back to the file driver with the ctx that installed it (ctx extension uninstall twin-pkg), before the update (ERR_INVALID_TRANSITION)\n"
        );
        // a feature extension holding the same driver name is no driver extension
        put(
            ".contexture/extensions/.state/twin-pkg.files",
            "package twin-pkg\nversion 1.0.0\nkind feature\n",
        );
        assert_eq!(configured_driver_extension(&drawer), None);
        // posix is never a driver extension
        put(
            ".contexture/config",
            "record.format: 2\nstorage.driver: posix\n",
        );
        put(
            ".contexture/extensions/.state/twin-pkg.files",
            "package twin-pkg\nversion 1.0.0\nkind driver\ndriver posix\n",
        );
        assert_eq!(configured_driver_extension(&drawer), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_guard_names_an_installed_module_holding_documents_with_no_declarations() {
        use crate::listing::Drawer;
        use ctx_storage::sys::{os_bytes, q};
        use std::path::Path;

        let exe = std::env::current_exe().expect("test exe");
        let profile = exe.parent().and_then(Path::parent).expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-undeclared-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, body: &str| {
            let at = root.join(rel);
            if let Some(parent) = at.parent() {
                std::fs::create_dir_all(parent).expect("parent");
            }
            std::fs::write(at, body).expect("write");
        };
        put(
            ".contexture/extensions/modules/docs/data",
            "root: .contexture/docs\nkey: <repo>/<slug>\n",
        );
        put(
            ".contexture/docs/workspace/demo.md",
            "@doc capability demo\n",
        );
        let root_bytes = os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        };
        assert!(installed_module_undeclared_documents(&drawer, b"docs"));
        // a declaration file shipped in the module folder passes the module over
        put(
            ".contexture/extensions/modules/docs/declarations/doc",
            "module: \"docs\"\n",
        );
        assert!(!installed_module_undeclared_documents(&drawer, b"docs"));
        // declarations installed in the namespace's reserved area pass it too
        std::fs::remove_dir_all(root.join(".contexture/extensions/modules/docs/declarations"))
            .expect("remove declarations");
        put(".contexture/docs/_decl/doc", "module: \"docs\"\n");
        assert!(!installed_module_undeclared_documents(&drawer, b"docs"));
        // a module holding no whole document passes
        std::fs::remove_dir_all(root.join(".contexture/docs/_decl")).expect("remove _decl");
        std::fs::remove_dir_all(root.join(".contexture/docs/workspace")).expect("remove docs");
        assert!(!installed_module_undeclared_documents(&drawer, b"docs"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_format_zero_plan_names_the_windows_five_before_the_run() {
        let unix = extensions_promise(false);
        let windows = extensions_promise(true);
        assert!(!unix
            .windows(b"shipped shell extensions".len())
            .any(|w| w == b"shipped shell extensions"));
        assert!(windows
            .windows(b"the five shipped shell extensions are left uninstalled".len())
            .any(|w| w == b"the five shipped shell extensions are left uninstalled"));
        assert!(USAGE
            .windows(b"on Windows the five shipped shell extensions".len())
            .any(|w| w == b"on Windows the five shipped shell extensions"));
    }

    #[test]
    fn a_rooted_catalog_source_stands_alone_and_a_relative_one_sits_under_the_root() {
        assert_eq!(source_at(b"/w", b"./catalog"), b"/w/catalog".to_vec());
        assert_eq!(
            source_at(b"/w", b"/elsewhere/catalog"),
            b"/elsewhere/catalog".to_vec()
        );
        // the drive form is the Windows absolute path, never the relative folder <root>/C:/...
        #[cfg(windows)]
        assert_eq!(source_at(b"/w", b"C:/catalog"), b"C:/catalog".to_vec());
        #[cfg(unix)]
        assert_ne!(source_at(b"/w", b"C:/catalog"), b"/w/C:/catalog".to_vec());
    }

    fn test_app(root: &[u8]) -> crate::inputs::App {
        let d = crate::listing::Drawer {
            dir: [root, b"/.contexture"].concat(),
            root: root.to_vec(),
        };
        crate::inputs::app(&d)
    }

    #[test]
    fn a_ref_and_a_refs_value_take_their_full_addresses() {
        let app = test_app(b"/w");
        let body = b"@entry 2026-01-01-x\n  ANCHOR: A1\n  WHAT: \"text\"\n  REF: \"journal#old\"\n  REF: \"unit#u/task/kept\"\n  REF: \"a bare word\"\n";
        let (out, n) = rewrite_text(body, b"u", &app);
        assert_eq!(n, 1);
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("REF: \"unit#u/entry/old\""));
        assert!(text.contains("REF: \"unit#u/task/kept\""));
        assert!(text.contains("REF: \"a bare word\""));
        let refs = b"  REFS: [unit#u/task/a, backlog#t, file#./x.sh]\n";
        let (out, n) = rewrite_text(refs, b"u", &app);
        assert_eq!(n, 1);
        assert_eq!(
            String::from_utf8_lossy(&out),
            "  REFS: [unit#u/task/a, unit#u/task/t, file#./x.sh]\n"
        );
    }

    #[test]
    fn a_crlf_line_keeps_its_ending() {
        let app = test_app(b"/w");
        let (out, n) = rewrite_text(b"  REF: \"knowledge#K\"\r\n", b"u", &app);
        assert_eq!(n, 1);
        assert_eq!(out, b"  REF: \"unit#u/finding/K\"\r\n".to_vec());
    }

    #[test]
    fn the_step_ids_are_stable() {
        assert_eq!(Step::RootMove.id(), b"root-move");
        assert_eq!(Step::PointerRewrite.id(), b"pointer-rewrite");
        assert_eq!(Step::FormatZero.id(), b"format-0");
        assert_eq!(Step::RecordFormat.id(), b"record-format");
    }

    #[test]
    fn a_header_reads_v_semver() {
        let v = parse_header(b"# contexture v0.89.1: the loader\n@boot\n")
            .expect("header")
            .expect("version");
        assert_eq!((v.major, v.minor, v.patch), (0, 89, 1));
        assert_eq!(v.text, b"v0.89.1");
        assert!(parse_header(b"@boot\n").expect("no header").is_none());
        assert!(parse_header(b"# contexture v0.89: x\n").is_err());
    }

    #[test]
    fn an_install_record_line_reads_its_crlf_twin() {
        assert_eq!(
            record_token(b"version 0.1.0\r\nkind driver\r\n", b"kind "),
            Some(b"driver".to_vec())
        );
        assert_eq!(record_token(b"version 0.1.0\n", b"kind "), None);
    }

    #[test]
    fn the_official_source_follows_the_catalog_shape() {
        assert_eq!(
            official_source(
                &Official::GitHub(b"owner/repo/ext".to_vec()),
                b"docs",
                b"v1.2.3"
            ),
            b"owner/repo/ext/docs@v1.2.3".to_vec()
        );
        assert_eq!(
            official_source(
                &Official::Folder(b"./.contexture/catalog".to_vec()),
                b"docs",
                b"v1.2.3"
            ),
            b"./.contexture/catalog/docs".to_vec()
        );
    }

    #[test]
    fn a_source_splits_at_its_first_blank_and_a_path_is_a_path() {
        assert_eq!(
            split_source(b"./sources/x pin=abc --as=a=b"),
            (b"./sources/x".to_vec(), b" pin=abc --as=a=b".to_vec())
        );
        assert_eq!(
            split_source(b"\"a folder/x\" pin=1"),
            (b"a folder/x".to_vec(), b" pin=1".to_vec())
        );
        assert!(path_source(b"./x"));
        assert!(path_source(b"/x"));
        assert!(path_source(b"C:/x"));
        assert!(!path_source(b"owner/repo"));
        assert!(!path_source(b"name"));
        assert_eq!(
            line_value(b"a folder/x", b" pin=1"),
            b"\"a folder/x\" pin=1".to_vec()
        );
    }

    #[test]
    fn a_configuration_source_reads_in_the_one_spelling() {
        #[cfg(unix)]
        assert_eq!(
            source_token(b"./sources/x pin=1"),
            (b"./sources/x".to_vec(), b" pin=1".to_vec())
        );
        #[cfg(windows)]
        {
            assert_eq!(
                source_token(b"C:\\sources\\x pin=1"),
                (b"C:/sources/x".to_vec(), b" pin=1".to_vec())
            );
            assert_eq!(
                source_token(b"c:/sources/x"),
                (b"C:/sources/x".to_vec(), Vec::new())
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_freeze_stays_held_while_a_hook_like_child_runs_through_the_entry_path() {
        use crate::hooks;
        use crate::listing::Drawer;
        use crate::stream::Output;
        use ctx_storage::sys::q;
        use std::path::PathBuf;

        fn link_file(src: &std::path::Path, dest: &std::path::Path) {
            if dest.is_file() {
                return;
            }
            if std::fs::hard_link(src, dest).is_err() {
                std::fs::copy(src, dest).expect("entry copy");
            }
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755))
                .expect("entry mode");
        }

        fn ctx_binary() -> PathBuf {
            if let Some(p) = std::env::var_os("CTX_ENGINE_CTX") {
                return PathBuf::from(p);
            }
            let exe = std::env::current_exe().expect("test exe");
            let profile = exe
                .parent()
                .and_then(std::path::Path::parent)
                .expect("test profile");
            for candidate in [
                profile.join("ctx"),
                profile
                    .parent()
                    .map(|t| t.join("release/ctx"))
                    .unwrap_or_default(),
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/release/ctx"),
            ] {
                if candidate.is_file() {
                    return candidate;
                }
            }
            panic!("the built ctx binary is absent; build it before running this test");
        }

        let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let base = workspace.join("base");
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe
            .parent()
            .and_then(std::path::Path::parent)
            .expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("freeze-hook-child-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for sub in [
            ".contexture/modules/unit/scripts",
            ".contexture/modules/store",
            ".contexture/units",
            ".contexture/tmp/entry",
            ".contexture/storage/scripts",
            ".contexture/storage/drivers/posix",
            ".contexture/extensions/modules/upgrader/scripts",
        ] {
            std::fs::create_dir_all(root.join(sub)).expect("scratch drawer");
        }
        for (from, to) in [
            (
                base.join(".contexture/modules/unit/data"),
                root.join(".contexture/modules/unit/data"),
            ),
            (
                base.join(".contexture/modules/unit/module"),
                root.join(".contexture/modules/unit/module"),
            ),
            (
                base.join(".contexture/modules/store/data"),
                root.join(".contexture/modules/store/data"),
            ),
            (
                base.join(".contexture/modules/store/module"),
                root.join(".contexture/modules/store/module"),
            ),
            (
                base.join(".contexture/storage/config"),
                root.join(".contexture/storage/config"),
            ),
        ] {
            std::fs::copy(from, to).expect("fixture copy");
        }
        std::fs::write(root.join(".contexture/config"), "record.format: 1\n").expect("config");
        let bin = ctx_binary();
        link_file(&bin, &root.join(".contexture/tmp/entry/ctx"));
        link_file(
            &bin,
            &root.join(".contexture/storage/scripts/driver-resolver"),
        );
        link_file(&bin, &root.join(".contexture/storage/scripts/store-data"));
        link_file(&bin, &root.join(".contexture/modules/unit/scripts/data"));
        link_file(&bin, &root.join(".contexture/storage/drivers/posix/driver"));
        let module_dir = root.join(".contexture/extensions/modules/upgrader");
        std::fs::write(
            module_dir.join("module"),
            "# summary: the hook probe module\n# command: upgrader-ping scripts/ping\n# hook: upgrade sh {module}/scripts/upgrade\n",
        )
        .expect("module manifest");
        let hook = module_dir.join("scripts/upgrade");
        std::fs::write(
            &hook,
            "#!/bin/sh\nstate=$($CTX_ROOT/.contexture/storage/scripts/driver-resolver move-state 2>/dev/null)\nprintf '%s|%s|%s\\n' \"${CTX_STORAGE_MOVE-unset}\" \"$CTX_HOOK_POINT\" \"$state\" > \"$CTX_ROOT/.contexture/tmp/hook-child\"\n",
        )
        .expect("hook script");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
                .expect("hook mode");
        }
        let root_bytes = ctx_storage::sys::os_bytes(root.as_os_str());
        let drawer = Drawer {
            dir: q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes.clone(),
        };
        std::env::remove_var("CTX_STORAGE_MOVE");
        let mut sink = Output::capture();
        let mut freeze = super::Freeze::take(&drawer, b"posix", &mut sink).expect("freeze take");
        let resolver = root.join(".contexture/storage/scripts/driver-resolver");
        let state = super::freeze_state(
            &root_bytes,
            ctx_storage::sys::os_bytes(resolver.as_os_str()).as_slice(),
        )
        .expect("freeze state");
        assert_eq!(String::from_utf8_lossy(&state).trim(), "held posix");
        let (rc, _stdout) = hooks::run_upgrade_capture(
            &drawer,
            b"upgrader",
            ctx_storage::sys::os_bytes(module_dir.as_os_str()).as_slice(),
            &mut sink,
        );
        assert_eq!(
            rc,
            0,
            "hook child failed: {}",
            String::from_utf8_lossy(sink.err_text())
        );
        let seen =
            std::fs::read_to_string(root.join(".contexture/tmp/hook-child")).expect("hook output");
        assert_eq!(seen.trim(), "unset|upgrade|held posix");
        let still = super::freeze_state(
            &root_bytes,
            ctx_storage::sys::os_bytes(resolver.as_os_str()).as_slice(),
        )
        .expect("freeze state after child");
        assert_eq!(String::from_utf8_lossy(&still).trim(), "held posix");
        assert!(freeze.release(&mut sink), "freeze release");
        let free = super::freeze_state(
            &root_bytes,
            ctx_storage::sys::os_bytes(resolver.as_os_str()).as_slice(),
        )
        .expect("freeze state after release");
        assert_eq!(String::from_utf8_lossy(&free).trim(), "free");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_freeze_relay_prints_the_resolvers_own_error_reason_and_says_run_ctx_migrate_again() {
        // A notice first line from the resolver is never the refusal: the ERROR line after it
        // carries the reason and its code.
        let stderr = b"driver-resolver: notice: a crashed move to driver 'posix' left its freeze, removed now; that move needs its recovery\ndriver-resolver: ERROR: storage is already being moved to driver 'posix'; one move at a time (ERR_STORAGE_LOCKED)\n";
        let (reason, code) = resolver_error(stderr);
        assert_eq!(
            String::from_utf8(reason).expect("utf8"),
            "storage is already being moved to driver 'posix'; one move at a time"
        );
        assert_eq!(String::from_utf8(code).expect("utf8"), "ERR_STORAGE_LOCKED");
        let mut sink = crate::stream::Output::capture();
        assert_eq!(
            relay_resolver(stderr, b"the storage freeze cannot be taken", &mut sink),
            2
        );
        assert_eq!(
            String::from_utf8_lossy(sink.err_text()),
            "ctx migrate: error: the storage freeze cannot be taken: storage is already being moved to driver 'posix'; one move at a time; run ctx migrate again (ERR_STORAGE_LOCKED)\n"
        );
        // Without an ERROR prefix the first non-notice line is the reason, its code still at
        // the end of the relay line.
        let plain = b"driver-resolver: notice: a crashed take left its freeze, removed now\nstorage write refused (ERR_STORAGE_WRITE)\n";
        let mut sink2 = crate::stream::Output::capture();
        assert_eq!(
            relay_resolver(plain, b"the storage freeze cannot be taken", &mut sink2),
            2
        );
        assert_eq!(
            String::from_utf8_lossy(sink2.err_text()),
            "ctx migrate: error: the storage freeze cannot be taken: storage write refused; run ctx migrate again (ERR_STORAGE_WRITE)\n"
        );
    }

    const OLD_LOADER: &[u8] = b"# contexture v0.89.1: the base loader; old\n@boot\n  boot-first: read the rhythm in force, ground check, and stamp, before any other act.\n";

    /// The config writer's hold is one process-wide struct, so the direct tests that call
    /// record_format run one at a time.
    static LOADER_CONFIG_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn loader_root(tag: &str) -> std::path::PathBuf {
        let exe = std::env::current_exe().expect("test exe");
        let profile = exe
            .parent()
            .and_then(std::path::Path::parent)
            .expect("test profile");
        let root = profile
            .join("tmp")
            .join(format!("ctx-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        root
    }

    fn loader_put(root: &std::path::Path, rel: &str, body: &[u8]) {
        let at = root.join(rel);
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(at, body).expect("write");
    }

    fn loader_drawer(root: &std::path::Path) -> crate::listing::Drawer {
        let root_bytes = ctx_storage::sys::os_bytes(root.as_os_str());
        crate::listing::Drawer {
            dir: ctx_storage::sys::q(&[&root_bytes, b"/.contexture"]),
            root: root_bytes,
        }
    }

    fn loader_backup_dir(root: &std::path::Path) -> Vec<u8> {
        let root_bytes = ctx_storage::sys::os_bytes(root.as_os_str());
        ctx_storage::sys::q(&[&root_bytes, b"/.contexture/backups/migrate-test"])
    }

    #[test]
    fn own_root_loaders_regular_copies_a_staged_loader_and_a_current_copy_are_planned_and_applied_with_backup(
    ) {
        use crate::stream::Output;
        let root = loader_root("loaders-own");
        let loader = crate::init::machine_loader();
        loader_put(&root, "AGENTS.md", OLD_LOADER);
        loader_put(&root, "CLAUDE.md", OLD_LOADER);
        loader_put(&root, "GEMINI.md", loader);
        loader_put(&root, "notes.md", b"# notes, not a loader\n");
        loader_put(&root, ".contexture/tmp/AGENTS.loader.md", OLD_LOADER);
        let drawer = loader_drawer(&root);
        let mut sink = Output::capture();
        let lp = plan_loaders(&drawer, &mut sink).expect("plan");
        let seen: Vec<(Vec<u8>, LoaderAction)> = lp
            .entries
            .iter()
            .map(|e| (e.rel.clone(), e.action))
            .collect();
        assert_eq!(
            seen,
            vec![
                (b"AGENTS.md".to_vec(), LoaderAction::Replace),
                (b"CLAUDE.md".to_vec(), LoaderAction::Replace),
                (b"GEMINI.md".to_vec(), LoaderAction::Current),
                (
                    b".contexture/tmp/AGENTS.loader.md".to_vec(),
                    LoaderAction::Replace
                ),
            ]
        );
        assert!(lp.has_work());
        let mut dry = Output::capture();
        print_loaders_plan(&lp, &mut dry);
        assert_eq!(
            String::from_utf8(dry.out_text().to_vec()).expect("utf8"),
            "    loaders:\n      AGENTS.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n      CLAUDE.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n      GEMINI.md: kept, already this ctx's loader\n      .contexture/tmp/AGENTS.loader.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n"
        );
        assert_eq!(
            String::from_utf8(loader_run_line(&lp)).expect("utf8"),
            "  loaders: replaced AGENTS.md, CLAUDE.md, .contexture/tmp/AGENTS.loader.md; backed up 3 under root/; kept GEMINI.md unchanged\n"
        );
        let backup_b = loader_backup_dir(&root);
        let mut b_sink = Output::capture();
        backup_loaders(&lp, &backup_b, &mut b_sink).expect("backup");
        let backup = root.join(".contexture/backups/migrate-test");
        assert_eq!(
            std::fs::read(backup.join("root/AGENTS.md"))
                .expect("backup agents")
                .as_slice(),
            OLD_LOADER
        );
        assert_eq!(
            std::fs::read(backup.join("root/CLAUDE.md"))
                .expect("backup claude")
                .as_slice(),
            OLD_LOADER
        );
        assert_eq!(
            std::fs::read(backup.join("root/.contexture/tmp/AGENTS.loader.md"))
                .expect("backup staged")
                .as_slice(),
            OLD_LOADER
        );
        assert!(!backup.join("root/GEMINI.md").exists());
        assert!(!backup.join("root/notes.md").exists());
        let mut apply = Output::capture();
        apply_loaders(&drawer, &lp, &mut apply).expect("apply");
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("agents")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("CLAUDE.md"))
                .expect("claude")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("GEMINI.md"))
                .expect("gemini")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("notes.md"))
                .expect("notes")
                .as_slice(),
            b"# notes, not a loader\n".as_slice()
        );
        assert_eq!(
            std::fs::read(root.join(".contexture/tmp/AGENTS.loader.md"))
                .expect("staged")
                .as_slice(),
            loader
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_foreign_agents_md_is_kept_and_the_loader_is_staged_as_ctx_init_does() {
        use crate::stream::Output;
        let root = loader_root("loaders-foreign");
        let loader = crate::init::machine_loader();
        let foreign = b"# my team rules\n  rule: keep\n";
        loader_put(&root, "AGENTS.md", foreign);
        let drawer = loader_drawer(&root);
        let mut sink = Output::capture();
        let lp = plan_loaders(&drawer, &mut sink).expect("plan");
        assert_eq!(lp.entries.len(), 1);
        assert_eq!(lp.entries[0].rel, b"AGENTS.md");
        assert_eq!(lp.entries[0].action, LoaderAction::Foreign);
        assert!(lp.stage_create);
        assert!(lp.has_work());
        let mut dry = Output::capture();
        print_loaders_plan(&lp, &mut dry);
        assert_eq!(
            String::from_utf8(dry.out_text().to_vec()).expect("utf8"),
            "    loaders:\n      AGENTS.md: kept, not a contexture loader; stage this ctx's loader at .contexture/tmp/AGENTS.loader.md\n"
        );
        assert_eq!(
            String::from_utf8(loader_run_line(&lp)).expect("utf8"),
            "  loaders: none replaced; kept AGENTS.md as a foreign loader; staged .contexture/tmp/AGENTS.loader.md\n"
        );
        let backup_b = loader_backup_dir(&root);
        let mut b_sink = Output::capture();
        backup_loaders(&lp, &backup_b, &mut b_sink).expect("backup");
        assert!(!root
            .join(".contexture/backups/migrate-test/root/AGENTS.md")
            .exists());
        let mut apply = Output::capture();
        apply_loaders(&drawer, &lp, &mut apply).expect("apply");
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("foreign")
                .as_slice(),
            foreign.as_slice()
        );
        assert_eq!(
            std::fs::read(root.join(".contexture/tmp/AGENTS.loader.md"))
                .expect("staged")
                .as_slice(),
            loader
        );
        let mut again_sink = Output::capture();
        let again = plan_loaders(&drawer, &mut again_sink).expect("plan again");
        assert_eq!(again.entries.len(), 2);
        assert_eq!(again.entries[1].action, LoaderAction::Current);
        assert!(!again.stage_create);
        assert!(!again.has_work());
        // An old staged loader under a foreign AGENTS.md is replaced and backed up.
        loader_put(&root, ".contexture/tmp/AGENTS.loader.md", OLD_LOADER);
        let mut old_sink = Output::capture();
        let old_staged = plan_loaders(&drawer, &mut old_sink).expect("plan old staged");
        assert_eq!(old_staged.entries.len(), 2);
        assert_eq!(old_staged.entries[1].action, LoaderAction::Replace);
        assert!(!old_staged.stage_create && old_staged.has_work());
        let mut old_dry = Output::capture();
        print_loaders_plan(&old_staged, &mut old_dry);
        assert!(String::from_utf8(old_dry.out_text().to_vec())
            .expect("utf8")
            .contains("      .contexture/tmp/AGENTS.loader.md: replace the old contexture loader with this ctx's loader (backed up under root/)\n"));
        let mut old_apply = Output::capture();
        apply_loaders(&drawer, &old_staged, &mut old_apply).expect("apply old staged");
        assert_eq!(
            std::fs::read(root.join(".contexture/tmp/AGENTS.loader.md"))
                .expect("staged replaced")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("foreign still")
                .as_slice(),
            foreign.as_slice()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_format_two_workspace_with_an_old_loader_plans_record_format_and_is_repaired() {
        use crate::stream::Output;
        let _guard = LOADER_CONFIG_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let root = loader_root("loaders-format-two");
        let loader = crate::init::machine_loader();
        loader_put(
            &root,
            ".contexture/config",
            format!("record.format: 2\nrecord.written-by: {}\n", super::VERSION).as_bytes(),
        );
        loader_put(&root, "AGENTS.md", OLD_LOADER);
        loader_put(&root, "CLAUDE.md", OLD_LOADER);
        let drawer = loader_drawer(&root);
        assert_eq!(ctx_storage::drawer::format(&drawer.dir).expect("format"), 2);
        let mut sink = Output::capture();
        let lp = plan_loaders(&drawer, &mut sink).expect("plan");
        assert!(lp.has_work());
        assert!(record_format_step_wanted(&drawer, Some(&lp)));
        // Without loader work the same format 2 workspace written by this ctx wants no step.
        assert!(!record_format_step_wanted(&drawer, None));
        let backup_b = loader_backup_dir(&root);
        let mut b_sink = Output::capture();
        backup_loaders(&lp, &backup_b, &mut b_sink).expect("backup");
        let planned = super::Plan {
            units: Vec::new(),
            root_units: Vec::new(),
            both_roots: Vec::new(),
            rewrites: Vec::new(),
            format: 2,
            written: Some(super::VERSION.as_bytes().to_vec()),
            steps: vec![Step::RecordFormat],
            shell: None,
            formats: Vec::new(),
            records: None,
            loaders: Some(lp),
        };
        let mut run = Output::capture();
        assert_eq!(super::record_format(&drawer, &planned, &mut run), 0);
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("agents")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("CLAUDE.md"))
                .expect("claude")
                .as_slice(),
            loader
        );
        let backup = root.join(".contexture/backups/migrate-test");
        assert_eq!(
            std::fs::read(backup.join("root/AGENTS.md"))
                .expect("backup agents")
                .as_slice(),
            OLD_LOADER
        );
        assert_eq!(
            std::fs::read(backup.join("root/CLAUDE.md"))
                .expect("backup claude")
                .as_slice(),
            OLD_LOADER
        );
        let out = String::from_utf8(run.out_text().to_vec()).expect("utf8");
        assert!(out.contains(&format!(
            "  record-format: record.format 2 and record.written-by ctx {} (was written by ctx {})\n",
            super::VERSION,
            super::VERSION
        )));
        assert!(out.contains("  loaders: replaced AGENTS.md, CLAUDE.md; backed up 2 under root/\n"));
        let mut replan = Output::capture();
        let again = plan_loaders(&drawer, &mut replan).expect("replan");
        assert!(!again.has_work());
        assert!(!record_format_step_wanted(&drawer, Some(&again)));
        let planned_again = super::Plan {
            units: Vec::new(),
            root_units: Vec::new(),
            both_roots: Vec::new(),
            rewrites: Vec::new(),
            format: 2,
            written: Some(super::VERSION.as_bytes().to_vec()),
            steps: Vec::new(),
            shell: None,
            formats: Vec::new(),
            records: None,
            loaders: Some(again),
        };
        let mut second = Output::capture();
        assert_eq!(
            super::record_format(&drawer, &planned_again, &mut second),
            0
        );
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("agents")
                .as_slice(),
            loader
        );
        assert!(String::from_utf8(second.out_text().to_vec())
            .expect("utf8")
            .contains("  loaders: none replaced; kept AGENTS.md, CLAUDE.md unchanged\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_killed_record_format_rerun_ends_whole() {
        use crate::stream::Output;
        let _guard = LOADER_CONFIG_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let root = loader_root("loaders-kill");
        let loader = crate::init::machine_loader();
        loader_put(&root, ".contexture/config", b"record.format: 1\n");
        loader_put(&root, "AGENTS.md", OLD_LOADER);
        loader_put(&root, "CLAUDE.md", OLD_LOADER);
        let drawer = loader_drawer(&root);
        let mut first_sink = Output::capture();
        let first = plan_loaders(&drawer, &mut first_sink).expect("first plan");
        assert!(first.has_work());
        let backup_b = loader_backup_dir(&root);
        let mut b1 = Output::capture();
        backup_loaders(&first, &backup_b, &mut b1).expect("backup");
        // Kill inside the step after the first loader write: AGENTS.md is new, CLAUDE.md old,
        // the format stamp is still 1, and the step is unstamped.
        std::fs::write(root.join("AGENTS.md"), loader).expect("partial write");
        assert_eq!(
            std::fs::read(root.join("CLAUDE.md"))
                .expect("claude old")
                .as_slice(),
            OLD_LOADER
        );
        let mut rerun_sink = Output::capture();
        let second = plan_loaders(&drawer, &mut rerun_sink).expect("rerun plan");
        assert_eq!(second.entries[0].action, LoaderAction::Current);
        assert_eq!(second.entries[1].action, LoaderAction::Replace);
        assert!(second.has_work());
        assert!(record_format_step_wanted(&drawer, Some(&second)));
        let mut b2 = Output::capture();
        backup_loaders(&second, &backup_b, &mut b2).expect("backup again");
        let planned = super::Plan {
            units: Vec::new(),
            root_units: Vec::new(),
            both_roots: Vec::new(),
            rewrites: Vec::new(),
            format: 1,
            written: None,
            steps: vec![Step::RecordFormat],
            shell: None,
            formats: Vec::new(),
            records: None,
            loaders: Some(second),
        };
        let mut run = Output::capture();
        assert_eq!(super::record_format(&drawer, &planned, &mut run), 0);
        assert_eq!(
            std::fs::read(root.join("AGENTS.md"))
                .expect("agents")
                .as_slice(),
            loader
        );
        assert_eq!(
            std::fs::read(root.join("CLAUDE.md"))
                .expect("claude")
                .as_slice(),
            loader
        );
        let backup = root.join(".contexture/backups/migrate-test");
        assert_eq!(
            std::fs::read(backup.join("root/AGENTS.md"))
                .expect("backup agents")
                .as_slice(),
            OLD_LOADER
        );
        assert_eq!(
            std::fs::read(backup.join("root/CLAUDE.md"))
                .expect("backup claude")
                .as_slice(),
            OLD_LOADER
        );
        assert!(String::from_utf8(run.out_text().to_vec())
            .expect("utf8")
            .contains(
            "  loaders: replaced CLAUDE.md; backed up 1 under root/; kept AGENTS.md unchanged\n"
        ));
        let mut end_sink = Output::capture();
        let end = plan_loaders(&drawer, &mut end_sink).expect("end plan");
        assert!(!end.has_work());
        assert!(!record_format_step_wanted(&drawer, Some(&end)));
        // With the format keys already current and one old loader left, record-format is still
        // wanted and repairs the workspace.
        loader_put(&root, "CLAUDE.md", OLD_LOADER);
        let mut repair_sink = Output::capture();
        let repair = plan_loaders(&drawer, &mut repair_sink).expect("repair plan");
        assert!(repair.has_work());
        assert!(record_format_step_wanted(&drawer, Some(&repair)));
        let planned_repair = super::Plan {
            units: Vec::new(),
            root_units: Vec::new(),
            both_roots: Vec::new(),
            rewrites: Vec::new(),
            format: 2,
            written: Some(super::VERSION.as_bytes().to_vec()),
            steps: vec![Step::RecordFormat],
            shell: None,
            formats: Vec::new(),
            records: None,
            loaders: Some(repair),
        };
        let mut repair_run = Output::capture();
        assert_eq!(
            super::record_format(&drawer, &planned_repair, &mut repair_run),
            0
        );
        assert_eq!(
            std::fs::read(root.join("CLAUDE.md"))
                .expect("repaired")
                .as_slice(),
            loader
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_root_loader_copy_is_kept_as_it_is_and_follows_the_replaced_loader() {
        use crate::stream::Output;
        let root = loader_root("loaders-symlink");
        let loader = crate::init::machine_loader();
        loader_put(&root, "AGENTS.md", OLD_LOADER);
        std::os::unix::fs::symlink("AGENTS.md", root.join("GEMINI.md")).expect("symlink");
        let drawer = loader_drawer(&root);
        let mut sink = Output::capture();
        let lp = plan_loaders(&drawer, &mut sink).expect("plan");
        assert_eq!(lp.entries.len(), 2);
        assert_eq!(lp.entries[0].action, LoaderAction::Replace);
        assert_eq!(lp.entries[1].rel, b"GEMINI.md");
        assert_eq!(lp.entries[1].action, LoaderAction::Symlink);
        assert_eq!(lp.entries[1].target.as_deref(), Some(&b"AGENTS.md"[..]));
        let mut dry = Output::capture();
        print_loaders_plan(&lp, &mut dry);
        assert!(String::from_utf8(dry.out_text().to_vec())
            .expect("utf8")
            .contains(
                "      GEMINI.md: symlink to AGENTS.md; kept as it is (follows AGENTS.md)\n"
            ));
        let backup_b = loader_backup_dir(&root);
        let mut b = Output::capture();
        backup_loaders(&lp, &backup_b, &mut b).expect("backup");
        assert!(!root
            .join(".contexture/backups/migrate-test/root/GEMINI.md")
            .exists());
        let mut apply = Output::capture();
        apply_loaders(&drawer, &lp, &mut apply).expect("apply");
        assert!(std::fs::symlink_metadata(root.join("GEMINI.md"))
            .expect("link meta")
            .file_type()
            .is_symlink());
        assert_eq!(
            std::fs::read(root.join("GEMINI.md"))
                .expect("follows")
                .as_slice(),
            loader
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_base_loader_bytes_are_the_binary_loader_with_the_explicit_instruction_clause_and_no_retired_verb(
    ) {
        let bytes: &[u8] = include_bytes!("../../../AGENTS.md");
        assert_eq!(bytes, crate::init::machine_loader());
        let text = String::from_utf8_lossy(bytes);
        assert!(text.contains(
            "an explicit instruction to begin a named or immediate task and proceed is the confirmation"
        ));
        assert!(!text.contains("ground check, and stamp"));
        for retired in [
            "ctx unit stamp",
            "ctx unit audit",
            "ctx unit refresh",
            "ctx unit transfer",
        ] {
            assert!(
                !text.contains(retired),
                "the loader must not name the retired verb {retired}"
            );
        }
    }
}
