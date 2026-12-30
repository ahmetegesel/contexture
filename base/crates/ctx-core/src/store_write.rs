//! The store's write verbs decided from the data handed in: put and set. The declaration the loop
//! answered and the container's keys are read here with the store grammar, a generated id is drawn
//! from the day, the seed, who is calling, and the counter the app reserved, the write forms apply
//! to the old record, the ref lines compose before the first undeclared field, and the plan is one
//! Put. Nothing here reads a file, the clock, the environment, a stream, or the process, and
//! nothing starts a program; every refusal is a kind with its values, and the one renderer makes
//! today's sentence.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Expect, Fingerprint, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_WRITE,
};
use crate::job::{StorePut, StoreSet};
use crate::record_write::mechanical::{self, Change};
use crate::record_write::trace::{build_trace, fingerprint, trace_key, TraceSpec};
use crate::store_decl::{migrated_parse, migrated_removed_key, migrated_type};
use crate::store_text::{
    apply as apply_fields, parse, utf8_ok, Action, Decl, Field, Record, StoreTextError,
    StoreTextKind, ERR_SCHEMA_VIOLATION,
};
use crate::text::{escape, q_join};

use crate::store::join;

const CONTAINERS: &[u8] = b"containers";

fn refused(function: Function, code: Code, kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(function, code, kind))
}

fn unreadable(function: Function, call: ReadCall, failed: ReadFailed) -> Decision {
    Decision::refused(Refusal::unreadable(function, call, failed))
}

/// A write helper's refusal, boxed so the helper's `Result` stays small on the stack; the decide
/// boundary unboxes it into the decision's own box.
type Stopped = Box<Refusal>;

/// One store grammar failure as the verb's refusal: the error's own code chooses the exit class
/// and its kind and line make today's sentence.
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

fn grammar_kind(function: Function, kind: StoreTextKind) -> Stopped {
    Box::new(Refusal::new(
        function,
        ERR_INVALID_ARGUMENT,
        RefusalKind::StoreGrammar { kind, line: 0 },
    ))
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

/// The declaration's state as a write sees it: absent and dropped carry the put hint, live goes
/// on. The stored record's grammar is read before its state, as the app's declaration load did.
fn live_declaration(
    function: Function,
    container: &[u8],
    declaration: &[u8],
) -> Result<Record, Decision> {
    let rec = match parse(declaration) {
        Ok(r) => r,
        Err(e) => return Err(Decision::refused(*grammar(function, e))),
    };
    if rec.value(b"state") == b"dropped" {
        return Err(refused(
            function,
            ERR_SCHEMA_VIOLATION,
            RefusalKind::StoreWriteContainerDropped {
                container: container.to_vec(),
            },
        ));
    }
    Ok(rec)
}

fn declaration_absent(function: Function, container: &[u8]) -> Decision {
    refused(
        function,
        ERR_SCHEMA_VIOLATION,
        RefusalKind::StoreWriteContainerAbsent {
            container: container.to_vec(),
        },
    )
}

/// A generated id: the day the command was handed then five lowercase letters or digits, drawn
/// until no record holds it and the declaration never retired it.
fn mint(job: &StorePut, keys: &[Bytes], retired_ids: &[Bytes]) -> Result<Bytes, Stopped> {
    let mut held: Vec<Bytes> = Vec::new();
    for k in keys {
        held.push(lower(tail(&job.container, k)));
    }
    for n in 0..50 {
        let id = compose_id(&job.date, job.seed, job.who, job.counter + n);
        let want = lower(&id);
        if !held.iter().any(|h| h == &want) && !retired_ids.iter().any(|r| lower(r) == want) {
            return Ok(id);
        }
    }
    Err(Box::new(Refusal::new(
        Function::StorePut,
        ERR_STORAGE_WRITE,
        RefusalKind::StoreNoFreeId {
            container: job.container.clone(),
        },
    )))
}

/// A given id's freedom: a case twin refuses as existing, then a retired id refuses.
fn id_free(
    function: Function,
    container: &[u8],
    keys: &[Bytes],
    retired_ids: &[Bytes],
    id: &[u8],
) -> Option<Refusal> {
    let want = lower(id);
    for k in keys {
        let held = tail(container, k);
        if lower(held) == want {
            if held == id {
                return Some(Refusal::new(
                    function,
                    ERR_ENTITY_EXISTS,
                    RefusalKind::StoreRecordExists {
                        container: container.to_vec(),
                        id: id.to_vec(),
                    },
                ));
            }
            return Some(Refusal::new(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::StoreRecordExistsAs {
                    container: container.to_vec(),
                    id: id.to_vec(),
                    twin: held.to_vec(),
                },
            ));
        }
    }
    if retired_ids.iter().any(|r| lower(r) == want) {
        return Some(Refusal::new(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::StoreIdRetired {
                container: container.to_vec(),
                id: id.to_vec(),
            },
        ));
    }
    None
}

fn tail<'a>(container: &[u8], key: &'a [u8]) -> &'a [u8] {
    key.strip_prefix(&q_join(&[container, b"/"])[..])
        .unwrap_or(key)
}

