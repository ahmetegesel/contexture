//! ctx unit diagnose called with data: the resolver's handshake and probes, the whole listing's
//! ACTIVE count, and the mode registry the human form names. Fixed answers, no storage and no
//! process.

#![cfg(test)]

use ctx_core::contract::{
    ActiveCount, Answer, Ask, Data, Decision, DriverSource, Function, GroupAnswer, Key, Lacked,
    Landing, ListAnswer, Plan, ReadFailed, ResolverAnswer,
};
use ctx_core::diagnose::{answer_diagnose, decide_diagnose};
use ctx_core::job::{Caller, Diagnose, Job, Mode};

fn key(unit: &str, part: &str) -> Key {
    Key::new(format!("{unit}/{part}").into_bytes())
}

fn prefix(data: &mut Data, keys: &[&str]) {
    data.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(keys.iter().map(|k| k.as_bytes().to_vec()).collect()),
    });
}

fn one(data: &mut Data, key: Key, value: Option<Vec<u8>>) {
    data.add(Ask::Group {
        keys: vec![key],
        answer: GroupAnswer::Keys(vec![value]),
    });
}

fn state(status: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\n").into_bytes()
}

fn job(json: bool, leftovers: bool) -> Diagnose {
    Diagnose {
        caller: Caller::default(),
        config_present: true,
        config_driver: None,
        env_driver: Some(b"posix".to_vec()),
        leftovers,
        json,
        record: false,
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

fn ok(out: &str) -> ResolverAnswer {
    ResolverAnswer {
        code: 0,
        out: out.as_bytes().to_vec(),
        err: Vec::new(),
    }
}

/// The handshake, the health, and the listing: two units, one ACTIVE and one CLOSED.
fn base(j: &Diagnose) -> Data {
    let mut d = Data::new();
    assert_eq!(lacked(decide_diagnose(j, &d)), Lacked::Descriptor);
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    assert_eq!(
        lacked(decide_diagnose(j, &d)),
        Lacked::Health {
            namespace: b"unit".to_vec()
        }
    );
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}"),
    });
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    one(&mut d, key("u-a", "journal"), None);
    one(&mut d, key("u-b", "journal"), None);
    d
}

fn answer(j: &Diagnose, data: &Data) -> Answer {
    answer_diagnose(j, data, &Plan::read(), &Landing::all()).expect("the diagnose answers")
}

