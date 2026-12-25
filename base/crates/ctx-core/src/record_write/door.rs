//! The private door's record-write decision: parse the whole request, read every declaration, old
//! record, and fixed removal record the request names, check each item against its declaration
//! through the shared write plan, and return one aggregated batch of conditional actions (all or
//! nothing, in request order, one clock reading) with each item's answer. A removal uses the
//! shared removal plan; a request with one refusal returns no plan at all. Pure: no file, clock,
//! environment, or process.

use crate::contract::{
    Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Plan, ReadCall, Refusal,
    RefusalKind, Write, ERR_STORAGE_READ,
};
use crate::record_write::declaration::{declaration_key, DeclarationRecord};
use crate::record_write::mechanical::{is_mechanical, REF};
use crate::record_write::plan::{
    plan_record, plan_remove, removed_answer, Proposal, RecordAnswer, RecordPlan, RecordRemove,
    RecordWrite, RemovedAnswer,
};
use crate::record_write::wire::{parse_request, ItemKind, RecordItem, RecordRequest};
use crate::store_text::{
    parse, Action, Decl, Record, Shape, StoreTextError, StoreTextKind, ERR_SCHEMA_VIOLATION,
};
use crate::wire::STORE_GET_MALFORMED_READ_ANSWER;

/// One record-write doorway request: the caller's module namespace, the whole wire on standard
/// input, the clock's one reading for the request, and the day the date default fills from.
#[derive(Clone, Copy, Debug)]
pub struct RecordDoor<'a> {
    pub module: &'a [u8],
    pub wire: &'a [u8],
    pub now: &'a [u8],
    pub date: &'a [u8],
}

/// What one planned request carries: the aggregated conditional actions in landing order and each
/// item's answer in request order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorPlan {
    pub actions: Vec<Write>,
    pub answers: Vec<RecordAnswer>,
}

enum Stop {
    Refused(Box<Refusal>),
    Lacked(Lacked),
}

fn store_refusal(e: StoreTextError) -> Refusal {
    Refusal::new(
        Function::RecordWrite,
        e.code,
        RefusalKind::StoreGrammar {
            kind: e.kind,
            line: e.line,
        },
    )
}

fn container_decl_key(container: &[u8]) -> Result<Vec<u8>, StoreTextError> {
    match container.iter().rposition(|&c| c == b'/') {
        Some(pos) => {
            let parent = container.get(..pos).unwrap_or_default();
            let name = container.get(pos + 1..).unwrap_or_default();
            declaration_key(parent, name)
        }
        None => declaration_key(b"", container),
    }
}

struct Reads {
    keys: Vec<Key>,
    values: Vec<Option<Bytes>>,
}

impl Reads {
    fn get(&self, key: &[u8]) -> Option<&[u8]> {
        let want = Key::new(key.to_vec());
        let pos = self.keys.iter().position(|k| k == &want)?;
        self.values.get(pos).and_then(|v| v.as_deref())
    }
}

fn answer_reads(data: &Data, keys: Vec<Key>) -> Result<Reads, Stop> {
    match data.group(&keys) {
        None => Err(Stop::Lacked(Lacked::Group { keys })),
        Some(GroupAnswer::Failed(f)) => Err(Stop::Refused(Box::new(Refusal::unreadable(
            Function::RecordWrite,
            ReadCall::Get,
            f.clone(),
        )))),
        Some(GroupAnswer::Keys(values)) => {
            if values.len() != keys.len() {
                return Err(Stop::Refused(Box::new(Refusal::new(
                    Function::RecordWrite,
                    ERR_STORAGE_READ,
                    RefusalKind::ReadFailed {
                        call: ReadCall::Get,
                        code: 2,
                        line: STORE_GET_MALFORMED_READ_ANSWER.to_vec(),
                    },
                ))));
            }
            Ok(Reads {
                keys,
                values: values.clone(),
            })
        }
    }
}

