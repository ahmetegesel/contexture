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
