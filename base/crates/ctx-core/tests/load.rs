//! The load's selection and page plan called with data: a unit with finished tasks, old receipts,
//! and a superseded finding; the read job's asks, its one retry, and its refusals; the refs form's
//! order; and the page split. Nothing here starts a program or reads a file.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Part, Plan, ReadCall,
    ReadFailed, Refusal, RefusalKind, Unit, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Load, LoadRefs};
use ctx_core::load::{
    decide_load, decide_load_refs, paginate, select, Arts, EntryForm, FindingForm, RefArts,
    TaskForm, LINE_TARGET,
};
use ctx_core::model::{Art, BlockKind};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a load\"\nrepos: [alpha, beta]\n".to_vec()
}

fn arts() -> Arts {
    Arts {
        state: Art::value(true, &state(), None),
        backlog: Art::value(
            true,
            b"@task one\n  STATUS: DONE\n  OBJECTIVE: \"the first\"\n\n@task two\n  STATUS: DONE\n  OBJECTIVE ::\n    a second\n    line\n\n@task three\n  STATUS: TODO\n  OBJECTIVE: \"the third\"\n",
            Some(BlockKind::Backlog),
        ),
        knowledge: Art::value(
            true,
            b"@finding OLD\n  SUMMARY ::\n    the old decision\n\n@finding NEW\n  SUPERSEDES: OLD (replaced)\n  SUMMARY ::\n    the new decision\n\n@finding LIVE\n  SUMMARY ::\n    a live decision\n",
            Some(BlockKind::Knowledge),
        ),
        journal: Art::value(
            true,
            b"@entry r-one\n  WHAT: \"backlog/one: DONE (e one)\"\n\n@entry r-two\n  WHAT: \"backlog/two: DONE (e two)\"\n\n@entry r-three\n  WHAT: \"backlog/three: DONE (e three)\"\n\n@entry r-four\n  WHAT: \"backlog/four: DONE (e four)\"\n\n@entry r-five\n  WHAT: \"backlog/five: DONE (e five)\"\n\n@entry plain\n  WHAT: \"an event\"\n",
            Some(BlockKind::Journal),
        ),
    }
}

fn group(data: &mut Data, keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) {
    data.add(Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    });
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

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

// ---------------------------------------------------------------- the selection

#[test]
fn the_selection_loads_finished_tasks_by_their_rule_and_leaves_superseded_findings_out() {
    let sel = select(&arts(), &[]);
    let tasks: Vec<(usize, TaskForm)> = sel.tasks.iter().map(|t| (t.ordinal, t.form)).collect();
    assert_eq!(
        tasks,
        vec![
            (1, TaskForm::OneLine),
            (2, TaskForm::Compact),
            (3, TaskForm::Whole),
        ]
    );
    let findings: Vec<(usize, FindingForm)> =
        sel.findings.iter().map(|f| (f.ordinal, f.form)).collect();
    assert_eq!(
        findings,
        vec![
            (1, FindingForm::LeftOut),
            (2, FindingForm::Whole),
            (3, FindingForm::Whole),
        ]
    );
    let entries: Vec<(usize, EntryForm)> =
        sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        entries,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Receipt),
            (3, EntryForm::Whole),
            (4, EntryForm::Whole),
            (5, EntryForm::Whole),
            (6, EntryForm::Whole),
        ]
    );
    assert_eq!(
        sel.counts,
        ctx_core::load::LoadCounts {
            done: 1,
            left_out: 1,
            older: 2,
        }
    );
    assert_eq!(sel.repos, b"alpha, beta".to_vec());
}

#[test]
fn a_receipts_newest_three_group_by_the_task_slug_and_never_the_entry_slug() {
    let mut a = arts();
    a.journal = Art::value(
        true,
        b"@entry x-one\n  WHAT: \"backlog/t: DONE (first)\"\n\n@entry y-two\n  WHAT: \"backlog/t: DONE (second)\"\n\n@entry z-three\n  WHAT: \"backlog/t: DONE (third)\"\n\n@entry w-four\n  WHAT: \"backlog/t: DONE (fourth)\"\n",
        Some(BlockKind::Journal),
    );
    let sel = select(&a, &[]);
    let forms: Vec<EntryForm> = sel.entries.iter().map(|e| e.form).collect();
    assert_eq!(
        forms,
        vec![
            EntryForm::Receipt,
            EntryForm::Receipt,
            EntryForm::Receipt,
            EntryForm::Whole,
        ]
    );
    assert_eq!(sel.counts.older, 3);
}

