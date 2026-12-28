//! The data doorway's plain operations called with data: each decides from the keys and forms the
//! app parsed and the driver's answers the loop fetched, and answers the storage's own bytes as
//! data. No storage, no process, a fixed namespace.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, CondOp, Data, DataAnswer, DataCall, DataEntry, DataReadAnswer, Decision,
    Fingerprint, Function, GroupAnswer, Key, Lacked, Landing, Plan, ReadCall, ReadFailed, Refusal,
    RefusalKind, TurnSet, Write, ERR_ENTITY_EXISTS,
};
use ctx_core::job::{Caller, DataJob, DataOp, GetForm, Job, Mode};
use ctx_core::store_text::Action;

fn key(b: &[u8]) -> Key {
    Key::new(b.to_vec())
}

fn job(op: DataOp) -> Job {
    Job::Data(DataJob {
        caller: Caller::default(),
        namespace: b"notes".to_vec(),
        op,
    })
}

fn get(form: GetForm, keys: &[&[u8]]) -> Job {
    job(DataOp::Get {
        form,
        keys: keys.iter().map(|k| key(k)).collect(),
    })
}

fn asked(call: DataCall, answer: DataReadAnswer) -> Data {
    Data::with(vec![Ask::Data { call, answer }])
}

fn bytes(b: &[u8]) -> DataReadAnswer {
    DataReadAnswer::Bytes(b.to_vec())
}

fn failed(code: i32, line: &[u8]) -> DataReadAnswer {
    DataReadAnswer::Failed(ReadFailed {
        code,
        line: line.to_vec(),
    })
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn answered(j: &Job, data: &Data, plan: &Plan) -> DataAnswer {
    match j.answer(data, plan, &Landing::all()) {
        Some(Answer::Data(a)) => a,
        Some(other) => panic!("expected a data answer, got {other:?}"),
        None => panic!("expected an answer"),
    }
}

fn absent_line() -> &'static [u8] {
    b"store.get: error: key 'gone' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n"
}

#[test]
fn get_bytes_asks_one_call_for_every_key_and_answers_the_driver_bytes() {
    let j = get(GetForm::Bytes, &[b"a", b"b"]);
    let call = DataCall::Get {
        keys: vec![key(b"a"), key(b"b")],
    };
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data { call: call.clone() }
    );
    let data = asked(call, bytes(b"{\"namespace\":\"notes\",\"items\":[]}\n"));
    let plan = planned(j.decide(&data));
    assert!(plan.writes.is_empty());
    assert_eq!(
        answered(&j, &data, &plan),
        DataAnswer::Bytes(b"{\"namespace\":\"notes\",\"items\":[]}\n".to_vec())
    );
}

#[test]
fn a_failed_read_is_a_refusal_carrying_the_storage_line_and_code() {
    let j = get(GetForm::Bytes, &[b"a"]);
    let call = DataCall::Get {
        keys: vec![key(b"a")],
    };
    let data = asked(
        call,
        failed(
            2,
            b"store.get: error: cannot read key 'a' (ERR_STORAGE_READ)\n",
        ),
    );
    let r = refused(j.decide(&data));
    assert_eq!(r.function, Function::StoreGet);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line: b"store.get: error: cannot read key 'a' (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}

#[test]
fn get_raw_reads_its_one_key_and_the_doorway_makes_the_header() {
    let j = get(GetForm::Raw, &[b"a"]);
    let call = DataCall::Get {
        keys: vec![key(b"a")],
    };
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data { call: call.clone() }
    );
    let data = asked(call, bytes(b"body\n"));
    let plan = planned(j.decide(&data));
    assert_eq!(
        answered(&j, &data, &plan),
        DataAnswer::Bytes(b"body\n".to_vec())
    );
}

