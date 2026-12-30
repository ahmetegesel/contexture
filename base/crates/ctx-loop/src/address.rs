//! The address walk: whether one full address names something, answered as today's reference
//! check answered it. A `file#` path inside the workspace is its existence and one outside it is
//! the shape alone; the core's own owners answer in process (unit and store existence read through
//! the opened storage in process, lane, rhythm, and run no get verb, every other reserved word no
//! owner), and every other owner is its module table class (not installed, no get verb) and then
//! its own get child through the handed ctx binary. The walk starts children only for an
//! extension's owner.

use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_core::contract::{
    ident_valid, AddressOutcome, Answer as CoreAnswer, Ask, ReadCall, ReadFailed, ReadFailure, Ref,
    Refusal, RefusalKind,
};
use ctx_core::job::{Caller, EntryShow, FindingShow, Job, LaneGet, RecordJob, Show, StoreGet};
use ctx_core::owners::{core_owner, CoreOwnerClass};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_storage::fields::{self, Decl};
use ctx_storage::records;
use ctx_storage::sys::{path_of, q, root_len};

use crate::run::{Loop, Outcome};
use crate::store::Store;

/// The drawer's own ctx answering the owner class: `has`, `noget`, or `none` on stdout.
const OWNER: &[u8] = b"_owner";

/// The unit namespace of the record store.
const UNIT_NS: &[u8] = b"unit";

/// The store namespace of the record store.
const STORE_NS: &[u8] = b"store";

/// Answer one address question and record exactly what was asked.
pub fn answer(store: &Store, bin: &[u8], r: &Ref) -> Ask {
    Ask::Address {
        address: r.clone(),
        answer: walk(store, bin, r.as_bytes()),
    }
}

/// One full address's outcome, as the reference check classes it; a probe whose read failed is
/// carried with its call and the storage's line.
fn walk(store: &Store, bin: &[u8], rf: &[u8]) -> Result<AddressOutcome, ReadFailure> {
    let root = store.root();
    let h = rf.iter().position(|&c| c == b'#').unwrap_or(rf.len());
    let owner = &rf[..h];
    let path = if h < rf.len() { &rf[h + 1..] } else { &[][..] };
    if owner == b"file" {
        let f = path.split(|&c| c == b'#').next().unwrap_or_default();
        if !inside(root, f) {
            return Ok(AddressOutcome::Seen);
        }
        let t = if root_len(f) > 0 {
            f.to_vec()
        } else {
            q(&[root, b"/", f])
        };
        return Ok(if path_of(&t).exists() {
            AddressOutcome::Seen
        } else {
            AddressOutcome::Missing
        });
    }
    if let Some(class) = core_owner(owner) {
        return match class {
            CoreOwnerClass::HasGet => {
                if path.first() == Some(&b'-') {
                    return Ok(AddressOutcome::Missing);
                }
                let seen = if owner == b"unit" {
                    unit_exists(store, path)?
                } else {
                    store_exists(store, path)?
                };
                Ok(if seen {
                    AddressOutcome::Seen
                } else {
                    AddressOutcome::Missing
                })
            }
            CoreOwnerClass::NoGetVerb => Ok(AddressOutcome::NoGetVerb),
            CoreOwnerClass::NoSuchOwner => Ok(AddressOutcome::NoSuchOwner),
        };
    }
    Ok(match owner_class(root, bin, owner) {
        Some(b"has") => {
            if path.first() == Some(&b'-') {
                return Ok(AddressOutcome::Missing);
            }
            if owner_get(root, bin, owner, path) {
                AddressOutcome::Seen
            } else {
                AddressOutcome::Missing
            }
        }
        Some(b"noget") => AddressOutcome::NoGetVerb,
        Some(_) => AddressOutcome::NoSuchOwner,
        None => {
            // The drawer did not answer the class: today's get probe is the only fact left, so a
            // success is seen and a failure is missing, as today's failed owner get read.
            if owner_get(root, bin, owner, path) {
                AddressOutcome::Seen
            } else {
                AddressOutcome::Missing
            }
        }
    })
}

