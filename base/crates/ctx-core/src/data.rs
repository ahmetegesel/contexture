//! The private data doorway's plain operations decided from the data handed in: the keys and
//! forms the app parsed, the namespace the caller's declaration named, and the driver's answers the
//! shared loop fetched. The doorway's operations are the store contract's own calls, so the core
//! asks them whole and answers the driver's bytes as data; the app keeps the flags, the JSON
//! lines, and every exit code. Nothing here reads a file, the clock, the environment, or a stream,
//! and nothing starts a program.

use crate::contract::{
    Answer, Bytes, CondOp, Data, DataAnswer, DataCall, DataEntry, DataReadAnswer, Decision,
    Fingerprint, Function, GroupAnswer, Key, Lacked, Landing, Plan, ReadCall, ReadFailed, Refusal,
    Write,
};
use crate::job::{DataJob, DataOp, GetForm};
use crate::store_text::{Action, Decl};
use crate::store_write::{decl_of, put_record, set_record, MalformedOld};

/// The marker a stored key's absence line carries, as the storage core words it.
const ABSENT: &[u8] = b"(ERR_ENTITY_NOT_FOUND)";

/// Whether a failed single-key read is today's absence: exit code 1 and the storage's own marker.
fn absent(failed: &ReadFailed) -> bool {
    failed.code == 1 && failed.line.windows(ABSENT.len()).any(|w| w == ABSENT)
}

/// One read's answer, when the loop fetched it: the bytes, or the storage's refusal.
fn read(data: &Data, call: &DataCall) -> Option<DataReadAnswer> {
    data.data(call).cloned()
}

/// The function a read's refusal names: the storage call's own name.
fn read_function(call: &DataCall) -> Function {
    match call {
        DataCall::Get { .. } => Function::StoreGet,
        DataCall::List { .. } => Function::StoreList,
        DataCall::Scan => Function::StoreScan,
        DataCall::Search { .. } => Function::StoreSearch,
        DataCall::Place => Function::StoragePlace,
    }
}

fn read_call(call: &DataCall) -> ReadCall {
    match call {
        DataCall::Get { .. } => ReadCall::Get,
        DataCall::List { .. } => ReadCall::List,
        DataCall::Scan => ReadCall::Scan,
        DataCall::Search { .. } => ReadCall::Search,
        DataCall::Place => ReadCall::Place,
    }
}

/// One read decided: the whole call, its driver answer as data, or its failure as a refusal.
fn decide_read(call: DataCall, data: &Data) -> Decision {
    match read(data, &call) {
        None => Decision::Lacked(Lacked::Data { call }),
        Some(DataReadAnswer::Bytes(_)) => Decision::Planned(Plan::read()),
        Some(DataReadAnswer::Failed(failed)) => Decision::refused(Refusal::unreadable(
            read_function(&call),
            read_call(&call),
            failed,
        )),
    }
}

/// The bytes a fetched read answered, when its answer is data and not a refusal.
fn answered_bytes(data: &Data, call: &DataCall) -> Option<Bytes> {
    match read(data, call) {
        Some(DataReadAnswer::Bytes(bytes)) => Some(bytes),
        _ => None,
    }
}

fn fingerprint_get(key: &Key) -> DataCall {
    DataCall::Get {
        keys: vec![key.clone()],
    }
}

fn listed(prefix: &Key) -> DataCall {
    DataCall::List {
        prefix: prefix.clone(),
    }
}

fn searched(text: &[u8]) -> DataCall {
    DataCall::Search {
        mode: b"exact".to_vec(),
        limit: Some(b"0".to_vec()),
        query: text.to_vec(),
    }
}