// SC-20 [the-engine-r21, modules-r-data1]
#[test]
fn get_fingerprints_reads_one_key_at_a_time_and_records_absence() {
    let j = get(GetForm::Fingerprints, &[b"a", b"gone"]);
    let first = DataCall::Get {
        keys: vec![key(b"a")],
    };
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data {
            call: first.clone()
        }
    );
    let data = asked(first.clone(), bytes(b"one\n"));
    let second = DataCall::Get {
        keys: vec![key(b"gone")],
    };
    assert_eq!(
        lacked(j.decide(&data)),
        Lacked::Data {
            call: second.clone()
        }
    );
    let mut both = data.clone();
    both.add(Ask::Data {
        call: second,
        answer: failed(1, absent_line()),
    });
    let plan = planned(j.decide(&both));
    assert_eq!(
        answered(&j, &both, &plan),
        DataAnswer::Fingerprints(vec![
            DataEntry {
                key: key(b"a"),
                value: Some(b"one\n".to_vec()),
            },
            DataEntry {
                key: key(b"gone"),
                value: None,
            },
        ])
    );
    // a failing key after an earlier answer refuses the read with the storage's failure and
    // its code, the earlier key read alone and no short fingerprint answer planned
    let jf = get(GetForm::Fingerprints, &[b"a", b"bad"]);
    let fail_call = DataCall::Get {
        keys: vec![key(b"bad")],
    };
    let mut failing = asked(
        DataCall::Get {
            keys: vec![key(b"a")],
        },
        bytes(b"one\n"),
    );
    failing.add(Ask::Data {
        call: fail_call,
        answer: failed(
            2,
            b"store.get: error: key 'bad' unreadable (ERR_STORAGE_READ)\n",
        ),
    });
    let r = refused(jf.decide(&failing));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line: b"store.get: error: key 'bad' unreadable (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
    assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
}

