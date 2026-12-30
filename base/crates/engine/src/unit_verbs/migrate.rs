//! ctx unit migrate: the sweep the native ctx still serves. Each segment is one job through the
//! pure core and the shared loop, its plan one upkeep call the loop carries after the landing and
//! its answer read back as data; the lines of every swept segment, the stopped line, the backup
//! stamp, and the signal handling stay this command's own. The root move and the pointer rewrite
//! are ctx migrate's steps, and every non sweep form refuses naming it.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, Once};

use ctx_core::contract::{Answer, Function, Refusal, RefusalKind, SweepSegment, ERR_STORAGE_READ};
use ctx_core::job::{Caller, Job, SweepCall, SweepGuard, SweepPlan};
use ctx_core::sweep::{
    record_leftover_keys, record_leftover_totals, record_segment_folders, record_segment_targets,
    RecordSegment,
};
use ctx_storage::flags;
use ctx_storage::sys::{
    dirname, env_bytes, exists, is_file, mkdir_p, move_entry, path_of, placed, remove_file,
};

use crate::stream::Output;
use crate::views;

use super::wire::{self, cat, line, Ran};

const USAGE: &[u8] =
    b"Usage: ctx unit migrate --sweep [--dry-run] [--delete] (<unit> [<unit>...] | --all)";

/// What the signal handler acts on: the mark's root, the backup's stamp, the form, and the phase
/// (the stop line before the sweep ended, a silent exit after).
struct State {
    root: Vec<u8>,
    stamp: Vec<u8>,
    dry: bool,
    del: bool,
    after: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    root: Vec::new(),
    stamp: Vec::new(),
    dry: false,
    del: false,
    after: false,
});
static TRAPS: Once = Once::new();
/// A handler has taken the run over: the main thread prints nothing more and waits for its exit.
static STOPPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The leftovers mark's path, as the verb library's stamp names it.
fn mark(root: &[u8]) -> Vec<u8> {
    let base = {
        let s = env_bytes("CTX_STORE_ROOT");
        if s.is_empty() {
            root.to_vec()
        } else {
            s
        }
    };
    cat(&[&base, b"/.contexture/tmp/unit-leftovers.stamp"])
}

/// vb_stamp_put: the mark written whole through a temp beside it; silent when the drawer cannot
/// hold it.
fn mark_put(root: &[u8], text: &[u8], who: u32) {
    let p = mark(root);
    // an entry at the stamp's place that is no regular file is never renamed over
    if path_of(&p)
        .symlink_metadata()
        .map(|m| !m.file_type().is_file())
        .unwrap_or(false)
    {
        return;
    }
    if let Some(d) = path_of(&p).parent().map(|x| x.to_path_buf()) {
        let _ = std::fs::create_dir_all(&d);
    }
    let t = cat(&[&p, b".", who.to_string().as_bytes()]);
    if std::fs::write(path_of(&t), cat(&[text, b"\n"])).is_ok()
        && ctx_storage::sys::replace(&t, &p).is_ok()
    {
        return;
    }
    let _ = std::fs::remove_file(path_of(&t));
}

fn mark_clear(root: &[u8]) {
    let _ = std::fs::remove_file(path_of(&mark(root)));
}

/// mg_sweep_stop: the storage child in flight stopped and waited for, the mark lifted, then the
/// one stop line; a run after the sweep ends exits silently as the shell's later traps did.
fn on_signal(code: i32) -> ! {
    STOPPING.store(true, std::sync::atomic::Ordering::SeqCst);
    let (root, stamp, dry, del, after) = {
        let s = state();
        (s.root.clone(), s.stamp.clone(), s.dry, s.del, s.after)
    };
    if !dry {
        mark_clear(&root);
    }
    if !after {
        let out = if dry {
            b"migrate: stopped by a signal; nothing written\n".to_vec()
        } else if del {
            b"migrate: stopped by a signal; what the sweep deleted before the stop stays deleted\n"
                .to_vec()
        } else if !stamp.is_empty() {
            cat(&[b"migrate: stopped by a signal; what the sweep moved before the stop lies in the backup stamped ", &stamp, b"\n"])
        } else {
            b"migrate: stopped by a signal before the sweep moved anything\n".to_vec()
        };
        crate::stream::emergency_err(&out);
    }
    std::process::exit(code)
}