/// The operation's decision: a read's lack or plan, a write's plan, or the doorway's pure answers.
pub fn decide_data(job: &DataJob, data: &Data) -> Decision {
    match &job.op {
        DataOp::Get { form, keys } => match form {
            GetForm::Bytes | GetForm::Raw => {
                decide_read(DataCall::Get { keys: keys.clone() }, data)
            }
            GetForm::Fingerprints => {
                for key in keys {
                    let call = fingerprint_get(key);
                    match read(data, &call) {
                        None => return Decision::Lacked(Lacked::Data { call }),
                        Some(DataReadAnswer::Bytes(_)) => {}
                        Some(DataReadAnswer::Failed(failed)) => {
                            if absent(&failed) {
                                continue;
                            }
                            return Decision::refused(Refusal::unreadable(
                                Function::StoreGet,
                                ReadCall::Get,
                                failed,
                            ));
                        }
                    }
                }
                Decision::Planned(Plan::read())
            }
        },
        DataOp::List { prefix } => decide_read(listed(prefix), data),
        DataOp::Scan => decide_read(DataCall::Scan, data),
        DataOp::Search { text } => decide_read(searched(text), data),
        DataOp::Root => decide_read(DataCall::Place, data),
        DataOp::Fields { .. } => Decision::Planned(Plan::read()),
        DataOp::Put { key, expect, value } => Decision::Planned(Plan::write(vec![match expect {
            None => Write::Put {
                key: key.clone(),
                value: value.clone(),
            },
            Some(expect) => Write::Cond {
                key: key.clone(),
                expect: expect.clone(),
                op: CondOp::Put,
                value: value.clone(),
            },
        }])),
        DataOp::Delete { key, expect } => Decision::Planned(Plan::write(vec![match expect {
            None => Write::Delete { key: key.clone() },
            Some(expect) => Write::Cond {
                key: key.clone(),
                expect: expect.clone(),
                op: CondOp::Delete,
                value: Vec::new(),
            },
        }])),
        DataOp::Batch { wire } => {
            Decision::Planned(Plan::write(vec![Write::Batch { wire: wire.clone() }]))
        }
        DataOp::RecordGet { key } => decide_record_get(&job.namespace, key, data),
        DataOp::RecordPut {
            key,
            fields,
            actions,
            now: _,
            date,
        } => decide_record_put(key, fields, actions, date),
        DataOp::RecordSet {
            key,
            fields,
            actions,
            expect,
            now: _,
            date,
        } => decide_record_set(key, fields, actions, expect.as_ref(), date, data),
        DataOp::RecordCheck {
            key,
            fields,
            actions,
            now: _,
            date,
        } => decide_record_check(key, fields, actions, date, data),
        DataOp::RecordWrite { wire, now, date } => {
            let door = crate::record_write::door::RecordDoor {
                module: &job.namespace,
                wire,
                now,
                date,
                caller: &job.caller,
            };
            crate::record_write::door::decide_door(&door, data)
        }
        DataOp::RecordMigrate { wire } => {
            let door = crate::record_write::door::MigrateDoor {
                module: &job.namespace,
                wire,
            };
            crate::record_write::door::decide_migrated_door(&door, data)
        }
    }
}

/// The one get a record operation reads its key with: the caller's own key, whole.
fn record_get_call(key: &Key) -> DataCall {
    DataCall::Get {
        keys: vec![key.clone()],
    }
}

/// The fixed removal record's key for a record name, read on the shared logic's record path.
fn removal_key_for(key: &Key) -> Key {
    Key::new(crate::record_write::plan::removal_read_key(key.as_bytes()))
}

/// The declaration the write forms check against: the doorway refuses a malformed one before any
/// read, as its declaration load always did.
fn record_decl(function: Function, fields: &[Bytes]) -> Result<Decl, Decision> {
    decl_of(function, fields).map_err(|r| Decision::refused(*r))
}

/// record-get: the stored record's bytes, or the removed answer read from the fixed removal
/// record; absence without a removal record is the storage's own line and code.
fn decide_record_get(namespace: &[u8], key: &Key, data: &Data) -> Decision {
    let call = record_get_call(key);
    match read(data, &call) {
        None => Decision::Lacked(Lacked::Data { call }),
        Some(DataReadAnswer::Bytes(_)) => Decision::Planned(Plan::read()),
        Some(DataReadAnswer::Failed(failed)) => {
            if !absent(&failed) {
                return Decision::refused(Refusal::unreadable(
                    Function::RecordGet,
                    ReadCall::Get,
                    failed,
                ));
            }
            let keys = vec![removal_key_for(key)];
            match data.group(&keys) {
                None => Decision::Lacked(Lacked::Group { keys }),
                Some(GroupAnswer::Failed(f)) => Decision::refused(Refusal::unreadable(
                    Function::RecordGet,
                    ReadCall::Get,
                    f.clone(),
                )),
                Some(GroupAnswer::Keys(values)) => {
                    let removal = values.first().and_then(|v| v.as_deref());
                    match crate::record_write::door::removed_line(
                        Function::RecordGet,
                        namespace,
                        key.as_bytes(),
                        removal,
                    ) {
                        Ok(Some(_)) => Decision::Planned(Plan::read()),
                        Ok(None) => Decision::refused(Refusal::unreadable(
                            Function::RecordGet,
                            ReadCall::Get,
                            failed,
                        )),
                        Err(r) => Decision::refused(*r),
                    }
                }
            }
        }
    }
}

