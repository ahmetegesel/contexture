//! ctx unit migrate --sweep called with data: the plan call reads the declaration's answer, each
//! named unit's state and the namespace's two listings; one segment's call plans its one upkeep
//! call and its answer reads the landing; the both-roots guard answers walked and the shadow
//! count. Fixed data, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Landed, Landing, ListAnswer, Plan,
    ReadFailed, Refusal, RefusalKind, SweepSegment, TurnSet, Unit, Upkeep, UpkeepAnswer,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
    ERR_STORAGE_WRITE,
};
use ctx_core::job::{Caller, Job, Mode, SweepCall, SweepGuard, SweepPlan};
use ctx_core::sweep::{
    record_leftover_keys, record_leftover_totals, record_segment_folders, record_segment_targets,
    record_segments, unit_record_key, RecordSegment,
};

fn plan_job(units: &[&[u8]], all: bool, declared: bool) -> Job {
    Job::SweepPlan(SweepPlan {
        caller: Caller::default(),
        units: units.iter().map(|u| u.to_vec()).collect(),
        all,
        declared,
        record: false,
    })
}

fn record_plan_job(units: &[&[u8]], all: bool) -> Job {
    Job::SweepPlan(SweepPlan {
        caller: Caller::default(),
        units: units.iter().map(|u| u.to_vec()).collect(),
        all,
        declared: true,
        record: true,
    })
}

fn call_job(segment: SweepSegment, dry: bool, del: bool, stamp: &[u8]) -> Job {
    Job::SweepCall(SweepCall {
        caller: Caller::default(),
        segment,
        namespace: b"unit".to_vec(),
        dry,
        del,
        stamp: stamp.to_vec(),
    })
}

fn guard_job(segment: SweepSegment) -> Job {
    Job::SweepGuard(SweepGuard {
        caller: Caller::default(),
        segment,
        namespace: b"unit".to_vec(),
    })
}

fn group(keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) -> Ask {
    Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    }
}

fn listing(keys: &[&[u8]]) -> Ask {
    Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(keys.iter().map(|k| k.to_vec()).collect()),
    }
}

fn landing(upkeep: Option<UpkeepAnswer>) -> Landing {
    Landing {
        writes: Landed::All,
        upkeep,
        notice: None,
    }
}

fn key(k: &[u8]) -> Key {
    Key::new(k.to_vec())
}

fn answered(answer: &Answer) -> bool {
    matches!(
        answer,
        Answer::SweepPlanned { .. }
            | Answer::Swept { .. }
            | Answer::SweepGuarded { .. }
            | Answer::SweepRefused { .. }
    )
}

// TR-44 [the-record-r-swp02]
#[test]
fn the_plan_refuses_a_declaration_that_does_not_declare_the_state_unsearched() {
    let j = plan_job(&[], true, false);
    assert_eq!(j.function(), Function::UnitSweep);
    assert_eq!(j.mode(), Mode::Read);
    assert_eq!(j.turn_set(), TurnSet::none());
    match j.decide(&Data::default()) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ERR_INVALID_ARGUMENT);
            assert_eq!(r.kind, RefusalKind::SweepUndeclared);
        }
        other => panic!("expected the undeclared refusal, got {other:?}"),
    }
}

// TR-38 [the-record-r-swp02]
// TR-39 [the-record-r-swp02]
#[test]
fn a_named_unit_is_read_one_state_at_a_time_in_argument_order() {
    let j = plan_job(&[b"b", b"a"], false, true);
    match j.decide(&Data::default()) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Group {
                keys: vec![key(b"b/state")]
            }
        ),
        other => panic!("expected the first state ask, got {other:?}"),
    }
    let data = Data::with(vec![group(
        vec![key(b"b/state")],
        vec![Some(b"state".to_vec())],
    )]);
    match j.decide(&data) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Group {
                keys: vec![key(b"a/state")]
            }
        ),
        other => panic!("expected the second state ask, got {other:?}"),
    }
    let data = Data::with(vec![
        group(vec![key(b"b/state")], vec![Some(b"state".to_vec())]),
        group(vec![key(b"a/state")], vec![None]),
    ]);
    match j.decide(&data) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
            assert_eq!(
                r.kind,
                RefusalKind::UnitNotFound {
                    unit: b"a".to_vec()
                }
            );
        }
        other => panic!("expected the absent unit, got {other:?}"),
    }
}

