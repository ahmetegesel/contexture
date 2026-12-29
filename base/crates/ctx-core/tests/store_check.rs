//! ctx store check called with data: the two sweep forms decide one upkeep call and no write, and
//! the answer after the landing carries the upkeep's bytes or makes today's storage refusal of a
//! failed one; the container form decides the declaration, the container's keys, and every
//! record's conformance and answers the typed violations. Fixed answers, no storage and no
//! process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, ReadCall, ReadFailed, Refusal, RefusalKind, StoreCheckForm, StoreCheckRow, TurnSet,
    Upkeep, UpkeepAnswer, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Mode, StoreCheck, StoreCheckContainer};
use ctx_core::store_check::classify_store_leftovers;
use ctx_core::store_text::{StoreTextKind, StoreViolation};

fn job(form: StoreCheckForm, args: &[&[u8]]) -> Job {
    Job::StoreCheck(StoreCheck {
        caller: Caller::default(),
        form,
        sweep_args: args.iter().map(|a| a.to_vec()).collect(),
    })
}

fn landing(upkeep: Option<UpkeepAnswer>) -> Landing {
    Landing {
        writes: Landed::All,
        upkeep,
        notice: None,
    }
}

// TR-01 [store-r6, store-r8, the-engine-r-lf7vr, the-engine-r-ov2vq]
// TR-02 [store-r6, the-engine-r-lf7vr]
// DIAG-LEFTOVERS [the-engine-r-lf7vr]
#[test]
fn the_leftovers_probe_plans_its_upkeep_and_no_write_and_takes_no_turn() {
    let j = job(StoreCheckForm::Leftovers, &[]);
    assert_eq!(j.mode(), Mode::Read);
    assert_eq!(j.function(), Function::StoreCheck);
    assert_eq!(j.turn_set(), TurnSet::none());
    match j.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert_eq!(p.upkeep, Some(Upkeep::Leftovers));
            assert!(p.hooks.is_empty());
        }
        other => panic!("expected the leftovers plan, got {other:?}"),
    }
}

// TR-04 [store-r6, the-engine-r-swp01]
#[test]
fn the_sweep_plans_todays_args_in_todays_order_and_still_takes_no_unit_turn() {
    let j = job(StoreCheckForm::Sweep, &[b"--dry-run", b"--delete"]);
    assert_eq!(j.mode(), Mode::Write);
    assert_eq!(j.turn_set(), TurnSet::none());
    match j.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert!(p.hooks.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![b"--dry-run".to_vec(), b"--delete".to_vec()],
                })
            );
        }
        other => panic!("expected the sweep plan, got {other:?}"),
    }
    let dry = job(StoreCheckForm::Sweep, &[b"--dry-run"]);
    match dry.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![b"--dry-run".to_vec()],
            })
        ),
        other => panic!("expected the dry run's plan, got {other:?}"),
    }
}

// TR-04 [store-r6, the-engine-r-swp01]
// TR-05 [store-r6, the-engine-r-swp01]
#[test]
fn the_delete_and_prefix_sweep_args_are_planned_in_order_with_no_write_and_no_turn() {
    let j = job(
        StoreCheckForm::Sweep,
        &[b"--delete", b"--prefix=ideas/", b"--dry-run"],
    );
    assert_eq!(j.mode(), Mode::Write);
    assert_eq!(j.function(), Function::StoreCheck);
    assert_eq!(j.turn_set(), TurnSet::none());
    match j.decide(&Data::default()) {
        Decision::Planned(p) => {
            assert!(p.writes.is_empty());
            assert!(p.hooks.is_empty());
            assert_eq!(
                p.upkeep,
                Some(Upkeep::Sweep {
                    args: vec![
                        b"--delete".to_vec(),
                        b"--prefix=ideas/".to_vec(),
                        b"--dry-run".to_vec(),
                    ],
                })
            );
        }
        other => panic!("expected the delete sweep plan, got {other:?}"),
    }
    let prefix = job(StoreCheckForm::Sweep, &[b"--prefix=ideas/"]);
    match prefix.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![b"--prefix=ideas/".to_vec()],
            })
        ),
        other => panic!("expected the prefix sweep plan, got {other:?}"),
    }
}

