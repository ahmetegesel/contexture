//! The store's delete verb and its declaration's own changes decided from the data handed in:
//! the declaration the loop answered, the container's keys, and the write forms the app read.
//! Delete removes one record and retires its id, or drops a whole container with every key
//! removed and its declaration kept dropped; the declaration's declare and change compose the
//! store kept lines (retired ids, owner, state) in the core's stored text. Nothing here reads a
//! file, the clock, the environment, a stream, or the process, and nothing starts a program;
//! every refusal is a kind with its values, and the one renderer makes today's sentence.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Expect, Fingerprint, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, StoreOwnedWrite, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{StoreChange, StoreCount, StoreDeclare, StoreDelete, StoreDrop, StoreOwn};
use crate::record_write::declaration::{
    check_declaration_change, declaration_key as declaration_area_key, DeclarationRecord,
};
use crate::record_write::mechanical::{self, Change};
use crate::record_write::trace::{
    build_removal_record, build_trace, fingerprint, parse_removal_record, removal_key, trace_key,
    TraceSpec,
};
use crate::store::join;
use crate::store_text::{
    apply as apply_fields, compose, containers_decl, owner_line, parse, removal_check, retire_into,
    retired_line, retired_record, system_record, Action, Decl, Field, Record, StoreTextError,
    DROPPED_STATE, ERR_SCHEMA_VIOLATION,
};

const CONTAINERS: &[u8] = b"containers";

fn refused(function: Function, code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(function, code, kind))
}

fn unreadable(function: Function, call: ReadCall, failed: ReadFailed) -> Decision {
    Decision::refused(Refusal::unreadable(function, call, failed))
}

/// A write helper's refusal, boxed so the helper's `Result` stays small on the stack; the decide
/// boundary unboxes it into the decision's own box.
pub(crate) type Stopped = Box<Refusal>;

fn grammar(function: Function, e: StoreTextError) -> Stopped {
    Box::new(Refusal::new(
        function,
        e.code,
        RefusalKind::StoreGrammar {
            kind: e.kind,
            line: e.line,
        },
    ))
}

/// Parse and validate a migrated `_decl/<container>` declaration record at its namespace and key.
pub(crate) fn migrated_parse(
    function: Function,
    container: &[u8],
    raw: &[u8],
) -> Result<DeclarationRecord, Stopped> {
    let key = declaration_area_key(b"", container).map_err(|e| grammar(function, e))?;
    DeclarationRecord::parse_at(b"store", &key, raw).map_err(|e| grammar(function, e))
}

/// The typed declaration a migrated declaration record names, its fields, moves, and removal rule
/// validated by the declaration grammar.
pub(crate) fn migrated_type(function: Function, dr: &DeclarationRecord) -> Result<Decl, Stopped> {
    dr.decl().map_err(|e| grammar(function, e))
}

/// The fixed removal record key of a migrated store record: `_trace/<container>/<id>/removed`.
pub(crate) fn migrated_removed_key(container: &[u8], id: &[u8]) -> Key {
    Key::new(removal_key(&join(&[container, b"/", id])))
}

/// The removed answer of one store record read from its standing removal record, or from a
/// legacy declaration's retired list when no removal record stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreRemoved {
    pub why: Vec<u8>,
    pub at: Vec<u8>,
}