/// Whether the declaration retired this id, whatever its case.
fn retired_in(rec: &Record, id: &[u8]) -> bool {
    let want = lower(id);
    rec.values(b"retired").iter().any(|v| lower(v) == want)
}

fn lower(v: &[u8]) -> Bytes {
    v.iter().map(u8::to_ascii_lowercase).collect()
}

/// The write forms split into the ref actions and the rest, as today's split did.
fn split(actions: &[Action]) -> (Vec<Action>, Vec<Action>) {
    actions.iter().cloned().partition(|a| a.field() != b"ref")
}

/// The ref actions applied to the old items, each added ref checked by the full address shape, the
/// lines composed in the store's escape. The ref list is one of the store's built-in fields, so
/// its malformed forms keep the grammar's sentences.
fn apply_refs(function: Function, actions: &[Action], old: &[Bytes]) -> Result<Bytes, Stopped> {
    let mut items = old.to_vec();
    let field = || b"ref".to_vec();
    for a in actions {
        match a {
            Action::Set(_, _) => {
                return Err(grammar_kind(
                    function,
                    StoreTextKind::FieldListSetRefused { field: field() },
                ))
            }
            Action::Block(_, _) => {
                return Err(grammar_kind(
                    function,
                    StoreTextKind::FieldLineExpectedBlock { field: field() },
                ))
            }
            Action::Unset(_) => items.clear(),
            Action::Add(_, v) | Action::Remove(_, v) => {
                if v.is_empty() {
                    return Err(grammar_kind(
                        function,
                        StoreTextKind::FieldEmptyValue { field: field() },
                    ));
                }
                if !utf8_ok(v) {
                    return Err(grammar_kind(
                        function,
                        StoreTextKind::FieldValueNotUtf8 { field: field() },
                    ));
                }
                if matches!(a, Action::Add(_, _)) {
                    if !crate::contract::ref_shape_ok(v) {
                        return Err(Box::new(Refusal::new(
                            function,
                            ERR_INVALID_ARGUMENT,
                            RefusalKind::RefBrokenShape {
                                reference: v.clone(),
                            },
                        )));
                    }
                    if items.iter().any(|x| x == v) {
                        return Err(grammar_kind(
                            function,
                            StoreTextKind::FieldAlreadyHolds {
                                field: field(),
                                value: v.clone(),
                            },
                        ));
                    }
                    items.push(v.clone());
                } else {
                    if v.contains(&b'\n') || !items.iter().any(|x| x == v) {
                        return Err(Box::new(Refusal::new(
                            function,
                            ERR_INVALID_ARGUMENT,
                            RefusalKind::StoreRefLacks { item: v.clone() },
                        )));
                    }
                    items.retain(|x| x != v);
                }
            }
        }
    }
    let mut lines = Bytes::new();
    for v in &items {
        lines.extend_from_slice(&q_join(&[b"ref: \"", &escape(v), b"\"\n"]));
    }
    Ok(lines)
}

