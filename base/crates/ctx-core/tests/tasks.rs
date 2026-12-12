//! The eight task verbs called with data: each decision with a fixed state, backlog and journal
//! and nothing started; each answer after a landing; one answer twice; today's refusals, plan
//! writes, receipts and wire bytes.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Data, Decision, Function, GroupAnswer, HookPoint, Lacked, Landing,
    Part, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, TaskShape, TurnSet, Unit,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
    ERR_STORAGE_READ, ERR_UNIT_CLOSED,
};
use ctx_core::job::{
    Add, Caller, Complete, Drop, Job, List, Listed, Mode, Move, Refs, Show, Update,
};
use ctx_core::model::{task_json, taskitem_json, Art, BlockKind};
use ctx_core::text::{jstr, q_join};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state_bytes(status: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n").into_bytes()
}

const BACKLOG: &str = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"first\"\n\n@task t2\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"second\"\n\n@task t3\n  STATUS: DONE\n  OBJECTIVE: \"third\"\n";

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-09-t3-completed\n  ANCHOR: A2\n  WHAT: \"backlog/t3: DONE (shipped)\"\n  THREAD: none\n";

fn data(status: &str, backlog: &str, journal: &str) -> Data {
    Data::with(vec![
        group(
            &[Part::backlog()],
            Some(state_bytes(status)),
            vec![Some(backlog.as_bytes().to_vec())],
        ),
        group(
            &[Part::backlog(), Part::journal()],
            Some(state_bytes(status)),
            vec![
                Some(backlog.as_bytes().to_vec()),
                Some(journal.as_bytes().to_vec()),
            ],
        ),
        Ask::Address {
            address: ctx_core::contract::Ref::new(b"file#./README.md").expect("the ref"),
            outcome: AddressOutcome::Seen,
        },
    ])
}

/// The keys one task verb reads from a unit: the state first, then each part asked.
fn keys(parts: &[Part]) -> Vec<ctx_core::contract::Key> {
    let mut v = vec![ctx_core::contract::Key::unit_part(&unit(), &Part::state())];
    for p in parts {
        v.push(ctx_core::contract::Key::unit_part(&unit(), p));
    }
    v
}

/// One group answered: the state, then each part, in the asked order.
fn group(parts: &[Part], state: Option<Vec<u8>>, vals: Vec<Option<Vec<u8>>>) -> Ask {
    let mut values = vec![state];
    values.extend(vals);
    Ask::Group {
        keys: keys(parts),
        answer: GroupAnswer::Keys(values),
    }
}

/// One unit whose state the store does not hold, its backlog asked and never read.
fn absent_unit(parts: &[Part]) -> Data {
    let mut vals: Vec<Option<Vec<u8>>> = Vec::new();
    for _ in parts {
        vals.push(None);
    }
    Data::with(vec![group(parts, None, vals)])
}