// ---------------------------------------------------------------- the job

fn main_keys() -> Vec<Key> {
    let u = unit();
    vec![Key::unit_part(&u, &Part::state())]
}

fn part_keys() -> Vec<Key> {
    let u = unit();
    vec![
        Key::unit_part(&u, &Part::backlog()),
        Key::unit_part(&u, &Part::knowledge()),
        Key::unit_part(&u, &Part::journal()),
    ]
}

fn load_job() -> Job {
    Job::Load(Load {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    })
}

fn main_data() -> Data {
    let mut data = Data::new();
    group(&mut data, main_keys(), vec![Some(state())]);
    group(
        &mut data,
        part_keys(),
        vec![
            Some(b"@task one\n  STATUS: DONE\n  OBJECTIVE: \"the first\"\n".to_vec()),
            Some(
                b"@finding OLD\n  SUMMARY ::\n    old\n\n@finding NEW\n  SUPERSEDES: OLD (x)\n  SUMMARY ::\n    new\n"
                    .to_vec(),
            ),
            Some(b"@entry r\n  WHAT: \"backlog/one: DONE (e)\"\n".to_vec()),
        ],
    );
    data
}

#[test]
fn the_load_job_asks_the_state_then_the_three_parts_and_answers_the_selection_and_wire() {
    let mut data = Data::new();
    let d = decide_load(
        match &load_job() {
            Job::Load(j) => j,
            _ => panic!("the load job"),
        },
        &data,
    );
    assert_eq!(lacked(d), Lacked::Group { keys: main_keys() });
    group(&mut data, main_keys(), vec![Some(state())]);
    let d = decide_load(
        match &load_job() {
            Job::Load(j) => j,
            _ => panic!("expected the load job"),
        },
        &data,
    );
    assert_eq!(lacked(d), Lacked::Group { keys: part_keys() });
    let data = main_data();
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let plan = planned(decide_load(j, &data));
    assert!(plan.writes.is_empty());
    let answer = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::Loaded {
            wire, selection, ..
        }) => (wire, selection),
        other => panic!("expected a loaded answer, got {other:?}"),
    };
    assert!(answer.0.starts_with(b"{\"unit\":\"u\",\"state\":"));
    assert!(answer.0.ends_with(b"]}"));
    assert_eq!(answer.1.tasks[0].form, TaskForm::OneLine);
    assert_eq!(answer.1.counts.done, 1);
    assert_eq!(answer.1.counts.left_out, 1);
}