/// Answer `ctx unit history store#containers/<name>` from the declaration record's own bytes,
/// its traces under the declaration's trace prefix, and a standing removal record: each changed
/// declaration field named with what stood in it, `no traces` when the declaration stands with
/// none, and the removed or dropped state kept. Pure over the bytes handed in; the app fetches
/// the declaration's rows.
///
/// # Errors
///
/// Returns the refusal for a missing address or a malformed standing removal record.
pub fn declaration_history_lines(
    raw: &[u8],
    current: Option<&[u8]>,
    trace_rows: &[(Vec<u8>, Vec<u8>)],
    removed_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, Box<Refusal>> {
    let key = raw.strip_prefix(b"store#").unwrap_or(raw);
    crate::unit_records::reads::record_history_lines(
        raw,
        key,
        current,
        trace_rows,
        removed_bytes,
        true,
    )
}

/// Read the removed answer of a store record: a standing removal record's `why` and `at`, or a
/// legacy declaration's retired list answering that the id was retired before the migration with
/// an empty `at`. A malformed removal record or a missing id answers None, so the caller keeps its
/// own refusal.
pub fn removed_store_answer(
    declaration: Option<&[u8]>,
    removal: Option<&[u8]>,
    id: &[u8],
) -> Option<StoreRemoved> {
    if let Some(bytes) = removal {
        let rec = parse_removal_record(bytes)?;
        return Some(StoreRemoved {
            why: rec.why,
            at: rec.at,
        });
    }
    let rec = parse(declaration?).ok()?;
    let want = id.to_ascii_lowercase();
    let retired = rec
        .values(b"retired")
        .iter()
        .any(|v| v.to_ascii_lowercase() == want);
    retired.then(|| StoreRemoved {
        why: crate::wire::RETIRED_BEFORE_MIGRATION.to_vec(),
        at: Vec::new(),
    })
}

/// The version a migrated declaration record carries in its mechanical fields, one when absent.
pub(crate) fn migrated_decl_version(dr: &DeclarationRecord) -> u64 {
    dr.mechanical
        .iter()
        .find(|f| f.name == b"_version")
        .and_then(|f| f.values.first())
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(1)
}

/// The mechanical fields of a changed migrated declaration record: the old birth kept when it was
/// known, the change time set, the change word `not_said`, and the version raised by one.
pub(crate) fn migrated_decl_bumped(dr: &DeclarationRecord, now: &[u8]) -> Vec<Field> {
    let old = migrated_decl_version(dr);
    let mut out = Vec::new();
    if let Some(born) = dr.mechanical.iter().find(|f| f.name == b"_born") {
        out.push(born.clone());
    }
    out.push(Field::line(b"_changed", vec![now.to_vec()]));
    out.push(Field::line(
        b"_change",
        vec![Change::NotSaid.as_bytes().to_vec()],
    ));
    out.push(Field::line(
        b"_version",
        vec![old.saturating_add(1).to_string().into_bytes()],
    ));
    out
}

/// The mechanical fields of a migrated declaration record born at the clock's one reading at the
/// version a name's history continues at: one for a fresh declaration, and the version after the
/// last trace for a freed name written again.
pub(crate) fn migrated_decl_birth_at(now: &[u8], version: u64) -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![now.to_vec()]),
        Field::line(b"_changed", vec![now.to_vec()]),
        Field::line(b"_change", vec![Change::NotSaid.as_bytes().to_vec()]),
        Field::line(b"_version", vec![version.to_string().into_bytes()]),
    ]
}

/// The mechanical fields of a migrated declaration record born at the clock's one reading.
pub(crate) fn migrated_decl_birth(now: &[u8]) -> Vec<Field> {
    migrated_decl_birth_at(now, 1)
}

/// The trace key prefix under which a migrated declaration record's history stands:
/// `_trace/_decl/<name>/`. The fixed `removed` key, when present, shares the prefix and is
/// ignored by the version scan.
fn declaration_trace_prefix(container: &[u8]) -> Vec<u8> {
    let mut out = b"_trace/".to_vec();
    let Ok(key) = declaration_area_key(b"", container) else {
        return out;
    };
    out.extend_from_slice(&key);
    out.push(b'/');
    out
}

/// The last version in a migrated declaration record's history, the largest positive decimal
/// segment under `_trace/_decl/<name>/`; zero when the history holds none.
fn declaration_last_version(
    function: Function,
    data: &Data,
    container: &[u8],
) -> Result<u64, Decision> {
    let prefix = declaration_trace_prefix(container);
    let key = Key::new(prefix.clone());
    let Some(answer) = data.prefix(&key) else {
        return Err(Decision::Lacked(Lacked::Prefix { prefix: key }));
    };
    match answer {
        ListAnswer::Failed(f) => Err(unreadable(function, ReadCall::List, f.clone())),
        ListAnswer::Keys(keys) => {
            let mut last = 0u64;
            for k in keys {
                let Some(rest) = k.strip_prefix(prefix.as_slice()) else {
                    continue;
                };
                let Ok(text) = std::str::from_utf8(rest) else {
                    continue;
                };
                if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                if let Ok(n) = text.parse::<u64>() {
                    if n >= 1 && n > last {
                        last = n;
                    }
                }
            }
            Ok(last)
        }
    }
}

fn declaration_key(container: &[u8]) -> Key {
    Key::new(join(&[CONTAINERS, b"/", container]))
}

fn record_key(container: &[u8], id: &[u8]) -> Key {
    Key::new(join(&[container, b"/", id]))
}

fn container_prefix(container: &[u8]) -> Key {
    Key::new(join(&[container, b"/"]))
}

/// One group's first occurrence: the key's value or its recorded absence, a lack when the group
/// was never asked, the storage's refusal as values when the read failed.
fn group_first(function: Function, data: &Data, key: &Key) -> Result<Option<Bytes>, Decision> {
    match data.group(std::slice::from_ref(key)) {
        None => Err(Decision::Lacked(Lacked::Group {
            keys: vec![key.clone()],
        })),
        Some(GroupAnswer::Failed(f)) => Err(unreadable(function, ReadCall::StoreGet, f.clone())),
        Some(GroupAnswer::Keys(values)) => Ok(values.first().and_then(|v| v.clone())),
    }
}