// TR-04 [store-r6, the-engine-r-swp01]
#[test]
fn the_answer_carries_the_upkeep_answer_the_landing_holds() {
    let j = job(StoreCheckForm::Sweep, &[b"--dry-run"]);
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    let answer = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"root\":{\"state\":\"walked\"},\"dry_run\":true}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(answer.clone()))) {
        Some(Answer::Checked { form, upkeep }) => {
            assert_eq!(form, StoreCheckForm::Sweep);
            assert_eq!(upkeep, answer);
        }
        other => panic!("expected the carried upkeep answer, got {other:?}"),
    }
}

// TR-01 [store-r6, store-r8, the-engine-r-lf7vr, the-engine-r-ov2vq]
// TR-02 [store-r6, the-engine-r-lf7vr]
// TR-03 [store-r6, the-engine-r-lf7vr]
#[test]
fn the_leftovers_answer_carries_the_wire_its_kinds_items_and_bytes_and_its_empty_forms() {
    let j = job(StoreCheckForm::Leftovers, &[]);
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected the leftovers plan, got {other:?}"),
    };
    let walked = UpkeepAnswer {
        ok: true,
        code: 0,
        answer: b"{\"driver\":\"posix\",\"namespace\":\"store\",\"root\":{\"state\":\"walked\",\"entries\":4,\"keys\":2,\"documents\":1,\"kinds\":{\"empty_folders\":{\"count\":1,\"bytes\":0},\"outside_keys\":{\"count\":1,\"bytes\":4},\"stray_files\":{\"count\":1,\"bytes\":3}}},\"fallback\":{\"state\":\"absent\"}}".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(walked.clone()))) {
        Some(Answer::Checked { form, upkeep }) => {
            assert_eq!(form, StoreCheckForm::Leftovers);
            assert_eq!(upkeep, walked);
            assert_eq!(upkeep.answer, walked.answer);
        }
        other => panic!("expected the carried leftovers wire, got {other:?}"),
    }
    for wire in [
        b"{\"root\":{\"state\":\"absent\"},\"fallback\":{\"state\":\"none\"}}".to_vec(),
        b"{\"root\":{\"state\":\"walked\",\"entries\":1,\"keys\":1,\"documents\":1,\"kinds\":{}},\"fallback\":{\"state\":\"absent\"}}".to_vec(),
    ] {
        let empty = UpkeepAnswer {
            ok: true,
            code: 0,
            answer: wire.clone(),
        };
        match j.answer(&Data::default(), &plan, &landing(Some(empty))) {
            Some(Answer::Checked { form, upkeep }) => {
                assert_eq!(form, StoreCheckForm::Leftovers);
                assert_eq!(upkeep.answer, wire);
            }
            other => panic!("expected the carried empty leftovers form, got {other:?}"),
        }
    }
}