fn seeded() -> Data {
    data("ACTIVE", BACKLOG, JOURNAL)
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lack(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn put(plan: &Plan, part: Part) -> Vec<u8> {
    plan.put(&ctx_core::contract::Key::unit_part(&unit(), &part))
        .expect("the plan's write")
        .to_vec()
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

fn wants(backlog: &[u8], slug: &[u8]) -> Vec<u8> {
    let b = Art::value(true, backlog, Some(BlockKind::Backlog));
    let i = b.find_task(slug).expect("the task");
    q_join(&[
        b"{\"unit\":",
        &jstr(b"u"),
        b",\"task\":",
        &task_json(&b, i),
        b"}",
    ])
}

fn wants_item(backlog: &[u8], slug: &[u8]) -> Vec<u8> {
    let b = Art::value(true, backlog, Some(BlockKind::Backlog));
    let i = b.find_task(slug).expect("the task");
    q_join(&[
        b"{\"unit\":",
        &jstr(b"u"),
        b",\"task\":",
        &taskitem_json(b.items.get(i).expect("the item")),
        b"}",
    ])
}

// ---------------------------------------------------------------- add

#[test]
fn add_decides_one_put_and_lands_the_full_task() {
    let job = Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t4".to_vec(),
        objective: Some(b"fourth".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    };
    let p = planned(Job::Add(job.clone()).decide(&seeded()));
    assert_eq!(
        Job::Add(job.clone()).turn_set(),
        TurnSet::Units(vec![unit()])
    );
    assert_eq!(Job::Add(job.clone()).function(), Function::TaskAdd);
    assert_eq!(p.writes.len(), 1);
    assert_eq!(p.hooks.len(), 1);
    assert_eq!(p.hooks[0].point, HookPoint::TaskLanding);
    assert_eq!(p.hooks[0].pairs[1], (&b"CTX_ACT"[..], b"add".to_vec()));
    let got = put(&p, Part::backlog());
    let want = q_join(&[
        BACKLOG.as_bytes(),
        b"\n@task t4\n  STATUS: TODO\n  OBJECTIVE: \"fourth\"\n",
    ]);
    assert_eq!(
        String::from_utf8_lossy(&got),
        String::from_utf8_lossy(&want)
    );
    let ans = wire(Job::Add(job).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(ans, wants(&got, b"t4"));
    assert!(String::from_utf8_lossy(&ans).contains("\"ordinal\":4"));
}

#[test]
fn add_asks_the_unit_then_each_address_before_planning() {
    let job = Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t4".to_vec(),
        objective: Some(b"fourth".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: Some(Refs::Handed(vec![
            b"file#./README.md".to_vec(),
            b"file#./README.md".to_vec(),
        ])),
    };
    match Job::Add(job.clone()).decide(&Data::new()) {
        Decision::Lacked(Lacked::Group { keys: asked }) => {
            assert_eq!(asked, keys(&[Part::backlog()]));
        }
        other => panic!("expected the group's lack, got {other:?}"),
    }
    let only_unit = Data::with(vec![group(
        &[Part::backlog()],
        Some(state_bytes("ACTIVE")),
        vec![Some(BACKLOG.as_bytes().to_vec())],
    )]);
    match Job::Add(job).decide(&only_unit) {
        Decision::Lacked(Lacked::Address { address }) => {
            assert_eq!(address.as_bytes(), b"file#./README.md")
        }
        other => panic!("expected the address's lack, got {other:?}"),
    }
}

#[test]
fn add_refuses_todays_cases() {
    let base = Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t4".to_vec(),
        objective: Some(b"fourth".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    };
    let dup = Add {
        caller: Caller::default(),
        slug: b"t1".to_vec(),
        ..base.clone()
    };
    let r = refused(Job::Add(dup).decide(&seeded()));
    assert_eq!(r.function, Function::TaskAdd);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::TaskExists {
            slug: b"t1".to_vec(),
            unit: b"u".to_vec(),
        }
    );

    let no_objective = Add {
        caller: Caller::default(),
        objective: None,
        ..base.clone()
    };
    let r = refused(Job::Add(no_objective).decide(&seeded()));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"objective".to_vec(),
        }
    );

    let closed = data("CLOSED", BACKLOG, JOURNAL);
    let r = refused(Job::Add(base.clone()).decide(&closed));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec(),
        }
    );

    let absent = absent_unit(&[Part::backlog()]);
    let r = refused(Job::Add(base.clone()).decide(&absent));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec(),
        }
    );

    let empty = Add {
        caller: Caller::default(),
        unit: Vec::new(),
        ..base.clone()
    };
    let r = refused(Job::Add(empty).decide(&seeded()));
    assert_eq!(r.kind, RefusalKind::MissingUnit);

    let with_ref = Add {
        caller: Caller::default(),
        refs: Some(Refs::Handed(vec![b"file#nope".to_vec()])),
        ..base
    };
    let missing = Data::with(vec![
        group(
            &[Part::backlog()],
            Some(state_bytes("ACTIVE")),
            vec![Some(BACKLOG.as_bytes().to_vec())],
        ),
        Ask::Address {
            address: ctx_core::contract::Ref::new(b"file#nope").expect("the ref"),
            outcome: AddressOutcome::Missing,
        },
    ]);
    let r = refused(Job::Add(with_ref).decide(&missing));
    assert_eq!(r.function, Function::TaskAdd);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"file#nope".to_vec(),
        }
    );
}