// TR-38 [the-record-r-swp02]
#[test]
fn the_plan_answers_the_named_segments_and_a_failed_state_read_is_the_storage_refusal() {
    let j = plan_job(&[b"a"], false, true);
    let data = Data::with(vec![group(
        vec![key(b"a/state")],
        vec![Some(b"state".to_vec())],
    )]);
    let plan = match j.decide(&data) {
        Decision::Planned(p) => p,
        other => panic!("expected the plan, got {other:?}"),
    };
    match j.answer(&data, &plan, &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => {
            assert_eq!(segments, vec![SweepSegment::Unit(b"a".to_vec())])
        }
        other => panic!("expected the named segment, got {other:?}"),
    }
    let failed = Data::with(vec![Ask::Group {
        keys: vec![key(b"a/state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: the read failed (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }]);
    match j.decide(&failed) {
        Decision::Refused(r) => assert_eq!(
            r.kind,
            RefusalKind::ReadFailed {
                call: ctx_core::contract::ReadCall::Get,
                code: 2,
                line: b"store.get: error: the read failed (ERR_STORAGE_READ)\n".to_vec(),
            }
        ),
        other => panic!("expected the failed read, got {other:?}"),
    }
}

// TR-40 [the-record-r-swp02]
#[test]
fn the_whole_namespace_takes_today_s_two_listings_and_labels_a_segment_without_a_unit_apart() {
    let j = plan_job(&[], true, true);
    match j.decide(&Data::default()) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Prefix {
                prefix: Key::new(Vec::new())
            }
        ),
        other => panic!("expected the first listing, got {other:?}"),
    }
    let data = Data::with(vec![listing(&[b"a/state", b"a/backlog", b"x/old.md"])]);
    match j.decide(&data) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Prefix {
                prefix: Key::new(Vec::new())
            }
        ),
        other => panic!("expected the second listing, got {other:?}"),
    }
    let data = Data::with(vec![
        listing(&[b"a/state", b"a/backlog", b"x/old.md"]),
        listing(&[b"a/state"]),
    ]);
    let plan = match j.decide(&data) {
        Decision::Planned(p) => p,
        other => panic!("expected the whole plan, got {other:?}"),
    };
    match j.answer(&data, &plan, &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => assert_eq!(
            segments,
            vec![
                SweepSegment::Unit(b"a".to_vec()),
                SweepSegment::Prefix(b"x".to_vec()),
                SweepSegment::Top,
            ]
        ),
        other => panic!("expected the derived segments, got {other:?}"),
    }
    let failed = Data::with(vec![Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: no (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }]);
    match j.decide(&failed) {
        Decision::Refused(r) => assert_eq!(
            r.kind,
            RefusalKind::ReadFailed {
                call: ctx_core::contract::ReadCall::List,
                code: 2,
                line: b"store.list: error: no (ERR_STORAGE_READ)\n".to_vec(),
            }
        ),
        other => panic!("expected the failed listing, got {other:?}"),
    }
}

// TR-37 [the-record-r-swp02]
#[test]
fn a_segments_call_plans_todays_args_in_todays_order() {
    let dry = call_job(SweepSegment::Unit(b"a".to_vec()), true, true, &[]);
    assert_eq!(dry.mode(), Mode::Write);
    assert_eq!(dry.turn_set(), TurnSet::none());
    match dry.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![
                        b"--dry-run".to_vec(),
                        b"--delete".to_vec(),
                        b"--prefix=a/".to_vec()
                    ],
                })
            );
        }
        other => panic!("expected the dry plan, got {other:?}"),
    }
    let moved = call_job(
        SweepSegment::Unit(b"a".to_vec()),
        false,
        false,
        b"20261211-120102-9",
    );
    let turn = moved.turn_set();
    match &turn {
        TurnSet::Units(units) => {
            assert_eq!(units.len(), 1);
            assert_eq!(units[0].as_bytes(), b"a");
        }
        other => panic!("expected the segment's unit turn, got {other:?}"),
    }
    match moved.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![
                    b"--stamp=20261211-120102-9".to_vec(),
                    b"--prefix=a/".to_vec(),
                ],
            })
        ),
        other => panic!("expected the move's plan, got {other:?}"),
    }
    let del = call_job(SweepSegment::Prefix(b"a".to_vec()), false, true, &[]);
    match del.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![b"--delete".to_vec(), b"--prefix=a/".to_vec()],
            })
        ),
        other => panic!("expected the delete plan, got {other:?}"),
    }
    let top = call_job(SweepSegment::Top, false, false, b"20261211-120102-9");
    assert_eq!(top.turn_set(), TurnSet::none());
    match top.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![b"--stamp=20261211-120102-9".to_vec(), b"--loose".to_vec(),],
            })
        ),
        other => panic!("expected the loose plan, got {other:?}"),
    }
}