#[test]
fn a_fingerprint_read_failing_of_another_cause_is_a_refusal_not_an_absence() {
    let j = get(GetForm::Fingerprints, &[b"a"]);
    let call = DataCall::Get {
        keys: vec![key(b"a")],
    };
    let data = asked(
        call,
        failed(
            1,
            b"store.get: error: the namespace is unreadable (ERR_STORAGE_READ)\n",
        ),
    );
    let r = refused(j.decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 1,
            line: b"store.get: error: the namespace is unreadable (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}

#[test]
fn list_scan_and_search_ask_the_store_contracts_own_calls() {
    let l = job(DataOp::List { prefix: key(b"a/") });
    let listed = DataCall::List { prefix: key(b"a/") };
    assert_eq!(
        lacked(l.decide(&Data::new())),
        Lacked::Data {
            call: listed.clone()
        }
    );
    let data = asked(listed, bytes(b"{\"namespace\":\"notes\",\"keys\":[]}\n"));
    let plan = planned(l.decide(&data));
    assert_eq!(
        answered(&l, &data, &plan),
        DataAnswer::Bytes(b"{\"namespace\":\"notes\",\"keys\":[]}\n".to_vec())
    );

    let s = job(DataOp::Scan);
    assert_eq!(
        lacked(s.decide(&Data::new())),
        Lacked::Data {
            call: DataCall::Scan
        }
    );
    let data = asked(
        DataCall::Scan,
        bytes(b"{\"namespace\":\"notes\",\"items\":[]}\n"),
    );
    let plan = planned(s.decide(&data));
    assert_eq!(plan.writes, Vec::new());
    assert!(matches!(answered(&s, &data, &plan), DataAnswer::Bytes(_)));

    let q = job(DataOp::Search {
        text: b"needle".to_vec(),
    });
    let searched = DataCall::Search {
        mode: b"exact".to_vec(),
        limit: Some(b"0".to_vec()),
        query: b"needle".to_vec(),
    };
    assert_eq!(
        lacked(q.decide(&Data::new())),
        Lacked::Data {
            call: searched.clone()
        }
    );
    let data = asked(searched, bytes(b"{\"namespace\":\"notes\"}\n"));
    let plan = planned(q.decide(&data));
    assert!(matches!(answered(&q, &data, &plan), DataAnswer::Bytes(_)));
}

#[test]
fn root_asks_the_storage_place_read_and_answers_the_driver_bytes_unread() {
    let j = job(DataOp::Root);
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data {
            call: DataCall::Place
        }
    );
    for raw in [
        b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n".as_slice(),
        b"{\"namespace\":\"notes\",\"root\":\"\"}\n".as_slice(),
        b"not json at all\n".as_slice(),
        b"bytes without a newline".as_slice(),
    ] {
        let data = asked(DataCall::Place, bytes(raw));
        let plan = planned(j.decide(&data));
        assert!(plan.writes.is_empty());
        assert_eq!(answered(&j, &data, &plan), DataAnswer::Bytes(raw.to_vec()));
    }
}

#[test]
fn a_failed_storage_place_read_is_a_storage_refusal_with_its_code_and_line() {
    let j = job(DataOp::Root);
    for (code, line) in [
        (
            1,
            b"storage.place: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n".as_slice(),
        ),
        (
            2,
            b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n".as_slice(),
        ),
    ] {
        let data = asked(DataCall::Place, failed(code, line));
        let r = refused(j.decide(&data));
        assert_eq!(r.function, Function::StoragePlace);
        assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
        assert_eq!(
            r.kind,
            RefusalKind::ReadFailed {
                call: ReadCall::Place,
                code,
                line: line.to_vec(),
            }
        );
    }
}

#[test]
fn fields_answers_the_declaration_lines_as_data() {
    let j = job(DataOp::Fields {
        fields: vec![b"what: required block".to_vec()],
    });
    assert_eq!(
        answered(&j, &Data::new(), &Plan::read()),
        DataAnswer::Fields {
            namespace: b"notes".to_vec(),
            fields: vec![b"what: required block".to_vec()],
        }
    );
}

// SC-22 [the-engine-r-cond1, the-engine-r19, modules-r-data1]
#[test]
fn put_and_delete_plan_the_one_write_or_the_one_conditional_call() {
    let plain = job(DataOp::Put {
        key: key(b"a"),
        expect: None,
        value: b"v\n".to_vec(),
    });
    let plan = planned(plain.decide(&Data::new()));
    assert_eq!(
        plan.writes,
        vec![Write::Put {
            key: key(b"a"),
            value: b"v\n".to_vec(),
        }]
    );
    assert_eq!(
        answered(&plain, &Data::new(), &plan),
        DataAnswer::Written {
            namespace: b"notes".to_vec(),
            key: Some(key(b"a")),
            actions: None,
        }
    );

    let cond = job(DataOp::Put {
        key: key(b"a"),
        expect: Some(Fingerprint::new(b"print".to_vec())),
        value: b"v\n".to_vec(),
    });
    let plan = planned(cond.decide(&Data::new()));
    assert_eq!(
        plan.writes,
        vec![Write::Cond {
            key: key(b"a"),
            expect: Fingerprint::new(b"print".to_vec()),
            op: CondOp::Put,
            value: b"v\n".to_vec(),
        }]
    );

    let absent = job(DataOp::Put {
        key: key(b"a"),
        expect: Some(Fingerprint::new(b"absent".to_vec())),
        value: Vec::new(),
    });
    let plan = planned(absent.decide(&Data::new()));
    assert!(matches!(
        plan.writes.first(),
        Some(Write::Cond {
            expect,
            op: CondOp::Put,
            ..
        }) if expect.as_bytes() == b"absent"
    ));

    let delete = job(DataOp::Delete {
        key: key(b"a"),
        expect: None,
    });
    let plan = planned(delete.decide(&Data::new()));
    assert_eq!(plan.writes, vec![Write::Delete { key: key(b"a") }]);

    let delete_cond = job(DataOp::Delete {
        key: key(b"a"),
        expect: Some(Fingerprint::new(b"absent".to_vec())),
    });
    let plan = planned(delete_cond.decide(&Data::new()));
    assert_eq!(
        plan.writes,
        vec![Write::Cond {
            key: key(b"a"),
            expect: Fingerprint::new(b"absent".to_vec()),
            op: CondOp::Delete,
            value: Vec::new(),
        }]
    );
}

// SC-19 [the-engine-r-cond1]
// SC-23 [the-engine-r-cond1, the-engine-r21]
#[test]
fn batch_plans_the_wire_whole_and_answers_its_action_count() {
    let wire = b"action=put\nkey=a\nvalue_b64=YQo=\naction=delete\nkey=b\n".to_vec();
    let j = job(DataOp::Batch { wire: wire.clone() });
    let plan = planned(j.decide(&Data::new()));
    assert_eq!(plan.writes, vec![Write::Batch { wire }]);
    assert_eq!(
        answered(&j, &Data::new(), &plan),
        DataAnswer::Written {
            namespace: b"notes".to_vec(),
            key: None,
            actions: Some(2),
        }
    );
    // a conditioned batch's wire travels whole: the core drops no if-match line and counts its
    // actions; the driver checks every condition line's shape and value under its lock
    let conditioned =
        b"action=put\nkey=a\nvalue_b64=YQo=\nif-match=absent\naction=delete\nkey=b\nif-match=0123\n"
            .to_vec();
    let c = job(DataOp::Batch {
        wire: conditioned.clone(),
    });
    let plan = planned(c.decide(&Data::new()));
    assert_eq!(plan.writes, vec![Write::Batch { wire: conditioned }]);
    assert_eq!(
        answered(&c, &Data::new(), &plan),
        DataAnswer::Written {
            namespace: b"notes".to_vec(),
            key: None,
            actions: Some(2),
        }
    );
    let empty = job(DataOp::Batch { wire: Vec::new() });
    let plan = planned(empty.decide(&Data::new()));
    assert_eq!(
        answered(&empty, &Data::new(), &plan),
        DataAnswer::Written {
            namespace: b"notes".to_vec(),
            key: None,
            actions: Some(0),
        }
    );
}

#[test]
fn the_caller_rides_unread_and_changes_no_decision_or_answer() {
    let with = |caller: Caller| {
        Job::Data(DataJob {
            caller,
            namespace: b"notes".to_vec(),
            op: DataOp::Put {
                key: key(b"a"),
                expect: None,
                value: b"v\n".to_vec(),
            },
        })
    };
    let door = with(Caller::module(b"notes".to_vec()));
    let line = with(Caller::default());
    assert_eq!(door.decide(&Data::new()), line.decide(&Data::new()));
    let plan = planned(door.decide(&Data::new()));
    assert_eq!(
        answered(&door, &Data::new(), &plan),
        answered(&line, &Data::new(), &plan)
    );
}

#[test]
fn mode_function_and_turn_set_follow_the_operation() {
    let read = get(GetForm::Bytes, &[b"a"]);
    assert_eq!(read.mode(), Mode::Read);
    assert_eq!(read.function(), Function::StoreGet);
    assert_eq!(read.turn_set(), TurnSet::none());

    let write = job(DataOp::Put {
        key: key(b"a"),
        expect: None,
        value: Vec::new(),
    });
    assert_eq!(write.mode(), Mode::Write);
    assert_eq!(write.function(), Function::StoreBatch);
    assert_eq!(write.turn_set(), TurnSet::Door(b"notes".to_vec()));

    let cond = job(DataOp::Delete {
        key: key(b"a"),
        expect: Some(Fingerprint::new(b"absent".to_vec())),
    });
    assert_eq!(cond.function(), Function::StoreCond);

    let scan = job(DataOp::Scan);
    assert_eq!(scan.function(), Function::StoreScan);
    let search = job(DataOp::Search {
        text: b"q".to_vec(),
    });
    assert_eq!(search.function(), Function::StoreSearch);
    let batch = job(DataOp::Batch { wire: Vec::new() });
    assert_eq!(batch.function(), Function::StoreBatch);
    let list = job(DataOp::List { prefix: key(b"") });
    assert_eq!(list.function(), Function::StoreList);
    let root = job(DataOp::Root);
    assert_eq!(root.mode(), Mode::Read);
    assert_eq!(root.function(), Function::StoragePlace);
    assert_eq!(root.turn_set(), TurnSet::none());
}

// the typed record operations: the same decisions the store verbs make, the doorway's conditional
// write and absence predicate, and the two rules the doorway had to take from the store's copy

fn notes() -> Vec<Vec<u8>> {
    vec![
        b"what: required block".to_vec(),
        b"why: optional block".to_vec(),
        b"status: optional line one-of OPEN|DONE default OPEN".to_vec(),
        b"tags: optional line".to_vec(),
    ]
}

fn get_call(k: &[u8]) -> DataCall {
    DataCall::Get { keys: vec![key(k)] }
}

fn absent_read_line(key: &[u8]) -> Vec<u8> {
    let mut v = b"store.get: error: key '".to_vec();
    v.extend_from_slice(key);
    v.extend_from_slice(b"' not found in namespace 'notes' (ERR_ENTITY_NOT_FOUND)\n");
    v
}

fn absent(key: &[u8]) -> DataReadAnswer {
    failed(1, &absent_read_line(key))
}

#[test]
fn record_get_asks_one_read_and_answers_the_stored_record() {
    let j = job(DataOp::RecordGet { key: key(b"r1") });
    let call = get_call(b"r1");
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data { call: call.clone() }
    );
    let data = asked(call, bytes(b"what ::\n  the body\nstatus: \"OPEN\"\n"));
    let plan = planned(j.decide(&data));
    assert!(plan.writes.is_empty());
    assert_eq!(
        answered(&j, &data, &plan),
        DataAnswer::RecordGot {
            namespace: b"notes".to_vec(),
            key: key(b"r1"),
            record: b"what ::\n  the body\nstatus: \"OPEN\"\n".to_vec(),
        }
    );
}