fn handler(code: i32) {
    on_signal(code);
}

fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::signal_loop(handler));
}

/// One job through the pure core and the shared loop; this command owns the signals, so the
/// loop's own cleanup stays unarmed. A handler that took the run over parks this thread, which
/// prints nothing more, until the handler's exit.
fn job(inputs: &crate::inputs::Inputs, job: &Job) -> Ran {
    let ran = wire::job_with(inputs, job, false);
    while STOPPING.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    ran
}

/// mg_sweep_label: one sweep line under its segment's label.
fn label(segment: &SweepSegment, text: &[u8]) -> Vec<u8> {
    match segment {
        SweepSegment::Unit(name) => cat(&[b"unit ", name, b": ", text, b"\n"]),
        SweepSegment::Prefix(name) => {
            cat(&[b"outside the units, key segment ", name, b": ", text, b"\n"])
        }
        SweepSegment::Top => cat(&[b"outside the units: ", text, b"\n"]),
    }
}

/// mg_sweep_partial: the lines of what the run swept before a refusal, then the run total and the
/// backup's stamp.
fn stopped(
    done: &[(SweepSegment, Vec<u8>)],
    dry: bool,
    del: bool,
    stamp: &[u8],
    n: i64,
    record: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    for (segment, flat) in done {
        let text = if record {
            views::sweep_summary_records(flat)
        } else {
            views::sweep_summary(flat)
        };
        let t = text.strip_suffix(b"\n").unwrap_or(&text).to_vec();
        out.extend_from_slice(&label(segment, &t));
    }
    let w = if n == 1 {
        "1 item".to_string()
    } else {
        format!("{n} items")
    };
    let closing = if dry {
        if n == 0 {
            b"dry run: would stop before sweeping anything; nothing written\n".to_vec()
        } else {
            format!("dry run: would stop after sweeping {w}; nothing written\n").into_bytes()
        }
    } else if n == 0 {
        b"stopped: nothing swept before the stop\n".to_vec()
    } else if del {
        format!("stopped: swept {w} before the stop, deleted with no backup kept\n").into_bytes()
    } else {
        format!(
            "stopped: swept {w} before the stop, moved into the backup stamped {}\n",
            String::from_utf8_lossy(stamp)
        )
        .into_bytes()
    };
    out.extend_from_slice(&closing);
    out
}

/// The items the refused call swept before its stop, as today's sweep read the driver's line.
fn swept_before(r: &Refusal) -> i64 {
    let RefusalKind::SweepFailed { line, .. } = &r.kind else {
        return 0;
    };
    const NEEDLE: &[u8] = b"items swept before it";
    let Some(p) = line.windows(NEEDLE.len()).position(|w| w == NEEDLE) else {
        return 0;
    };
    let b = &line[..p];
    let digits: Vec<u8> = b
        .iter()
        .rev()
        .skip_while(|c| **c == b' ')
        .take_while(|c| c.is_ascii_digit())
        .copied()
        .collect();
    let s: String = digits.iter().rev().map(|&c| c as char).collect();
    s.parse().unwrap_or(0)
}

/// The record-shaped sweep's read context: the declared record root, the namespace listing,
/// and each listed key's byte size.
struct RecordSweep {
    root_rel: Vec<u8>,
    keys: Vec<Vec<u8>>,
    sizes: Vec<usize>,
}

