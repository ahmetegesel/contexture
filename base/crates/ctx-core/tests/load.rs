//! The load's selection and page plan called with data: a unit with finished tasks, old receipts,
//! and a superseded finding; the read job's asks, its one retry, and its refusals; the refs form's
//! order; and the page split. Nothing here starts a program or reads a file.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Part, Plan, ReadCall,
    ReadFailed, Refusal, RefusalKind, Unit, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, FindingList, Job, Load, LoadRefs};
use ctx_core::load::{
    decide_load, decide_load_refs, paginate, select, Arts, EntryForm, FindingForm, RefArts,
    TaskForm, LINE_TARGET,
};
use ctx_core::model::{Art, BlockKind, Kind};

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

// T1 [the-record-r-agqjp]
// T9 [the-record-r-agqjp]
// R1 [the-record-r8]
// R2 [the-record-r8]
// R3 [the-record-r8]
// R4 [the-record-r8]
// R5 [the-record-r-agqjp]
// R7 [the-record-r8]
// R8 [the-record-r8]
// S1 [the-record-r14]
// S2 [the-record-r14]
// S3 [the-record-r14]
// S5 [the-record-r14]
// S6 [the-record-r14]
// S7 [the-record-r14]
// S8 [the-record-r14]
// S9 [the-record-r14]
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

// R1 [the-record-r8]
// R2 [the-record-r8]
// R3 [the-record-r8]
// R4 [the-record-r8]
// R5 [the-record-r-agqjp]
// R7 [the-record-r8]
// R8 [the-record-r8]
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

// TC28 [the-record-r11]
// TC03 [the-record-r1]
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
// R-b [the-record-r14]
#[test]
fn a_missing_main_unit_refuses_after_its_state_call_and_a_malformed_one_reads_nothing() {
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let (_, rounds, calls, decision) = drive_grouped(|d| decide_load(j, d), &[], None);
    let r = refused(decision);
    assert_eq!(r.code.as_bytes(), ERR_ENTITY_NOT_FOUND.as_bytes());
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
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

// TC65 [the-record-r1]
// F-REF-UNIT [the-record-r1]
// F-REFS-FORM [the-record-r14]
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

#[test]
fn the_main_load_fetches_every_state_ref_session_as_a_reference_unit() {
    let job = load_job();
    let Job::Load(j) = &job else {
        panic!("expected the load job")
    };
    let mut values = vec![("u/state".to_string(), state_with_refs(&["r1", "r2"]))];
    values.extend(load_values("u"));
    for r in ["r1", "r2"] {
        values.push((format!("{r}/state"), state()));
        values.extend(load_values(r));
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
        vec![
            unit_key("r2", "state"),
            unit_key("r2", "backlog"),
            unit_key("r2", "knowledge"),
            unit_key("r2", "journal"),
        ],
    ];
    assert_eq!(calls, want);
    assert_eq!(rounds, 7);
    let answer = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::Loaded {
            wire, selection, ..
        }) => (wire, selection),
        other => panic!("expected a loaded answer, got {other:?}"),
    };
    assert_eq!(answer.1.refs.len(), 2);
    assert_eq!(answer.1.refs[0].unit, b"r1".to_vec());
    assert_eq!(answer.1.refs[1].unit, b"r2".to_vec());
    assert!(answer.1.refs.iter().all(|r| r.present));
    let wire = String::from_utf8_lossy(&answer.0);
    assert!(wire.contains("\"unit\":\"r1\",\"present\":true"), "{wire}");
    assert!(wire.contains("\"unit\":\"r2\",\"present\":true"), "{wire}");
}

// ---------------------------------------------------------------- the page plan

fn tagged(section: &str, lines: &[String]) -> String {
    lines.iter().map(|l| format!("{section}\t{l}\n")).collect()
}

// F2 [the-record-r-agqjp]
// F3 [the-record-r-agqjp]
// F4 [the-record-r-agqjp]
// F5 [the-record-r-agqjp]
// P [the-record-r-agqjp]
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

// F2 [the-record-r-agqjp]
// F3 [the-record-r-agqjp]
// F4 [the-record-r-agqjp]
// F5 [the-record-r-agqjp]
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

// F2 [the-record-r-agqjp]
// F3 [the-record-r-agqjp]
// F4 [the-record-r-agqjp]
// F5 [the-record-r-agqjp]
// F-REF-UNIT [the-record-r1]
// R6 [the-record-r8]
// S1 [the-record-r14]
// S2 [the-record-r14]
// S3 [the-record-r14]
// S5 [the-record-r14]
// S7 [the-record-r14]
// S8 [the-record-r14]
// S9 [the-record-r14]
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