#[test]
fn a_failed_state_call_is_read_once_more_as_todays_fallback_did() {
    let mut data = Data::new();
    data.add(Ask::Group {
        keys: main_keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let Job::Load(j) = load_job() else {
        panic!("expected the load job")
    };
    let first = decide_load(&j, &data);
    assert_eq!(lacked(first), Lacked::Group { keys: main_keys() });
    group(&mut data, main_keys(), vec![Some(state())]);
    let second = decide_load(&j, &data);
    assert_eq!(lacked(second), Lacked::Group { keys: part_keys() });
}

#[test]
fn a_failed_state_read_twice_is_a_storage_refusal_with_its_code_and_line() {
    let mut data = Data::new();
    let failed = GroupAnswer::Failed(ReadFailed {
        code: 2,
        line: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
    });
    data.add(Ask::Group {
        keys: main_keys(),
        answer: failed.clone(),
    });
    data.add(Ask::Group {
        keys: main_keys(),
        answer: failed,
    });
    let Job::Load(j) = load_job() else {
        panic!("expected the load job")
    };
    let r = refused(decide_load(&j, &data));
    assert_eq!(r.function, Function::SessionLoad);
    assert_eq!(r.code.as_bytes(), ERR_STORAGE_READ.as_bytes());
    match r.kind {
        RefusalKind::ReadFailed { call, code, .. } => {
            assert_eq!(call, ReadCall::Get);
            assert_eq!(code, 2);
        }
        other => panic!("expected a read refusal, got {other:?}"),
    }
}

#[test]
fn a_missing_state_is_unit_not_found_and_a_failed_parts_group_is_its_own_refusal() {
    let mut data = Data::new();
    group(&mut data, main_keys(), vec![None]);
    let Job::Load(j) = load_job() else {
        panic!("expected the load job")
    };
    let r = refused(decide_load(&j, &data));
    assert_eq!(r.code.as_bytes(), ERR_ENTITY_NOT_FOUND.as_bytes());
    assert!(matches!(r.kind, RefusalKind::UnitNotFound { .. }));

    let mut data = Data::new();
    group(&mut data, main_keys(), vec![Some(state())]);
    data.add(Ask::Group {
        keys: part_keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 127,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_load(&j, &data));
    match r.kind {
        RefusalKind::ReadFailed { code, .. } => assert_eq!(code, 127),
        other => panic!("expected a read refusal, got {other:?}"),
    }
}

fn unit_key(u: &str, part: &str) -> Key {
    Key::new(format!("{u}/{part}").into_bytes())
}

fn state_with_refs(refs: &[&str]) -> Vec<u8> {
    format!(
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a load\"\nrepos: [alpha]\nref_sessions: [{}]\n",
        refs.join(", ")
    )
    .into_bytes()
}

/// A loop over a fixed namespace for the load jobs: answers every group lack the decision names,
/// records each call's keys in order, and counts the deciding rounds. A named group fails once,
/// as a failed storage call, so a fallback path's smaller asks are read next.
fn drive_grouped(
    decide: impl Fn(&Data) -> Decision,
    values: &[(String, Vec<u8>)],
    fail_group: Option<&[String]>,
) -> (Data, usize, Vec<Vec<Key>>, Decision) {
    let mut data = Data::new();
    let mut calls: Vec<Vec<Key>> = Vec::new();
    let mut rounds = 0usize;
    let mut failed = false;
    loop {
        rounds += 1;
        assert!(rounds < 1_000, "the decision never finished");
        match decide(&data) {
            d @ Decision::Planned(_) | d @ Decision::Refused(_) => return (data, rounds, calls, d),
            Decision::Lacked(Lacked::Group { keys }) => {
                let names: Vec<String> = keys
                    .iter()
                    .map(|k| String::from_utf8_lossy(k.as_bytes()).to_string())
                    .collect();
                let want_fail = !failed && fail_group.is_some_and(|f| f == names.as_slice());
                let answer = if want_fail {
                    failed = true;
                    GroupAnswer::Failed(ReadFailed {
                        code: 2,
                        line: b"store.get: error: cannot read (ERR_STORAGE_READ)\n".to_vec(),
                    })
                } else {
                    GroupAnswer::Keys(
                        keys.iter()
                            .map(|k| {
                                values
                                    .iter()
                                    .find(|(n, _)| n.as_bytes() == k.as_bytes())
                                    .map(|(_, v)| v.clone())
                            })
                            .collect(),
                    )
                };
                calls.push(keys.clone());
                data.add(Ask::Group { keys, answer });
            }
            other => panic!("an unexpected decision {other:?}"),
        }
    }
}

fn load_values(u: &str) -> Vec<(String, Vec<u8>)> {
    vec![
        (
            format!("{u}/backlog"),
            b"@task one\n  STATUS: TODO\n  OBJECTIVE: \"one\"\n".to_vec(),
        ),
        (
            format!("{u}/knowledge"),
            b"@finding A\n  SUMMARY ::\n    a\n".to_vec(),
        ),
        (
            format!("{u}/journal"),
            b"@entry e\n  ANCHOR: A1\n  WHAT: \"backlog/one: DONE (e)\"\n  THREAD: none\n".to_vec(),
        ),
    ]
}

// UD-10 [the-record-r1]
#[test]
fn the_load_job_keeps_main_s_read_order_and_rounds_with_refs_and_an_absent_ref() {
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = vec![("u/state".to_string(), state_with_refs(&["r1", "r2", "r3"]))];
    values.extend(load_values("u"));
    for r in ["r1", "r3"] {
        values.push((format!("{r}/state"), state()));
        values.extend(load_values(r));
    }
    // each reference unit carries its own finding so a pick from another unit shows
    for (name, value) in &mut values {
        match name.as_str() {
            "r1/knowledge" => {
                *value = b"@finding R1\n  SUMMARY ::\n    r1 only\n".to_vec();
            }
            "r3/knowledge" => {
                *value = b"@finding R3\n  SUMMARY ::\n    r3 only\n".to_vec();
            }
            _ => {}
        }
    }
    let (data, rounds, calls, decision) = drive_grouped(|d| decide_load(j, d), &values, None);
    planned(decision);
    let u = unit();
    let want: Vec<Vec<Key>> = vec![
        vec![Key::unit_part(&u, &Part::state())],
        part_keys(),
        vec![unit_key("r1", "state")],
        vec![
            unit_key("r1", "state"),
            unit_key("r1", "backlog"),
            unit_key("r1", "knowledge"),
            unit_key("r1", "journal"),
        ],
        vec![unit_key("r2", "state")],
        vec![unit_key("r3", "state")],
        vec![
            unit_key("r3", "state"),
            unit_key("r3", "backlog"),
            unit_key("r3", "knowledge"),
            unit_key("r3", "journal"),
        ],
    ];
    assert_eq!(calls, want);
    assert_eq!(rounds, 8);
    let answer = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::Loaded {
            wire, selection, ..
        }) => (wire, selection),
        other => panic!("expected a loaded answer, got {other:?}"),
    };
    assert_eq!(answer.1.refs.len(), 3);
    assert_eq!(answer.1.refs[0].unit, b"r1".to_vec());
    assert_eq!(answer.1.refs[1].unit, b"r2".to_vec());
    assert_eq!(answer.1.refs[2].unit, b"r3".to_vec());
    assert!(answer.1.refs[0].present);
    assert!(!answer.1.refs[1].present);
    assert!(answer.1.refs[2].present);
    let wire = String::from_utf8_lossy(&answer.0);
    assert!(wire.contains("\"unit\":\"r2\",\"present\":false"));
    let r1_at = wire.find("\"unit\":\"r1\"").expect("r1's ref object");
    let r3_at = wire.find("\"unit\":\"r3\"").expect("r3's ref object");
    let r1 = &wire[r1_at..r3_at];
    let r3 = &wire[r3_at..];
    assert!(
        r1.contains("r1 only") && !r1.contains("r3 only"),
        "r1's read stays inside its unit: {wire}"
    );
    assert!(
        r3.contains("r3 only") && !r3.contains("r1 only"),
        "r3's read stays inside its unit: {wire}"
    );
}

#[test]
fn a_failed_four_key_ref_group_falls_back_to_the_state_and_three_parts_in_today_s_order() {
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = vec![("u/state".to_string(), state_with_refs(&["r1"]))];
    values.extend(load_values("u"));
    values.push(("r1/state".to_string(), state()));
    values.extend(load_values("r1"));
    let fail = vec![
        "r1/state".to_string(),
        "r1/backlog".to_string(),
        "r1/knowledge".to_string(),
        "r1/journal".to_string(),
    ];
    let (data, rounds, calls, decision) =
        drive_grouped(|d| decide_load(j, d), &values, Some(&fail));
    planned(decision);
    let u = unit();
    let want: Vec<Vec<Key>> = vec![
        vec![Key::unit_part(&u, &Part::state())],
        part_keys(),
        vec![unit_key("r1", "state")],
        vec![
            unit_key("r1", "state"),
            unit_key("r1", "backlog"),
            unit_key("r1", "knowledge"),
            unit_key("r1", "journal"),
        ],
        vec![unit_key("r1", "state")],
        vec![unit_key("r1", "backlog")],
        vec![unit_key("r1", "knowledge")],
        vec![unit_key("r1", "journal")],
    ];
    assert_eq!(calls, want);
    assert_eq!(rounds, 9);
    let answer = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::Loaded {
            wire, selection, ..
        }) => (wire, selection),
        other => panic!("expected a loaded answer, got {other:?}"),
    };
    assert_eq!(answer.1.refs.len(), 1);
    assert!(answer.1.refs[0].present);
    assert!(String::from_utf8_lossy(&answer.0).contains("\"unit\":\"r1\",\"present\":true"));
}