/// The record-shaped unit namespace's root, when the unit declaration record stands there: the
/// declared record root holds `_decl/unit.md`, checked without a storage call so an old document
/// drawer's undeclared refusal still reads nothing.
fn record_sweep_root(root: &[u8]) -> Option<Vec<u8>> {
    let data_file = cat(&[root, b"/.contexture/modules/unit/data"]);
    let Ok(text) = std::fs::read(path_of(&data_file)) else {
        return None;
    };
    let rel = text.split(|&c| c == b'\n').find_map(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line).trim_ascii();
        line.strip_prefix(b"root:").map(|v| v.trim_ascii().to_vec())
    })?;
    let decl = cat(&[root, b"/", &rel, b"/_decl/unit.md"]);
    is_file(&decl).then_some(rel)
}

/// The record-shaped sweep's read context, read once through the store's own record listing and
/// batched get of the keys beyond the declared records.
fn record_sweep_context(
    inputs: &crate::inputs::Inputs,
    root_rel: Vec<u8>,
) -> Result<RecordSweep, ctx_loop::store::Fail> {
    let store = ctx_loop::store::Store::open(&inputs.opened, &inputs.edge, b"unit");
    let keys = store.list_checked(b"")?;
    let leftovers = record_leftover_keys(&keys, None);
    let refs: Vec<&[u8]> = leftovers.iter().map(Vec::as_slice).collect();
    let values = store.record_get_many(&refs)?;
    let mut lens: HashMap<Vec<u8>, usize> = HashMap::new();
    for (key, value) in leftovers.iter().zip(values.iter()) {
        lens.insert(key.clone(), value.as_ref().map_or(0, Vec::len));
    }
    let sizes = keys
        .iter()
        .map(|key| lens.get(key).copied().unwrap_or(0))
        .collect();
    Ok(RecordSweep {
        root_rel,
        keys,
        sizes,
    })
}

/// The one measure of the records of no declared container a record-shaped drawer holds: their
/// count and bytes from the same listing and sizes the sweep reads. A drawer without the unit
/// declaration record (an old document drawer) has none.
pub(super) fn record_leftover_measure(inputs: &crate::inputs::Inputs) -> Result<(i64, i64), ()> {
    let Some(root_rel) = record_sweep_root(&inputs.root) else {
        return Ok((0, 0));
    };
    let ctx = record_sweep_context(inputs, root_rel).map_err(|_| ())?;
    let (count, bytes) = record_leftover_totals(&ctx.keys, &ctx.sizes);
    Ok((count as i64, bytes as i64))
}

/// The one probe measure the nudge and diagnose share: the driver's probe answer flattened,
/// with the records of no declared container merged in.
pub(super) fn merged_unit_leftovers(
    inputs: &crate::inputs::Inputs,
) -> Result<(Vec<u8>, i64, i64), ()> {
    let store = ctx_loop::store::Store::open(&inputs.opened, &inputs.edge, b"unit");
    let raw = store.leftovers().map_err(|_| ())?;
    merged_unit_leftovers_raw(inputs, &raw)
}

/// The same measure over a probe answer already read: the flat answer with the records of no
/// declared container merged in, their count, and their bytes.
pub(super) fn merged_unit_leftovers_raw(
    inputs: &crate::inputs::Inputs,
    raw: &[u8],
) -> Result<(Vec<u8>, i64, i64), ()> {
    let flat = ctx_storage::json::flatten(raw).map_err(|_| ())?;
    let (count, bytes) = record_leftover_measure(inputs)?;
    Ok((
        views::with_record_leftovers(&flat, count, bytes, 0, None),
        count,
        bytes,
    ))
}