// ---------------------------------------------------------------- reading assertions added by core-tests-reading-assertions

fn arts_of(backlog: &str, knowledge: &str, journal: &str) -> Arts {
    Arts {
        state: Art::value(true, &state(), None),
        backlog: Art::value(true, backlog.as_bytes(), Some(BlockKind::Backlog)),
        knowledge: Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge)),
        journal: Art::value(true, journal.as_bytes(), Some(BlockKind::Journal)),
    }
}

fn board_wire_of(backlog: &[u8], journal: &[u8]) -> Vec<u8> {
    let u = unit();
    let keys = vec![
        Key::unit_part(&u, &Part::state()),
        Key::unit_part(&u, &Part::backlog()),
        Key::unit_part(&u, &Part::journal()),
    ];
    let d = Data::with(vec![
        Ask::Group {
            keys,
            answer: GroupAnswer::Keys(vec![
                Some(state()),
                Some(backlog.to_vec()),
                Some(journal.to_vec()),
            ]),
        },
        Ask::RhythmInForce {
            name: None,
            answer: ctx_core::contract::RhythmInForce::Absent,
        },
    ]);
    let job = ctx_core::job::Board {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    };
    ctx_core::board::answer_board(&job, &d, &Plan::read(), &Landing::all())
        .expect("the board answers")
        .wire()
}

fn receipt_journal_five() -> String {
    "@entry 1999-12-31-r1\n  WHAT: \"backlog/t1: DONE (e1)\"\n\n@entry 1999-12-31-r2\n  WHAT: \"backlog/t2: DONE (e2)\"\n\n@entry 1999-12-31-r3\n  WHAT: \"backlog/t3: DONE (e3)\"\n\n@entry 1999-12-31-r4\n  WHAT: \"backlog/t4: DONE (e4)\"\n\n@entry 1999-12-31-r5\n  WHAT: \"backlog/t5: DONE (e5)\"\n".to_string()
}

// R1 [the-record-r8]
#[test]
fn five_live_receipts_keep_the_newest_three_whole_and_the_older_two_short() {
    let journal = receipt_journal_five();
    let sel = select(&arts_of("", "", &journal), &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Receipt),
            (3, EntryForm::Whole),
            (4, EntryForm::Whole),
            (5, EntryForm::Whole),
        ]
    );
    assert_eq!(sel.counts.older, 2);
    assert_eq!(sel.counts.done, 0);
    assert_eq!(sel.counts.left_out, 0);
}

// R5 [the-record-r-agqjp]
#[test]
fn the_receipt_footer_count_is_exactly_the_older_receipt_picks() {
    let five = receipt_journal_five();
    let sel = select(&arts_of("", "", &five), &[]);
    let shortened = sel
        .entries
        .iter()
        .filter(|e| e.form == EntryForm::Receipt)
        .count();
    assert_eq!(sel.counts.older, shortened);
    assert_eq!(sel.counts.older, 2);

    let closed = "@entry 1999-12-31-r1\n  WHAT: \"backlog/t1: DONE (e1)\"\n\n@entry 1999-12-31-r2\n  WHAT: \"backlog/t2: DONE (e2)\"\n  CLOSES: 1999-12-31-r1 (discarded: the later evidence stands)\n\n@entry 1999-12-31-r3\n  WHAT: \"backlog/t3: DONE (e3)\"\n\n@entry 1999-12-31-r4\n  WHAT: \"backlog/t4: DONE (e4)\"\n\n@entry 1999-12-31-r5\n  WHAT: \"backlog/t5: DONE (e5)\"\n";
    let sel = select(&arts_of("", "", closed), &[]);
    let shortened = sel
        .entries
        .iter()
        .filter(|e| e.form == EntryForm::Receipt)
        .count();
    assert_eq!(sel.counts.older, shortened);
    assert_eq!(sel.counts.older, 1);
    assert_eq!(
        sel.entries.len(),
        4,
        "the closed receipt is not a live pick"
    );
}