// X-f-STORE [the-engine-r24]
// X-q-ACTIVE [the-engine-r24]
// DIAG-LEFTOVERS [the-engine-r-lf7vr]
// X-f-HEALTH [the-engine-r24]
#[test]
fn the_diagnose_asks_the_handshake_the_health_the_listing_the_probes_and_the_modes() {
    let j = job(false, true);
    let mut d = base(&j);
    assert_eq!(
        lacked(decide_diagnose(&j, &d)),
        Lacked::Leftovers {
            namespace: b"unit".to_vec()
        }
    );
    d.add(Ask::Leftovers {
        namespace: b"unit".to_vec(),
        answer: ok("{\"root\":{\"state\":\"walked\"}}"),
    });
    assert_eq!(lacked(decide_diagnose(&j, &d)), Lacked::Modes);
    d.add(Ask::Modes {
        registry: b"exact\tan exact match\n".to_vec(),
    });
    planned(decide_diagnose(&j, &d));
    assert_eq!(Mode::Read, Job::Diagnose(j.clone()).mode());
    assert_eq!(Function::Diagnose.name(), b"diagnose");
    match answer(&j, &d) {
        Answer::Diagnosed {
            config_present,
            driver_name,
            driver_source,
            descriptor,
            health,
            active,
            modes,
            leftovers,
            ..
        } => {
            assert!(config_present);
            assert_eq!(driver_name, b"posix");
            assert_eq!(driver_source, DriverSource::Environment);
            assert_eq!(descriptor.code, 0);
            assert_eq!(health.code, 0);
            assert_eq!(active, ActiveCount::Count(1));
            assert_eq!(modes, Some(b"exact\tan exact match\n".to_vec()));
            assert!(leftovers.is_some());
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

#[test]
fn the_json_form_never_asks_the_mode_registry() {
    let j = job(true, false);
    let d = base(&j);
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { modes, .. } => assert_eq!(modes, None),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// X-q-UNREAD [the-engine-r24]
#[test]
fn a_failed_listing_reads_as_an_unknown_count_carrying_the_call_s_line() {
    let j = job(true, false);
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{}"),
    });
    d.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(vec![b"u-a/state".to_vec()]),
    });
    d.add(Ask::Group {
        keys: vec![key("u-a", "state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'u-a/state' in namespace 'unit' (ERR_STORAGE_READ)\n"
                .to_vec(),
        }),
    });
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(
            active,
            ActiveCount::Unread(
                b"store.get: error: cannot read key 'u-a/state' in namespace 'unit' (ERR_STORAGE_READ)\n"
                    .to_vec()
            )
        ),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

/// A loop over a fixed namespace: answers every lack the decision names, one storage call for
/// each key and for each listing, and counts how often the decision is run.
fn drive(j: &Diagnose, listing: &[String], values: &[(String, Vec<u8>)]) -> (Data, usize, usize) {
    let mut d = Data::new();
    let (mut rounds, mut calls) = (0, 0);
    loop {
        rounds += 1;
        assert!(rounds < 10_000, "the decision never planned");
        match decide_diagnose(j, &d) {
            Decision::Planned(_) => return (d, rounds, calls),
            Decision::Lacked(Lacked::Descriptor) => {
                d.add(Ask::Descriptor {
                    answer: ok("{\"driver\":\"posix\"}"),
                });
            }
            Decision::Lacked(Lacked::Health { namespace }) => {
                d.add(Ask::Health {
                    namespace,
                    answer: ok("{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}"),
                });
            }
            Decision::Lacked(Lacked::Prefix { prefix }) => {
                calls += 1;
                let under: Vec<Vec<u8>> = listing
                    .iter()
                    .filter(|k| k.as_bytes().starts_with(prefix.as_bytes()))
                    .map(|k| k.as_bytes().to_vec())
                    .collect();
                d.add(Ask::Prefix {
                    prefix,
                    answer: ListAnswer::Keys(under),
                });
            }
            Decision::Lacked(Lacked::Group { keys }) => {
                calls += 1;
                let k = &keys[0];
                let v = values
                    .iter()
                    .find(|(n, _)| n.as_bytes() == k.as_bytes())
                    .map(|(_, v)| v.clone());
                d.add(Ask::Group {
                    keys,
                    answer: GroupAnswer::Keys(vec![v]),
                });
            }
            Decision::Lacked(Lacked::Groups { groups }) => {
                for keys in groups {
                    assert_eq!(keys.len(), 1, "every group is one key");
                    calls += 1;
                    let k = &keys[0];
                    let v = values
                        .iter()
                        .find(|(n, _)| n.as_bytes() == k.as_bytes())
                        .map(|(_, v)| v.clone());
                    d.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Keys(vec![v]),
                    });
                }
            }
            Decision::Lacked(Lacked::Modes) => {
                d.add(Ask::Modes {
                    registry: b"exact\tan exact match\n".to_vec(),
                });
            }
            other => panic!("an unexpected decision {other:?}"),
        }
    }
}