/// The folders a dry run of a record segment expects removal to empty: each candidate folder
/// from the deepest up, only when every entry it holds is a target file or a candidate child
/// folder already emptied; an unreadable folder or any entry that stays leaves it standing.
fn folders_would_empty(
    root: &[u8],
    root_rel: &[u8],
    segment: &SweepSegment,
    keys: &[Vec<u8>],
    targets: &RecordSegment,
) -> i64 {
    let candidates = record_segment_folders(keys, segment);
    let target_set: HashSet<&[u8]> = targets.keys.iter().map(Vec::as_slice).collect();
    let mut dirs = candidates;
    dirs.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    let mut removed: HashSet<Vec<u8>> = HashSet::new();
    let base = cat(&[root, b"/", root_rel]);
    for dir in &dirs {
        let full = cat(&[&base, b"/", dir]);
        let Ok(rd) = std::fs::read_dir(path_of(&full)) else {
            continue;
        };
        let mut removable = true;
        for ent in rd {
            let Ok(ent) = ent else {
                removable = false;
                break;
            };
            let name = ctx_storage::sys::os_bytes(ent.file_name().as_os_str());
            let rel = cat(&[dir.as_slice(), b"/", name.as_slice()]);
            let Ok(ft) = ent.file_type() else {
                removable = false;
                break;
            };
            if ft.is_dir() {
                if !removed.contains(&rel) {
                    removable = false;
                    break;
                }
            } else if ft.is_file() {
                let key = rel.strip_suffix(b".md").unwrap_or(&rel);
                if !target_set.contains(key) {
                    removable = false;
                    break;
                }
            } else {
                removable = false;
                break;
            }
        }
        if removable {
            removed.insert(dir.clone());
        }
    }
    removed.len() as i64
}

/// One segment's records of no declared container: moved into the same stamped backup tree
/// storage.sweep uses (`sweep-<stamp>/unit/root/<key>.md`), or with --delete removed, then the
/// folders their removal leaves empty are removed up to the record root; returns how many
/// folders removal actually emptied.
fn apply_record_sweep(
    root: &[u8],
    ctx: &RecordSweep,
    segment: &RecordSegment,
    del: bool,
    stamp: &[u8],
) -> Result<i64, Vec<u8>> {
    for key in &segment.keys {
        let src = cat(&[root, b"/", &ctx.root_rel, b"/", key, b".md"]);
        if !is_file(&src) {
            continue;
        }
        if del {
            if !remove_file(&src) {
                return Err(cat(&[b"could not delete the record ", key]));
            }
        } else {
            let dst = cat(&[
                root,
                b"/.contexture/backups/sweep-",
                stamp,
                b"/unit/root/",
                key,
                b".md",
            ]);
            let parent = dirname(&dst).to_vec();
            if !mkdir_p(&parent) {
                return Err(cat(&[
                    b"could not make the backup folder for the record ",
                    key,
                ]));
            }
            if exists(&dst) {
                return Err(cat(&[
                    b"the backup already holds the place of the record ",
                    key,
                ]));
            }
            if !move_entry(&src, &dst) {
                return Err(cat(&[b"could not move the record ", key]));
            }
        }
    }
    let root_dir = cat(&[root, b"/", &ctx.root_rel]);
    let mut removed = 0i64;
    for key in &segment.keys {
        let src = cat(&[root, b"/", &ctx.root_rel, b"/", key, b".md"]);
        let mut dir = dirname(&src).to_vec();
        while dir.len() > root_dir.len() && dir.starts_with(&root_dir) {
            if std::fs::remove_dir(path_of(&dir)).is_err() {
                break;
            }
            removed += 1;
            dir = dirname(&dir).to_vec();
        }
    }
    Ok(removed)
}

/// Whether a segment's refusal is the storage layer stopping at a symbolic link at a document's
/// key path: that stops only its own unit's sweep, its line naming the path.
fn is_link_at_key_refusal(r: &Refusal) -> bool {
    const NEEDLE: &[u8] = b"symbolic link at a document's key path";
    let RefusalKind::SweepFailed { line, .. } = &r.kind else {
        return false;
    };
    line.windows(NEEDLE.len()).any(|w| w == NEEDLE)
}