// TR-04 [store-r6, the-engine-r-swp01]
#[test]
fn the_sweep_answer_carries_the_wire_its_items_total_and_nothing_moved_form() {
    let j = job(StoreCheckForm::Sweep, &[b"--dry-run"]);
    let plan = match j.decide(&Data::default()) {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    };
    for wire in [
        b"{\"driver\":\"posix\",\"namespace\":\"store\",\"mode\":\"move\",\"dry_run\":false,\"stamp\":\"20261211-120102-9\",\"root\":{\"state\":\"walked\",\"kinds\":{\"empty_folders\":{\"count\":1,\"bytes\":0}},\"emptied\":1,\"left\":0},\"fallback\":{\"state\":\"absent\"}}".to_vec(),
        b"{\"driver\":\"posix\",\"namespace\":\"store\",\"mode\":\"delete\",\"dry_run\":false,\"stamp\":null,\"root\":{\"state\":\"walked\",\"kinds\":{},\"emptied\":0,\"left\":0},\"fallback\":{\"state\":\"absent\"}}".to_vec(),
        b"{\"driver\":\"posix\",\"namespace\":\"store\",\"mode\":\"move\",\"dry_run\":false,\"stamp\":null,\"root\":{\"state\":\"walked\",\"kinds\":{},\"emptied\":0,\"left\":0},\"fallback\":{\"state\":\"absent\"}}".to_vec(),
    ] {
        let answer = UpkeepAnswer {
            ok: true,
            code: 0,
            answer: wire.clone(),
        };
        match j.answer(&Data::default(), &plan, &landing(Some(answer))) {
            Some(Answer::Checked { form, upkeep }) => {
                assert_eq!(form, StoreCheckForm::Sweep);
                assert_eq!(upkeep.answer, wire);
            }
            other => panic!("expected the carried sweep wire, got {other:?}"),
        }
    }
}