/// record-put: the declared forms on a new record, landed as the doorway's one conditional write
/// with the word `absent`, so an existing key refuses and the record is never overwritten.
fn decide_record_put(key: &Key, fields: &[Bytes], actions: &[Action], date: &[u8]) -> Decision {
    let decl = match record_decl(Function::RecordPut, fields) {
        Ok(d) => d,
        Err(d) => return d,
    };
    match put_record(Function::RecordPut, &decl, actions, date) {
        Ok(value) => Decision::Planned(Plan::write(vec![Write::Cond {
            key: key.clone(),
            expect: Fingerprint::new(b"absent".to_vec()),
            op: CondOp::Put,
            value,
        }])),
        Err(r) => Decision::refused(*r),
    }
}

/// record-set: the declared forms on the old record, landed as the doorway's one conditional
/// write; the caller's fingerprint when it gave one, the old value's own otherwise. A missing
/// key refuses with the storage's own line, as the doorway always answered it.
fn decide_record_set(
    key: &Key,
    fields: &[Bytes],
    actions: &[Action],
    expect: Option<&Fingerprint>,
    date: &[u8],
    data: &Data,
) -> Decision {
    let decl = match record_decl(Function::RecordSet, fields) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let call = record_get_call(key);
    let old = match read(data, &call) {
        None => return Decision::Lacked(Lacked::Data { call }),
        Some(DataReadAnswer::Bytes(b)) => b.clone(),
        Some(DataReadAnswer::Failed(failed)) => {
            return Decision::refused(Refusal::unreadable(
                Function::RecordSet,
                ReadCall::Get,
                failed,
            ))
        }
    };
    let value = match set_record(
        Function::RecordSet,
        &decl,
        &old,
        MalformedOld::Refuse,
        actions,
        date,
    ) {
        Ok(v) => v,
        Err(r) => return Decision::refused(*r),
    };
    let expect = match expect {
        Some(f) => f.clone(),
        None => match data.fingerprint(key) {
            Some(hex) => Fingerprint::new(hex.clone()),
            None => return Decision::Lacked(Lacked::Fingerprint { key: key.clone() }),
        },
    };
    Decision::Planned(Plan::write(vec![Write::Cond {
        key: key.clone(),
        expect,
        op: CondOp::Put,
        value,
    }]))
}

/// record-check: the same forms as a set, composed and answered with the state they would take,
/// and nothing written.
fn decide_record_check(
    key: &Key,
    fields: &[Bytes],
    actions: &[Action],
    date: &[u8],
    data: &Data,
) -> Decision {
    let decl = match record_decl(Function::RecordCheck, fields) {
        Ok(d) => d,
        Err(d) => return d,
    };
    let call = record_get_call(key);
    let old = match read(data, &call) {
        None => return Decision::Lacked(Lacked::Data { call }),
        Some(DataReadAnswer::Bytes(b)) => b.clone(),
        Some(DataReadAnswer::Failed(failed)) => {
            if !absent(&failed) {
                return Decision::refused(Refusal::unreadable(
                    Function::RecordCheck,
                    ReadCall::Get,
                    failed,
                ));
            }
            Vec::new()
        }
    };
    match set_record(
        Function::RecordCheck,
        &decl,
        &old,
        MalformedOld::Refuse,
        actions,
        date,
    ) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(r) => Decision::refused(*r),
    }
}

/// The fingerprints a fetched read answered, in the asked order, absence recorded.
fn fingerprints(data: &Data, keys: &[Key]) -> Vec<DataEntry> {
    let mut entries = Vec::with_capacity(keys.len());
    for key in keys {
        let value = match read(data, &fingerprint_get(key)) {
            Some(DataReadAnswer::Bytes(bytes)) => Some(bytes),
            _ => None,
        };
        entries.push(DataEntry {
            key: key.clone(),
            value,
        });
    }
    entries
}