// TR-42 [the-record-r-swp02]
#[test]
fn a_guard_plans_its_one_dry_run_and_takes_the_segments_turn() {
    let j = guard_job(SweepSegment::Unit(b"a".to_vec()));
    assert_eq!(j.mode(), Mode::Write);
    assert_eq!(
        j.turn_set(),
        TurnSet::Units(vec![Unit::new(b"a").expect("the segment's unit")])
    );
    match j.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert!(p.hooks.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![b"--dry-run".to_vec(), b"--prefix=a/".to_vec()],
                })
            );
        }
        other => panic!("expected the guard plan, got {other:?}"),
    }
    let prefix = guard_job(SweepSegment::Prefix(b"x".to_vec()));
    assert_eq!(prefix.mode(), Mode::Write);
    assert_eq!(
        prefix.turn_set(),
        TurnSet::Units(vec![Unit::new(b"x").expect("the prefix segment's unit")])
    );
    match prefix.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![b"--dry-run".to_vec(), b"--prefix=x/".to_vec()],
                })
            );
        }
        other => panic!("expected the prefix guard plan, got {other:?}"),
    }
    let top = guard_job(SweepSegment::Top);
    assert_eq!(top.mode(), Mode::Write);
    assert_eq!(top.turn_set(), TurnSet::none());
    match top.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![b"--dry-run".to_vec(), b"--prefix=/".to_vec()],
                })
            );
        }
        other => panic!("expected the top guard plan, got {other:?}"),
    }
}

// TR-38 [the-record-r-swp02]
#[test]
fn a_closed_named_unit_is_accepted_as_its_own_segment_and_nothing_else_is_planned() {
    let j = plan_job(&[b"closed"], false, true);
    let data = Data::with(vec![group(
        vec![key(b"closed/state")],
        vec![Some(
            b"status: CLOSED\ncurrent_anchor: A2\nobjective: \"the closed unit\"\nrepos: []\n"
                .to_vec(),
        )],
    )]);
    match j.decide(&data) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert_eq!(p.upkeep, None);
            assert!(p.hooks.is_empty());
        }
        other => panic!("expected the closed named unit's plan, got {other:?}"),
    }
    match j.answer(&data, &Plan::read(), &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => assert_eq!(
            segments,
            vec![SweepSegment::Unit(b"closed".to_vec())],
            "only the named closed unit's segment is planned, no Top and no other unit"
        ),
        other => panic!("expected the closed named segment, got {other:?}"),
    }
    let call = call_job(
        SweepSegment::Unit(b"closed".to_vec()),
        false,
        false,
        b"20261211-120102-9",
    );
    match &call.turn_set() {
        TurnSet::Units(units) => {
            assert_eq!(units.len(), 1);
            assert_eq!(units[0].as_bytes(), b"closed");
        }
        other => panic!("expected the closed unit's own turn, got {other:?}"),
    }
    match call.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![
                    b"--stamp=20261211-120102-9".to_vec(),
                    b"--prefix=closed/".to_vec(),
                ],
            })
        ),
        other => panic!("expected the closed unit's call plan, got {other:?}"),
    }
}