/// One group's `occurrence`th answer, counting from the first ask: delete's declaration is read
/// twice as today's retire helper read it, so the second read asks again.
fn group_at(
    function: Function,
    data: &Data,
    key: &Key,
    occurrence: usize,
) -> Result<Option<Bytes>, Decision> {
    match data.group_at(std::slice::from_ref(key), occurrence) {
        None => Err(Decision::Lacked(Lacked::Group {
            keys: vec![key.clone()],
        })),
        Some(GroupAnswer::Failed(f)) => Err(unreadable(function, ReadCall::StoreGet, f.clone())),
        Some(GroupAnswer::Keys(values)) => Ok(values.first().and_then(|v| v.clone())),
    }
}

fn read_declaration(function: Function, raw: &[u8]) -> Result<Record, Stopped> {
    parse(raw).map_err(|e| grammar(function, e))
}

fn is_dropped(rec: &Record) -> bool {
    rec.value(b"state") == b"dropped"
}

fn retired_in(rec: &Record, id: &[u8]) -> bool {
    let want = id.to_ascii_lowercase();
    rec.values(b"retired")
        .iter()
        .any(|v| v.to_ascii_lowercase() == want)
}

/// The first store kept field a user write names, in today's fixed word order: retired, state,
/// owner, each scanned across every action before the next word.
fn kept_field(actions: &[Action]) -> Option<Vec<u8>> {
    for name in [&b"retired"[..], &b"state"[..], &b"owner"[..]] {
        if actions.iter().any(|a| a.field() == name) {
            return Some(name.to_vec());
        }
    }
    None
}

/// The declaration's old core without the store kept lines, which a change applies its forms to.
fn old_core(rec: &Record) -> Vec<u8> {
    let core: Vec<Field> = rec
        .fields
        .iter()
        .filter(|f| !matches!(f.name.as_slice(), b"retired" | b"state" | b"owner"))
        .cloned()
        .collect();
    Record { fields: core }.emit(&[])
}

/// A composed declaration's field lines parse as the typed declaration the containers container
/// keeps.
fn check_fields(function: Function, new: &[u8]) -> Result<(), Decision> {
    let Ok(rec) = parse(new) else {
        return Err(refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreDeclarationUnreadable,
        ));
    };
    Decl::parse(&rec.values(b"fields")).map_err(|e| Decision::refused(*grammar(function, e)))?;
    Ok(())
}

/// store delete: the container's drop, or the record's deletion with its id retired beside the
/// declaration's kept text, in one batch.
pub fn decide_store_delete(job: &StoreDelete, data: &Data) -> Decision {
    if job.reason.is_empty() {
        return refused(
            Function::StoreDelete,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordRemovalNoReason,
        );
    }
    if job.container == CONTAINERS {
        return decide_drop(job, data);
    }
    if let Some(raw) = &job.migrated {
        return decide_migrated_delete(job, raw, data);
    }
    let function = Function::StoreDelete;
    let declaration = declaration_key(&job.container);
    let rec = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(None) => {
            return refused(
                function,
                ERR_SCHEMA_VIOLATION,
                RefusalKind::StoreWriteContainerAbsent {
                    container: job.container.clone(),
                },
            )
        }
        Ok(Some(raw)) => match read_declaration(function, &raw) {
            Ok(rec) => rec,
            Err(r) => return Decision::refused(*r),
        },
    };
    if is_dropped(&rec) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreWriteContainerDropped {
                container: job.container.clone(),
            },
        );
    }
    if !crate::contract::ident_valid(&job.id) {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreMalformedId { id: job.id.clone() },
        );
    }
    let key = record_key(&job.container, &job.id);
    match group_first(function, data, &key) {
        Err(d) => return d,
        Ok(Some(_)) => {}
        Ok(None) => {
            if retired_in(&rec, &job.id) {
                return refused(
                    function,
                    ERR_ENTITY_NOT_FOUND,
                    RefusalKind::StoreRecordRetired {
                        container: job.container.clone(),
                        id: job.id.clone(),
                    },
                );
            }
            return refused(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreRecordMissing {
                    container: job.container.clone(),
                    id: job.id.clone(),
                },
            );
        }
    }
    // today's retire helper read the declaration a second time, after the record's read; the
    // second answer is the one whose kept text the plan writes
    let kept = match group_at(function, data, &declaration, 1) {
        Err(d) => return d,
        Ok(None) => Record::default(),
        Ok(Some(raw)) => match read_declaration(function, &raw) {
            Ok(rec) => rec,
            Err(r) => return Decision::refused(*r),
        },
    };
    let value = retire_into(&kept, &retired_line(&job.id));
    Decision::Planned(Plan::write(vec![
        Write::Delete { key },
        Write::Put {
            key: declaration_key(&job.container),
            value,
        },
    ]))
}