/// The batch wire's action count: one per `action=` line, the number the driver answers.
fn actions(wire: &[u8]) -> u64 {
    wire.split(|&c| c == b'\n')
        .filter(|l| l.starts_with(b"action="))
        .count() as u64
}

/// The operation's answer after the landing.
pub fn answer_data(job: &DataJob, data: &Data, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let namespace = job.namespace.clone();
    let answer = match &job.op {
        DataOp::Get { form, keys } => match form {
            GetForm::Bytes | GetForm::Raw => {
                DataAnswer::Bytes(answered_bytes(data, &DataCall::Get { keys: keys.clone() })?)
            }
            GetForm::Fingerprints => DataAnswer::Fingerprints(fingerprints(data, keys)),
        },
        DataOp::List { prefix } => DataAnswer::Bytes(answered_bytes(data, &listed(prefix))?),
        DataOp::Scan => DataAnswer::Bytes(answered_bytes(data, &DataCall::Scan)?),
        DataOp::Search { text } => DataAnswer::Bytes(answered_bytes(data, &searched(text))?),
        DataOp::Root => DataAnswer::Bytes(answered_bytes(data, &DataCall::Place)?),
        DataOp::Fields { fields } => DataAnswer::Fields {
            namespace,
            fields: fields.clone(),
        },
        DataOp::Put { key, .. } | DataOp::Delete { key, .. } => DataAnswer::Written {
            namespace,
            key: Some(key.clone()),
            actions: None,
        },
        DataOp::Batch { wire } => DataAnswer::Written {
            namespace,
            key: None,
            actions: Some(actions(wire)),
        },
        DataOp::RecordGet { key } => {
            if let Some(record) = answered_bytes(data, &record_get_call(key)) {
                DataAnswer::RecordGot {
                    namespace: namespace.clone(),
                    key: key.clone(),
                    record,
                }
            } else {
                let keys = vec![removal_key_for(key)];
                let removal = match data.group(&keys) {
                    Some(GroupAnswer::Keys(values)) => values.first().cloned().flatten(),
                    _ => None,
                };
                let line = crate::record_write::door::removed_line(
                    Function::RecordGet,
                    &namespace,
                    key.as_bytes(),
                    removal.as_deref(),
                )
                .ok()??;
                DataAnswer::RecordRemoved { line }
            }
        }
        DataOp::RecordPut { key, .. } | DataOp::RecordSet { key, .. } => {
            DataAnswer::RecordWritten {
                namespace,
                key: key.clone(),
                record: plan.put(key)?.to_vec(),
            }
        }
        DataOp::RecordCheck {
            key,
            fields,
            actions,
            now: _,
            date,
        } => {
            let old = match read(data, &record_get_call(key)) {
                Some(DataReadAnswer::Bytes(b)) => Some(b.clone()),
                _ => None,
            };
            let decl = Decl::parse(fields).ok()?;
            let record = set_record(
                Function::RecordCheck,
                &decl,
                old.as_deref().unwrap_or_default(),
                MalformedOld::Refuse,
                actions,
                date,
            )
            .ok()?;
            DataAnswer::RecordChecked {
                namespace,
                key: key.clone(),
                state: if old.is_some() {
                    b"update".to_vec()
                } else {
                    b"create".to_vec()
                },
                record,
            }
        }
        DataOp::RecordWrite { wire, now, date } => {
            let door = crate::record_write::door::RecordDoor {
                module: &job.namespace,
                wire,
                now,
                date,
                caller: &job.caller,
            };
            let lines = crate::record_write::door::answer_door(&door, data, plan, landing)?;
            DataAnswer::RecordWrote { lines }
        }
        DataOp::RecordMigrate { wire } => {
            let door = crate::record_write::door::MigrateDoor {
                module: &job.namespace,
                wire,
            };
            let lines =
                crate::record_write::door::answer_migrated_door(&door, data, plan, landing)?;
            return Some(Answer::RecordVerb {
                function: Function::RecordMigrate,
                out: lines,
                err: Vec::new(),
            });
        }
    };
    Some(Answer::Data(answer))
}
