//! The data doorway's plain operations called with data: each decides from the keys and forms the
//! app parsed and the driver's answers the loop fetched, and answers the storage's own bytes as
//! data. No storage, no process, a fixed namespace.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, CondOp, Data, DataAnswer, DataCall, DataEntry, DataReadAnswer, Decision,
    Fingerprint, Function, Key, Lacked, Landing, Plan, ReadCall, ReadFailed, Refusal, RefusalKind,
    TurnSet, Write,
};
use ctx_core::job::{Caller, DataJob, DataOp, GetForm, Job, Mode};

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
fn root_answers_the_declared_root_only_under_the_built_in_layout() {
    let builtin = job(DataOp::Root {
        root: b".contexture/notes".to_vec(),
        builtin: true,
    });
    assert_eq!(
        answered(&builtin, &Data::new(), &Plan::read()),
        DataAnswer::Root {
            namespace: b"notes".to_vec(),
            root: b".contexture/notes".to_vec(),
        }
    );
    let external = job(DataOp::Root {
        root: b".contexture/notes".to_vec(),
        builtin: false,
    });
    assert_eq!(
        answered(&external, &Data::new(), &Plan::read()),
        DataAnswer::Root {
            namespace: b"notes".to_vec(),
            root: Vec::new(),
        }
    );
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
    let door = with(Caller::given(b"notes".to_vec()));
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
}
