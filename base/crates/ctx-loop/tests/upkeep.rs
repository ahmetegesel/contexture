//! The loop's upkeep slot: a plan's upkeep call is carried after its writes and before the answer,
//! its answer rides in the landing, a dry run's call is made too, a failed call travels back as
//! today's storage refusal, and the sweep takes no unit turn. The store check's two forms are the
//! first plans that carry one.

#![cfg(test)]

mod common;

use ctx_core::contract::{
    Answer, Landed, ReadCall, RefusalKind, StoreCheckForm, UpkeepAnswer, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, StoreCheck};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const RESOLVER: &str = r##"
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut calls = fs::read_to_string(root.join("calls")).unwrap_or_default();
    calls.push_str(&args.join(" "));
    calls.push('\n');
    if root.join(".contexture/tmp/locks/unit").is_dir() {
        calls.push_str("turn held\n");
    } else {
        calls.push_str("no turn\n");
    }
    fs::write(root.join("calls"), calls).expect("the calls");
    let answer = |text: &str| {
        let _ = std::io::stdout().write_all(text.as_bytes());
        let _ = std::io::stdout().flush();
    };
    match args.first().map(String::as_str).unwrap_or("") {
        "storage.leftovers" => {
            answer("{\"root\":{\"state\":\"walked\",\"documents\":2,\"entries\":3}}\n");
            std::process::exit(0);
        }
        "storage.sweep" => {
            if root.join("fail-sweep").exists() {
                let _ = std::io::stderr().write_all(
                    b"storage.sweep: error: 1 entry whose name holds a newline lies in the reach (ERR_STORAGE_READ)\n",
                );
                std::process::exit(2);
            }
            answer("{\"mode\":\"move\",\"root\":{\"state\":\"walked\",\"emptied\":0}}\n");
            std::process::exit(0);
        }
        "storage.health" => {
            answer("{\"health\":\"ok\"}\n");
            std::process::exit(0);
        }
        _ => std::process::exit(1),
    }
}
"##;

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
    root
}

fn drawer(name: &str) -> Vec<u8> {
    let root = scratch(name);
    common::place(&root, "upkeep", RESOLVER);
    root
}

fn job(form: StoreCheckForm, args: &[&[u8]]) -> Job {
    Job::StoreCheck(StoreCheck {
        caller: Caller::default(),
        form,
        sweep_args: args.iter().map(|a| a.to_vec()).collect(),
    })
}

fn calls(root: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .expect("the calls")
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_sweep_is_carried_as_the_plans_upkeep_after_the_landing_and_its_answer_rides_back() {
    let root = drawer("sweep");
    let run = Loop::new(
        Store::open(&root, b"store"),
        4242,
        Vec::new(),
        ctx_storage::LOCK_WAIT,
    );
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
            answer: b"{\"mode\":\"move\",\"root\":{\"state\":\"walked\",\"emptied\":0}}\n".to_vec(),
        })
    );
    match answer {
        Answer::Checked { form, upkeep } => {
            assert_eq!(form, StoreCheckForm::Sweep);
            assert_eq!(upkeep, landing.upkeep.clone().expect("the upkeep answer"));
        }
        other => panic!("expected the carried answer, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec!["storage.sweep store", "no turn"],
        "the sweep is the one call and no unit turn is taken"
    );
    remove_tree(&root);
}

#[test]
fn a_dry_runs_upkeep_is_still_made_and_its_flags_are_todays() {
    let root = drawer("dry");
    let run = Loop::new(
        Store::open(&root, b"store"),
        4242,
        Vec::new(),
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&job(StoreCheckForm::Sweep, &[b"--dry-run"]));
    assert!(matches!(out, Outcome::Answered { .. }), "{out:?}");
    assert_eq!(
        calls(&root),
        vec!["storage.sweep store --dry-run", "no turn"],
        "a dry run asks the driver and takes no turn"
    );
    remove_tree(&root);
}

#[test]
fn the_leftovers_probe_is_an_upkeep_and_its_answer_rides_back() {
    let root = drawer("leftovers");
    let run = Loop::new(
        Store::open(&root, b"store"),
        4242,
        Vec::new(),
        ctx_storage::LOCK_WAIT,
    );
    match run.run(&job(StoreCheckForm::Leftovers, &[])) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            assert_eq!(
                landing.upkeep,
                Some(UpkeepAnswer {
                    ok: true,
                    code: 0,
                    answer: b"{\"root\":{\"state\":\"walked\",\"documents\":2,\"entries\":3}}\n"
                        .to_vec(),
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
    assert_eq!(calls(&root), vec!["storage.leftovers store", "no turn"]);
    remove_tree(&root);
}

#[test]
fn a_failed_upkeep_travels_back_as_todays_storage_refusal_with_its_call_and_code() {
    let root = drawer("failed");
    std::fs::write(path_of(&q(&[&root, b"/fail-sweep"])), b"").expect("the marker");
    let run = Loop::new(
        Store::open(&root, b"store"),
        4242,
        Vec::new(),
        ctx_storage::LOCK_WAIT,
    );
    match run.run(&job(StoreCheckForm::Sweep, &[])) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            let failed = UpkeepAnswer {
                ok: false,
                code: 2,
                answer: b"storage.sweep: error: 1 entry whose name holds a newline lies in the reach (ERR_STORAGE_READ)\n".to_vec(),
            };
            assert_eq!(landing.writes, Landed::All);
            assert_eq!(landing.upkeep, Some(failed.clone()));
            match answer {
                Answer::UpkeepRefused { refusal } => {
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
                other => panic!("expected the upkeep's refusal, got {other:?}"),
            }
        }
        other => panic!("expected the failed upkeep's answer, got {other:?}"),
    }
    remove_tree(&root);
}
