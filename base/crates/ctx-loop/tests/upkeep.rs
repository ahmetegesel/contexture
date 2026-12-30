//! The loop's upkeep slot: a plan's upkeep call is carried after its writes and before the answer,
//! its answer rides in the landing, a dry run's call is made too, a failed call travels back as
//! today's storage refusal, and the sweep takes no unit turn. The store check's two forms are the
//! first plans that carry one.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{
    Answer, Landed, RefusalKind, StoreCheckForm, UpkeepAnswer, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, StoreCheck};
use ctx_loop::run::{Loop, Outcome};
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const GHOST: &[u8] = b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/store-check-sweep/upkeep-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    common::declare(
        &root,
        "store",
        "root: .contexture/store\nkey: <container>/<id>\n",
    );
    root
}

fn ghost(root: &[u8]) {
    std::fs::write(
        path_of(&q(&[root, b"/.contexture/config"])),
        b"record.format: 2\nstorage.driver: ghost\n",
    )
    .expect("the config");
}

fn job(form: StoreCheckForm, args: &[&[u8]]) -> Job {
    Job::StoreCheck(StoreCheck {
        caller: Caller::default(),
        form,
        sweep_args: args.iter().map(|a| a.to_vec()).collect(),
    })
}

#[test]
fn the_sweep_is_carried_as_the_plans_upkeep_after_the_landing_and_its_answer_rides_back() {
    let root = scratch("sweep");
    let store = common::store(&root, b"store");
    let expected = store.sweep(&[]).expect("the direct sweep answer");
    let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
    let out = run.run(&job(StoreCheckForm::Sweep, &[]));
    let (answer, landing) = match out {
        Outcome::Answered {
            answer, landing, ..
        } => (answer, landing),
        other => panic!("expected the upkeep's answer, got {other:?}"),
    };
    assert_eq!(landing.writes, Landed::All);
    assert_eq!(
        landing.upkeep,
        Some(UpkeepAnswer {
            ok: true,
            code: 0,
            answer: expected,
        })
    );
    match answer {
        Answer::Checked { form, upkeep } => {
            assert_eq!(form, StoreCheckForm::Sweep);
            assert_eq!(upkeep, landing.upkeep.clone().expect("the upkeep answer"));
        }
        other => panic!("expected the carried answer, got {other:?}"),
    }
    remove_tree(&root);
}

#[test]
fn a_dry_runs_upkeep_is_still_made_and_its_flags_are_todays() {
    let root = scratch("dry");
    let store = common::store(&root, b"store");
    let expected = store.sweep(&[b"--dry-run"]).expect("the dry sweep answer");
    let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
    let out = run.run(&job(StoreCheckForm::Sweep, &[b"--dry-run"]));
    match out {
        Outcome::Answered { landing, .. } => {
            assert_eq!(
                landing.upkeep,
                Some(UpkeepAnswer {
                    ok: true,
                    code: 0,
                    answer: expected,
                })
            );
        }
        other => panic!("expected the answered run, got {other:?}"),
    }
    remove_tree(&root);
}

#[test]
fn the_leftovers_probe_is_an_upkeep_and_its_answer_rides_back() {
    let root = scratch("leftovers");
    let store = common::store(&root, b"store");
    let expected = store.leftovers().expect("the direct leftovers answer");
    let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
    match run.run(&job(StoreCheckForm::Leftovers, &[])) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            assert_eq!(
                landing.upkeep,
                Some(UpkeepAnswer {
                    ok: true,
                    code: 0,
                    answer: expected,
                })
            );
            assert!(matches!(
                answer,
                Answer::Checked {
                    form: StoreCheckForm::Leftovers,
                    ..
                }
            ));
        }
        other => panic!("expected the probe's answer, got {other:?}"),
    }
    remove_tree(&root);
}

#[test]
fn a_failed_upkeep_travels_back_as_todays_storage_refusal_with_its_call_and_code() {
    let root = scratch("failed");
    ghost(&root);
    let store = common::store(&root, b"store");
    let failed = store.sweep(&[]).expect_err("the refused sweep");
    assert_eq!(failed.rc, 2);
    assert_eq!(failed.stderr, GHOST);
    let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
    match run.run(&job(StoreCheckForm::Sweep, &[])) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            let upkeep = UpkeepAnswer {
                ok: false,
                code: 2,
                answer: GHOST.to_vec(),
            };
            assert_eq!(landing.writes, Landed::All);
            assert_eq!(landing.upkeep, Some(upkeep));
            match answer {
                Answer::UpkeepRefused { refusal } => {
                    assert_eq!(refusal.code, ERR_STORAGE_READ);
                    assert_eq!(
                        refusal.kind,
                        RefusalKind::ReadFailed {
                            call: ctx_core::contract::ReadCall::Sweep,
                            code: 2,
                            line: GHOST.to_vec(),
                        }
                    );
                }
                other => panic!("expected the upkeep's refusal, got {other:?}"),
            }
        }
        other => panic!("expected the failed upkeep's answer, got {other:?}"),
    }
    remove_tree(&root);
}