// R4 [the-record-r8]
#[test]
fn a_closed_receipt_is_not_live_never_picked_and_never_counted() {
    let journal = "@entry 1999-12-31-r1\n  WHAT: \"backlog/t1: DONE (e1)\"\n\n@entry 1999-12-31-r2\n  WHAT: \"backlog/t2: DONE (e2)\"\n  CLOSES: 1999-12-31-r1 (discarded: the later evidence stands)\n\n@entry 1999-12-31-r3\n  WHAT: \"backlog/t3: DONE (e3)\"\n\n@entry 1999-12-31-r4\n  WHAT: \"backlog/t4: DONE (e4)\"\n\n@entry 1999-12-31-r5\n  WHAT: \"backlog/t5: DONE (e5)\"\n";
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    assert_ne!(art.items[0].closed_by, 0, "the first receipt is closed");
    let sel = select(&arts_of("", "", journal), &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Whole),
            (3, EntryForm::Whole),
            (4, EntryForm::Whole),
        ],
        "four live receipts remain, the oldest one short and the newest three whole"
    );
    assert_eq!(sel.counts.older, 1);
}

// R2 [the-record-r8]
#[test]
fn a_reopened_and_recompleted_task_groups_by_the_what_and_keeps_the_third_whole() {
    let journal = "@entry 1999-12-31-repeat-completed\n  WHAT: \"backlog/repeat: DONE (the first evidence)\"\n\n@entry 1999-12-31-task-alpha-completed\n  WHAT: \"backlog/task-alpha: DONE (alpha)\"\n\n@entry 1999-12-31-repeat-completed-1\n  WHAT: \"backlog/repeat: DONE (the second evidence)\"\n\n@entry 1999-12-31-task-beta-completed\n  WHAT: \"backlog/task-beta: DONE (beta)\"\n\n@entry 1999-12-31-repeat-completed-1-1\n  WHAT: \"backlog/repeat: DONE (the third evidence)\"\n";
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    let sel = select(&arts_of("", "", journal), &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Whole),
            (3, EntryForm::Receipt),
            (4, EntryForm::Whole),
            (5, EntryForm::Whole),
        ],
        "the two older receipts of the repeated task shorten, the third stays whole"
    );
    assert_eq!(sel.counts.older, 2);
    let third = art
        .items
        .iter()
        .position(|it| it.slug() == b"1999-12-31-repeat-completed-1-1")
        .expect("the third generated slug");
    assert_eq!(
        art.items[third].what.as_deref(),
        Some(&b"backlog/repeat: DONE (the third evidence)"[..])
    );
    let shown =
        String::from_utf8_lossy(&ctx_core::model::entry_json(&art, third, false)).to_string();
    assert!(
        shown.contains("\"slug\":\"1999-12-31-repeat-completed-1-1\""),
        "{shown}"
    );
}

// R6 [the-record-r8]
#[test]
fn the_refs_form_and_ref_units_apply_the_newest_three_rule_while_the_board_keeps_every_entry_whole()
{
    let journal = "@entry 1999-12-31-r1\n  WHAT: \"backlog/t1: DONE (evidence one)\"\n\n@entry 1999-12-31-r2\n  WHAT: \"backlog/t2: DONE (evidence two)\"\n\n@entry 1999-12-31-r3\n  WHAT: \"backlog/t3: DONE (evidence three)\"\n\n@entry 1999-12-31-r4\n  WHAT: \"backlog/t4: DONE (evidence four)\"\n";
    let main = arts_of("", "", journal);
    let refs = vec![RefArts {
        unit: b"ref".to_vec(),
        present: true,
        backlog: Art::absent(),
        knowledge: Art::absent(),
        journal: Art::value(true, journal.as_bytes(), Some(BlockKind::Journal)),
    }];
    let want = vec![
        (1, EntryForm::Receipt),
        (2, EntryForm::Whole),
        (3, EntryForm::Whole),
        (4, EntryForm::Whole),
    ];
    let sel = select(&main, &refs);
    let main_forms: Vec<(usize, EntryForm)> =
        sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(main_forms, want);
    assert_eq!(sel.counts.older, 1);
    let ref_forms: Vec<(usize, EntryForm)> = sel.refs[0]
        .entries
        .iter()
        .map(|e| (e.ordinal, e.form))
        .collect();
    assert_eq!(ref_forms, want);
    assert_eq!(sel.refs[0].counts.older, 1);

    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"ref".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load refs job")
    };
    let mut d = Data::new();
    group(&mut d, ref_keys("ref"), vec![Some(state())]);
    group(
        &mut d,
        ref_parts("ref"),
        vec![Some(state()), None, None, Some(journal.as_bytes().to_vec())],
    );
    let plan = planned(decide_load_refs(j, &d));
    let selection = match job.answer(&d, &plan, &Landing::all()) {
        Some(Answer::RefLoaded { selection, .. }) => selection,
        other => panic!("expected a ref answer, got {other:?}"),
    };
    let refs_form_forms: Vec<(usize, EntryForm)> = selection.refs[0]
        .entries
        .iter()
        .map(|e| (e.ordinal, e.form))
        .collect();
    assert_eq!(refs_form_forms, want);
    assert_eq!(selection.refs[0].counts.older, 1);

    let board = board_wire_of(b"", journal.as_bytes());
    let board_text = String::from_utf8_lossy(&board).to_string();
    assert_eq!(
        board_text.matches("\"kind\":\"entry\",\"slug\":\"").count(),
        4,
        "the direct board carries every live entry whole: {board_text}"
    );
    for what in [
        "backlog/t1: DONE (evidence one)",
        "backlog/t2: DONE (evidence two)",
        "backlog/t3: DONE (evidence three)",
        "backlog/t4: DONE (evidence four)",
    ] {
        assert!(
            board_text.contains(what),
            "the board keeps {what}: {board_text}"
        );
    }
}