/// A migrated record's delete: the record removed on the record path with its version-named
/// trace and fixed removal record, all in one conditional batch, the declaration untouched.
fn decide_migrated_delete(job: &StoreDelete, raw: &[u8], data: &Data) -> Decision {
    let function = Function::StoreDelete;
    let dr = match migrated_parse(function, &job.container, raw) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    if dr.state.as_deref() == Some(b"dropped") {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreWriteContainerDropped {
                container: job.container.clone(),
            },
        );
    }
    let decl = match migrated_type(function, &dr) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    if !crate::contract::ident_valid(&job.id) {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreMalformedId { id: job.id.clone() },
        );
    }
    let key = record_key(&job.container, &job.id);
    let old_bytes = match group_first(function, data, &key) {
        Err(d) => return d,
        Ok(Some(v)) => v,
        Ok(None) => {
            let rk = migrated_removed_key(&job.container, &job.id);
            match group_first(function, data, &rk) {
                Err(d) => return d,
                Ok(Some(_)) => {
                    return refused(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        RefusalKind::StoreRecordRetired {
                            container: job.container.clone(),
                            id: job.id.clone(),
                        },
                    )
                }
                Ok(None) => {
                    return refused(
                        function,
                        ERR_ENTITY_NOT_FOUND,
                        RefusalKind::StoreRecordMissing {
                            container: job.container.clone(),
                            id: job.id.clone(),
                        },
                    )
                }
            }
        }
    };
    if let Err(e) = removal_check(&decl, &job.container) {
        return Decision::refused(*grammar(function, e));
    }
    let old_rec = parse(&old_bytes).unwrap_or_default();
    let old_ver = mechanical::version_of(&old_rec);
    let record_name = join(&[&job.container, b"/", &job.id]);
    let reason: &[u8] = job.reason.as_slice();
    let fp = fingerprint(&old_bytes);
    let tkey = trace_key(&record_name, old_ver);
    let trace_bytes = build_trace(&TraceSpec {
        module: b"store",
        record_name: &record_name,
        version: old_ver,
        at: &job.now,
        change: Change::NotSaid,
        why: Some(reason),
        part: None,
        caller: None,
        unit: None,
        scope: None,
        old_bytes: &old_bytes,
    });
    let rk = removal_key(&record_name);
    let removed_bytes = build_removal_record(reason, &job.now);
    Decision::Planned(Plan::write(vec![
        Write::DeleteIf {
            key,
            expect: Expect::Fingerprint(Fingerprint::new(fp)),
        },
        Write::PutIf {
            key: Key::new(tkey),
            value: trace_bytes,
            expect: Expect::Absent,
        },
        Write::PutIf {
            key: Key::new(rk),
            value: removed_bytes,
            expect: Expect::Absent,
        },
    ]))
}

/// The container's drop: its declaration read, its keys listed, one batch deleting every key and
/// putting the declaration with every id retired and the dropped state last.
fn decide_drop(job: &StoreDelete, data: &Data) -> Decision {
    if let Some(raw) = &job.migrated {
        return decide_migrated_drop(job, raw, data);
    }
    let function = Function::StoreDelete;
    let name = job.id.as_slice();
    let declaration = declaration_key(name);
    let rec = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(None) => {
            return refused(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: name.to_vec(),
                },
            )
        }
        Ok(Some(raw)) => match read_declaration(function, &raw) {
            Ok(rec) => rec,
            Err(r) => return Decision::refused(*r),
        },
    };
    if is_dropped(&rec) {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreContainerAlreadyDropped {
                container: name.to_vec(),
            },
        );
    }
    let owner = rec.value(b"owner");
    if !owner.is_empty() {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreContainerOwned {
                container: name.to_vec(),
                owner,
                write: StoreOwnedWrite::Delete,
            },
        );
    }
    let prefix = container_prefix(name);
    let keys = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let head = join(&[name, b"/"]);
    let mut added = Bytes::new();
    for k in &keys {
        let id = k.strip_prefix(&head[..]).unwrap_or(k);
        added.extend_from_slice(&retired_line(id));
    }
    let mut value = retire_into(&rec, &added);
    value.extend_from_slice(DROPPED_STATE);
    let mut writes: Vec<Write> = keys
        .into_iter()
        .map(|k| Write::Delete { key: Key::new(k) })
        .collect();
    writes.push(Write::Put {
        key: declaration_key(name),
        value,
    });
    Decision::Planned(Plan::write(writes))
}