// TR-43 [the-record-r-swp02]
#[test]
fn a_call_answers_the_landing_s_bytes_and_a_failed_upkeep_carries_the_driver_s_line() {
    let j = call_job(
        SweepSegment::Unit(b"a".to_vec()),
        false,
        false,
        b"20261211-120102-9",
    );
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    let answer = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"root\":{\"state\":\"walked\"}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(answer.clone()))) {
        Some(a) => {
            assert!(answered(&a));
            match a {
                Answer::Swept { segment, upkeep } => {
                    assert_eq!(segment, SweepSegment::Unit(b"a".to_vec()));
                    assert_eq!(upkeep, answer);
                }
                other => panic!("expected the swept answer, got {other:?}"),
            }
        }
        None => panic!("the landed call answers"),
    }
    let failed = UpkeepAnswer {
        ok: false,
        code: 2,
        answer:
            b"storage.sweep: error: the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\n"
                .to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(failed))) {
        Some(Answer::SweepRefused { refusal }) => {
            assert_eq!(refusal.code, ERR_STORAGE_WRITE);
            assert_eq!(
                refusal.kind,
                RefusalKind::SweepFailed {
                    segment: SweepSegment::Unit(b"a".to_vec()),
                    code: 2,
                    line: b"the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)".to_vec(),
                }
            );
        }
        other => panic!("expected the driver's refusal, got {other:?}"),
    }
}

// TR-42 [the-record-r-swp02]
#[test]
fn a_dry_call_refuses_its_own_answer_when_the_deprecated_root_is_walked_and_the_keys_are_held() {
    let j = call_job(SweepSegment::Unit(b"a".to_vec()), true, false, &[]);
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    let walked = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"fallback\":{\"state\":\"walked\",\"shadowed_keys\":{\"count\":2}}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(walked))) {
        Some(Answer::SweepRefused { refusal }) => {
            assert_eq!(refusal.code, ERR_ENTITY_EXISTS);
            assert_eq!(
                refusal.kind,
                RefusalKind::SweepShadowed {
                    segment: SweepSegment::Unit(b"a".to_vec()),
                    namespace: b"unit".to_vec(),
                    count: 2,
                }
            );
        }
        other => panic!("expected the shadow refusal, got {other:?}"),
    }
    let clean = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"fallback\":{\"state\":\"walked\",\"shadowed_keys\":{\"count\":0}}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(clean))) {
        Some(Answer::Swept { .. }) => {}
        other => panic!("expected the clean answer, got {other:?}"),
    }
}

// TR-42 [the-record-r-swp02]
#[test]
fn the_guard_answers_walked_and_the_shadow_count() {
    let j = guard_job(SweepSegment::Prefix(b"x".to_vec()));
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    let walked = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"fallback\":{\"state\":\"walked\"}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(walked))) {
        Some(Answer::SweepGuarded { walked }) => assert!(walked),
        other => panic!("expected the walked guard, got {other:?}"),
    }
    let absent = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"root\":{\"state\":\"walked\"}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(absent))) {
        Some(Answer::SweepGuarded { walked }) => assert!(!walked),
        other => panic!("expected the absent guard, got {other:?}"),
    }
    let shadowed = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"fallback\":{\"state\":\"walked\",\"shadowed_keys\":{\"count\":1}}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(shadowed))) {
        Some(Answer::SweepRefused { refusal }) => assert_eq!(
            refusal.kind,
            RefusalKind::SweepShadowed {
                segment: SweepSegment::Prefix(b"x".to_vec()),
                namespace: b"unit".to_vec(),
                count: 1,
            }
        ),
        other => panic!("expected the guard's shadow refusal, got {other:?}"),
    }
}

// TR-43 [the-record-r-swp02]
#[test]
fn a_failed_guard_upkeep_is_the_sweep_failed_refusal_with_the_driver_s_line() {
    let j = guard_job(SweepSegment::Prefix(b"x".to_vec()));
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    let failed = UpkeepAnswer {
        ok: false,
        code: 2,
        answer:
            b"storage.sweep: error: one of the items the sweep planned is or holds a document, so it stopped (4 items swept before it) (ERR_STORAGE_WRITE)\n"
                .to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(failed))) {
        Some(Answer::SweepRefused { refusal }) => {
            assert_eq!(refusal.function, Function::UnitSweep);
            assert_eq!(refusal.code, ERR_STORAGE_WRITE);
            assert_eq!(
                refusal.kind,
                RefusalKind::SweepFailed {
                    segment: SweepSegment::Prefix(b"x".to_vec()),
                    code: 2,
                    line: b"one of the items the sweep planned is or holds a document, so it stopped (4 items swept before it) (ERR_STORAGE_WRITE)".to_vec(),
                }
            );
        }
        other => panic!("expected the guard's driver refusal, got {other:?}"),
    }
}