#[test]
fn add_reads_a_listed_payload_list_at_todays_point_of_the_checks() {
    let listed = |count: &[u8], items: Vec<Vec<u8>>| Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t4".to_vec(),
        objective: Some(b"fourth".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: Some(Refs::Listed(Listed {
            count: count.to_vec(),
            items,
        })),
    };
    // the unit's own checks run first, so a malformed count never hides them
    let absent = absent_unit(&[Part::backlog()]);
    let r = refused(Job::Add(listed(b"x", Vec::new())).decide(&absent));
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec(),
        }
    );
    let no_objective = Add {
        caller: Caller::default(),
        objective: None,
        ..listed(b"x", Vec::new())
    };
    let r = refused(Job::Add(no_objective).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"objective".to_vec(),
        }
    );
    // the list is read after the field checks, at today's point, under the function's name
    let r = refused(Job::Add(listed(b"x", Vec::new())).decide(&seeded()));
    assert_eq!(r.function, Function::TaskAdd);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::MalformedListCount {
            key: b"refs".to_vec(),
        }
    );
    let r = refused(Job::Add(listed(b"2", vec![b"file#./README.md".to_vec()])).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::ListLacksElement {
            key: b"refs".to_vec(),
            element: 2,
        }
    );
    // a well-formed list is the task's refs, and an absent count is no list at all
    let p = planned(Job::Add(listed(b"1", vec![b"file#./README.md".to_vec()])).decide(&seeded()));
    assert!(String::from_utf8_lossy(&put(&p, Part::backlog())).contains("REFS: [file#./README.md]"));
}

// ---------------------------------------------------------------- update