/// A migrated container's drop: the listed records group-read and each removed with its
/// version-named trace and fixed removal record, and the declaration record marked dropped with
/// its own change trace, all in one conditional batch.
fn decide_migrated_drop(job: &StoreDelete, raw: &[u8], data: &Data) -> Decision {
    let function = Function::StoreDelete;
    let name = job.id.as_slice();
    let dr = match migrated_parse(function, name, raw) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    if dr.state.as_deref() == Some(b"dropped") {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreContainerAlreadyDropped {
                container: name.to_vec(),
            },
        );
    }
    let owner = dr.owner.clone().unwrap_or_default();
    if !owner.is_empty() {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreContainerOwned {
                container: name.to_vec(),
                owner,
                write: StoreOwnedWrite::Delete,
            },
        );
    }
    let prefix = container_prefix(name);
    let keys = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let record_keys: Vec<Key> = keys.iter().cloned().map(Key::new).collect();
    let values: Vec<Option<Bytes>> = if record_keys.is_empty() {
        Vec::new()
    } else {
        match data.group(&record_keys) {
            None => return Decision::Lacked(Lacked::Group { keys: record_keys }),
            Some(GroupAnswer::Failed(f)) => {
                return unreadable(function, ReadCall::StoreGet, f.clone())
            }
            Some(GroupAnswer::Keys(values)) => values.clone(),
        }
    };
    let head = join(&[name, b"/"]);
    let mut writes: Vec<Write> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let Some(old_bytes) = values.get(i).and_then(|v| v.clone()) else {
            continue;
        };
        let id = k.strip_prefix(&head[..]).unwrap_or(k);
        let record_name = join(&[name, b"/", id]);
        let old_rec = parse(&old_bytes).unwrap_or_default();
        let old_ver = mechanical::version_of(&old_rec);
        let tkey = trace_key(&record_name, old_ver);
        let trace_bytes = build_trace(&TraceSpec {
            module: b"store",
            record_name: &record_name,
            version: old_ver,
            at: &job.now,
            change: Change::NotSaid,
            why: Some(job.reason.as_slice()),
            part: None,
            caller: None,
            unit: None,
            scope: None,
            old_bytes: &old_bytes,
        });
        writes.push(Write::DeleteIf {
            key: Key::new(k.clone()),
            expect: Expect::Fingerprint(Fingerprint::new(fingerprint(&old_bytes))),
        });
        writes.push(Write::PutIf {
            key: Key::new(tkey),
            value: trace_bytes,
            expect: Expect::Absent,
        });
        writes.push(Write::PutIf {
            key: Key::new(removal_key(&record_name)),
            value: build_removal_record(job.reason.as_slice(), &job.now),
            expect: Expect::Absent,
        });
    }
    let mut new_dr = dr.clone();
    new_dr.state = Some(b"dropped".to_vec());
    new_dr.mechanical = migrated_decl_bumped(&dr, &job.now);
    let decl_change = match check_declaration_change(
        &dr,
        &new_dr,
        &job.now,
        Change::NotSaid,
        Some(job.reason.as_slice()),
    ) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Some(c) = decl_change {
        writes.push(Write::PutIf {
            key: Key::new(c.trace_key),
            value: c.trace,
            expect: Expect::Absent,
        });
    }
    let new_bytes = new_dr.emit();
    let dkey = match declaration_area_key(b"", name) {
        Ok(k) => k,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(e) = DeclarationRecord::parse_at(b"store", &dkey, &new_bytes) {
        return Decision::refused(*grammar(function, e));
    }
    writes.push(Write::PutIf {
        key: Key::new(dkey),
        value: new_bytes,
        expect: Expect::Fingerprint(Fingerprint::new(fingerprint(raw))),
    });
    Decision::Planned(Plan::write(writes))
}

/// store put `containers/<name>`: declare a container, inheriting a dropped name's retired ids.
/// On a migrated format 2 drawer an absent declaration carries the empty migrated marker and
/// lands as a declaration record at `_decl/<name>`; a declaration record's bytes stand or the
/// legacy `containers/<name>` line answers on a format 1 drawer.
pub fn decide_store_declare(job: &StoreDeclare, data: &Data) -> Decision {
    if let Some(raw) = &job.migrated {
        if raw.is_empty() {
            return decide_new_migrated_declare(job);
        }
        return decide_migrated_declare(job, raw, data);
    }
    let function = Function::StorePut;
    let declaration = declaration_key(&job.container);
    let old = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(v) => v,
    };
    let old_rec = match old {
        None => None,
        Some(raw) => match read_declaration(function, &raw) {
            Ok(rec) => Some(rec),
            Err(r) => return Decision::refused(*r),
        },
    };
    if old_rec.as_ref().is_some_and(|rec| !is_dropped(rec)) {
        return refused(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::StoreContainerDeclared {
                container: job.container.clone(),
            },
        );
    }
    if let Some(field) = kept_field(&job.actions) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreFieldKept { field },
        );
    }
    let new = match apply_fields(&containers_decl(), b"", &job.actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(d) = check_fields(function, &new) {
        return d;
    }
    let kept = old_rec.as_ref().map(retired_record).unwrap_or_default();
    Decision::Planned(Plan::write(vec![Write::Put {
        key: declaration,
        value: compose(&new, &kept),
    }]))
}