#[test]
fn the_plan_and_the_calls_answer_nothing_before_the_landing() {
    let j = call_job(SweepSegment::Top, false, false, &[]);
    let plan = Plan::read();
    let refused = Landing {
        writes: Landed::NotAtAll {
            refusal: Refusal::new(
                Function::UnitSweep,
                ERR_STORAGE_READ,
                RefusalKind::SweepUndeclared,
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(j.answer(&Data::default(), &plan, &refused).is_none());
    assert!(j.answer(&Data::default(), &plan, &landing(None)).is_none());
}

#[test]
fn record_sweep_predicate_lists_leftovers_and_skips_records_and_reserved_areas() {
    let declared: &[&[u8]] = &[
        b"alpha",
        b"alpha/scope/s1",
        b"alpha/note/n1",
        b"alpha/wait/w1",
        b"alpha/finding/F",
        b"alpha/entry/e1",
        b"alpha/lane/l1",
        b"alpha/lane/l1/journal/j1",
    ];
    for key in declared {
        assert!(unit_record_key(key), "{:?}", String::from_utf8_lossy(key));
    }
    for key in [
        &b"alpha/notes"[..],
        &b"alpha/scope"[..],
        &b"alpha/lane/l1/journal"[..],
        &b"_decl/unit"[..],
        &b"_trace/alpha/1"[..],
        &b"alpha/notes/x"[..],
    ] {
        assert!(!unit_record_key(key), "{:?}", String::from_utf8_lossy(key));
    }
    let keys: Vec<Vec<u8>> = vec![
        b"_decl/unit".to_vec(),
        b"_decl/unit/scope".to_vec(),
        b"_trace/alpha/1".to_vec(),
        b"alpha".to_vec(),
        b"alpha/scope/s1".to_vec(),
        b"alpha/notes".to_vec(),
        b"alpha/lane/l1/journal".to_vec(),
        b"beta/notes".to_vec(),
    ];
    assert_eq!(
        record_leftover_keys(&keys, Some(b"alpha")),
        vec![b"alpha/notes".to_vec(), b"alpha/lane/l1/journal".to_vec()]
    );
    assert_eq!(
        record_leftover_keys(&keys, None),
        vec![
            b"alpha/notes".to_vec(),
            b"alpha/lane/l1/journal".to_vec(),
            b"beta/notes".to_vec()
        ]
    );
    assert_eq!(
        record_segments(&keys),
        vec![
            SweepSegment::Unit(b"alpha".to_vec()),
            SweepSegment::Prefix(b"beta".to_vec()),
            SweepSegment::Top,
        ]
    );
}

#[test]
fn old_unit_documents_beside_their_records_are_counted_as_leftovers() {
    let keys: Vec<Vec<u8>> = vec![
        b"u".to_vec(),
        b"u/state".to_vec(),
        b"u/backlog".to_vec(),
        b"u/knowledge".to_vec(),
        b"u/journal".to_vec(),
        b"u/lanes/work/recipe".to_vec(),
        b"u/lanes/work/journal".to_vec(),
        b"u/lanes/work/report".to_vec(),
        b"u/scope/s".to_vec(),
    ];
    let old = vec![
        b"u/state".to_vec(),
        b"u/backlog".to_vec(),
        b"u/knowledge".to_vec(),
        b"u/journal".to_vec(),
        b"u/lanes/work/recipe".to_vec(),
        b"u/lanes/work/journal".to_vec(),
        b"u/lanes/work/report".to_vec(),
    ];
    assert_eq!(record_leftover_keys(&keys, Some(b"u")), old);
    let sizes = vec![1usize; keys.len()];
    let segment = record_segment_targets(&keys, &sizes, &SweepSegment::Unit(b"u".to_vec()));
    assert_eq!(segment.keys, old);
    assert_eq!(segment.bytes, old.len());
    assert_eq!(segment.folders, 2);
}

// --- record format 2: record-shaped plan and the records of no declared container ---

fn record_listing(keys: &[&[u8]]) -> Ask {
    listing(keys)
}

#[test]
fn the_record_plan_derives_its_segments_from_one_record_listing_and_labels_a_bare_record_a_unit() {
    let j = record_plan_job(&[], true);
    match j.decide(&Data::default()) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Prefix {
                prefix: Key::new(Vec::new())
            }
        ),
        other => panic!("expected the one record listing, got {other:?}"),
    }
    let data = Data::with(vec![record_listing(&[
        b"alpha",
        b"alpha/scope/s1",
        b"alpha/notes",
        b"beta/other/x",
        b"_decl/unit",
    ])]);
    let plan = match j.decide(&data) {
        Decision::Planned(p) => p,
        other => panic!("expected the record plan after one listing, got {other:?}"),
    };
    match j.answer(&data, &plan, &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => assert_eq!(
            segments,
            vec![
                SweepSegment::Unit(b"alpha".to_vec()),
                SweepSegment::Prefix(b"beta".to_vec()),
                SweepSegment::Top,
            ],
            "a bare record key names a unit, a top segment with no bare record is a prefix"
        ),
        other => panic!("expected the record segments, got {other:?}"),
    }
}

#[test]
fn the_record_plan_checks_a_named_unit_by_its_bare_record_key_and_refuses_a_missing_one() {
    let j = record_plan_job(&[b"a"], false);
    match j.decide(&Data::default()) {
        Decision::Lacked(lack) => assert_eq!(
            lack,
            ctx_core::contract::Lacked::Group {
                keys: vec![key(b"a")]
            },
            "the record world holds a unit by its bare record key, not an old state document"
        ),
        other => panic!("expected the bare unit record read, got {other:?}"),
    }
    let present = Data::with(vec![group(vec![key(b"a")], vec![Some(b"record".to_vec())])]);
    let plan = match j.decide(&present) {
        Decision::Planned(p) => p,
        other => panic!("expected the unit's plan, got {other:?}"),
    };
    match j.answer(&present, &plan, &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => {
            assert_eq!(segments, vec![SweepSegment::Unit(b"a".to_vec())])
        }
        other => panic!("expected the named unit segment, got {other:?}"),
    }
    let missing = Data::with(vec![group(vec![key(b"a")], vec![None])]);
    match j.decide(&missing) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
            assert_eq!(
                r.kind,
                RefusalKind::UnitNotFound {
                    unit: b"a".to_vec()
                }
            );
        }
        other => panic!("expected the missing record unit refusal, got {other:?}"),
    }
}