#[test]
fn record_get_reads_absence_as_the_storages_own_line_and_code() {
    let j = job(DataOp::RecordGet {
        key: key(b"absent"),
    });
    let removal_key = key(b"_trace/absent/removed");
    let mut data = asked(get_call(b"absent"), absent(b"absent"));
    assert_eq!(
        lacked(j.decide(&data)),
        Lacked::Group {
            keys: vec![removal_key.clone()],
        }
    );
    data.add(Ask::Group {
        keys: vec![removal_key],
        answer: GroupAnswer::Keys(vec![None]),
    });
    let r = refused(j.decide(&data));
    assert_eq!(r.function, Function::RecordGet);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 1,
            line: absent_read_line(b"absent"),
        }
    );
}

#[test]
fn record_get_reads_the_removed_answer_from_the_fixed_removal_record() {
    let j = job(DataOp::RecordGet { key: key(b"gone") });
    let removal_key = key(b"_trace/gone/removed");
    let mut data = asked(get_call(b"gone"), absent(b"gone"));
    data.add(Ask::Group {
        keys: vec![removal_key],
        answer: GroupAnswer::Keys(vec![Some(
            b"removed: \"true\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n"
                .to_vec(),
        )]),
    });
    let plan = planned(j.decide(&data));
    assert_eq!(
        answered(&j, &data, &plan),
        DataAnswer::RecordRemoved {
            line: b"{\"namespace\":\"notes\",\"key\":\"gone\",\"state\":\"removed\",\"why\":\"the memo was let go\",\"at\":\"2026-12-25T09:40:03.120544Z\"}\n".to_vec(),
        }
    );
}