/// A new `containers/<name>` declaration on a migrated format 2 drawer: a declaration record born
/// at `_decl/<name>` with its module, parent, and name identity and the mechanical fields from
/// the handed clock reading, written only when absent.
fn decide_new_migrated_declare(job: &StoreDeclare) -> Decision {
    let function = Function::StorePut;
    if let Some(field) = kept_field(&job.actions) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreFieldKept { field },
        );
    }
    let new = match apply_fields(&containers_decl(), b"", &job.actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(d) = check_fields(function, &new) {
        return d;
    }
    let Ok(core) = parse(&new) else {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreDeclarationUnreadable,
        );
    };
    let description = core.value(b"description");
    let minting = core.value(b"minting");
    let fields = core.values(b"fields");
    let new_dr = DeclarationRecord::new(b"store", b"", &job.container, &description, &minting)
        .with_fields(fields)
        .with_mechanical(migrated_decl_birth(&job.now));
    let new_bytes = new_dr.emit();
    let dkey = match declaration_area_key(b"", &job.container) {
        Ok(k) => k,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(e) = DeclarationRecord::parse_at(b"store", &dkey, &new_bytes) {
        return Decision::refused(*grammar(function, e));
    }
    if let Err(e) = migrated_type(function, &new_dr) {
        return Decision::refused(*e);
    }
    Decision::Planned(Plan::write(vec![Write::PutIf {
        key: Key::new(dkey),
        value: new_bytes,
        expect: Expect::Absent,
    }]))
}

/// A migrated `containers/<name>` declaration: a live declaration refuses as already declared;
/// a dropped one is declared anew at its `_decl` key through the record path under the free-name
/// rule: the new record is born at the version after the last trace, the old traces stay, and the
/// dropped declaration record gives way to the new one in the same conditional write.
fn decide_migrated_declare(job: &StoreDeclare, raw: &[u8], data: &Data) -> Decision {
    let function = Function::StorePut;
    let dr = match migrated_parse(function, &job.container, raw) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    if dr.state.as_deref() != Some(b"dropped") {
        return refused(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::StoreContainerDeclared {
                container: job.container.clone(),
            },
        );
    }
    if let Some(field) = kept_field(&job.actions) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreFieldKept { field },
        );
    }
    let new = match apply_fields(&containers_decl(), b"", &job.actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(d) = check_fields(function, &new) {
        return d;
    }
    let Ok(core) = parse(&new) else {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreDeclarationUnreadable,
        );
    };
    let last = match declaration_last_version(function, data, &job.container) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let version = last.saturating_add(1);
    let description = core.value(b"description");
    let minting = core.value(b"minting");
    let fields = core.values(b"fields");
    let new_dr = DeclarationRecord::new(b"store", b"", &job.container, &description, &minting)
        .with_fields(fields)
        .with_mechanical(migrated_decl_birth_at(&job.now, version));
    let new_bytes = new_dr.emit();
    let dkey = match declaration_area_key(b"", &job.container) {
        Ok(k) => k,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(e) = DeclarationRecord::parse_at(b"store", &dkey, &new_bytes) {
        return Decision::refused(*grammar(function, e));
    }
    if let Err(e) = migrated_type(function, &new_dr) {
        return Decision::refused(*e);
    }
    Decision::Planned(Plan::write(vec![Write::PutIf {
        key: Key::new(dkey),
        value: new_bytes,
        expect: Expect::Fingerprint(Fingerprint::new(fingerprint(raw))),
    }]))
}