/// A refused probe's read failure, when its refusal carries one.
fn refusal_failure(r: &Refusal) -> Option<ReadFailure> {
    match &r.kind {
        RefusalKind::ReadFailed { call, code, line } => Some(ReadFailure {
            call: *call,
            failed: ReadFailed {
                code: *code,
                line: line.clone(),
            },
        }),
        _ => None,
    }
}

/// A failed store call as its read failure.
fn fail_read(call: ReadCall, f: crate::store::Fail) -> ReadFailure {
    ReadFailure {
        call,
        failed: ReadFailed {
            code: f.rc,
            line: f.stderr,
        },
    }
}

/// Whether a read-only probe job answers: a refusal carrying a failed read is that failure, any
/// other refusal or outcome is the absent class.
fn probe_exists(store: &Store, ns: &[u8], job: &Job, wait: Duration) -> Result<bool, ReadFailure> {
    match probe(store, ns, job, wait) {
        Outcome::Answered { .. } => Ok(true),
        Outcome::Refused(r) => match refusal_failure(&r) {
            Some(f) => Err(f),
            None => Ok(false),
        },
        _ => Ok(false),
    }
}

/// One read-only job through the shared loop over the opened storage in namespace `ns`: the data
/// door's policy, a read taking no turn, no hook told, and no child started.
fn probe(store: &Store, ns: &[u8], job: &Job, wait: Duration) -> Outcome {
    let opened = Store::open(store.opened(), store.edge(), ns);
    Loop::door(opened, 0, wait).run(job)
}

/// Whether the unit owner's get answers in process: on a record-shaped unit namespace the core's
/// RecordGet read job, its operand built as `ctx unit get` builds it; on a document-shaped
/// namespace the job its old path reads.
fn unit_exists(outer: &Store, path: &[u8]) -> Result<bool, ReadFailure> {
    let store = Store::open(outer.opened(), outer.edge(), UNIT_NS);
    if unit_record_world(&store)? {
        let operand = if !path.contains(&b'#') && !path.contains(&b'/') {
            q(&[b"unit#", path])
        } else {
            path.to_vec()
        };
        let job = Job::RecordGet(RecordJob {
            caller: Caller::default(),
            operands: vec![operand],
            flags: Vec::new(),
            stdin: Vec::new(),
            now: Vec::new(),
            today: Vec::new(),
            lane: None,
            json: false,
        });
        return probe_exists(&store, UNIT_NS, &job, store.opened().waits.lock);
    }
    unit_legacy_exists(&store, path)
}

/// Whether the unit namespace is record-shaped: a migrated unit declaration record or a top-level
/// unit record, as `ctx unit get` reads the world.
fn unit_record_world(store: &Store) -> Result<bool, ReadFailure> {
    match store.record_list(b"_decl/unit/") {
        Ok(keys) if keys.iter().any(|k| k.starts_with(b"_decl/unit/")) => return Ok(true),
        Ok(_) => {}
        Err(f) => return Err(fail_read(ReadCall::List, f)),
    }
    match store.list(b"") {
        Ok(keys) => Ok(keys.iter().any(|k| !k.contains(&b'/'))),
        Err(f) => Err(fail_read(ReadCall::List, f)),
    }
}