#[test]
fn record_segment_targets_name_only_records_of_no_declared_container_and_count_the_folders_they_empty(
) {
    // every declared record shape of the unit module is never a target
    let keys: Vec<Vec<u8>> = vec![
        b"_decl/unit".to_vec(),
        b"_trace/alpha/scope/s1/1".to_vec(),
        b"alpha".to_vec(),
        b"alpha/scope/s1".to_vec(),
        b"alpha/note/n1".to_vec(),
        b"alpha/wait/w1".to_vec(),
        b"alpha/finding/F".to_vec(),
        b"alpha/entry/e1".to_vec(),
        b"alpha/lane/l1".to_vec(),
        b"alpha/lane/l1/journal/j1".to_vec(),
        b"alpha/other/x".to_vec(),
        b"alpha/notes".to_vec(),
        b"alpha/other/y/z".to_vec(),
        b"beta/other/x".to_vec(),
    ];
    let sizes: Vec<usize> = vec![10, 10, 11, 12, 13, 14, 15, 16, 17, 18, 3, 5, 7, 9];
    let alpha = record_segment_targets(&keys, &sizes, &SweepSegment::Unit(b"alpha".to_vec()));
    assert_eq!(
        alpha,
        RecordSegment {
            keys: vec![
                b"alpha/other/x".to_vec(),
                b"alpha/notes".to_vec(),
                b"alpha/other/y/z".to_vec()
            ],
            bytes: 15,
            folders: 2,
            // alpha/other and alpha/other/y hold only undeclared records and are emptied;
            // alpha is kept by its declared scope, note, wait, finding, entry and lane beneath it
        }
    );
    let beta = record_segment_targets(&keys, &sizes, &SweepSegment::Unit(b"beta".to_vec()));
    assert_eq!(
        beta,
        RecordSegment {
            keys: vec![b"beta/other/x".to_vec()],
            bytes: 9,
            folders: 2,
        },
        "a folder with no declared record beneath it is emptied, the unit folder among them"
    );
    let top = record_segment_targets(&keys, &sizes, &SweepSegment::Top);
    assert_eq!(
        top,
        RecordSegment {
            keys: Vec::new(),
            bytes: 0,
            folders: 0,
        },
        "a bare key is a declared unit record, never a top leftover"
    );
    let all = record_segment_targets(&keys, &sizes, &SweepSegment::Prefix(b"alpha".to_vec()));
    assert_eq!(
        all, alpha,
        "a prefix segment scopes by its first key segment"
    );
    let summed: usize = keys
        .iter()
        .enumerate()
        .filter(|(_, k)| {
            !k.starts_with(b"_decl") && !k.starts_with(b"_trace") && !unit_record_key(k)
        })
        .map(|(i, _)| sizes[i])
        .sum();
    assert_eq!(
        alpha.bytes + beta.bytes + top.bytes,
        summed,
        "the parts sum to the whole"
    );
}