/// store set `containers/<name>`: change a declaration forward only, its retired ids, owner, and
/// state kept.
pub fn decide_store_change(job: &StoreChange, data: &Data) -> Decision {
    if let Some(raw) = &job.migrated {
        return decide_migrated_change(job, raw);
    }
    let function = Function::StoreSet;
    let declaration = declaration_key(&job.container);
    let rec = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(None) => {
            return refused(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::StoreContainerAbsent {
                    container: job.container.clone(),
                },
            )
        }
        Ok(Some(raw)) => match read_declaration(function, &raw) {
            Ok(rec) => rec,
            Err(r) => return Decision::refused(*r),
        },
    };
    if is_dropped(&rec) {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreWriteContainerDropped {
                container: job.container.clone(),
            },
        );
    }
    let owner = rec.value(b"owner");
    if !owner.is_empty() {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreContainerOwned {
                container: job.container.clone(),
                owner,
                write: StoreOwnedWrite::Change,
            },
        );
    }
    if let Some(field) = kept_field(&job.actions) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreFieldKept { field },
        );
    }
    let core = old_core(&rec);
    let new = match apply_fields(&containers_decl(), &core, &job.actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(d) = check_fields(function, &new) {
        return d;
    }
    Decision::Planned(Plan::write(vec![Write::Put {
        key: declaration,
        value: compose(&new, &system_record(&rec)),
    }]))
}

/// store delete's answer: the record id or the container name the landed plan removed.
pub fn answer_store_delete(job: &StoreDelete, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    if job.migrated.is_some() {
        return Some(Answer::StoreDeleted { id: job.id.clone() });
    }
    let name: &[u8] = if job.container == CONTAINERS {
        &job.id
    } else {
        &job.container
    };
    plan.put(&declaration_key(name))?;
    Some(Answer::StoreDeleted { id: job.id.clone() })
}

/// store put `containers/<name>`'s answer: the declared or changed name.
pub fn answer_store_declare(job: &StoreDeclare, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    if job.migrated.is_none() {
        plan.put(&declaration_key(&job.container))?;
    }
    Some(Answer::StoreWrote {
        container: CONTAINERS.to_vec(),
        id: job.container.clone(),
    })
}

/// store set `containers/<name>`'s answer: the name as today's line prints it.
pub fn answer_store_change(job: &StoreChange, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    if job.migrated.is_none() {
        plan.put(&declaration_key(&job.container))?;
    }
    Some(Answer::StoreWrote {
        container: CONTAINERS.to_vec(),
        id: job.container.clone(),
    })
}

/// A migrated `containers/<name>` declaration changed forward: its description, minting, and
/// field lines updated, its moves, remove rule, carried owner, state, and original kept, its
/// mechanical fields and trace written on the record path.
fn decide_migrated_change(job: &StoreChange, raw: &[u8]) -> Decision {
    let function = Function::StoreSet;
    let dr = match migrated_parse(function, &job.container, raw) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    if dr.state.as_deref() == Some(b"dropped") {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::StoreWriteContainerDropped {
                container: job.container.clone(),
            },
        );
    }
    let owner = dr.owner.clone().unwrap_or_default();
    if !owner.is_empty() {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreContainerOwned {
                container: job.container.clone(),
                owner,
                write: StoreOwnedWrite::Change,
            },
        );
    }
    if let Some(field) = kept_field(&job.actions) {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreFieldKept { field },
        );
    }
    let mut fields = vec![
        Field::line(b"description", vec![dr.description.clone()]),
        Field::line(b"minting", vec![dr.minting.clone()]),
    ];
    for l in &dr.fields {
        fields.push(Field::line(b"fields", vec![l.clone()]));
    }
    let core = Record { fields }.emit(&[]);
    let new = match apply_fields(&containers_decl(), &core, &job.actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    if let Err(d) = check_fields(function, &new) {
        return d;
    }
    let Ok(core_new) = parse(&new) else {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreDeclarationUnreadable,
        );
    };
    let description = core_new.value(b"description");
    let minting = core_new.value(b"minting");
    let field_lines = core_new.values(b"fields");
    let dkey = match declaration_area_key(b"", &job.container) {
        Ok(k) => k,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    let equal = description == dr.description && minting == dr.minting && field_lines == dr.fields;
    if equal {
        return Decision::Planned(Plan::write(vec![Write::PutIf {
            key: Key::new(dkey),
            value: raw.to_vec(),
            expect: Expect::Fingerprint(Fingerprint::new(fingerprint(raw))),
        }]));
    }
    let mut new_dr = dr.clone();
    new_dr.description = description;
    new_dr.minting = minting;
    new_dr.fields = field_lines;
    new_dr.mechanical = migrated_decl_bumped(&dr, &job.now);
    let decl_change = match check_declaration_change(&dr, &new_dr, &job.now, Change::NotSaid, None)
    {
        Ok(c) => c,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    let new_bytes = new_dr.emit();
    if let Err(e) = DeclarationRecord::parse_at(b"store", &dkey, &new_bytes) {
        return Decision::refused(*grammar(function, e));
    }
    if let Err(e) = migrated_type(function, &new_dr) {
        return Decision::refused(*e);
    }
    let mut writes = Vec::new();
    if let Some(c) = decl_change {
        writes.push(Write::PutIf {
            key: Key::new(c.trace_key),
            value: c.trace,
            expect: Expect::Absent,
        });
    }
    writes.push(Write::PutIf {
        key: Key::new(dkey),
        value: new_bytes,
        expect: Expect::Fingerprint(Fingerprint::new(fingerprint(raw))),
    });
    Decision::Planned(Plan::write(writes))
}

/// The private store reader's own: declare a container under its owning extension, or change a
/// live declaration the same extension owns. The same flow today's reader ran under the library
/// lock, its owner and declaration records the store kept, its kept lines the declaration's own.
pub fn decide_store_own(job: &StoreOwn, data: &Data) -> Decision {
    let function = Function::StoreOwn;
    let declaration = declaration_key(&job.container);
    let old = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(v) => v,
    };
    let old_rec = match old {
        None => None,
        Some(raw) => match read_declaration(function, &raw) {
            Ok(rec) => Some(rec),
            Err(r) => return Decision::refused(*r),
        },
    };
    let kept = match &old_rec {
        Some(rec) if !is_dropped(rec) => {
            let held = rec.value(b"owner");
            if held.as_slice() != job.owner.as_slice() {
                return refused(
                    function,
                    ERR_SCHEMA_VIOLATION,
                    RefusalKind::StoreReaderOwned {
                        container: job.container.clone(),
                        owner: held,
                    },
                );
            }
            system_record(rec)
        }
        Some(rec) => {
            let mut kept = retired_record(rec);
            kept.extend_from_slice(&owner_line(&job.owner));
            kept
        }
        None => owner_line(&job.owner),
    };
    Decision::Planned(Plan::write(vec![Write::Put {
        key: declaration,
        value: compose(&job.declaration, &kept),
    }]))
}