#[test]
fn update_rewrites_the_named_fields_and_answers_the_full_task() {
    let job = Update {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        objective: Some(b"first, reworded".to_vec()),
        description: Some(b"a description".to_vec()),
        criteria: None,
        details: None,
        refs: None,
    };
    let p = planned(Job::Update(job.clone()).decide(&seeded()));
    let got = put(&p, Part::backlog());
    let s = String::from_utf8_lossy(&got);
    assert!(
        s.contains("@task t1\n  STATUS: TODO\n  OBJECTIVE: \"first, reworded\""),
        "{s}"
    );
    assert!(s.contains("  DESCRIPTION ::\n    a description\n"), "{s}");
    assert!(s.contains("OBJECTIVE: \"second\""), "{s}");
    let ans = wire(Job::Update(job).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(ans, wants(&got, b"t1"));
    assert!(String::from_utf8_lossy(&ans).contains("first, reworded"));
}

#[test]
fn update_refuses_a_task_it_does_not_hold() {
    let job = Update {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t9".to_vec(),
        objective: Some(b"x".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    };
    let r = refused(Job::Update(job).decide(&seeded()));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::TaskNotFound {
            slug: b"t9".to_vec(),
            unit: b"u".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- start and reopen

#[test]
fn start_moves_todo_and_answers_the_item() {
    let job = Move {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    };
    let p = planned(Job::Start(job.clone()).decide(&seeded()));
    let got = put(&p, Part::backlog());
    assert!(String::from_utf8_lossy(&got).contains("@task t1\n  STATUS: IN_PROGRESS"));
    let ans = wire(Job::Start(job).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(ans, wants_item(&got, b"t1"));
    assert_eq!(
        String::from_utf8_lossy(&ans),
        "{\"unit\":\"u\",\"task\":{\"slug\":\"t1\",\"status\":\"IN_PROGRESS\",\"objective\":\"first\"}}"
    );
}

#[test]
fn start_refuses_any_other_status() {
    let job = Move {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t2".to_vec(),
    };
    let r = refused(Job::Start(job).decide(&seeded()));
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::Transition {
            slug: b"t2".to_vec(),
            status: b"IN_PROGRESS".to_vec(),
            allowed: vec![b"TODO".to_vec()],
            verb: b"task.start".to_vec(),
        }
    );
}

#[test]
fn reopen_moves_in_progress_or_done_and_refuses_todo() {
    let done = Move {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t3".to_vec(),
    };
    let p = planned(Job::Reopen(done.clone()).decide(&seeded()));
    assert!(String::from_utf8_lossy(&put(&p, Part::backlog())).contains("@task t3\n  STATUS: TODO"));
    let ans = wire(Job::Reopen(done).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(
        String::from_utf8_lossy(&ans),
        "{\"unit\":\"u\",\"task\":{\"slug\":\"t3\",\"status\":\"TODO\",\"objective\":\"third\"}}"
    );
    let todo = Move {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    };
    let r = refused(Job::Reopen(todo).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::Transition {
            slug: b"t1".to_vec(),
            status: b"TODO".to_vec(),
            allowed: vec![b"IN_PROGRESS".to_vec(), b"DONE".to_vec()],
            verb: b"task.reopen".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- complete

#[test]
fn complete_lands_the_task_and_its_receipt_in_one_batch() {
    let job = Complete {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        evidence: Some(b"ran the suite".to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    };
    let p = planned(Job::Complete(job.clone()).decide(&seeded()));
    assert_eq!(p.writes.len(), 2);
    assert!(String::from_utf8_lossy(&put(&p, Part::backlog())).contains("@task t1\n  STATUS: DONE"));
    let journal = put(&p, Part::journal());
    let want = q_join(&[
        JOURNAL.as_bytes(),
        b"\n@entry 1999-12-31-t1-completed\n  ANCHOR: A2\n  WHAT: \"backlog/t1: DONE (ran the suite)\"\n  THREAD: none\n",
    ]);
    assert_eq!(
        String::from_utf8_lossy(&journal),
        String::from_utf8_lossy(&want)
    );
    let ans = wire(Job::Complete(job).answer(&seeded(), &p, &Landing::all()));
    let b = Art::value(true, &put(&p, Part::backlog()), Some(BlockKind::Backlog));
    let j = Art::value(true, &journal, Some(BlockKind::Journal));
    let ti = b.find_task(b"t1").expect("the task");
    let want = q_join(&[
        b"{\"unit\":",
        &jstr(b"u"),
        b",\"task\":",
        &taskitem_json(b.items.get(ti).expect("the item")),
        b",\"receipt\":",
        &ctx_core::model::entry_json(&j, j.items.len() - 1, false),
        b"}",
    ]);
    assert_eq!(ans, want);
}

#[test]
fn complete_takes_the_next_receipt_suffix_and_refuses_todays_cases() {
    let journal = JOURNAL.to_owned()
        + "\n@entry 1999-12-31-t1-completed\n  ANCHOR: A2\n  WHAT: \"an earlier receipt\"\n";
    let d = data("ACTIVE", BACKLOG, &journal);
    let job = Complete {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        evidence: Some(b"again".to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    };
    let p = planned(Job::Complete(job).decide(&d));
    assert!(String::from_utf8_lossy(&put(&p, Part::journal()))
        .contains("@entry 1999-12-31-t1-completed-1\n"));

    let bad_date = Complete {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        evidence: Some(b"again".to_vec()),
        date: Some(b"10-12-2026".to_vec()),
    };
    let r = refused(Job::Complete(bad_date).decide(&seeded()));
    assert_eq!(r.kind, RefusalKind::DateMalformed);

    let no_evidence = Complete {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        evidence: None,
        date: Some(b"1999-12-31".to_vec()),
    };
    let r = refused(Job::Complete(no_evidence).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"evidence".to_vec(),
        }
    );

    let done = Complete {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t3".to_vec(),
        evidence: Some(b"again".to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    };
    let r = refused(Job::Complete(done).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::Transition {
            slug: b"t3".to_vec(),
            status: b"DONE".to_vec(),
            allowed: vec![b"TODO".to_vec(), b"IN_PROGRESS".to_vec()],
            verb: b"task.complete".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- drop

#[test]
fn drop_removes_the_task_and_lands_its_receipt() {
    let job = Drop {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        reason: None,
        date: Some(b"1999-12-31".to_vec()),
    };
    let p = planned(Job::Drop(job.clone()).decide(&seeded()));
    let b = String::from_utf8_lossy(&put(&p, Part::backlog())).to_string();
    assert!(!b.contains("@task t1"), "{b}");
    assert!(b.contains("@task t2"), "{b}");
    assert!(String::from_utf8_lossy(&put(&p, Part::journal()))
        .contains("@entry 1999-12-31-t1-dropped\n  ANCHOR: A2\n  WHAT: \"backlog/t1: DROPPED (task dropped)\"\n  THREAD: none\n"));
    let ans = wire(Job::Drop(job).answer(&seeded(), &p, &Landing::all()));
    let s = String::from_utf8_lossy(&ans);
    assert!(
        s.starts_with("{\"unit\":\"u\",\"slug\":\"t1\",\"receipt\":{\"kind\":\"entry\""),
        "{s}"
    );
}

#[test]
fn drop_refuses_an_in_progress_task_with_todays_line() {
    let job = Drop {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t2".to_vec(),
        reason: Some(b"not needed".to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    };
    let r = refused(Job::Drop(job).decide(&seeded()));
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::DropInProgress {
            slug: b"t2".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- list and show

#[test]
fn list_filters_and_answers_items() {
    let job = List {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        status: b"TODO".to_vec(),
    };
    let p = planned(Job::List(job.clone()).decide(&seeded()));
    assert!(p.writes.is_empty());
    assert!(p.hooks.is_empty());
    assert_eq!(Job::List(job.clone()).mode(), Mode::Read);
    let ans = wire(Job::List(job).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(
        String::from_utf8_lossy(&ans),
        "{\"unit\":\"u\",\"tasks\":[{\"slug\":\"t1\",\"status\":\"TODO\",\"objective\":\"first\"}]}"
    );
    let bogus = List {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        status: b"in_progress".to_vec(),
    };
    let r = refused(Job::List(bogus).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::ListStatus {
            status: b"in_progress".to_vec(),
        }
    );
}

#[test]
fn show_answers_the_task_whole_and_refuses_a_bad_slug() {
    let job = Show {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    };
    let p = planned(Job::Show(job.clone()).decide(&seeded()));
    let ans = wire(Job::Show(job).answer(&seeded(), &p, &Landing::all()));
    assert_eq!(ans, wants(BACKLOG.as_bytes(), b"t1"));
    let bad = Show {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"bad slug".to_vec(),
    };
    let r = refused(Job::Show(bad).decide(&seeded()));
    assert_eq!(
        r.kind,
        RefusalKind::MalformedSlug {
            slug: b"bad slug".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- the answer, twice

#[test]
fn one_answer_called_twice_reads_the_same_bytes() {
    let job = Show {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    };
    let p = planned(Job::Show(job.clone()).decide(&seeded()));
    let a = Job::Show(job.clone()).answer(&seeded(), &p, &Landing::all());
    let b = Job::Show(job).answer(&seeded(), &p, &Landing::all());
    assert_eq!(wire(a), wire(b));

    let job = Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t4".to_vec(),
        objective: Some(b"fourth".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    };
    let p = planned(Job::Add(job.clone()).decide(&seeded()));
    let a = Job::Add(job.clone()).answer(&seeded(), &p, &Landing::all());
    let b = Job::Add(job).answer(&seeded(), &p, &Landing::all());
    assert_eq!(wire(a), wire(b));
}

#[test]
fn an_answer_that_did_not_land_whole_is_none() {
    let job = Show {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    };
    let p = planned(Job::Show(job.clone()).decide(&seeded()));
    let not_at_all = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::TaskList,
                ERR_INVALID_ARGUMENT,
                RefusalKind::DateMalformed,
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::Show(job).answer(&seeded(), &p, &not_at_all).is_none());
}

// ---------------------------------------------------------------- the shapes the model pins

#[test]
fn the_answer_wire_matches_the_models_task_shapes() {
    let b = Art::value(true, BACKLOG.as_bytes(), Some(BlockKind::Backlog));
    for (slug, shape) in [
        (b"t1".as_slice(), TaskShape::Full),
        (b"t2".as_slice(), TaskShape::Full),
        (b"t3".as_slice(), TaskShape::Item),
    ] {
        let i = b.find_task(slug).expect("the task");
        let task = ctx_core::contract::Task::of(&b, i).expect("the task value");
        let ans = Answer::Task {
            unit: unit(),
            task,
            shape,
        };
        let inner = if shape == TaskShape::Full {
            task_json(&b, i)
        } else {
            taskitem_json(b.items.get(i).expect("the item"))
        };
        let want = q_join(&[b"{\"unit\":", &jstr(b"u"), b",\"task\":", &inner, b"}"]);
        assert_eq!(ans.wire(), want);
    }
}

// ---------------------------------------------------------------- the failed read

fn show() -> Job {
    Job::Show(Show {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
    })
}

fn part_key(part: Part) -> Vec<ctx_core::contract::Key> {
    vec![ctx_core::contract::Key::unit_part(&unit(), &part)]
}

fn a_failed_group() -> ReadFailed {
    ReadFailed {
        code: 2,
        line: b"store.get: error: cannot read key 'u/backlog' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec(),
    }
}

#[test]
fn a_failed_group_asks_again_in_smaller_groups_state_then_each_part_alone() {
    let failed = a_failed_group();
    // the whole group failed: the state alone is the next ask
    let whole = Data::with(vec![Ask::Group {
        keys: keys(&[Part::backlog()]),
        answer: GroupAnswer::Failed(failed.clone()),
    }]);
    assert_eq!(
        lack(show().decide(&whole)),
        Lacked::Group { keys: keys(&[]) }
    );
    // the state alone answered present: the part alone is the next ask
    let state = Data::with(vec![
        Ask::Group {
            keys: keys(&[Part::backlog()]),
            answer: GroupAnswer::Failed(failed),
        },
        Ask::Group {
            keys: keys(&[]),
            answer: GroupAnswer::Keys(vec![Some(state_bytes("ACTIVE"))]),
        },
    ]);
    assert_eq!(
        lack(show().decide(&state)),
        Lacked::Group {
            keys: part_key(Part::backlog())
        }
    );
}

#[test]
fn a_failed_read_is_a_refusal_carrying_the_storage_exit_code_and_line() {
    // the state gone beside a failed group: the unit is not found, and the failure is never read
    // as an absent part
    let state_absent = Data::with(vec![
        Ask::Group {
            keys: keys(&[Part::backlog()]),
            answer: GroupAnswer::Failed(a_failed_group()),
        },
        Ask::Group {
            keys: keys(&[]),
            answer: GroupAnswer::Keys(vec![None]),
        },
    ]);
    let r = refused(show().decide(&state_absent));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec(),
        }
    );

    // the state present and the part's own read failed: the core's refusal is the read's, its
    // exit code and line as values
    let failed = ReadFailed {
        code: 127,
        line: b"driver-resolver: the driver is gone (ERR_DRIVER_NOT_FOUND)\n".to_vec(),
    };
    let part_failed = Data::with(vec![
        Ask::Group {
            keys: keys(&[Part::backlog()]),
            answer: GroupAnswer::Failed(failed.clone()),
        },
        Ask::Group {
            keys: keys(&[]),
            answer: GroupAnswer::Keys(vec![Some(state_bytes("ACTIVE"))]),
        },
        Ask::Group {
            keys: part_key(Part::backlog()),
            answer: GroupAnswer::Failed(failed.clone()),
        },
    ]);
    let r = refused(show().decide(&part_failed));
    assert_eq!(r.function, Function::TaskGet);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: failed.code,
            line: failed.line.clone(),
        }
    );
}