// R7 [the-record-r8]
#[test]
fn a_legacy_receipt_without_an_anchor_reads_null_and_one_before_an_anchor_keeps_one_newline() {
    let journal = "@entry 1999-12-31-legacy-receipt\n  WHAT: \"backlog/legacy-task: DONE (the legacy evidence)\"\n\n@entry 1999-12-31-before-completed\n  ANCHOR: A1\n  WHAT: \"backlog/before-task: DONE (the before evidence)\"\n\n@anchor A2 1999-12-31\n\n@entry 1999-12-31-mid-one-completed\n  ANCHOR: A2\n  WHAT: \"backlog/mid-one-task: DONE (the mid one evidence)\"\n\n@entry 1999-12-31-newest-completed\n  ANCHOR: A2\n  WHAT: \"backlog/newest-task: DONE (the newest evidence)\"\n";
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    let legacy = art
        .items
        .iter()
        .position(|it| it.slug() == b"1999-12-31-legacy-receipt")
        .expect("the legacy receipt");
    assert_eq!(art.items[legacy].anchor, None);
    let legacy_json =
        String::from_utf8_lossy(&ctx_core::model::entry_json(&art, legacy, false)).to_string();
    assert!(
        legacy_json.contains("\"slug\":\"1999-12-31-legacy-receipt\"")
            && legacy_json.contains("\"anchor\":null"),
        "{legacy_json}"
    );
    let before = art
        .items
        .iter()
        .position(|it| it.slug() == b"1999-12-31-before-completed")
        .expect("the receipt before the anchor");
    assert_eq!(art.items[before].anchor.as_deref(), Some(&b"A1"[..]));
    assert_eq!(ctx_core::model::next_kind(&art, before), Some(Kind::Anchor));
    let before_text =
        ctx_core::model::item_text(&art.items[before], ctx_core::model::next_kind(&art, before));
    assert!(
        before_text.ends_with(b"\n"),
        "{:?}",
        String::from_utf8_lossy(&before_text)
    );
    assert!(
        !before_text.ends_with(b"\n\n"),
        "one newline before an anchor"
    );
    let mid = art
        .items
        .iter()
        .position(|it| it.slug() == b"1999-12-31-mid-one-completed")
        .expect("the mid receipt");
    assert_eq!(ctx_core::model::next_kind(&art, mid), Some(Kind::Entry));
    let mid_text =
        ctx_core::model::item_text(&art.items[mid], ctx_core::model::next_kind(&art, mid));
    assert!(
        mid_text.ends_with(b"\n\n"),
        "the canonical entry separator is blank"
    );

    let sel = select(&arts_of("", "", journal), &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Whole),
            (3, EntryForm::Whole),
            (4, EntryForm::Whole),
        ]
    );
    assert_eq!(sel.counts.older, 1);
}

// R8 [the-record-r8]
#[test]
fn a_long_evidence_cuts_at_the_first_colon_space_done_after_the_task_slug() {
    let long_a = "backlog/task-one: DONE (review at 3: DONE (a) and more (b: c), the tail stays long 0123456789 0123456789 0123456789)";
    let long_b = "backlog/task-one: DONE (second evidence: DONE (x) and (y: z))";
    let journal = format!(
        "@entry 1999-12-31-b\n  WHAT: \"backlog/task-two: DONE (evidence two)\"\n\n@entry 1999-12-31-c\n  WHAT: \"backlog/task-three: DONE (evidence three)\"\n\n@entry 1999-12-31-d\n  WHAT: \"backlog/task-four: DONE (evidence four)\"\n\n@entry 1999-12-31-a-long\n  WHAT: \"{long_a}\"\n\n@entry 1999-12-31-b-long\n  WHAT: \"{long_b}\"\n"
    );
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    assert_eq!(
        art.items[3].what.as_deref(),
        Some(long_a.as_bytes()),
        "the long evidence is stored whole"
    );
    let sel = select(&arts_of("", "", &journal), &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Receipt),
            (2, EntryForm::Whole),
            (3, EntryForm::Whole),
            (4, EntryForm::Receipt),
            (5, EntryForm::Whole),
        ],
        "both long receipts group under task-one; its newest stays whole, the other shortens"
    );
    assert_eq!(sel.counts.older, 2);
}