fn push_key(keys: &mut Vec<Key>, key: Vec<u8>) {
    let key = Key::new(key);
    if !keys.contains(&key) {
        keys.push(key);
    }
}

/// The actions a whole record write lands over the old record: a line or block field replaces
/// the old value, a list field replaces its whole item list (remove every old item, add every new
/// one), and every old declared field the new record leaves out is unset. A supplied mechanical
/// field passes through so the shared plan refuses it.
fn whole_record_actions(rec: &Record, old: Option<&Record>, decl: &Decl) -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    let ref_declared = decl.declares_ref();
    for f in &rec.fields {
        if f.name == REF && !ref_declared {
            continue;
        }
        let name = f.name.clone();
        match f.shape {
            Shape::Block => out.push(Action::Block(name, f.body.clone())),
            Shape::Line => {
                let list = decl.field(&name).is_some_and(|fd| fd.list);
                if name == REF && ref_declared && !list {
                    // The declaration declares `ref` as its own line field: only the first
                    // `ref` value is the declared field, later values are built-in ref lines.
                    if let Some(v) = f.values.first() {
                        out.push(Action::Set(name.clone(), v.clone()));
                    }
                } else if is_mechanical(&name) {
                    if let Some(v) = f.values.first() {
                        out.push(Action::Set(name.clone(), v.clone()));
                    }
                    for v in f.values.iter().skip(1) {
                        out.push(Action::Add(name.clone(), v.clone()));
                    }
                } else if list {
                    let old_vals = old
                        .and_then(|r| r.field(&name))
                        .map(|of| of.values.clone())
                        .unwrap_or_default();
                    if old_vals != f.values {
                        for v in old_vals {
                            out.push(Action::Remove(name.clone(), v));
                        }
                        for v in &f.values {
                            out.push(Action::Add(name.clone(), v.clone()));
                        }
                    }
                } else {
                    if let Some(v) = f.values.first() {
                        out.push(Action::Set(name.clone(), v.clone()));
                    }
                    for v in f.values.iter().skip(1) {
                        out.push(Action::Add(name.clone(), v.clone()));
                    }
                }
            }
        }
    }
    if let Some(old_rec) = old {
        for of in &old_rec.fields {
            if (of.name == REF && !ref_declared) || is_mechanical(&of.name) {
                continue;
            }
            if rec.field(&of.name).is_none() {
                out.push(Action::Unset(of.name.clone()));
            }
        }
    }
    out
}

/// The trace's unit and scope for one item: the item's explicit headers when given, else the
/// unit module's own context (its unit is the first record-name segment and a scope record names
/// itself), and none for a module whose records carry no unit context.
fn context(module: &[u8], address: &[u8], item: &RecordItem) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let unit = item.unit.clone().or_else(|| {
        if module == b"unit" {
            address
                .split(|&c| c == b'/')
                .next()
                .filter(|s| !s.is_empty())
                .map(<[u8]>::to_vec)
        } else {
            None
        }
    });
    let scope = item.scope.clone().or_else(|| {
        if module == b"unit" {
            let mut segs = address.split(|&c| c == b'/');
            let _unit = segs.next();
            if segs.next() == Some(b"scope".as_slice()) {
                Some(address.to_vec())
            } else {
                None
            }
        } else {
            None
        }
    });
    (unit, scope)
}

fn take_outcome(
    outcome: crate::record_write::plan::Outcome,
    actions: &mut Vec<Write>,
    answers: &mut Vec<RecordAnswer>,
) -> Result<(), Stop> {
    match outcome {
        crate::record_write::plan::Outcome::Planned(RecordPlan {
            actions: item_actions,
            answer,
        }) => {
            actions.extend(item_actions);
            answers.push(answer);
            Ok(())
        }
        crate::record_write::plan::Outcome::Refused(r) => Err(Stop::Refused(r)),
        crate::record_write::plan::Outcome::Lacked(l) => Err(Stop::Lacked(l)),
    }
}

