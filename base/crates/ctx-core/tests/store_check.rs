//! ctx store check called with data: the two sweep forms decide one upkeep call and no write, and
//! the answer after the landing carries the upkeep's bytes or makes today's storage refusal of a
//! failed one. Fixed answers, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Data, Decision, Function, Landed, Landing, Plan, ReadCall, RefusalKind, StoreCheckForm,
    TurnSet, Upkeep, UpkeepAnswer, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Mode, StoreCheck};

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

#[test]
fn the_sweep_plans_todays_args_in_todays_order_and_still_takes_no_unit_turn() {
    let j = job(StoreCheckForm::Sweep, &[b"--dry-run", b"--delete"]);
    assert_eq!(j.mode(), Mode::Write);
    assert_eq!(j.turn_set(), TurnSet::none());
    match j.decide(&Data::default()) {
        Decision::Planned(p) => assert_eq!(
            p.upkeep,
            Some(Upkeep::Sweep {
                args: vec![b"--dry-run".to_vec(), b"--delete".to_vec()],
            })
        ),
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

#[test]
fn no_answer_before_the_landing_and_none_without_an_upkeep_answer() {
    let j = job(StoreCheckForm::Leftovers, &[]);
    let plan = Plan::read();
    let unlanded = Landing {
        writes: Landed::NotAtAll {
            refusal: ctx_core::contract::Refusal::new(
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
    match probe.answer(&Data::default(), &plan, &landing(Some(failed))) {
        Some(Answer::UpkeepRefused { refusal }) => assert!(matches!(
            refusal.kind,
            RefusalKind::ReadFailed {
                call: ReadCall::Leftovers,
                code: 1,
                ..
            }
        )),
        other => panic!("expected the probe's refusal, got {other:?}"),
    }
}