/// The private store reader's drop: a live declaration the named owner holds is dropped with
/// every record removed and every id retired; an absent or dropped name is already done.
pub fn decide_store_drop(job: &StoreDrop, data: &Data) -> Decision {
    let function = Function::StoreDrop;
    if job.reason.is_empty() {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordRemovalNoReason,
        );
    }
    let name = job.container.as_slice();
    let declaration = declaration_key(name);
    let rec = match group_first(function, data, &declaration) {
        Err(d) => return d,
        Ok(None) => return Decision::Planned(Plan::write(Vec::new())),
        Ok(Some(raw)) => match read_declaration(function, &raw) {
            Ok(rec) => rec,
            Err(r) => return Decision::refused(*r),
        },
    };
    if is_dropped(&rec) {
        return Decision::Planned(Plan::write(Vec::new()));
    }
    let held = rec.value(b"owner");
    if held.as_slice() != job.owner.as_slice() {
        return refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreReaderNotOwned {
                container: job.container.clone(),
                held,
            },
        );
    }
    let prefix = container_prefix(name);
    let keys = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let head = join(&[name, b"/"]);
    let mut added = Bytes::new();
    for k in &keys {
        let id = k.strip_prefix(&head[..]).unwrap_or(k);
        added.extend_from_slice(&retired_line(id));
    }
    let mut value = retire_into(&rec, &added);
    value.extend_from_slice(DROPPED_STATE);
    let mut writes: Vec<Write> = keys
        .into_iter()
        .map(|k| Write::Delete { key: Key::new(k) })
        .collect();
    writes.push(Write::Put {
        key: declaration,
        value,
    });
    Decision::Planned(Plan::write(writes))
}

/// The private store reader's count: the keys the container's prefix holds, asked as one listing.
pub fn decide_store_count(job: &StoreCount, data: &Data) -> Decision {
    let prefix = container_prefix(&job.container);
    match data.prefix_checked(&prefix) {
        None => Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => {
            unreadable(Function::StoreCount, ReadCall::StoreList, f.clone())
        }
        Some(ListAnswer::Keys(_)) => Decision::Planned(Plan::read()),
    }
}

/// The private store reader's own answer: the name the landed plan wrote, no line today.
pub fn answer_store_own(job: &StoreOwn, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    plan.put(&declaration_key(&job.container))?;
    Some(Answer::StoreWrote {
        container: CONTAINERS.to_vec(),
        id: job.container.clone(),
    })
}

/// The private store reader's drop answer: the name it dropped, or the absent/dropped name the
/// empty plan left as already done.
pub fn answer_store_drop(job: &StoreDrop, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    Some(Answer::StoreWrote {
        container: CONTAINERS.to_vec(),
        id: job.container.clone(),
    })
}

/// The private store reader's count answer: the listed prefix's key count.
pub fn answer_store_count(
    job: &StoreCount,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let prefix = container_prefix(&job.container);
    match data.prefix_checked(&prefix) {
        Some(ListAnswer::Keys(keys)) => Some(Answer::StoreCounted { count: keys.len() }),
        _ => None,
    }
}