/// The declaration guard: the state is declared unsearched, as the data reader marked it.
fn declares_unsearched(decl: &[u8]) -> bool {
    decl.split(|&c| c == b'\n').any(|l| {
        l.starts_with(b"@unsearched\t") && {
            let u = &l[12..];
            u.len() > 8
                && u.ends_with(b">/state")
                && u.starts_with(b"<")
                && u[1..u.len() - 7]
                    .iter()
                    .all(|&c| c.is_ascii_alphanumeric() || c == b'_')
        }
    })
}

/// The declaration the reader could not serve, as today's one line.
fn undeclared_read(sink: &mut Output) -> i32 {
    let r = Refusal::new(
        Function::UnitSweep,
        ERR_STORAGE_READ,
        RefusalKind::SweepDeclarationUnreadable,
    );
    wire::refused(&r, sink)
}

/// A flat sweep answer's item text, or today's malformed-answer line.
fn flat_of(answer: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    ctx_storage::json::flatten(answer).map_err(|_| {
        b"store.sweep: error: the sweep answer is malformed (ERR_STORAGE_READ)".to_vec()
    })
}

/// The form's job for one segment's sweep call.
fn call_job(segment: &SweepSegment, dry: bool, del: bool, stamp: &[u8]) -> Job {
    Job::SweepCall(SweepCall {
        caller: Caller::default(),
        segment: segment.clone(),
        namespace: b"unit".to_vec(),
        dry,
        del,
        stamp: stamp.to_vec(),
    })
}

/// The both-roots guard's job for one segment.
fn guard_job(segment: &SweepSegment) -> Job {
    Job::SweepGuard(SweepGuard {
        caller: Caller::default(),
        segment: segment.clone(),
        namespace: b"unit".to_vec(),
    })
}

/// Mark the sweep ended and lift the leftovers mark, before any line is printed: a signal from
/// here on exits silently as today's later trap did.
fn settle(root: &[u8], dry: bool) {
    {
        let mut s = state();
        s.after = true;
    }
    if !dry {
        mark_clear(root);
    }
}

fn bad_forward(value: &[u8], why: &[u8], sink: &mut Output) -> i32 {
    line(
        &cat(&[
            b"migrate: error: malformed forward '",
            value,
            b"': ",
            why,
            b" (ERR_INVALID_ARGUMENT)",
        ]),
        sink,
    );
    1
}

/// mg_prefix_ok: a side of a forward is a full address prefix, names no retired short form, holds
/// no placeholder, and ends in a slash or a hash.
fn prefix_ok(
    inputs: &crate::inputs::Inputs,
    value: &[u8],
    side: &[u8],
    sink: &mut Output,
) -> Option<i32> {
    if !ctx_record::engine::ref_shape_ok(&cat(&[side, b"x"])) {
        return Some(bad_forward(value, b"the form is --forward=<old prefix>=<new prefix>, each prefix an owner, a hash, and an optional path prefix, one token without blanks, control characters, or double quotes", sink));
    }
    if super::refs_wire::suggest(inputs, &cat(&[side, b"x"]), b"<unit>").is_some() {
        return Some(bad_forward(
            value,
            &cat(&[
                b"the prefix '",
                side,
                b"' is a retired short form, never a full address",
            ]),
            sink,
        ));
    }
    if side.iter().any(|c| matches!(c, b'<' | b'>' | b'*')) || side.windows(3).any(|w| w == b"...")
    {
        return Some(bad_forward(value, &cat(&[b"the prefix '", side, b"' holds a placeholder character (an angle bracket, a star, or three dots), which the rewrite never forwards"]), sink));
    }
    if side.last() != Some(&b'/') && side.last() != Some(&b'#') {
        return Some(bad_forward(
            value,
            &cat(&[
                b"the prefix '",
                side,
                b"' ends in neither a slash nor a hash, so it cuts inside a name",
            ]),
            sink,
        ));
    }
    None
}