/// A stored record the grammar cannot read, at a set: the private doorway refused the write with
/// the record's own line, as it always did; the store set read the bytes as an empty record and
/// wrote over them, as its app always did. One copy of the write, the policy handed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MalformedOld {
    Refuse,
    Empty,
}

/// The record with its ref lines placed after the declared fields, before any other field.
fn compose(core: &[u8], ref_lines: &[u8], decl: &Decl) -> Bytes {
    let Ok(rec) = parse(core) else {
        return core.to_vec();
    };
    let names = decl.names();
    let mut out = Bytes::new();
    let mut done = false;
    for f in &rec.fields {
        if !done && !names.iter().any(|n| n == &f.name) {
            out.extend_from_slice(ref_lines);
            done = true;
        }
        let one = Record {
            fields: vec![f.clone()],
        };
        out.extend_from_slice(&one.emit(&[]));
    }
    if !done {
        out.extend_from_slice(ref_lines);
    }
    out
}

/// The declaration's field lines as the typed declaration the write forms check against.
pub(crate) fn decl_of(function: Function, field_lines: &[Bytes]) -> Result<Decl, Stopped> {
    Decl::parse(field_lines).map_err(|e| grammar(function, e))
}

/// store put: the declaration's state, the minting's words, the given id's shape and freedom, the
/// field forms, the ref lines, and the one record put. A generated id is drawn from the handed
/// day, seed, who, and counter, never from the caller.
pub fn decide_store_put(job: &StorePut, data: &Data) -> Decision {
    if let Some(raw) = &job.migrated {
        return decide_migrated_put(job, raw, data);
    }
    let function = Function::StorePut;
    let declaration = declaration_key(&job.container);
    let rec = match data.group(std::slice::from_ref(&declaration)) {
        None => {
            return Decision::Lacked(Lacked::Group {
                keys: vec![declaration],
            })
        }
        Some(GroupAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => {
            let Some(raw) = values.first().and_then(|v| v.clone()) else {
                return declaration_absent(function, &job.container);
            };
            match live_declaration(function, &job.container, &raw) {
                Ok(r) => r,
                Err(d) => return d,
            }
        }
    };
    let generated = rec.value(b"minting") == b"generated";
    if generated {
        if !job.id.is_empty() {
            return refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGeneratedTakesNoId {
                    container: job.container.clone(),
                },
            );
        }
    } else {
        if job.id.is_empty() {
            return refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGivenTakesId {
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
    }
    let prefix = container_prefix(&job.container);
    let keys = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let retired_ids = rec.values(b"retired");
    let id = if generated {
        match mint(job, &keys, &retired_ids) {
            Ok(id) => id,
            Err(r) => return Decision::refused(*r),
        }
    } else {
        if let Some(r) = id_free(function, &job.container, &keys, &retired_ids, &job.id) {
            return Decision::refused(r);
        }
        job.id.clone()
    };
    let decl = match decl_of(function, &rec.values(b"fields")) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    match put_record(function, &decl, job.actions.as_slice(), &job.date) {
        Ok(value) => Decision::Planned(Plan::write(vec![Write::Put {
            key: record_key(&job.container, &id),
            value,
        }])),
        Err(r) => Decision::refused(*r),
    }
}

/// The retired ids a migrated container's fixed removal records name, read from the reserved
/// `_trace/<container>/` listing.
fn migrated_retired_ids(
    function: Function,
    container: &[u8],
    data: &Data,
) -> Result<Vec<Bytes>, Decision> {
    let prefix = Key::new(join(&[b"_trace/", container, b"/"]));
    match data.prefix_checked(&prefix) {
        None => Err(Decision::Lacked(Lacked::PrefixChecked { prefix })),
        Some(ListAnswer::Failed(f)) => Err(unreadable(function, ReadCall::StoreList, f.clone())),
        Some(ListAnswer::Keys(keys)) => {
            let head = q_join(&[b"_trace/", container, b"/"]);
            let mut out = Vec::new();
            for k in keys {
                if let Some(rest) = k.strip_prefix(&head[..]) {
                    if let Some(id) = rest.strip_suffix(b"/removed") {
                        if !id.is_empty() && !id.contains(&b'/') {
                            out.push(id.to_vec());
                        }
                    }
                }
            }
            Ok(out)
        }
    }
}

/// A migrated `_decl/<container>` declaration's record put: the old field and ref rules, the id
/// checks against the migrated keys and fixed removal records, and a record born with the
/// mechanical fields at the handed clock reading.
fn decide_migrated_put(job: &StorePut, raw: &[u8], data: &Data) -> Decision {
    let function = Function::StorePut;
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
    let generated = dr.minting == b"generated";
    if generated {
        if !job.id.is_empty() {
            return refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGeneratedTakesNoId {
                    container: job.container.clone(),
                },
            );
        }
    } else {
        if job.id.is_empty() {
            return refused(
                function,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGivenTakesId {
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
    }
    let prefix = container_prefix(&job.container);
    let keys = match data.prefix_checked(&prefix) {
        None => return Decision::Lacked(Lacked::PrefixChecked { prefix }),
        Some(ListAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreList, f.clone()),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
    };
    let retired_ids = match migrated_retired_ids(function, &job.container, data) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let id = if generated {
        match mint(job, &keys, &retired_ids) {
            Ok(id) => id,
            Err(r) => return Decision::refused(*r),
        }
    } else {
        if let Some(r) = id_free(function, &job.container, &keys, &retired_ids, &job.id) {
            return Decision::refused(r);
        }
        job.id.clone()
    };
    let base = match put_record(function, &decl, job.actions.as_slice(), &job.date) {
        Ok(v) => v,
        Err(r) => return Decision::refused(*r),
    };
    let mut parsed = match parse(&base) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    mechanical::fill_birth(&mut parsed, &job.now);
    let bytes = mechanical::emit(&parsed, &decl.names());
    Decision::Planned(Plan::write(vec![Write::PutIf {
        key: record_key(&job.container, &id),
        value: bytes,
        expect: Expect::Absent,
    }]))
}

/// The field forms and the ref lines applied to a new record, its stored text composed.
pub fn put_record(
    function: Function,
    decl: &Decl,
    actions: &[Action],
    date: &[u8],
) -> Result<Bytes, Stopped> {
    let (field_actions, ref_actions) = split(actions);
    let new = apply_fields(decl, b"", &field_actions, date).map_err(|e| grammar(function, e))?;
    let ref_lines = apply_refs(function, &ref_actions, &[])?;
    Ok(compose(&new, &ref_lines, decl))
}

/// store set: the declaration's state, the id's shape, the record's presence and retirement, the
/// field forms against the old core, the ref lines against the old items, and the one record put.
pub fn decide_store_set(job: &StoreSet, data: &Data) -> Decision {
    if let Some(raw) = &job.migrated {
        return decide_migrated_set(job, raw, data);
    }
    let function = Function::StoreSet;
    let declaration = declaration_key(&job.container);
    let rec = match data.group(std::slice::from_ref(&declaration)) {
        None => {
            return Decision::Lacked(Lacked::Group {
                keys: vec![declaration],
            })
        }
        Some(GroupAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => {
            let Some(raw) = values.first().and_then(|v| v.clone()) else {
                return declaration_absent(function, &job.container);
            };
            match live_declaration(function, &job.container, &raw) {
                Ok(r) => r,
                Err(d) => return d,
            }
        }
    };
    if !crate::contract::ident_valid(&job.id) {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::StoreMalformedId { id: job.id.clone() },
        );
    }
    let key = record_key(&job.container, &job.id);
    let old = match data.group(std::slice::from_ref(&key)) {
        None => return Decision::Lacked(Lacked::Group { keys: vec![key] }),
        Some(GroupAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => match values.first().and_then(|v| v.clone()) {
            Some(v) => v,
            None => {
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
        },
    };
    let decl = match decl_of(function, &rec.values(b"fields")) {
        Ok(d) => d,
        Err(r) => return Decision::refused(*r),
    };
    match set_record(
        function,
        &decl,
        &old,
        MalformedOld::Empty,
        &job.actions,
        &job.date,
    ) {
        Ok(value) => Decision::Planned(Plan::write(vec![Write::Put { key, value }])),
        Err(r) => Decision::refused(*r),
    }
}

/// A migrated `_decl/<container>` declaration's record set: the old field and ref rules over the
/// stored record's declared fields, a changed record with its mechanical fields and one trace in
/// one conditional batch, and an equal write leaving the stored bytes untouched.
fn decide_migrated_set(job: &StoreSet, raw: &[u8], data: &Data) -> Decision {
    let function = Function::StoreSet;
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
    let old_bytes = match data.group(std::slice::from_ref(&key)) {
        None => return Decision::Lacked(Lacked::Group { keys: vec![key] }),
        Some(GroupAnswer::Failed(f)) => return unreadable(function, ReadCall::StoreGet, f.clone()),
        Some(GroupAnswer::Keys(values)) => match values.first().and_then(|v| v.clone()) {
            Some(v) => v,
            None => {
                let rk = migrated_removed_key(&job.container, &job.id);
                match data.group(std::slice::from_ref(&rk)) {
                    None => return Decision::Lacked(Lacked::Group { keys: vec![rk] }),
                    Some(GroupAnswer::Failed(f)) => {
                        return unreadable(function, ReadCall::StoreGet, f.clone());
                    }
                    Some(GroupAnswer::Keys(values)) => {
                        if values.first().and_then(|v| v.as_ref()).is_some() {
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
            }
        },
    };
    let old_rec = parse(&old_bytes).unwrap_or_default();
    let old_refs = old_rec.values(b"ref");
    let old_core = Record {
        fields: old_rec
            .fields
            .iter()
            .filter(|f| f.name != b"ref" && !mechanical::is_mechanical(&f.name))
            .cloned()
            .collect::<Vec<Field>>(),
    }
    .emit(&[]);
    let (field_actions, ref_actions) = split(&job.actions);
    let new = match apply_fields(&decl, &old_core, &field_actions, &job.date) {
        Ok(v) => v,
        Err(e) => return Decision::refused(*grammar(function, e)),
    };
    let ref_lines = match apply_refs(function, &ref_actions, &old_refs) {
        Ok(v) => v,
        Err(r) => return Decision::refused(*r),
    };
    let composed = compose(&new, &ref_lines, &decl);
    let new_rec = parse(&composed).unwrap_or_default();
    match mechanical::changed(&old_rec, &new_rec, None, &job.now) {
        None => Decision::Planned(Plan::write(vec![Write::PutIf {
            key,
            value: old_bytes.clone(),
            expect: Expect::Fingerprint(Fingerprint::new(fingerprint(&old_bytes))),
        }])),
        Some(filled) => {
            let value = mechanical::emit(&filled, &decl.names());
            let old_ver = mechanical::version_of(&old_rec);
            let record_name = join(&[&job.container, b"/", &job.id]);
            let tkey = trace_key(&record_name, old_ver);
            let caller = job.caller.line();
            let trace_bytes = build_trace(&TraceSpec {
                module: b"store",
                record_name: &record_name,
                version: old_ver,
                at: &job.now,
                change: Change::NotSaid,
                why: None,
                part: None,
                caller: caller.as_deref(),
                unit: None,
                scope: None,
                old_bytes: &old_bytes,
            });
            Decision::Planned(Plan::write(vec![
                Write::PutIf {
                    key,
                    value,
                    expect: Expect::Fingerprint(Fingerprint::new(fingerprint(&old_bytes))),
                },
                Write::PutIf {
                    key: Key::new(tkey),
                    value: trace_bytes,
                    expect: Expect::Absent,
                },
            ]))
        }
    }
}

/// The old record's core, its ref items held apart, the field forms applied, the ref lines
/// composed. A stored record the grammar cannot read takes the caller's policy: refused with the
/// record's own line, or read as empty, as the two apps each did.
pub fn set_record(
    function: Function,
    decl: &Decl,
    old: &[u8],
    unknown: MalformedOld,
    actions: &[Action],
    date: &[u8],
) -> Result<Bytes, Stopped> {
    let parsed = match parse(old) {
        Ok(r) => Some(r),
        Err(e) => match unknown {
            MalformedOld::Refuse => return Err(grammar(function, e)),
            MalformedOld::Empty => None,
        },
    };
    let old_refs = parsed
        .as_ref()
        .map(|r| r.values(b"ref"))
        .unwrap_or_default();
    let old_core = parsed
        .map(|r| {
            let core: Vec<Field> = r.fields.into_iter().filter(|f| f.name != b"ref").collect();
            Record { fields: core }.emit(&[])
        })
        .unwrap_or_default();
    let (field_actions, ref_actions) = split(actions);
    let new =
        apply_fields(decl, &old_core, &field_actions, date).map_err(|e| grammar(function, e))?;
    let ref_lines = apply_refs(function, &ref_actions, &old_refs)?;
    Ok(compose(&new, &ref_lines, decl))
}

/// The id the landed plan's one record write carries, read from the plan's own key.
fn written_id(container: &[u8], plan: &Plan) -> Option<Bytes> {
    for w in &plan.writes {
        let key = match w {
            Write::Put { key, .. } | Write::PutIf { key, .. } => key,
            _ => continue,
        };
        let prefix = q_join(&[container, b"/"]);
        if let Some(id) = key.as_bytes().strip_prefix(&prefix[..]) {
            return Some(id.to_vec());
        }
    }
    None
}

/// store put's answer: the id the plan wrote.
pub fn answer_store_put(job: &StorePut, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    Some(Answer::StoreWrote {
        container: job.container.clone(),
        id: written_id(&job.container, plan)?,
    })
}

/// store set's answer: the id the plan wrote, today's printed line.
pub fn answer_store_set(job: &StoreSet, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    Some(Answer::StoreWrote {
        container: job.container.clone(),
        id: written_id(&job.container, plan)?,
    })
}

/// A generated id: the day the command was handed, a hyphen, and the five characters the command's
/// seed, who is calling, and the minting's counter mix to. Pure: the mint hands the counter in.
pub fn compose_id(date: &[u8], seed: u64, who: u32, counter: u64) -> Bytes {
    q_join(&[date, b"-", &rand_five(seed, who, counter)])
}

/// The id's five random characters: the command's seed, who is calling, and the counter the
/// minting passes, mixed as the clock, the process id, and the counter were.
fn rand_five(seed: u64, who: u32, counter: u64) -> Bytes {
    const C: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bits = seed ^ (who as u64).rotate_left(17) ^ counter.rotate_left(33);
    let mut o = Bytes::with_capacity(5);
    for _ in 0..5 {
        o.push(C[(bits % 36) as usize]);
        bits /= 36;
        if bits == 0 {
            bits = seed.rotate_left(7) | 1;
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::compose_id;

    #[test]
    fn the_id_is_the_day_then_five_lowercase_characters_and_one_answer_twice() {
        let id = compose_id(b"1999-12-31", 1_796_889_668_621_048_500, 4321, 7);
        assert_eq!(
            id,
            compose_id(b"1999-12-31", 1_796_889_668_621_048_500, 4321, 7)
        );
        let text = String::from_utf8(id).unwrap();
        let tail = text.strip_prefix("1999-12-31-").unwrap();
        assert_eq!(tail.len(), 5);
        assert!(
            tail.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "{tail}"
        );
        // the counter is a source: the next draw differs, which is why one answer twice is read here
        assert_ne!(
            compose_id(b"1999-12-31", 1_796_889_668_621_048_500, 4321, 8),
            compose_id(b"1999-12-31", 1_796_889_668_621_048_500, 4321, 7)
        );
    }
}