#[test]
fn the_listing_decision_runs_once_for_each_set_and_never_once_for_each_key() {
    let j = job(true, false);
    let listing: Vec<String> = [
        "u-a/journal",
        "u-a/state",
        "u-b/journal",
        "u-b/state",
        "u-c/journal",
        "u-c/state",
        "u-d/journal",
        "u-d/state",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let journal =
        b"@entry 2026-09-20-e\n  ANCHOR: A1\n  WHAT: \"an event\"\n  THREAD: none\n".to_vec();
    let values: Vec<(String, Vec<u8>)> = vec![
        ("u-a/state".into(), state("ACTIVE")),
        ("u-a/journal".into(), journal.clone()),
        ("u-b/journal".into(), journal.clone()),
        ("u-c/state".into(), state("CLOSED")),
        ("u-d/state".into(), state("ACTIVE")),
        ("u-d/journal".into(), journal),
    ];
    let (d, rounds, calls) = drive(&j, &listing, &values);
    // The listing, the four states, and the four journals: today's single calls, one for each key.
    assert_eq!(calls, 1 + 4 + 4);
    // The descriptor and the health, the listing, the states as one set, the journals as one set,
    // then the plan: never a run of the decision for each key.
    assert_eq!(rounds, 6);
    assert_eq!(d.asks().len(), 2 + 1 + 4 + 4);
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(active, ActiveCount::Count(2)),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

#[test]
fn a_failed_group_inside_the_state_set_reads_as_an_unknown_count_and_no_later_key_is() {
    let j = job(true, false);
    let line =
        b"store.get: error: cannot read key 'u-b/state' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec();
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{}"),
    });
    prefix(&mut d, &["u-a/state", "u-b/state", "u-c/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    d.add(Ask::Group {
        keys: vec![key("u-b", "state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: line.clone(),
        }),
    });
    let asks = d.asks().len();
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(active, ActiveCount::Unread(line)),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
    assert_eq!(d.asks().len(), asks, "no later key was asked");
}

#[test]
fn a_failed_group_inside_the_journal_set_reads_as_an_unknown_count_and_no_later_key_is() {
    let j = job(true, false);
    let line =
        b"store.get: error: cannot read key 'u-b/journal' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec();
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{}"),
    });
    prefix(&mut d, &["u-a/state", "u-b/state", "u-c/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    one(&mut d, key("u-c", "state"), Some(state("ACTIVE")));
    one(
        &mut d,
        key("u-a", "journal"),
        Some(b"@entry 2026-09-20-e\n  WHAT: \"an event\"\n  THREAD: none\n".to_vec()),
    );
    d.add(Ask::Group {
        keys: vec![key("u-b", "journal")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: line.clone(),
        }),
    });
    let asks = d.asks().len();
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(active, ActiveCount::Unread(line)),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
    assert_eq!(d.asks().len(), asks, "no later key was asked");
}