// S2 [the-record-r14]
#[test]
fn a_chain_of_two_supersessions_leaves_only_the_last_finding_and_counts_one_footer() {
    let knowledge = "@finding F_ONE\n  SUMMARY ::\n    first\n\n@finding F_TWO\n  SUPERSEDES: F_ONE (superseded)\n  SUMMARY ::\n    second\n\n@finding F_THREE\n  SUPERSEDES: F_TWO (superseded)\n  SUMMARY ::\n    third\n";
    let art = Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge));
    assert_eq!(art.successor(b"F_ONE"), Some(&b"F_TWO"[..]));
    assert_eq!(art.successor(b"F_TWO"), Some(&b"F_THREE"[..]));
    assert_eq!(art.successor(b"F_THREE"), None);
    let sel = select(&arts_of("", knowledge, ""), &[]);
    let picks: Vec<(usize, FindingForm)> =
        sel.findings.iter().map(|f| (f.ordinal, f.form)).collect();
    assert_eq!(
        picks,
        vec![
            (1, FindingForm::LeftOut),
            (2, FindingForm::LeftOut),
            (3, FindingForm::Whole),
        ]
    );
    assert_eq!(sel.counts.left_out, 2);
    let wire = String::from_utf8_lossy(&ctx_core::model::knowledge_json(&art)).to_string();
    assert!(
        wire.contains("\"name\":\"F_ONE\"")
            && wire.contains("\"superseded_by\":\"F_TWO\",\"active\":false"),
        "{wire}"
    );
    assert!(
        wire.contains("\"name\":\"F_TWO\"")
            && wire.contains("\"superseded_by\":\"F_THREE\",\"active\":false"),
        "{wire}"
    );
    assert!(
        wire.contains("\"name\":\"F_THREE\"")
            && wire.contains("\"superseded_by\":null,\"active\":true"),
        "{wire}"
    );
}

// S3 [the-record-r14]
#[test]
fn the_load_and_finding_list_active_name_the_same_set() {
    let knowledge = "@finding F_A\n  SUMMARY ::\n    a\n\n@finding F_B\n  SUPERSEDES: F_A (superseded)\n  SUMMARY ::\n    b\n\n@finding F_C\n  SUMMARY ::\n    c\n\n@finding F_D\n  SUPERSEDES: F_C (superseded)\n  SUMMARY ::\n    d\n\n@finding F_E\n  SUPERSEDES: F_D (superseded)\n  SUMMARY ::\n    e\n\n@finding F_LIVE\n  SUMMARY ::\n    live\n";
    let art = Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge));
    let sel = select(&arts_of("", knowledge, ""), &[]);
    let mut loaded: Vec<Vec<u8>> = sel
        .findings
        .iter()
        .filter(|p| p.form == FindingForm::Whole)
        .map(|p| art.items[p.ordinal - 1].name().to_vec())
        .collect();
    loaded.sort();

    let mut d = Data::new();
    group(
        &mut d,
        vec![Key::unit_part(&unit(), &Part::knowledge())],
        vec![Some(knowledge.as_bytes().to_vec())],
    );
    let job = FindingList {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        which: b"active".to_vec(),
    };
    let answer = ctx_core::findings::answer_finding_list(&job, &d, &Plan::read(), &Landing::all())
        .expect("the finding list answers");
    let mut listed: Vec<Vec<u8>> = match answer {
        Answer::FindingListed { findings, .. } => findings.iter().map(|f| f.name.clone()).collect(),
        other => panic!("expected the finding list answer, got {other:?}"),
    };
    listed.sort();
    assert_eq!(
        listed,
        vec![b"F_B".to_vec(), b"F_E".to_vec(), b"F_LIVE".to_vec()]
    );
    assert_eq!(loaded, listed);
}