fn plan_for_item(
    door: &RecordDoor<'_>,
    item: &RecordItem,
    decl: &Decl,
    old: Option<&[u8]>,
    removal: Option<&[u8]>,
    data: &Data,
) -> Result<crate::record_write::plan::Outcome, Stop> {
    let (unit, scope) = context(door.module, &item.address, item);
    match item.kind {
        ItemKind::Record => {
            let old_rec = match old {
                Some(bytes) => {
                    Some(parse(bytes).map_err(|e| Stop::Refused(Box::new(store_refusal(e))))?)
                }
                None => None,
            };
            let actions = whole_record_actions(&item.fields, old_rec.as_ref(), decl);
            let start = decl.declared_ref_count();
            let refs = item
                .fields
                .field(REF)
                .map(|f| f.values.iter().skip(start).cloned().collect())
                .unwrap_or_default();
            let proposal = Proposal::Fields {
                actions: &actions,
                refs,
            };
            let ref_fields = decl.reference_fields();
            let w = RecordWrite {
                module: door.module,
                record_name: &item.address,
                decl,
                ref_fields: &ref_fields,
                old,
                removal,
                proposal,
                how: item.how,
                why: item.why.as_deref(),
                part: item.part.as_deref(),
                caller: None,
                unit: unit.as_deref(),
                scope: scope.as_deref(),
                now: door.now,
                today: door.date,
                condition: item.condition,
            };
            Ok(plan_record(data, &w))
        }
        ItemKind::Remove => {
            let w = RecordRemove {
                module: door.module,
                record_name: &item.address,
                decl,
                old,
                reason: &item.reason,
                unit: unit.as_deref(),
                scope: scope.as_deref(),
                now: door.now,
                condition: item.condition,
            };
            Ok(plan_remove(&w))
        }
    }
}

fn plan_door(door: &RecordDoor<'_>, data: &Data) -> Result<DoorPlan, Stop> {
    let request: RecordRequest = parse_request(door.wire).map_err(Stop::Refused)?;
    let mut decl_keys: Vec<Vec<u8>> = Vec::with_capacity(request.items.len());
    let mut reads_keys: Vec<Key> = Vec::new();
    for item in &request.items {
        let dk = container_decl_key(&item.container)
            .map_err(|e| Stop::Refused(Box::new(store_refusal(e))))?;
        decl_keys.push(dk.clone());
        push_key(&mut reads_keys, dk);
        push_key(&mut reads_keys, item.address.clone());
        if item.kind == ItemKind::Record {
            push_key(
                &mut reads_keys,
                crate::record_write::plan::removal_read_key(&item.address),
            );
        }
    }
    let reads = answer_reads(data, reads_keys)?;
    let mut actions: Vec<Write> = Vec::new();
    let mut answers: Vec<RecordAnswer> = Vec::new();
    for (item, dk) in request.items.iter().zip(&decl_keys) {
        let Some(decl_bytes) = reads.get(dk) else {
            return Err(Stop::Refused(Box::new(store_refusal(StoreTextError::new(
                ERR_SCHEMA_VIOLATION,
                StoreTextKind::ContainerNotDeclared {
                    container: item.container.clone(),
                },
            )))));
        };
        let record = DeclarationRecord::parse_at(door.module, dk, decl_bytes)
            .map_err(|e| Stop::Refused(Box::new(store_refusal(e))))?;
        let decl = record
            .decl()
            .map_err(|e| Stop::Refused(Box::new(store_refusal(e))))?;
        let old = reads.get(&item.address);
        let removal = if item.kind == ItemKind::Record {
            reads.get(&crate::record_write::plan::removal_read_key(&item.address))
        } else {
            None
        };
        let outcome = plan_for_item(door, item, &decl, old, removal, data)?;
        take_outcome(outcome, &mut actions, &mut answers)?;
    }
    Ok(DoorPlan { actions, answers })
}