/// Whether the old document path's get answers: the task, entry, finding, and lane jobs its unit
/// get runs, parsed as it parses them.
fn unit_legacy_exists(store: &Store, path: &[u8]) -> Result<bool, ReadFailure> {
    let Some(sl) = path.iter().position(|&c| c == b'/') else {
        return Ok(false);
    };
    let unit = &path[..sl];
    if !ident_valid(unit) {
        return Ok(false);
    }
    let rest = &path[sl + 1..];
    let kind = rest.split(|&c| c == b'/').next().unwrap_or_default();
    match kind {
        b"task" | b"entry" | b"finding" => {
            let Some(p) = rest.iter().position(|&c| c == b'/') else {
                return Ok(false);
            };
            let id = &rest[p + 1..];
            if !ident_valid(id) {
                return Ok(false);
            }
            let job = match kind {
                b"task" => Job::Show(Show {
                    caller: Caller::default(),
                    unit: unit.to_vec(),
                    slug: id.to_vec(),
                }),
                b"entry" => Job::EntryShow(EntryShow {
                    caller: Caller::default(),
                    unit: unit.to_vec(),
                    slug: id.to_vec(),
                }),
                _ => Job::FindingShow(FindingShow {
                    caller: Caller::default(),
                    unit: unit.to_vec(),
                    name: id.to_vec(),
                }),
            };
            probe_exists(store, UNIT_NS, &job, store.opened().waits.lock)
        }
        b"lane" => {
            let Some(r) = rest.strip_prefix(b"lane/") else {
                return Ok(false);
            };
            let Some(p) = r.iter().position(|&c| c == b'/') else {
                return Ok(false);
            };
            let lane = &r[..p];
            if !ident_valid(lane) {
                return Ok(false);
            }
            let r = &r[p + 1..];
            let (art, tail) = match r.iter().position(|&c| c == b'/') {
                Some(p) => (&r[..p], Some(&r[p + 1..])),
                None => (r, None),
            };
            if let Some(t) = tail {
                if !ident_valid(t) {
                    return Ok(false);
                }
            }
            let job = Job::LaneGet(LaneGet {
                caller: Caller::default(),
                unit: unit.to_vec(),
                lane: lane.to_vec(),
                art: art.to_vec(),
            });
            probe_exists(store, UNIT_NS, &job, store.opened().waits.lock)
        }
        _ => Ok(false),
    }
}

/// A container declaration as `ctx store get` loads it: its field lines and the declaration bytes
/// the StoreGet job takes, absent when the container has no declaration.
struct LoadedDecl {
    field_lines: Vec<Vec<u8>>,
    declaration: Option<Vec<u8>>,
}

/// Whether the store owner's get answers in process: the path rules, the declaration load, the
/// core's StoreGet read job, its removal fallback, and the declaration's effective check, as
/// `ctx store get` answers a live or removed record.
fn store_exists(outer: &Store, path: &[u8]) -> Result<bool, ReadFailure> {
    let Some((container, id)) = store_path(path) else {
        return Ok(false);
    };
    let store = Store::open(outer.opened(), outer.edge(), STORE_NS);
    let decl_name: &[u8] = if container == b"containers" {
        &id
    } else {
        &container
    };
    let Some(loaded) = decl_load_probe(&store, decl_name)? else {
        return Ok(false);
    };
    let job = Job::StoreGet(StoreGet {
        caller: Caller::default(),
        container: container.clone(),
        id: id.clone(),
        declaration: loaded.declaration.clone(),
    });
    match probe(&store, STORE_NS, &job, store.opened().waits.lock) {
        Outcome::Answered {
            answer: CoreAnswer::StoreGot { record, .. },
            ..
        } => Ok(container == b"containers" || effective_ok(&loaded.field_lines, &record)),
        Outcome::Refused(r) => {
            if let Some(f) = refusal_failure(&r) {
                return Err(f);
            }
            if container != b"containers" {
                removed_seen(&store, &container, &id, loaded.declaration.as_deref())
            } else {
                Ok(false)
            }
        }
        _ => Ok(false),
    }
}

/// The path rules of `ctx store get`: at most one slash, no leading or trailing slash, a word
/// container, a nonempty id, and a word id under `containers`; anything else names nothing.
fn store_path(path: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    if path.iter().filter(|&&c| c == b'/').count() > 1
        || path.starts_with(b"/")
        || path.ends_with(b"/")
    {
        return None;
    }
    let (container, id) = match path.iter().position(|&c| c == b'/') {
        Some(p) => (path[..p].to_vec(), path[p + 1..].to_vec()),
        None => (path.to_vec(), Vec::new()),
    };
    if !word_ok(&container) || id.is_empty() {
        return None;
    }
    if container == b"containers" && !word_ok(&id) {
        return None;
    }
    Some((container, id))
}