#[test]
fn no_answer_before_the_landing_and_none_without_an_upkeep_answer() {
    let j = job(StoreCheckForm::Leftovers, &[]);
    let plan = Plan::read();
    let unlanded = Landing {
        writes: Landed::NotAtAll {
            refusal: Refusal::new(
                Function::StoreCheck,
                ERR_STORAGE_READ,
                RefusalKind::ReadFailed {
                    call: ReadCall::Leftovers,
                    code: 2,
                    line: b"storage.leftovers: error: no\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(
        j.answer(&Data::default(), &plan, &unlanded).is_none(),
        "a batch that did not land answers nothing"
    );
    assert!(
        j.answer(&Data::default(), &plan, &landing(None)).is_none(),
        "a plan with an upkeep always carries one"
    );
}

// TR-05 [store-r6, the-engine-r-swp01]
#[test]
fn a_failed_upkeep_is_answered_as_todays_storage_refusal() {
    let j = job(StoreCheckForm::Sweep, &[]);
    let plan = Plan::read();
    let failed = UpkeepAnswer {
        ok: false,
        code: 2,
        answer: b"storage.sweep: error: 1 entry whose name holds a newline lies in the sweep's reach (ERR_STORAGE_READ)\n".to_vec(),
    };
    match j.answer(&Data::default(), &plan, &landing(Some(failed.clone()))) {
        Some(Answer::UpkeepRefused { refusal }) => {
            assert_eq!(refusal.function, Function::StoreCheck);
            assert_eq!(refusal.code, ERR_STORAGE_READ);
            assert_eq!(
                refusal.kind,
                RefusalKind::ReadFailed {
                    call: ReadCall::Sweep,
                    code: 2,
                    line: failed.answer,
                }
            );
        }
        other => panic!("expected the upkeep refusal, got {other:?}"),
    }
    let probe = job(StoreCheckForm::Leftovers, &[]);
    let failed = UpkeepAnswer {
        ok: false,
        code: 1,
        answer: b"storage.leftovers: error: the store is unreadable (ERR_STORAGE_READ)\n".to_vec(),
    };
    let failed_line = failed.answer.clone();
    match probe.answer(&Data::default(), &plan, &landing(Some(failed))) {
        Some(Answer::UpkeepRefused { refusal }) => {
            assert_eq!(refusal.function, Function::StoreCheck);
            assert_eq!(refusal.code, ERR_STORAGE_READ);
            assert_eq!(
                refusal.kind,
                RefusalKind::ReadFailed {
                    call: ReadCall::Leftovers,
                    code: 1,
                    line: failed_line,
                }
            );
        }
        other => panic!("expected the probe's refusal, got {other:?}"),
    }
}

// ---------------------------------------------------------------- the container form

fn ideas_decl() -> Vec<u8> {
    b"description: \"ideas\"\nminting: \"given\"\nfields: \"what: required line\"\nfields: \"status: optional line one-of OPEN|DONE default OPEN\"\n".to_vec()
}

fn stored(declaration: Option<&[u8]>, file: Option<&[u8]>) -> Job {
    Job::StoreCheckContainer(StoreCheckContainer {
        caller: Caller::default(),
        container: b"ideas".to_vec(),
        declaration: declaration.map(<[u8]>::to_vec),
        declaration_file: file.map(<[u8]>::to_vec),
    })
}

fn ideas_prefix() -> Key {
    Key::new(b"ideas/".to_vec())
}

fn ideas_key(id: &[u8]) -> Key {
    Key::new([b"ideas/".as_slice(), id].concat())
}

fn listing(ids: &[&[u8]]) -> Ask {
    Ask::PrefixChecked {
        prefix: ideas_prefix(),
        answer: ListAnswer::Keys(
            ids.iter()
                .map(|id| ideas_key(id).as_bytes().to_vec())
                .collect(),
        ),
    }
}

fn group(ids: &[&[u8]], values: Vec<Option<Vec<u8>>>) -> Ask {
    Ask::Group {
        keys: ids.iter().map(|id| ideas_key(id)).collect(),
        answer: GroupAnswer::Keys(values),
    }
}

fn landed() -> Landing {
    Landing {
        writes: Landed::All,
        upkeep: None,
        notice: None,
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn answer_of(job: &Job, data: &Data) -> Answer {
    job.answer(data, &Plan::read(), &landed())
        .expect("the job answers")
}

#[test]
fn the_container_check_asks_the_listing_then_the_group_and_answers_the_bad_records() {
    let j = stored(Some(&ideas_decl()), None);
    assert_eq!(j.mode(), Mode::Read);
    assert_eq!(j.function(), Function::StoreCheck);
    assert_eq!(j.turn_set(), TurnSet::none());
    assert_eq!(
        lacked(j.decide(&Data::default())),
        Lacked::PrefixChecked {
            prefix: ideas_prefix()
        }
    );
    let mut d = Data::default();
    d.add(listing(&[b"bad", b"good"]));
    assert_eq!(
        lacked(j.decide(&d)),
        Lacked::Group {
            keys: vec![ideas_key(b"bad"), ideas_key(b"good")]
        }
    );
    d.add(group(
        &[b"bad", b"good"],
        vec![
            Some(b"what: \"one\"\ncolour: \"red\"\n".to_vec()),
            Some(b"what: \"two\"\n".to_vec()),
        ],
    ));
    let plan = planned(j.decide(&d));
    assert!(plan.writes.is_empty());
    assert_eq!(plan.upkeep, None);
    assert!(plan.hooks.is_empty());
    match answer_of(&j, &d) {
        Answer::StoreChecked { container, rows } => {
            assert_eq!(container, b"ideas");
            assert_eq!(
                rows,
                vec![StoreCheckRow {
                    key: b"ideas/bad".to_vec(),
                    violations: vec![StoreViolation::Leftover {
                        field: b"colour".to_vec()
                    }],
                }]
            );
        }
        other => panic!("expected the container's rows, got {other:?}"),
    }
}

// SC-29 [store-r7, store-r6]
#[test]
fn every_violation_lands_in_the_declarations_order_then_the_leftovers() {
    let j = stored(Some(&ideas_decl()), None);
    let mut d = Data::default();
    d.add(listing(&[b"bad"]));
    d.add(group(
        &[b"bad"],
        vec![Some(b"status: \"MAYBE\"\ncolour: \"red\"\n".to_vec())],
    ));
    match answer_of(&j, &d) {
        Answer::StoreChecked { rows, .. } => assert_eq!(
            rows[0].violations,
            vec![
                StoreViolation::RequiredAbsent {
                    field: b"what".to_vec()
                },
                StoreViolation::NotInSet {
                    field: b"status".to_vec(),
                    value: b"MAYBE".to_vec(),
                    set: b"OPEN|DONE".to_vec(),
                },
                StoreViolation::Leftover {
                    field: b"colour".to_vec()
                },
            ]
        ),
        other => panic!("expected the violations, got {other:?}"),
    }
}

// SC-64 [store-r6]
#[test]
fn the_ref_field_is_kept_out_of_the_conformance() {
    let j = stored(Some(&ideas_decl()), None);
    let mut d = Data::default();
    d.add(listing(&[b"ok"]));
    d.add(group(
        &[b"ok"],
        vec![Some(b"what: \"one\"\nref: \"unit#u/t\"\n".to_vec())],
    ));
    match answer_of(&j, &d) {
        Answer::StoreChecked { rows, .. } => assert!(rows.is_empty()),
        other => panic!("expected no bad record, got {other:?}"),
    }
}

// SC-40 [store-r6]
// SC-63 [store-r6]
// SC-107 [store-r4]
// SC-108 [store-r4]
#[test]
fn a_stored_declaration_absent_or_dropped_refuses_and_a_file_record_is_read_instead() {
    let absent = refused(stored(None, None).decide(&Data::default()));
    assert_eq!(absent.function, Function::StoreCheck);
    assert_eq!(absent.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        absent.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"ideas".to_vec()
        }
    );
    let dropped_raw = b"description: \"ideas\"\nminting: \"given\"\nstate: \"dropped\"\n".to_vec();
    let dropped = refused(stored(Some(&dropped_raw), None).decide(&Data::default()));
    assert_eq!(dropped.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        dropped.kind,
        RefusalKind::StoreContainerDropped {
            container: b"ideas".to_vec()
        }
    );
    let file = ideas_decl();
    assert_eq!(
        lacked(stored(Some(&dropped_raw), Some(&file)).decide(&Data::default())),
        Lacked::PrefixChecked {
            prefix: ideas_prefix()
        }
    );
    assert_eq!(
        lacked(stored(None, Some(&file)).decide(&Data::default())),
        Lacked::PrefixChecked {
            prefix: ideas_prefix()
        }
    );
}

#[test]
fn a_malformed_declaration_field_line_refuses_with_the_grammar_kind() {
    let raw =
        b"description: \"ideas\"\nminting: \"given\"\nfields: \"x: optional text\"\n".to_vec();
    let r = refused(stored(Some(&raw), None).decide(&Data::default()));
    assert_eq!(r.function, Function::StoreCheck);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldShape { .. },
            ..
        }
    ));
}

#[test]
fn store_leftovers_classify_undeclared_records_and_stray_files_under_declared_containers() {
    let keys: Vec<Vec<u8>> = vec![
        b"_decl/items".to_vec(),
        b"_trace/items/a/removed".to_vec(),
        b"containers/items".to_vec(),
        b"items/a".to_vec(),
        b"items/stray.txt.bak".to_vec(),
        b"ghosts/g1".to_vec(),
        b"top".to_vec(),
    ];
    let values: Vec<Option<Vec<u8>>> = vec![
        Some(b"fields: what: optional line\n".to_vec()),
        Some(b"why: \"gone\"\n".to_vec()),
        Some(b"fields: what: required line\n".to_vec()),
        Some(b"what: \"a\"\n".to_vec()),
        Some(b"stray\n".to_vec()),
        Some(b"title: \"no container\"\n".to_vec()),
        Some(b"top\n".to_vec()),
    ];
    let declared = vec![b"items".to_vec()];
    let left = classify_store_leftovers(&keys, &values, &declared);
    assert_eq!(left.undeclared, vec![(b"ghosts/g1".to_vec(), 22)]);
    assert_eq!(left.strays, vec![(b"items/stray.txt.bak".to_vec(), 6)]);
    assert_eq!((left.record_count(), left.record_bytes()), (1, 22));
    assert_eq!((left.stray_count(), left.stray_bytes()), (1, 6));
    assert_eq!(
        left.keys(),
        vec![b"ghosts/g1".to_vec(), b"items/stray.txt.bak".to_vec()],
        "the declaration container, a declaration, a trace, and a removal record are never leftovers"
    );
}

#[test]
fn a_malformed_record_is_passed_over_never_refused_whole() {
    let j = stored(Some(&ideas_decl()), None);
    let mut d = Data::default();
    d.add(listing(&[b"loose"]));
    d.add(group(&[b"loose"], vec![Some(b"loose\n".to_vec())]));
    let plan = planned(j.decide(&d));
    assert!(plan.writes.is_empty());
    assert_eq!(plan.upkeep, None);
    match answer_of(&j, &d) {
        Answer::StoreChecked { rows, .. } => assert!(rows.is_empty(), "a stray file is no row"),
        other => panic!("expected the container check answer, got {other:?}"),
    }
}

#[test]
fn a_failed_listing_or_group_is_the_storages_refusal_with_its_call_and_code() {
    let j = stored(Some(&ideas_decl()), None);
    let mut d = Data::default();
    d.add(Ask::PrefixChecked {
        prefix: ideas_prefix(),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: no root\n".to_vec(),
        }),
    });
    assert_eq!(
        refused(j.decide(&d)).kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreList,
            code: 2,
            line: b"store.list: error: no root\n".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(listing(&[b"one"]));
    d.add(Ask::Group {
        keys: vec![ideas_key(b"one")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: no\n".to_vec(),
        }),
    });
    assert_eq!(
        refused(j.decide(&d)).kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreGet,
            code: 2,
            line: b"store.get: error: no\n".to_vec(),
        }
    );
}