#[test]
fn record_get_refuses_a_malformed_removal_record_under_its_read_function() {
    let j = job(DataOp::RecordGet { key: key(b"gone") });
    let removal_key = key(b"_trace/gone/removed");
    let mut data = asked(get_call(b"gone"), absent(b"gone"));
    data.add(Ask::Group {
        keys: vec![removal_key],
        answer: GroupAnswer::Keys(vec![Some(
            b"removed: \"false\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n"
                .to_vec(),
        )]),
    });
    let r = refused(j.decide(&data));
    assert_eq!(r.function, Function::RecordGet);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordRemovedNameReused {
            record: b"gone".to_vec(),
            why: b"the memo was let go".to_vec(),
        }
    );
}

// SC-18 [the-engine-r-cond1]
#[test]
fn record_put_plans_the_absent_condition_and_the_declared_record() {
    let j = job(DataOp::RecordPut {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![
            Action::Block(b"what".to_vec(), b"the body".to_vec()),
            Action::Add(
                b"ref".to_vec(),
                b"unit#portable-runtime/task/hidden-data-command".to_vec(),
            ),
        ],
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let plan = planned(j.decide(&Data::new()));
    let record =
        b"what ::\n  the body\nstatus: \"OPEN\"\nref: \"unit#portable-runtime/task/hidden-data-command\"\n"
            .to_vec();
    assert_eq!(
        plan.writes,
        vec![Write::Cond {
            key: key(b"r1"),
            expect: Fingerprint::new(b"absent".to_vec()),
            op: CondOp::Put,
            value: record.clone(),
        }]
    );
    assert_eq!(
        answered(&j, &Data::new(), &plan),
        DataAnswer::RecordWritten {
            namespace: b"notes".to_vec(),
            key: key(b"r1"),
            record,
        }
    );
}

// SC-17 [the-engine-r-cond1]
#[test]
fn record_set_reads_the_old_record_and_conditions_on_its_fingerprint() {
    let j = job(DataOp::RecordSet {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        expect: None,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let call = get_call(b"r1");
    assert_eq!(
        lacked(j.decide(&Data::new())),
        Lacked::Data { call: call.clone() }
    );
    let old = b"what ::\n  the body\nstatus: \"OPEN\"\nref: \"unit#a/task/b\"\n";
    let data = asked(call, bytes(old));
    assert_eq!(
        lacked(j.decide(&data)),
        Lacked::Fingerprint { key: key(b"r1") }
    );
    let mut data = data;
    data.add(Ask::Fingerprint {
        key: key(b"r1"),
        hex: vec![b'f'; 64],
    });
    let plan = planned(j.decide(&data));
    let record = b"what ::\n  the body\nstatus: \"DONE\"\nref: \"unit#a/task/b\"\n".to_vec();
    assert_eq!(
        plan.writes,
        vec![Write::Cond {
            key: key(b"r1"),
            expect: Fingerprint::new(vec![b'f'; 64]),
            op: CondOp::Put,
            value: record.clone(),
        }]
    );
    assert_eq!(
        answered(&j, &data, &plan),
        DataAnswer::RecordWritten {
            namespace: b"notes".to_vec(),
            key: key(b"r1"),
            record,
        }
    );
}

#[test]
fn record_set_takes_the_fingerprint_the_caller_gave() {
    let j = job(DataOp::RecordSet {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        expect: Some(Fingerprint::new(b"given".to_vec())),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let data = asked(get_call(b"r1"), bytes(b"what ::\n  x\nstatus: \"OPEN\"\n"));
    let plan = planned(j.decide(&data));
    assert!(matches!(
        plan.writes.first(),
        Some(Write::Cond { expect, .. }) if expect.as_bytes() == b"given"
    ));
}

// SC-24 [the-engine-r-cond1, the-engine-r21]
#[test]
fn record_set_refuses_an_absent_key_with_the_storages_line() {
    let j = job(DataOp::RecordSet {
        key: key(b"absent"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        expect: None,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let data = asked(get_call(b"absent"), absent(b"absent"));
    let r = refused(j.decide(&data));
    assert_eq!(r.function, Function::RecordSet);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 1,
            line: absent_read_line(b"absent"),
        }
    );
    // a stored key that cannot be read refuses the condition too, writing nothing, with the
    // storage's failure and its code
    let jr = job(DataOp::RecordSet {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        expect: None,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let unreadable = asked(
        get_call(b"r1"),
        failed(
            2,
            b"store.get: error: cannot read key 'r1' in namespace 'notes' (ERR_STORAGE_READ)\n",
        ),
    );
    let r = refused(jr.decide(&unreadable));
    assert_eq!(r.function, Function::RecordSet);
    assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line:
                b"store.get: error: cannot read key 'r1' in namespace 'notes' (ERR_STORAGE_READ)\n"
                    .to_vec(),
        }
    );
}

#[test]
fn record_check_answers_create_and_update_without_a_write() {
    let create = job(DataOp::RecordCheck {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Block(b"what".to_vec(), b"the body".to_vec())],
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let mut data = asked(get_call(b"r1"), absent(b"r1"));
    let plan = planned(create.decide(&data));
    assert!(plan.writes.is_empty());
    assert_eq!(
        answered(&create, &data, &plan),
        DataAnswer::RecordChecked {
            namespace: b"notes".to_vec(),
            key: key(b"r1"),
            state: b"create".to_vec(),
            record: b"what ::\n  the body\nstatus: \"OPEN\"\n".to_vec(),
        }
    );

    let update = job(DataOp::RecordCheck {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    data = asked(
        get_call(b"r1"),
        bytes(b"what ::\n  the body\nstatus: \"OPEN\"\n"),
    );
    let plan = planned(update.decide(&data));
    assert_eq!(
        answered(&update, &data, &plan),
        DataAnswer::RecordChecked {
            namespace: b"notes".to_vec(),
            key: key(b"r1"),
            state: b"update".to_vec(),
            record: b"what ::\n  the body\nstatus: \"DONE\"\n".to_vec(),
        }
    );
}

// SC-21 [the-record-r18, modules-r-data1]
#[test]
fn an_added_ref_with_a_unicode_blank_refuses_as_the_store_verbs_do() {
    for op in [
        DataOp::RecordPut {
            key: key(b"r1"),
            fields: notes(),
            actions: vec![
                Action::Block(b"what".to_vec(), b"the body".to_vec()),
                Action::Add(b"ref".to_vec(), b"unit#a/task/b\xc2\xa0c".to_vec()),
            ],
            now: b"2026-12-25T09:40:03.120544Z".to_vec(),
            date: b"1999-12-31".to_vec(),
        },
        DataOp::RecordCheck {
            key: key(b"r1"),
            fields: notes(),
            actions: vec![
                Action::Block(b"what".to_vec(), b"the body".to_vec()),
                Action::Add(b"ref".to_vec(), b"unit#a/task/b\xc2\xa0c".to_vec()),
            ],
            now: b"2026-12-25T09:40:03.120544Z".to_vec(),
            date: b"1999-12-31".to_vec(),
        },
    ] {
        let j = job(op);
        let data = asked(get_call(b"r1"), absent(b"r1"));
        let r = refused(j.decide(&data));
        assert_eq!(
            r.kind,
            RefusalKind::RefBrokenShape {
                reference: b"unit#a/task/b\xc2\xa0c".to_vec(),
            }
        );
    }
}

#[test]
fn a_remove_ref_holding_a_newline_refuses_and_escapes_its_item() {
    let j = job(DataOp::RecordSet {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Remove(b"ref".to_vec(), b"a\nb".to_vec())],
        expect: None,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let data = asked(
        get_call(b"r1"),
        bytes(b"what ::\n  the body\nstatus: \"OPEN\"\nref: \"a\\nb\"\n"),
    );
    let r = refused(j.decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRefLacks {
            item: b"a\nb".to_vec(),
        }
    );
}

#[test]
fn record_set_refuses_a_malformed_stored_record_as_the_doorway_always_did() {
    let j = job(DataOp::RecordSet {
        key: key(b"r1"),
        fields: notes(),
        actions: vec![Action::Set(b"status".to_vec(), b"DONE".to_vec())],
        expect: None,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
    });
    let data = asked(get_call(b"r1"), bytes(b"loose\n"));
    let r = refused(j.decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: ctx_core::store_text::StoreTextKind::RecordMalformed { line: 1 },
            line: 1,
        }
    );
}

#[test]
fn the_record_operations_carry_their_functions_and_write_modes() {
    let get = job(DataOp::RecordGet { key: key(b"r1") });
    assert_eq!(get.mode(), Mode::Read);
    assert_eq!(get.function(), Function::RecordGet);
    assert_eq!(get.turn_set(), TurnSet::none());
    let put = job(DataOp::RecordPut {
        key: key(b"r1"),
        fields: notes(),
        actions: Vec::new(),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: Vec::new(),
    });
    assert_eq!(put.mode(), Mode::Write);
    assert_eq!(put.function(), Function::RecordPut);
    assert_eq!(put.turn_set(), TurnSet::Door(b"notes".to_vec()));
    let check = job(DataOp::RecordCheck {
        key: key(b"r1"),
        fields: notes(),
        actions: Vec::new(),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: Vec::new(),
    });
    assert_eq!(check.mode(), Mode::Read);
    assert_eq!(check.function(), Function::RecordCheck);
}