// TC24 [the-engine-r9]
#[test]
fn a_missing_main_unit_refuses_after_its_state_call_and_a_malformed_one_reads_nothing() {
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let (_, rounds, calls, decision) = drive_grouped(|d| decide_load(j, d), &[], None);
    let r = refused(decision);
    assert_eq!(r.code.as_bytes(), ERR_ENTITY_NOT_FOUND.as_bytes());
    assert!(matches!(r.kind, RefusalKind::UnitNotFound { .. }));
    assert_eq!(calls, vec![main_keys()]);
    assert_eq!(rounds, 2);

    for malformed in [b"bad unit".as_slice(), b"../escape".as_slice()] {
        let bad = Job::Load(Load {
            caller: Caller::default(),
            unit: malformed.to_vec(),
        });
        let Job::Load(bj) = &bad else {
            panic!("expected the load job")
        };
        let (_, rounds, calls, decision) = drive_grouped(|d| decide_load(bj, d), &[], None);
        let r = refused(decision);
        assert_eq!(r.function, Function::SessionLoad);
        assert_eq!(r.code.as_bytes(), ERR_INVALID_ARGUMENT.as_bytes());
        assert_eq!(
            r.kind,
            RefusalKind::MalformedUnit {
                unit: malformed.to_vec()
            }
        );
        assert!(calls.is_empty(), "a malformed unit reads nothing");
        assert_eq!(rounds, 1);
    }
}