/// A word: a letter or digit, then letters, digits, underscore, and dash.
fn word_ok(v: &[u8]) -> bool {
    !v.is_empty()
        && v[0].is_ascii_alphanumeric()
        && v.iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// The container's declaration as `ctx store get` loads it: the migrated `_decl/<name>` record on
/// the record path, else the legacy `containers/<name>` record, absent when neither stands, and a
/// read failure carried; a grammar failure reads as no declaration.
fn decl_load_probe(store: &Store, name: &[u8]) -> Result<Option<LoadedDecl>, ReadFailure> {
    let migrated_key = q(&[b"_decl/", name]);
    match store.record_get(&migrated_key) {
        Err(f) => return Err(fail_read(ReadCall::Get, f)),
        Ok(Some(raw)) => {
            let Ok(dr) = DeclarationRecord::parse_at(b"store", &migrated_key, &raw) else {
                return Ok(None);
            };
            if records::parse(&raw).is_err() {
                return Ok(None);
            }
            return Ok(Some(LoadedDecl {
                field_lines: dr.fields,
                declaration: Some(raw),
            }));
        }
        Ok(None) => {}
    }
    match store.get(&q(&[b"containers/", name])) {
        Err(f) => Err(fail_read(ReadCall::Get, f)),
        Ok(None) => Ok(Some(LoadedDecl {
            field_lines: Vec::new(),
            declaration: None,
        })),
        Ok(Some(raw)) => {
            let Ok(rec) = records::parse(&raw) else {
                return Ok(None);
            };
            let field_lines = rec.values(b"fields");
            let declaration = rec.emit(&[]);
            Ok(Some(LoadedDecl {
                field_lines,
                declaration: Some(declaration),
            }))
        }
    }
}

/// Whether the declaration's field rules accept the record's stored bytes, as `ctx store get`
/// applies the declaration before printing a live record.
fn effective_ok(field_lines: &[Vec<u8>], record: &[u8]) -> bool {
    let Ok(d) = Decl::parse(field_lines) else {
        return false;
    };
    fields::effective(&d, record).is_ok()
}

/// Whether a refusal is a removed answer: the standing removal record's why and at, or the legacy
/// declaration's retired id, as the core's store removed answer reads them.
fn removed_seen(
    store: &Store,
    container: &[u8],
    id: &[u8],
    declaration: Option<&[u8]>,
) -> Result<bool, ReadFailure> {
    let record_name = q(&[container, b"/", id]);
    let key = ctx_core::record_write::plan::removal_read_key(&record_name);
    let removal = match store.record_get(&key) {
        Ok(v) => v,
        Err(f) => return Err(fail_read(ReadCall::Get, f)),
    };
    Ok(ctx_core::store_decl::removed_store_answer(declaration, removal.as_deref(), id).is_some())
}

/// The drawer's class for a name as a reference's owner, from the private reader the engine's
/// one listing rule answers.
fn owner_class(root: &[u8], bin: &[u8], owner: &[u8]) -> Option<&'static [u8]> {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg(path_of(OWNER)).arg(path_of(owner));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let out = c.output().ok()?;
    if !out.status.success() {
        return None;
    }
    match out.stdout.split(|&c| c == b'\n').next()? {
        b"has" => Some(b"has"),
        b"noget" => Some(b"noget"),
        b"none" => Some(b"none"),
        _ => None,
    }
}

/// The owner's own get through the drawer's ctx: today's one child with the folder, the root,
/// the C locale, a null stdin, and its answer read.
fn owner_get(root: &[u8], bin: &[u8], owner: &[u8], path: &[u8]) -> bool {
    let mut c = Command::new(path_of(bin));
    ctx_storage::entry::child(&mut c);
    c.arg(path_of(owner)).arg("get").arg(path_of(path));
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    matches!(c.output(), Ok(o) if o.status.success())
}

/// Whether a path lies inside the workspace: an absolute path under the root is; a relative one
/// is unless its parent segments climb above the root. A path outside reads as one, which the
/// walk leaves unchallenged, as today.
fn inside(root: &[u8], p: &[u8]) -> bool {
    let rel: &[u8] = if root_len(p) > 0 {
        let pl = q(&[p, b"/"]);
        let rl = q(&[root, b"/"]);
        if !pl.starts_with(&rl) {
            return false;
        }
        p.get(root.len() + 1..).unwrap_or_default()
    } else {
        p
    };
    let mut depth: i64 = 0;
    for s in rel.split(|&c| c == b'/') {
        if s == b".." {
            depth -= 1;
            if depth < 0 {
                return false;
            }
        } else if !s.is_empty() && s != b"." {
            depth += 1;
        }
    }
    true
}