// S5 [the-record-r14]
#[test]
fn the_refs_form_and_a_mounted_reference_unit_leave_the_superseded_finding_out_under_one_footer() {
    let knowledge = "@finding REF_OLD\n  SUMMARY ::\n    old\n\n@finding REF_NEW\n  SUPERSEDES: REF_OLD (superseded)\n  SUMMARY ::\n    new\n";
    let ref_arts = RefArts {
        unit: b"ref".to_vec(),
        present: true,
        backlog: Art::absent(),
        knowledge: Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge)),
        journal: Art::value(
            true,
            b"@entry 1999-12-31-r\n  WHAT: \"a note\"\n",
            Some(BlockKind::Journal),
        ),
    };
    let main_knowledge = "@finding READER_LIVE\n  SUMMARY ::\n    live\n";
    let main = arts_of("", main_knowledge, "");
    let sel = select(&main, std::slice::from_ref(&ref_arts));
    let picks: Vec<(usize, FindingForm)> = sel.refs[0]
        .findings
        .iter()
        .map(|f| (f.ordinal, f.form))
        .collect();
    assert_eq!(
        picks,
        vec![(1, FindingForm::LeftOut), (2, FindingForm::Whole)]
    );
    assert_eq!(sel.refs[0].counts.left_out, 1);

    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"ref".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load refs job")
    };
    let mut d = Data::new();
    group(&mut d, ref_keys("ref"), vec![Some(state())]);
    group(
        &mut d,
        ref_parts("ref"),
        vec![
            Some(state()),
            None,
            Some(knowledge.as_bytes().to_vec()),
            Some(b"@entry 1999-12-31-r\n  WHAT: \"a note\"\n".to_vec()),
        ],
    );
    let plan = planned(decide_load_refs(j, &d));
    let (wire, selection) = match job.answer(&d, &plan, &Landing::all()) {
        Some(Answer::RefLoaded { wire, selection }) => (wire, selection),
        other => panic!("expected a ref answer, got {other:?}"),
    };
    assert_eq!(selection.refs[0].counts.left_out, 1);
    let text = String::from_utf8_lossy(&wire).to_string();
    assert!(
        text.contains("\"name\":\"REF_OLD\"")
            && text.contains("\"superseded_by\":\"REF_NEW\",\"active\":false")
            && text.contains("\"name\":\"REF_NEW\""),
        "{text}"
    );
}

// S7 [the-record-r14]
#[test]
fn opaque_knowledge_renders_with_the_finding_and_never_counts_as_left_out() {
    let knowledge = "@finding ACTIVE_FINDING\n  SUMMARY ::\n    an active decision\n\n@note an opaque knowledge item\n  free text the grammar does not know as a finding\n";
    let art = Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge));
    let sel = select(&arts_of("", knowledge, ""), &[]);
    let picks: Vec<(usize, FindingForm)> =
        sel.findings.iter().map(|f| (f.ordinal, f.form)).collect();
    assert_eq!(picks, vec![(1, FindingForm::Whole)]);
    assert_eq!(sel.counts.left_out, 0);
    let wire = String::from_utf8_lossy(&ctx_core::model::knowledge_json(&art)).to_string();
    assert!(wire.contains("\"name\":\"ACTIVE_FINDING\""), "{wire}");
    assert!(
        wire.contains("\"kind\":\"opaque\"")
            && wire.contains("\"head\":\"@note an opaque knowledge item\""),
        "{wire}"
    );
}

// S8 [the-record-r14]
#[test]
fn an_opaque_item_beside_a_superseded_finding_leaves_the_old_finding_out_under_one_footer() {
    let knowledge = "@finding OLD_FINDING\n  SUMMARY ::\n    old\n\n@finding NEW_FINDING\n  SUPERSEDES: OLD_FINDING (superseded)\n  SUMMARY ::\n    new\n\n@note an opaque knowledge item\n  free text the grammar does not know as a finding\n";
    let art = Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge));
    let sel = select(&arts_of("", knowledge, ""), &[]);
    let picks: Vec<(usize, FindingForm)> =
        sel.findings.iter().map(|f| (f.ordinal, f.form)).collect();
    assert_eq!(
        picks,
        vec![(1, FindingForm::LeftOut), (2, FindingForm::Whole)]
    );
    assert_eq!(sel.counts.left_out, 1);
    let wire = String::from_utf8_lossy(&ctx_core::model::knowledge_json(&art)).to_string();
    assert!(wire.contains("\"kind\":\"opaque\""), "{wire}");
    assert!(
        wire.contains("\"head\":\"@note an opaque knowledge item\""),
        "{wire}"
    );
    assert!(
        wire.contains("\"name\":\"OLD_FINDING\"")
            && wire.contains("\"superseded_by\":\"NEW_FINDING\",\"active\":false")
            && wire.contains("\"name\":\"NEW_FINDING\""),
        "{wire}"
    );
}