#[test]
fn the_refs_form_keeps_main_s_read_order_and_rounds_for_several_units() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec(), b"b".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = Vec::new();
    for u in ["a", "b"] {
        values.push((format!("{u}/state"), state()));
        values.extend(load_values(u));
    }
    let (data, rounds, calls, decision) = drive_grouped(|d| decide_load_refs(j, d), &values, None);
    planned(decision);
    let want: Vec<Vec<Key>> = vec![
        vec![unit_key("a", "state")],
        vec![unit_key("b", "state")],
        vec![
            unit_key("a", "state"),
            unit_key("a", "backlog"),
            unit_key("a", "knowledge"),
            unit_key("a", "journal"),
        ],
        vec![
            unit_key("b", "state"),
            unit_key("b", "backlog"),
            unit_key("b", "knowledge"),
            unit_key("b", "journal"),
        ],
    ];
    assert_eq!(calls, want);
    assert_eq!(rounds, 5);
    let answer = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::RefLoaded { wire, selection }) => (wire, selection),
        other => panic!("expected a ref answer, got {other:?}"),
    };
    assert_eq!(answer.1.refs.len(), 2);
    assert!(answer.1.refs[0].present);
    assert!(answer.1.refs[1].present);
    assert!(answer
        .0
        .starts_with(b"{\"refs\":[{\"unit\":\"a\",\"present\":true"));
}

#[test]
fn a_missing_ref_unit_stops_at_its_state_and_reads_no_later_unit() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = Vec::new();
    for u in ["a", "c"] {
        values.push((format!("{u}/state"), state()));
        values.extend(load_values(u));
    }
    let (_, rounds, calls, decision) = drive_grouped(|d| decide_load_refs(j, d), &values, None);
    let r = refused(decision);
    assert_eq!(r.code.as_bytes(), ERR_ENTITY_NOT_FOUND.as_bytes());
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"b".to_vec()
        }
    );
    assert_eq!(
        calls,
        vec![vec![unit_key("a", "state")], vec![unit_key("b", "state")]]
    );
    assert_eq!(rounds, 3);
}