#[test]
fn a_record_absent_from_the_group_reads_empty_and_breaks_the_required_field() {
    let j = stored(Some(&ideas_decl()), None);
    let mut d = Data::default();
    d.add(listing(&[b"gone"]));
    d.add(group(&[b"gone"], vec![None]));
    match answer_of(&j, &d) {
        Answer::StoreChecked { rows, .. } => assert_eq!(
            rows[0].violations,
            vec![StoreViolation::RequiredAbsent {
                field: b"what".to_vec()
            }]
        ),
        other => panic!("expected the empty record's violation, got {other:?}"),
    }
}

#[test]
fn no_answer_before_the_landing_and_none_when_a_read_never_settled() {
    let j = stored(Some(&ideas_decl()), None);
    let plan = Plan::read();
    let mut d = Data::default();
    d.add(listing(&[b"one"]));
    d.add(group(&[b"one"], vec![Some(b"what: \"x\"\n".to_vec())]));
    let unlanded = Landing {
        writes: Landed::NotAtAll {
            refusal: Refusal::new(
                Function::StoreCheck,
                ERR_STORAGE_READ,
                RefusalKind::ReadFailed {
                    call: ReadCall::StoreList,
                    code: 2,
                    line: b"store.list: error: no\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(
        j.answer(&d, &plan, &unlanded).is_none(),
        "a batch that did not land answers nothing"
    );
    assert!(
        j.answer(&Data::default(), &plan, &landed()).is_none(),
        "a read never settled answers nothing"
    );
}

// SC-27 [store-r7, store-r6]
#[test]
fn a_new_required_field_is_named_absent_on_an_existing_record() {
    let raw = b"description: \"ideas\"\nminting: \"given\"\nfields: \"what: required line\"\nfields: \"tags: required line\"\n";
    let j = stored(Some(raw), None);
    let mut d = Data::default();
    d.add(listing(&[b"one"]));
    d.add(group(&[b"one"], vec![Some(b"what: \"one\"\n".to_vec())]));
    match answer_of(&j, &d) {
        Answer::StoreChecked { rows, .. } => assert_eq!(
            rows,
            vec![StoreCheckRow {
                key: b"ideas/one".to_vec(),
                violations: vec![StoreViolation::RequiredAbsent {
                    field: b"tags".to_vec()
                }],
            }]
        ),
        other => panic!("expected the violation, got {other:?}"),
    }
}