#[test]
fn the_driver_name_falls_from_the_environment_to_the_configuration_to_the_default() {
    let mut j = job(false, false);
    j.env_driver = None;
    j.config_driver = Some(b"fixture".to_vec());
    let d = base(&j);
    match answer(&j, &d) {
        Answer::Diagnosed {
            driver_name,
            driver_source,
            ..
        } => {
            assert_eq!(driver_name, b"fixture");
            assert_eq!(driver_source, DriverSource::Config);
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
    j.config_driver = None;
    let d = base(&j);
    match answer(&j, &d) {
        Answer::Diagnosed {
            driver_name,
            driver_source,
            ..
        } => {
            assert_eq!(driver_name, b"posix");
            assert_eq!(driver_source, DriverSource::Default);
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// X-q-ZERO [the-engine-r24]
#[test]
fn zero_active_units_are_counted_when_every_unit_is_closed() {
    let j = job(true, false);
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}"),
    });
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    one(&mut d, key("u-a", "state"), Some(state("CLOSED")));
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    one(&mut d, key("u-a", "journal"), None);
    one(&mut d, key("u-b", "journal"), None);
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(active, ActiveCount::Count(0)),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// X-f-STORE [the-engine-r24]
// X-q-ACTIVE [the-engine-r24]
#[test]
fn a_healthy_answer_with_active_units_carries_the_health_and_the_count_unchanged() {
    let j = job(true, false);
    let d = base(&j);
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { health, active, .. } => {
            assert_eq!(health.code, 0);
            assert_eq!(
                health.out,
                b"{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}".to_vec()
            );
            assert_eq!(active, ActiveCount::Count(1));
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// X-f-LOCK [the-engine-r24]
#[test]
fn only_the_unit_namespaces_health_answer_is_read() {
    let j = job(true, false);
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"docs".to_vec(),
        answer: ok("{\"health\":\"locked\",\"detail\":\"\",\"store\":\"present\"}"),
    });
    assert_eq!(
        lacked(decide_diagnose(&j, &d)),
        Lacked::Health {
            namespace: b"unit".to_vec()
        },
        "another namespace's health answer does not answer the unit probe"
    );
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}"),
    });
    prefix(&mut d, &["u-a/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    one(&mut d, key("u-a", "journal"), None);
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { health, .. } => assert_eq!(
            health.out,
            b"{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}".to_vec(),
            "the unit namespace's answer is the one carried"
        ),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// DIAG-NO-LEFTOVERS [the-engine-r-lf7vr]
#[test]
fn without_leftovers_the_answer_carries_no_leftovers() {
    let j = job(true, false);
    let d = base(&j);
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { leftovers, .. } => assert_eq!(leftovers, None),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
    let mut d = base(&j);
    d.add(Ask::Leftovers {
        namespace: b"unit".to_vec(),
        answer: ok("{\"root\":{\"state\":\"walked\"}}"),
    });
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { leftovers, .. } => {
            assert_eq!(leftovers, None, "--leftovers off carries no leftovers key")
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

// DIAG-LEFTOVERS-FAILED [the-engine-r-lf7vr]
#[test]
fn a_failed_leftovers_probe_is_carried_as_its_answer_and_never_refused() {
    let j = job(true, true);
    let mut d = base(&j);
    let failed = ResolverAnswer {
        code: 2,
        out: Vec::new(),
        err: b"the data file of namespace 'unit' cannot be read (ERR_STORAGE_READ)\n".to_vec(),
    };
    d.add(Ask::Leftovers {
        namespace: b"unit".to_vec(),
        answer: failed.clone(),
    });
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { leftovers, .. } => {
            let l = leftovers.expect("the failed probe is carried as data");
            assert_eq!(l, failed);
            assert_eq!(l.code, 2);
            assert!(String::from_utf8_lossy(&l.err).contains("cannot be read"));
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

#[test]
fn an_empty_environment_driver_falls_through_to_config_then_the_posix_default() {
    let mut j = job(false, false);
    j.env_driver = Some(Vec::new());
    j.config_driver = Some(b"sqlite".to_vec());
    let d = base(&j);
    match answer(&j, &d) {
        Answer::Diagnosed {
            config_driver,
            driver_name,
            driver_source,
            ..
        } => {
            assert_eq!(config_driver, Some(b"sqlite".to_vec()));
            assert_eq!(driver_name, b"sqlite");
            assert_eq!(driver_source, DriverSource::Config);
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
    j.config_driver = Some(Vec::new());
    let d = base(&j);
    match answer(&j, &d) {
        Answer::Diagnosed {
            config_driver,
            driver_name,
            driver_source,
            ..
        } => {
            assert_eq!(config_driver, Some(Vec::new()));
            assert_eq!(driver_name, b"posix");
            assert_eq!(driver_source, DriverSource::Default);
        }
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}

fn record_unit(status: &str) -> Vec<u8> {
    format!("objective: \"a unit\"\nstatus: \"{status}\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n").into_bytes()
}

// DIAG-RECORD [the-record-r1]
#[test]
fn record_diagnose_counts_the_active_unit_records_and_no_old_state() {
    let mut j = job(true, false);
    j.record = true;
    let mut d = Data::new();
    d.add(Ask::Descriptor {
        answer: ok("{\"driver\":\"posix\"}"),
    });
    d.add(Ask::Health {
        namespace: b"unit".to_vec(),
        answer: ok("{\"health\":\"ok\",\"detail\":\"\",\"store\":\"present\"}"),
    });
    prefix(&mut d, &["alpha", "alpha/scope/s1", "beta", "gamma"]);
    d.add(Ask::Group {
        keys: vec![
            Key::new(b"alpha".to_vec()),
            Key::new(b"beta".to_vec()),
            Key::new(b"gamma".to_vec()),
        ],
        answer: GroupAnswer::Keys(vec![
            Some(record_unit("active")),
            Some(record_unit("closed")),
            Some(record_unit("active")),
        ]),
    });
    planned(decide_diagnose(&j, &d));
    match answer(&j, &d) {
        Answer::Diagnosed { active, .. } => assert_eq!(active, ActiveCount::Count(2)),
        other => panic!("expected the diagnosed answer, got {other:?}"),
    }
}