#[test]
fn a_failed_four_key_ref_group_in_the_refs_form_falls_back_in_today_s_order() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = vec![("a/state".to_string(), state())];
    values.extend(load_values("a"));
    let fail = vec![
        "a/state".to_string(),
        "a/backlog".to_string(),
        "a/knowledge".to_string(),
        "a/journal".to_string(),
    ];
    let (data, rounds, calls, decision) =
        drive_grouped(|d| decide_load_refs(j, d), &values, Some(&fail));
    planned(decision);
    let want: Vec<Vec<Key>> = vec![
        vec![unit_key("a", "state")],
        vec![
            unit_key("a", "state"),
            unit_key("a", "backlog"),
            unit_key("a", "knowledge"),
            unit_key("a", "journal"),
        ],
        vec![unit_key("a", "state")],
        vec![unit_key("a", "backlog")],
        vec![unit_key("a", "knowledge")],
        vec![unit_key("a", "journal")],
    ];
    assert_eq!(calls, want);
    assert_eq!(rounds, 7);
    let answer = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::RefLoaded { wire, selection }) => (wire, selection),
        other => panic!("expected a ref answer, got {other:?}"),
    };
    assert_eq!(answer.1.refs.len(), 1);
    assert!(answer.1.refs[0].present);
    assert_eq!(answer.1.refs[0].entries.len(), 1);
    assert!(String::from_utf8_lossy(&answer.0).contains("\"board\":"));
}

#[test]
fn a_failed_state_group_in_the_refs_form_refuses_without_a_retry() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let fail = vec!["a/state".to_string()];
    let (_, rounds, calls, decision) = drive_grouped(|d| decide_load_refs(j, d), &[], Some(&fail));
    let r = refused(decision);
    assert_eq!(r.code.as_bytes(), ERR_STORAGE_READ.as_bytes());
    assert!(matches!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            ..
        }
    ));
    assert_eq!(calls, vec![vec![unit_key("a", "state")]]);
    assert_eq!(rounds, 2);
}

// ---------------------------------------------------------------- the refs form

fn ref_keys(r: &str) -> Vec<Key> {
    let ru = Unit::new(r.as_bytes()).expect("the ref unit");
    vec![Key::unit_part(&ru, &Part::state())]
}

fn ref_parts(r: &str) -> Vec<Key> {
    let ru = Unit::new(r.as_bytes()).expect("the ref unit");
    vec![
        Key::unit_part(&ru, &Part::state()),
        Key::unit_part(&ru, &Part::backlog()),
        Key::unit_part(&ru, &Part::knowledge()),
        Key::unit_part(&ru, &Part::journal()),
    ]
}

#[test]
fn the_refs_form_reads_every_state_before_every_part_and_refuses_the_first_absent() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec(), b"b".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let mut data = Data::new();
    assert_eq!(
        lacked(decide_load_refs(j, &data)),
        Lacked::Group {
            keys: ref_keys("a")
        }
    );
    group(&mut data, ref_keys("a"), vec![Some(state())]);
    assert_eq!(
        lacked(decide_load_refs(j, &data)),
        Lacked::Group {
            keys: ref_keys("b")
        }
    );
    group(&mut data, ref_keys("b"), vec![None]);
    let r = refused(decide_load_refs(j, &data));
    assert!(matches!(r.kind, RefusalKind::UnitNotFound { .. }));
}

#[test]
fn the_refs_form_answers_the_ref_selection_and_the_refload_wire() {
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"a".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load job")
    };
    let mut data = Data::new();
    group(&mut data, ref_keys("a"), vec![Some(state())]);
    group(
        &mut data,
        ref_parts("a"),
        vec![
            Some(state()),
            Some(b"@task one\n  STATUS: TODO\n  OBJECTIVE: \"one\"\n".to_vec()),
            Some(
                b"@finding OLD\n  SUMMARY ::\n    old\n\n@finding NEW\n  SUPERSEDES: OLD (x)\n  SUMMARY ::\n    new\n"
                    .to_vec(),
            ),
            Some(b"@entry r\n  WHAT: \"backlog/one: DONE (e)\"\n".to_vec()),
        ],
    );
    let plan = planned(decide_load_refs(j, &data));
    let answer = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RefLoaded { wire, selection }) => (wire, selection),
        other => panic!("expected a ref answer, got {other:?}"),
    };
    assert!(answer
        .0
        .starts_with(b"{\"refs\":[{\"unit\":\"a\",\"present\":true"));
    assert_eq!(answer.1.refs.len(), 1);
    assert_eq!(answer.1.refs[0].counts.left_out, 1);
    assert_eq!(answer.1.refs[0].counts.older, 0);
}