// S9 [the-record-r14]
#[test]
fn the_refs_form_and_ref_units_render_opaque_knowledge_and_count_only_left_out_findings() {
    let superseded = "@finding REF_OLD\n  SUMMARY ::\n    old\n\n@finding REF_NEW\n  SUPERSEDES: REF_OLD (superseded)\n  SUMMARY ::\n    new\n\n@note an opaque knowledge item\n  free text the grammar does not know as a finding\n";
    let plain = "@finding ACTIVE_FINDING\n  SUMMARY ::\n    active\n\n@note an opaque knowledge item\n  free text the grammar does not know as a finding\n";
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units: vec![b"ref-a".to_vec(), b"ref-b".to_vec()],
    });
    let Job::LoadRefs(j) = &job else {
        panic!("expected the load refs job")
    };
    let journal = b"@entry 1999-12-31-r\n  WHAT: \"a note\"\n".to_vec();
    let mut d = Data::new();
    group(&mut d, ref_keys("ref-a"), vec![Some(state())]);
    group(&mut d, ref_keys("ref-b"), vec![Some(state())]);
    group(
        &mut d,
        ref_parts("ref-a"),
        vec![
            Some(state()),
            None,
            Some(superseded.as_bytes().to_vec()),
            Some(journal.clone()),
        ],
    );
    group(
        &mut d,
        ref_parts("ref-b"),
        vec![
            Some(state()),
            None,
            Some(plain.as_bytes().to_vec()),
            Some(journal),
        ],
    );
    let plan = planned(decide_load_refs(j, &d));
    let (wire, selection) = match job.answer(&d, &plan, &Landing::all()) {
        Some(Answer::RefLoaded { wire, selection }) => (wire, selection),
        other => panic!("expected a ref answer, got {other:?}"),
    };
    assert_eq!(selection.refs[0].counts.left_out, 1);
    assert_eq!(selection.refs[1].counts.left_out, 0);
    let first: Vec<(usize, FindingForm)> = selection.refs[0]
        .findings
        .iter()
        .map(|f| (f.ordinal, f.form))
        .collect();
    assert_eq!(
        first,
        vec![(1, FindingForm::LeftOut), (2, FindingForm::Whole)]
    );
    let second: Vec<(usize, FindingForm)> = selection.refs[1]
        .findings
        .iter()
        .map(|f| (f.ordinal, f.form))
        .collect();
    assert_eq!(second, vec![(1, FindingForm::Whole)]);
    let text = String::from_utf8_lossy(&wire).to_string();
    assert!(text.contains("\"name\":\"REF_OLD\""), "{text}");
    assert!(text.contains("\"name\":\"REF_NEW\""), "{text}");
    assert_eq!(
        text.matches("\"head\":\"@note an opaque knowledge item\"")
            .count(),
        2,
        "both reference knowledge documents carry their opaque item: {text}"
    );

    // the same picks for a mounted reference from the main load's selection
    let refs = [
        RefArts {
            unit: b"ref-a".to_vec(),
            present: true,
            backlog: Art::absent(),
            knowledge: Art::value(true, superseded.as_bytes(), Some(BlockKind::Knowledge)),
            journal: Art::absent(),
        },
        RefArts {
            unit: b"ref-b".to_vec(),
            present: true,
            backlog: Art::absent(),
            knowledge: Art::value(true, plain.as_bytes(), Some(BlockKind::Knowledge)),
            journal: Art::absent(),
        },
    ];
    let mounted = select(&arts_of("", "", ""), &refs);
    assert_eq!(mounted.refs[0].counts.left_out, 1);
    assert_eq!(mounted.refs[1].counts.left_out, 0);
    assert_eq!(
        mounted.refs[1].findings,
        vec![ctx_core::load::FindingPick {
            ordinal: 1,
            form: FindingForm::Whole
        }]
    );
}

// T9 [the-record-r-agqjp]
#[test]
fn a_statusless_task_stays_a_whole_block_and_never_takes_the_one_line_form() {
    let backlog = "@task statusless-task\n  OBJECTIVE: \"the statusless objective\"\n  DESCRIPTION ::\n    the statusless body\n\n@task done-line\n  STATUS: DONE\n  OBJECTIVE: \"the shipped objective\"\n";
    let art = Art::value(true, backlog.as_bytes(), Some(BlockKind::Backlog));
    let sel = select(&arts_of(backlog, "", ""), &[]);
    let picks: Vec<(usize, TaskForm)> = sel.tasks.iter().map(|t| (t.ordinal, t.form)).collect();
    assert_eq!(picks, vec![(1, TaskForm::Whole), (2, TaskForm::OneLine)]);
    let json = String::from_utf8_lossy(&ctx_core::model::task_json(&art, 0)).to_string();
    assert!(json.contains("\"slug\":\"statusless-task\""), "{json}");
    assert!(json.contains("\"status\":\"TODO\""), "{json}");
}