/// mg_new_inside: a file# new prefix names a path inside the workspace.
fn new_inside(root: &[u8], value: &[u8], side: &[u8], sink: &mut Output) -> Option<i32> {
    let p = side.strip_prefix(b"file#")?;
    let p = p.split(|&c| c == b'#').next().unwrap_or_default();
    if super::refs_wire::inside(root, p) {
        None
    } else {
        Some(bad_forward(
            value,
            &cat(&[
                b"the new prefix '",
                side,
                b"' names a path outside the workspace, where no forwarded target is checked",
            ]),
            sink,
        ))
    }
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let (mut dry, mut sweep, mut del, mut fwd) = (false, false, false, false);
    let (mut fwd_old, mut fwd_new) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"dry-run",
                value: None,
            } => {
                if dry {
                    return wire::unknown(b"migrate", a, sink);
                }
                dry = true;
            }
            flags::Kind::Flag {
                name: b"sweep",
                value: None,
            } => {
                if sweep {
                    return wire::unknown(b"migrate", a, sink);
                }
                sweep = true;
            }
            flags::Kind::Flag {
                name: b"delete",
                value: None,
            } => {
                if del {
                    return wire::unknown(b"migrate", a, sink);
                }
                del = true;
            }
            flags::Kind::Flag {
                name: b"forward",
                value,
            } => {
                if fwd {
                    line(
                        b"migrate: error: --forward is given once per run (ERR_INVALID_ARGUMENT)",
                        sink,
                    );
                    return 1;
                }
                fwd = true;
                let v = value.unwrap_or_default();
                if let Some(e) = v.iter().position(|&c| c == b'=') {
                    fwd_old = v[..e].to_vec();
                    fwd_new = v[e + 1..].to_vec();
                }
                if fwd_old.is_empty() || fwd_new.is_empty() {
                    return bad_forward(v, b"the form is --forward=<old prefix>=<new prefix>, each prefix an owner, a hash, and an optional path prefix, one token without blanks, control characters, or double quotes", sink);
                }
                if let Some(rc) = prefix_ok(inputs, v, &fwd_old, sink) {
                    return rc;
                }
                if let Some(rc) = prefix_ok(inputs, v, &fwd_new, sink) {
                    return rc;
                }
                if let Some(rc) = new_inside(root, v, &fwd_new, sink) {
                    return rc;
                }
                if fwd_new.starts_with(&fwd_old[..]) || fwd_old.starts_with(&fwd_new[..]) {
                    return bad_forward(
                        v,
                        b"one prefix starts with the other, so a second run would forward again",
                        sink,
                    );
                }
            }
            _ => break,
        }
        i += 1;
    }
    if del && !sweep {
        line(b"migrate: error: --delete removes what the sweep finds, so it takes --sweep (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    if sweep && fwd {
        line(b"migrate: error: --sweep runs no other migration, so it takes no --forward (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    let rest: Vec<Vec<u8>> = args[i..].to_vec();
    if rest.is_empty() {
        return wire::usage(&[USAGE, b"help: ctx unit help migrate"], sink);
    }
    if matches!(
        flags::classify(&rest[0]),
        flags::Kind::Flag {
            name: b"all",
            value: None
        }
    ) {
        if rest.len() > 1 {
            return wire::unknown(b"migrate", &rest[1], sink);
        }
    } else {
        for u in &rest {
            if u.first() == Some(&b'-') {
                return wire::unknown(b"migrate", u, sink);
            }
            if !wire::slug_ok(u) {
                line(
                    &cat(&[
                        b"migrate: error: malformed unit '",
                        u,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]),
                    sink,
                );
                return 1;
            }
        }
    }
    if !sweep {
        line(b"migrate: error: the root move and the pointer rewrite are ctx migrate's steps; ctx unit migrate keeps --sweep (ERR_INVALID_ARGUMENT)", sink);
        return 1;
    }
    let all = matches!(rest.first().map(|a| a.as_slice()), Some(b"--all"));
    let units: Vec<Vec<u8>> = if all { Vec::new() } else { rest.clone() };

    {
        let mut s = state();
        s.root = root.to_vec();
        s.stamp = Vec::new();
        s.dry = dry;
        s.del = del;
        s.after = false;
    }
    arm();
    if !dry {
        mark_put(
            root,
            &cat(&[
                &inputs.date,
                b" sweeping ",
                inputs.who.to_string().as_bytes(),
            ]),
            inputs.who,
        );
    }
    // the install pre-check the old run made before it started the data program, today's line
    // and class for a drawer that lost it
    let data = placed(&cat(&[root, b"/.contexture/modules/unit/scripts/data"]));
    if !is_file(&data) {
        line(
            b"migrate: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)",
            sink,
        );
        return 2;
    }
    // the declaration guard's read stays at the edge, once, as the data program read it
    let store = ctx_loop::store::Store::open(&inputs.opened, &inputs.edge, b"unit");
    let declared = match store.data_reader(b"unit", b"--with-unsearched") {
        Ok(d) => declares_unsearched(&d),
        Err(_) => {
            mark_clear(root);
            let mut s = state();
            s.after = true;
            return undeclared_read(sink);
        }
    };
    let record_root = record_sweep_root(root);
    let record = record_root.is_some() && !declared;
    let declared = declared || record;
    let record_ctx = if record {
        match record_sweep_context(inputs, record_root.unwrap_or_default()) {
            Ok(ctx) => Some(ctx),
            Err(f) => {
                settle(root, dry);
                sink.err(&f.stderr);
                return f.rc;
            }
        }
    } else {
        None
    };
    let plan = Job::SweepPlan(SweepPlan {
        caller: Caller::default(),
        units,
        all,
        declared,
        record,
    });
    let segments = match job(inputs, &plan) {
        Ran::Answered { answer, .. } => match *answer {
            Answer::SweepPlanned { segments } => segments,
            _ => {
                settle(root, dry);
                line(b"unit.sweep: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
                return 2;
            }
        },
        Ran::Refused(r) => {
            settle(root, dry);
            return wire::refused(&r, sink);
        }
        Ran::Failed { rc, err } => {
            settle(root, dry);
            sink.err(&err);
            return rc;
        }
    };
    let stamp = if dry || del {
        Vec::new()
    } else {
        cat(&[&inputs.datetime, b"-", inputs.who.to_string().as_bytes()])
    };
    {
        let mut s = state();
        s.stamp = stamp.clone();
    }

    let mut done: Vec<(SweepSegment, Vec<u8>)> = Vec::new();
    let mut link_failures: Vec<Refusal> = Vec::new();
    let mut items: i64 = 0;
    let mut fallback_asked = false;
    let mut fallback_walked = false;
    'segments: for segment in &segments {
        if !dry && !matches!(segment, SweepSegment::Top) && (!fallback_asked || fallback_walked) {
            fallback_asked = true;
            match job(inputs, &guard_job(segment)) {
                Ran::Answered { answer, .. } => match *answer {
                    Answer::SweepGuarded { walked } => fallback_walked = walked,
                    Answer::SweepRefused { refusal } => {
                        if is_link_at_key_refusal(&refusal) {
                            link_failures.push(refusal);
                            continue 'segments;
                        }
                        settle(root, dry);
                        wire::out(&stopped(&done, dry, del, &stamp, items, record), sink);
                        return wire::refused(&refusal, sink);
                    }
                    _ => {
                        settle(root, dry);
                        line(b"unit.sweep: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
                        return 2;
                    }
                },
                Ran::Refused(r) => {
                    if is_link_at_key_refusal(&r) {
                        link_failures.push(r);
                        continue 'segments;
                    }
                    settle(root, dry);
                    wire::out(&stopped(&done, dry, del, &stamp, items, record), sink);
                    return wire::refused(&r, sink);
                }
                Ran::Failed { rc, err } => {
                    settle(root, dry);
                    wire::out(&stopped(&done, dry, del, &stamp, items, record), sink);
                    sink.err(&err);
                    return rc;
                }
            }
        }
        match job(inputs, &call_job(segment, dry, del, &stamp)) {
            Ran::Answered { answer, .. } => match *answer {
                Answer::Swept { segment, upkeep } => {
                    let mut flat = match flat_of(&upkeep.answer) {
                        Ok(v) => v,
                        Err(e) => {
                            settle(root, dry);
                            line(&cat(&[b"migrate: error: ", &e]), sink);
                            return 2;
                        }
                    };
                    if let Some(ctx) = &record_ctx {
                        let targets = record_segment_targets(&ctx.keys, &ctx.sizes, &segment);
                        let emptied = if dry {
                            folders_would_empty(root, &ctx.root_rel, &segment, &ctx.keys, &targets)
                        } else {
                            match apply_record_sweep(root, ctx, &targets, del, &stamp) {
                                Ok(n) => n,
                                Err(msg) => {
                                    settle(root, dry);
                                    line(
                                        &cat(&[b"migrate: error: ", &msg, b" (ERR_STORAGE_WRITE)"]),
                                        sink,
                                    );
                                    return 2;
                                }
                            }
                        };
                        flat = views::with_record_leftovers(
                            &flat,
                            targets.keys.len() as i64,
                            targets.bytes as i64,
                            emptied,
                            (!dry && !del).then_some(stamp.as_slice()),
                        );
                    }
                    items += views::sweep_items(&flat);
                    done.push((segment, flat));
                }
                Answer::SweepRefused { refusal } => {
                    if is_link_at_key_refusal(&refusal) {
                        link_failures.push(refusal);
                        continue 'segments;
                    }
                    settle(root, dry);
                    let n = items + swept_before(&refusal);
                    wire::out(&stopped(&done, dry, del, &stamp, n, record), sink);
                    return wire::refused(&refusal, sink);
                }
                _ => {
                    settle(root, dry);
                    line(b"unit.sweep: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
                    return 2;
                }
            },
            Ran::Refused(r) => {
                if is_link_at_key_refusal(&r) {
                    link_failures.push(r);
                    continue 'segments;
                }
                settle(root, dry);
                let n = items + swept_before(&r);
                wire::out(&stopped(&done, dry, del, &stamp, n, record), sink);
                return wire::refused(&r, sink);
            }
            Ran::Failed { rc, err } => {
                settle(root, dry);
                wire::out(&stopped(&done, dry, del, &stamp, items, record), sink);
                sink.err(&err);
                return rc;
            }
        }
    }
    settle(root, dry);
    if !link_failures.is_empty() {
        if !done.is_empty() {
            for (segment, flat) in &done {
                let text = if record {
                    views::sweep_summary_records(flat)
                } else {
                    views::sweep_summary(flat)
                };
                let t = text.strip_suffix(b"\n").unwrap_or(&text).to_vec();
                wire::out(&label(segment, &t), sink);
            }
            let flats: Vec<&[u8]> = done.iter().map(|(_, f)| f.as_slice()).collect();
            let closing = if record {
                views::sweep_close_records(&flats)
            } else {
                views::sweep_close(&flats)
            };
            wire::out(&closing, sink);
        }
        for r in &link_failures {
            let _ = wire::refused(r, sink);
        }
        return 2;
    }
    if done.is_empty() {
        wire::out(b"swept: no unit to sweep\n", sink);
        return 0;
    }
    for (segment, flat) in &done {
        let text = if record {
            views::sweep_summary_records(flat)
        } else {
            views::sweep_summary(flat)
        };
        let t = text.strip_suffix(b"\n").unwrap_or(&text).to_vec();
        wire::out(&label(segment, &t), sink);
    }
    let flats: Vec<&[u8]> = done.iter().map(|(_, f)| f.as_slice()).collect();
    let closing = if record {
        views::sweep_close_records(&flats)
    } else {
        views::sweep_close(&flats)
    };
    wire::out(&closing, sink);
    0
}
