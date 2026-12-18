//! The unit bootstrap called with data: the decision asks the version-control branch line and the
//! unit's existing keys, refuses today's lines, and plans the four fresh artifacts; the answer
//! reads the landed state twice the same. Fixed values only, nothing started.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Field, Function, Key, Lacked, Landed, Landing, ListAnswer, Part,
    Plan, ReadCall, ReadFailed, Refusal, RefusalKind, TurnSet, Unit, Write, ERR_ENTITY_EXISTS,
    ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Attention, Bootstrap, Caller, Job, Listed, Repos};

const BRANCH: &[u8] = b"feature/x";

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn bootstrap(objective: Option<&[u8]>, repos: Repos) -> Job {
    bootstrap_with(objective, Attention::Derived, repos)
}

fn bootstrap_with(objective: Option<&[u8]>, attention: Attention, repos: Repos) -> Job {
    Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        objective: objective.map(<[u8]>::to_vec),
        attention,
        repos,
    })
}

fn handed(repos: &[&[u8]]) -> Repos {
    Repos::Handed(repos.iter().map(|r| r.to_vec()).collect())
}

fn with_branch(branch: &[u8]) -> Data {
    Data::with(vec![Ask::VersionControl {
        branch: branch.to_vec(),
    }])
}

fn with_keys(keys: &[&[u8]]) -> Data {
    Data::with(vec![
        Ask::VersionControl {
            branch: BRANCH.to_vec(),
        },
        Ask::Prefix {
            prefix: Key::unit_prefix(&unit()),
            answer: ListAnswer::Keys(keys.iter().map(|k| k.to_vec()).collect()),
        },
    ])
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
    plan.put(&Key::unit_part(&unit(), &part))
        .expect("the plan's write")
        .to_vec()
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

fn a_refusal(r: &Refusal, code: &[u8], kind: RefusalKind) {
    assert_eq!(r.function, Function::SessionCreate);
    assert_eq!(r.code.as_bytes(), code);
    assert_eq!(r.kind, kind);
}

// R-b [the-record-r11]
#[test]
fn the_decision_asks_the_branch_line_then_the_units_keys() {
    let job = bootstrap(Some(b"the first unit"), handed(&[b"contexture"]));
    assert_eq!(lack(job.decide(&Data::new())), Lacked::VersionControl);
    assert_eq!(
        lack(job.decide(&with_branch(BRANCH))),
        Lacked::Prefix {
            prefix: Key::unit_prefix(&unit())
        }
    );
    let plan = planned(job.decide(&with_keys(&[])));
    let journal = put(&plan, Part::journal());
    assert!(String::from_utf8_lossy(&journal).contains("git: feature/x"));
}

// TC01 [the-record-r1]
// R-b [the-record-r11]
#[test]
fn the_plan_writes_the_four_fresh_artifacts_in_todays_order() {
    let job = bootstrap(Some(b"the first unit"), handed(&[b"contexture", b"hermes"]));
    let plan = planned(job.decide(&with_keys(&[])));
    let state = b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the first unit\"\nrepos: [contexture, hermes]\n";
    let journal = b"@anchor A1 (\"continues A0\", attention: fresh unit; objective: the first unit; git: feature/x)\n";
    assert_eq!(
        plan.writes,
        vec![
            Write::Put {
                key: Key::unit_part(&unit(), &Part::state()),
                value: state.to_vec(),
            },
            Write::Put {
                key: Key::unit_part(&unit(), &Part::backlog()),
                value: Vec::new(),
            },
            Write::Put {
                key: Key::unit_part(&unit(), &Part::knowledge()),
                value: Vec::new(),
            },
            Write::Put {
                key: Key::unit_part(&unit(), &Part::journal()),
                value: journal.to_vec(),
            },
        ]
    );
    assert_eq!(job.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(job.function(), Function::SessionCreate);
    assert!(plan.hooks.is_empty() && plan.upkeep.is_none());
}

// TC01 [the-record-r1]
#[test]
fn the_answer_reads_the_landed_state_and_reads_the_same_twice() {
    let job = bootstrap(Some(b"the first unit"), handed(&[b"contexture"]));
    let plan = planned(job.decide(&with_keys(&[])));
    let landing = Landing::all();
    let one = wire(job.answer(&Data::new(), &plan, &landing));
    let two = wire(job.answer(&Data::new(), &plan, &landing));
    assert_eq!(one, two);
    assert_eq!(
        one,
        b"{\"unit\":\"u\",\"state\":{\"unit\":\"u\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"the first unit\",\"repos\":[\"contexture\"],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[]}}".to_vec()
    );
}

// R-b [the-record-r11]
#[test]
fn the_answer_reads_a_none_branch_as_todays_attention_line() {
    let job = bootstrap(Some(b"the first unit"), Repos::Handed(Vec::new()));
    let data = Data::with(vec![
        Ask::VersionControl {
            branch: b"none".to_vec(),
        },
        Ask::Prefix {
            prefix: Key::unit_prefix(&unit()),
            answer: ListAnswer::Keys(Vec::new()),
        },
    ]);
    let plan = planned(job.decide(&data));
    let journal = put(&plan, Part::journal());
    assert!(String::from_utf8_lossy(&journal).contains("git: none"));
}

// TC02 [the-record-r11]
// TC28 [the-record-r11]
#[test]
fn a_leftover_of_any_kind_refuses_exists_as_today() {
    let job = bootstrap(Some(b"the first unit"), Repos::Handed(Vec::new()));
    for keys in [
        vec![b"u/state".as_slice()],
        vec![b"u/lanes/l/report".as_slice()],
    ] {
        let r = refused(job.decide(&with_keys(&keys)));
        a_refusal(
            &r,
            ERR_ENTITY_EXISTS.as_bytes(),
            RefusalKind::UnitExists {
                unit: b"u".to_vec(),
            },
        );
    }
}

#[test]
fn the_objective_is_needed_and_one_line() {
    let job = bootstrap(None, Repos::Handed(Vec::new()));
    a_refusal(
        &refused(job.decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::MissingPayloadKey {
            key: b"objective".to_vec(),
        },
    );
    let job = bootstrap(Some(b"first\nsecond"), Repos::Handed(Vec::new()));
    a_refusal(
        &refused(job.decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::TakesOneLine {
            field: Field::Objective,
        },
    );
    let job = bootstrap(Some(b"first\rsecond"), Repos::Handed(Vec::new()));
    a_refusal(
        &refused(job.decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::HoldsCarriageReturn {
            field: Field::Objective,
        },
    );
}

#[test]
fn a_branch_carrying_a_carriage_return_refuses_the_attention() {
    let job = bootstrap(Some(b"the first unit"), Repos::Handed(Vec::new()));
    let r = refused(job.decide(&Data::with(vec![Ask::VersionControl {
        branch: b"main\r".to_vec(),
    }])));
    a_refusal(
        &r,
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::HoldsCarriageReturn {
            field: Field::Attention,
        },
    );
}

// UD-12 [the-record-r11]
#[test]
fn a_data_door_hands_todays_attention_and_asks_no_branch() {
    let job = bootstrap_with(
        Some(b"the first unit"),
        Attention::Given(Some(b"compliance fixture".to_vec())),
        Repos::Handed(Vec::new()),
    );
    // only the unit keys are answered: a branch ask would leave the decision lacking
    let data = Data::with(vec![Ask::Prefix {
        prefix: Key::unit_prefix(&unit()),
        answer: ListAnswer::Keys(Vec::new()),
    }]);
    let plan = planned(job.decide(&data));
    let journal = put(&plan, Part::journal());
    assert!(String::from_utf8_lossy(&journal)
        .contains("@anchor A1 (\"continues A0\", attention: compliance fixture)"));
    let none = bootstrap_with(
        Some(b"the first unit"),
        Attention::Given(None),
        Repos::Handed(Vec::new()),
    );
    a_refusal(
        &refused(none.decide(&Data::new())),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::MissingPayloadKey {
            key: b"attention".to_vec(),
        },
    );
    let cr = bootstrap_with(
        Some(b"the first unit"),
        Attention::Given(Some(b"a\rb".to_vec())),
        Repos::Handed(Vec::new()),
    );
    a_refusal(
        &refused(cr.decide(&Data::new())),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::HoldsCarriageReturn {
            field: Field::Attention,
        },
    );
}

// UD-12 [the-record-r11]
#[test]
fn a_payload_repos_list_is_read_after_the_attention_check() {
    let job = |repos: Repos| bootstrap(Some(b"the first unit"), repos);
    let listed = |count: &[u8], items: &[&[u8]]| {
        Repos::Listed(Listed {
            count: count.to_vec(),
            items: items.iter().map(|i| i.to_vec()).collect(),
        })
    };
    a_refusal(
        &refused(job(listed(b"x", &[])).decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::MalformedReposCount,
    );
    a_refusal(
        &refused(job(listed(b"2", &[b"contexture"])).decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::ReposLacksElement { element: 2 },
    );
    a_refusal(
        &refused(job(listed(b"1", &[b"con\ntexture"])).decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::TakesOneLine {
            field: Field::ReposElement,
        },
    );
    a_refusal(
        &refused(job(listed(b"1", &[b"con\rtexture"])).decide(&with_keys(&[]))),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::HoldsCarriageReturn {
            field: Field::ReposElement,
        },
    );
    // the empty list reads as today's empty repos
    let plan = planned(job(Repos::Handed(Vec::new())).decide(&with_keys(&[])));
    assert!(put(&plan, Part::state())
        .windows(b"repos: []".len())
        .any(|w| w == b"repos: []"));
}

// UD-12 [the-record-r11]
// TC24 [the-engine-r9]
#[test]
fn a_malformed_unit_and_a_missing_unit_refuse_before_anything() {
    let malformed = Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: b"bad slug".to_vec(),
        objective: Some(b"x".to_vec()),
        attention: Attention::Derived,
        repos: Repos::Handed(Vec::new()),
    });
    a_refusal(
        &refused(malformed.decide(&Data::new())),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::MalformedUnit {
            unit: b"bad slug".to_vec(),
        },
    );
    let missing = Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: Vec::new(),
        objective: Some(b"x".to_vec()),
        attention: Attention::Derived,
        repos: Repos::Handed(Vec::new()),
    });
    a_refusal(
        &refused(missing.decide(&Data::new())),
        ERR_INVALID_ARGUMENT.as_bytes(),
        RefusalKind::MissingUnit,
    );
}

#[test]
fn a_not_whole_landing_answers_nothing() {
    let job = bootstrap(Some(b"the first unit"), Repos::Handed(Vec::new()));
    let plan = planned(job.decide(&with_keys(&[])));
    let landing = Landing {
        writes: Landed::NotAtAll {
            refusal: Refusal::new(
                Function::SessionCreate,
                ERR_INVALID_ARGUMENT,
                RefusalKind::DateMalformed,
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(job.answer(&Data::new(), &plan, &landing).is_none());
}

// storage-faults [the-record-r9, the-engine-r21]
#[test]
fn a_failed_listing_is_a_refusal_carrying_its_exit_code_and_line() {
    let job = bootstrap(Some(b"the first unit"), handed(&[b"contexture"]));
    let failed = ReadFailed {
        code: 2,
        line: b"store.list: error: cannot read key 'u/' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec(),
    };
    let data = Data::with(vec![
        Ask::VersionControl {
            branch: BRANCH.to_vec(),
        },
        Ask::Prefix {
            prefix: Key::unit_prefix(&unit()),
            answer: ListAnswer::Failed(failed.clone()),
        },
    ]);
    let r = refused(job.decide(&data));
    assert_eq!(r.function, Function::SessionCreate);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: failed.code,
            line: failed.line.clone(),
        }
    );
}