// F5 [the-record-r-agqjp]
#[test]
fn the_reference_units_sections_fill_the_same_page_plan() {
    let small = "ref ref-fill-a\tstatus: ACTIVE\nref ref-fill-a\tcurrent_anchor: A1\nref ref-fill-b\tstatus: ACTIVE\nref ref-fill-b\tcurrent_anchor: A1\n";
    let plan = paginate(small.as_bytes());
    assert_eq!(plan.count(), 1, "two small reference units fit one page");
    let names: Vec<Vec<u8>> = plan.sections.iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        names,
        vec![b"ref ref-fill-a".to_vec(), b"ref ref-fill-b".to_vec()]
    );
    assert_eq!(
        (
            plan.sections[0].first,
            plan.sections[0].last,
            plan.sections[0].from,
            plan.sections[0].to
        ),
        (1, 2, 1, 1)
    );
    assert_eq!(
        (
            plan.sections[1].first,
            plan.sections[1].last,
            plan.sections[1].from,
            plan.sections[1].to
        ),
        (3, 4, 1, 1)
    );
    assert_eq!(plan.pages[0].first, 1);
    assert_eq!(plan.pages[0].last, 4);
    assert_eq!(plan.pages[0].section, b"ref ref-fill-a".to_vec());

    let mut big = vec!["status: ACTIVE".to_string()];
    for b in 0..4 {
        big.push(format!("@entry e-{b}"));
        for i in 0..(LINE_TARGET / 2) {
            big.push(format!("  row {i}"));
        }
    }
    let mut text = tagged("ref ref-big", &big);
    text.push_str(&tagged(
        "ref ref-small",
        &[
            "status: ACTIVE".to_string(),
            "current_anchor: A1".to_string(),
        ],
    ));
    let plan = paginate(text.as_bytes());
    assert!(
        plan.count() >= 2,
        "the big reference unit pages across lines"
    );
    assert_eq!(plan.sections.len(), 2);
    assert_eq!(plan.sections[0].name, b"ref ref-big".to_vec());
    assert_eq!(plan.sections[0].first, 1);
    assert_eq!(plan.sections[0].from, 1);
    assert!(plan.sections[0].to >= 2);
    assert_eq!(plan.sections[1].name, b"ref ref-small".to_vec());
    assert_eq!(plan.sections[1].first, plan.sections[0].last + 1);
    assert_eq!(plan.sections[1].last, plan.total());
    assert_eq!(plan.sections[1].from, plan.sections[1].to);
    for p in &plan.pages {
        assert_eq!(plan.page_of(p.first), plan.page_of(p.last));
        assert!(plan.page_of(p.first) >= 1);
    }
}

// P [the-record-r-agqjp]
// R-b [the-record-r14]
#[test]
fn the_page_plan_numbers_every_page_so_one_past_the_end_is_out_of_range() {
    let mut lines = vec!["status: ACTIVE".to_string()];
    for b in 0..3 {
        lines.push(format!("@task task-{b}"));
        for i in 0..(LINE_TARGET / 2) {
            lines.push(format!("  row {i}"));
        }
    }
    let plan = paginate(tagged("backlog", &lines).as_bytes());
    assert!(plan.count() >= 2);
    assert_eq!(plan.pages.len(), plan.count());
    assert_eq!(plan.pages[0].first, 1);
    assert_eq!(plan.pages[plan.count() - 1].last, plan.total());
    for i in 0..plan.count() {
        let p = &plan.pages[i];
        assert_eq!(plan.page_of(p.first), i + 1);
        assert_eq!(plan.page_of(p.last), i + 1);
        if i > 0 {
            assert_eq!(p.first, plan.pages[i - 1].last + 1);
            assert!(
                plan.lines[p.first - 1].starts_with(b"@task "),
                "every later page starts at a block head"
            );
        }
    }
    assert_eq!(plan.page_of(0), 0, "no page holds line zero");
    assert_eq!(
        plan.page_of(plan.total() + 1),
        0,
        "a line past the end lies on no page"
    );
    let one_past = plan.count() + 1;
    assert!(plan.pages.get(one_past - 1).is_none());
}
