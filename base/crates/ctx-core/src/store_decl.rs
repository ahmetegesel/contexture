//! The store's delete verb and its declaration's own changes decided from the data handed in:
//! the declaration the loop answered, the container's keys, and the write forms the app read.
//! Delete removes one record and retires its id, or drops a whole container with every key
//! removed and its declaration kept dropped; the declaration's declare and change compose the
//! store kept lines (retired ids, owner, state) in the core's stored text. Nothing here reads a
//! file, the clock, the environment, a stream, or the process, and nothing starts a program;
//! every refusal is a kind with its values, and the one renderer makes today's sentence.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer,
    Plan, ReadCall, ReadFailed, Refusal, RefusalKind, StoreOwnedWrite, Write, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{StoreChange, StoreCount, StoreDeclare, StoreDelete, StoreDrop, StoreOwn};
use crate::store::join;
use crate::store_text::{
    apply as apply_fields, compose, containers_decl, owner_line, parse, retire_into, retired_line,
    retired_record, system_record, Action, Decl, Record, StoreTextError, DROPPED_STATE,
    ERR_SCHEMA_VIOLATION,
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
type Stopped = Box<Refusal>;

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
    let core: Vec<crate::store_text::Field> = rec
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
    if job.container == CONTAINERS {
        return decide_drop(job, data);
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

/// The container's drop: its declaration read, its keys listed, one batch deleting every key and
/// putting the declaration with every id retired and the dropped state last.
fn decide_drop(job: &StoreDelete, data: &Data) -> Decision {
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

/// store put `containers/<name>`: declare a container, inheriting a dropped name's retired ids.
pub fn decide_store_declare(job: &StoreDeclare, data: &Data) -> Decision {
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

/// store set `containers/<name>`: change a declaration forward only, its retired ids, owner, and
/// state kept.
pub fn decide_store_change(job: &StoreChange, data: &Data) -> Decision {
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
    plan.put(&declaration_key(&job.container))?;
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
    plan.put(&declaration_key(&job.container))?;
    Some(Answer::StoreWrote {
        container: CONTAINERS.to_vec(),
        id: job.container.clone(),
    })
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