#[test]
fn record_segment_targets_reads_no_declaration_or_trace_and_defaults_a_missing_size_to_zero() {
    let keys: Vec<Vec<u8>> = vec![
        b"_decl/unit".to_vec(),
        b"_trace/ghost/x/1".to_vec(),
        b"ghost/x".to_vec(),
        b"ghost/y".to_vec(),
    ];
    let sizes = [99usize, 99, 4];
    let got = record_segment_targets(&keys, &sizes, &SweepSegment::Prefix(b"ghost".to_vec()));
    assert_eq!(
        got,
        RecordSegment {
            keys: vec![b"ghost/x".to_vec(), b"ghost/y".to_vec()],
            bytes: 4,
            folders: 1,
        }
    );
    for area in [&b"_decl"[..], &b"_trace"[..]] {
        let segment = SweepSegment::Prefix(area.to_vec());
        let got = record_segment_targets(&keys, &sizes, &segment);
        assert_eq!(
            got,
            RecordSegment {
                keys: Vec::new(),
                bytes: 0,
                folders: 0,
            },
            "{:?}",
            String::from_utf8_lossy(area)
        );
        assert_eq!(
            record_segment_folders(&keys, &segment),
            Vec::<Vec<u8>>::new(),
            "{:?}",
            String::from_utf8_lossy(area)
        );
    }
}

#[test]
fn record_leftover_totals_counts_every_record_of_no_declared_container_once() {
    let keys: Vec<Vec<u8>> = vec![
        b"_decl/unit".to_vec(),
        b"_trace/alpha/1".to_vec(),
        b"alpha".to_vec(),
        b"alpha/scope/s1".to_vec(),
        b"alpha/notes".to_vec(),
        b"alpha/lane/l1/journal/j1".to_vec(),
        b"alpha/other/x".to_vec(),
        b"beta/other/y".to_vec(),
    ];
    let sizes: Vec<usize> = vec![1, 2, 3, 4, 5, 6, 7, 8];
    let (count, bytes) = record_leftover_totals(&keys, &sizes);
    assert_eq!((count, bytes), (3, 20));
    assert_eq!(
        count,
        record_leftover_keys(&keys, None).len(),
        "the measure and the sweep's key list name the same records"
    );
    let folder_list = record_segment_folders(&keys, &SweepSegment::Unit(b"alpha".to_vec()));
    assert_eq!(
        folder_list,
        vec![b"alpha/other".to_vec()],
        "only a folder with no declared record beneath it is a candidate"
    );
}

#[test]
fn duplicate_unit_names_are_swept_and_counted_once_in_the_record_plan() {
    let j = record_plan_job(&[b"a", b"a"], false);
    let present = Data::with(vec![group(vec![key(b"a")], vec![Some(b"record".to_vec())])]);
    let plan = match j.decide(&present) {
        Decision::Planned(p) => p,
        other => panic!("expected the unit's plan, got {other:?}"),
    };
    match j.answer(&present, &plan, &landing(None)) {
        Some(Answer::SweepPlanned { segments }) => {
            assert_eq!(segments, vec![SweepSegment::Unit(b"a".to_vec())])
        }
        other => panic!("expected one named segment, got {other:?}"),
    }
}