// ---------------------------------------------------------------- the page plan

fn tagged(section: &str, lines: &[String]) -> String {
    lines.iter().map(|l| format!("{section}\t{l}\n")).collect()
}

#[test]
fn the_page_plan_splits_a_section_between_its_blocks_and_names_each_span() {
    let mut lines = vec!["status: ACTIVE".to_string()];
    let mut blocks = Vec::new();
    for b in 0..4 {
        blocks.push(format!("@task task-{b}"));
        for i in 0..(LINE_TARGET / 2) {
            blocks.push(format!("  row {i}"));
        }
    }
    lines.extend(blocks);
    let plan = paginate(tagged("backlog", &lines).as_bytes());
    assert_eq!(plan.total(), lines.len());
    assert_eq!(plan.sections.len(), 1);
    assert_eq!(plan.sections[0].name, b"backlog".to_vec());
    assert_eq!(plan.sections[0].first, 1);
    assert_eq!(plan.sections[0].last, lines.len());
    assert!(plan.count() >= 3);
    assert_eq!(plan.sections[0].from, 1);
    assert_eq!(plan.sections[0].to, plan.count());
    for (i, p) in plan.pages.iter().enumerate() {
        assert!(p.first <= p.last);
        if i > 0 {
            assert_eq!(p.first, plan.pages[i - 1].last + 1);
            assert!(plan.lines[p.first - 1].starts_with(b"@task "));
        }
    }
}

#[test]
fn an_empty_tagged_text_plans_no_page() {
    let plan = paginate(b"");
    assert!(plan.is_empty());
    assert_eq!(plan.count(), 0);
}

#[test]
fn one_block_past_both_budgets_keeps_its_own_page_whole() {
    let mut lines = vec!["status: ACTIVE".to_string()];
    lines.push("@task huge".to_string());
    for i in 0..900 {
        lines.push(format!("  row {i} with a long body"));
    }
    lines.push("@task small".to_string());
    lines.push("  row small".to_string());
    let plan = paginate(tagged("backlog", &lines).as_bytes());
    assert_eq!(plan.count(), 3);
    assert_eq!(plan.pages[1].first, 2);
    assert_eq!(plan.pages[1].last, 902);
    assert_eq!(plan.pages[2].first, 903);
}

#[test]
fn the_ref_arts_read_the_same_rules_and_the_selection_carries_their_picks() {
    let refs = vec![RefArts {
        unit: b"r".to_vec(),
        present: true,
        backlog: Art::value(true, b"@task one\n  STATUS: TODO\n  OBJECTIVE: \"one\"\n", Some(BlockKind::Backlog)),
        knowledge: Art::value(
            true,
            b"@finding A\n  SUMMARY ::\n    a\n\n@finding B\n  SUPERSEDES: A (x)\n  SUMMARY ::\n    b\n",
            Some(BlockKind::Knowledge),
        ),
        journal: Art::value(
            true,
            b"@entry r-one\n  WHAT: \"backlog/t: DONE (e)\"\n",
            Some(BlockKind::Journal),
        ),
    }];
    let sel = select(&arts(), &refs);
    assert_eq!(sel.refs.len(), 1);
    assert_eq!(sel.refs[0].unit, b"r".to_vec());
    assert_eq!(sel.refs[0].counts.left_out, 1);
    assert_eq!(sel.refs[0].counts.older, 0);
    assert_eq!(sel.refs[0].entries.len(), 1);
}