/// Decide one whole record-write request over the data answered so far: a plan of the
/// aggregated conditional actions and item answers, a lack of a group read or a reference
/// address, or the first refusal (one refusal lands none of the list).
pub fn decide_door(door: &RecordDoor<'_>, data: &Data) -> Decision {
    match plan_door(door, data) {
        Ok(plan) => Decision::Planned(Plan::write(plan.actions)),
        Err(Stop::Refused(r)) => Decision::Refused(r),
        Err(Stop::Lacked(l)) => Decision::Lacked(l),
    }
}

/// One byte in a JSON string: quote, backslash, control characters escaped, every other byte
/// unchanged (record names and traces are already line-safe tokens).
fn json_string(v: &[u8]) -> Bytes {
    let mut out = Vec::with_capacity(v.len() + 2);
    out.push(b'"');
    for &c in v {
        match c {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            c if c < 0x20 => {
                out.extend_from_slice(format!("\\u{c:04x}").as_bytes());
            }
            c => out.push(c),
        }
    }
    out.push(b'"');
    out
}

/// The answer lines one JSON object per item in request order: `key`, `state`, `version`,
/// `fingerprint`, and `trace`, each line ending in a newline.
pub fn answer_lines(answers: &[RecordAnswer]) -> Bytes {
    let mut out = Vec::new();
    for a in answers {
        out.extend_from_slice(b"{\"key\":");
        out.extend_from_slice(&json_string(&a.key));
        out.extend_from_slice(b",\"state\":\"");
        out.extend_from_slice(a.state.as_bytes());
        out.extend_from_slice(b"\",\"version\":");
        out.extend_from_slice(a.version.to_string().as_bytes());
        out.extend_from_slice(b",\"fingerprint\":\"");
        out.extend_from_slice(&a.fingerprint);
        out.extend_from_slice(b"\",\"trace\":");
        out.extend_from_slice(&json_string(&a.trace));
        out.extend_from_slice(b"}\n");
    }
    out
}

/// The answer after the landing when it landed whole and matches the request's own plan, else
/// none: the request's answer lines in request order.
pub fn answer_door(
    door: &RecordDoor<'_>,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Bytes> {
    if !landing.landed() {
        return None;
    }
    let planned = plan_door(door, data).ok()?;
    if planned.actions != plan.writes {
        return None;
    }
    Some(answer_lines(&planned.answers))
}

/// The removed address's JSON line (the provisional record-get removed answer):
/// `{"namespace":"...","key":"...","state":"removed","why":"...","at":"..."}` with a newline.
pub fn removed_json(namespace: &[u8], answer: &RemovedAnswer) -> Bytes {
    let mut out = Vec::new();
    out.extend_from_slice(b"{\"namespace\":");
    out.extend_from_slice(&json_string(namespace));
    out.extend_from_slice(b",\"key\":");
    out.extend_from_slice(&json_string(&answer.key));
    out.extend_from_slice(b",\"state\":\"removed\",\"why\":");
    out.extend_from_slice(&json_string(&answer.why));
    out.extend_from_slice(b",\"at\":");
    out.extend_from_slice(&json_string(&answer.at));
    out.extend_from_slice(b"}\n");
    out
}

/// The removed answer read from the fixed removal record's bytes, with its JSON line: `None`
/// when no removal record stands, the line when it parses, and the removed-name refusal when a
/// standing record is malformed. `function` labels the refusal (`record.get` on the read path).
///
/// # Errors
///
/// Returns the shared removed-name refusal (`ERR_ENTITY_EXISTS`) for malformed standing bytes.
pub fn removed_line(
    function: Function,
    namespace: &[u8],
    record_name: &[u8],
    removal_bytes: Option<&[u8]>,
) -> Result<Option<Bytes>, Box<Refusal>> {
    Ok(removed_answer(function, record_name, removal_bytes)?.map(|a| removed_json(namespace, &a)))
}
